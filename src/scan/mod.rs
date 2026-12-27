//! Goes through the logs twice: once to find out what the secrets are, once to find every copy of each of them, also
//! where nothing around it gives it away.

mod skip;
pub mod sqlite;
pub mod text;
mod work;

use crate::apps::{KEYED, SIGNED, Source};
use crate::escape::{canonical, spellings, word_edge_after, word_edge_before};
use crate::json;
use crate::rules::{Confidence, Hit, Rules, judge};
use crate::secret::Secret;
use aho_corasick::{AhoCorasick, MatchKind};
use anyhow::Result;
use skip::{Found, Skipper};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};
use work::{Done, Lined, Task, What, over};

pub const HUNTED: &str = "hunted";

#[derive(Clone, Debug, PartialEq)]
pub enum At {
    File {
        offset: u64,
    },
    Cell {
        table: Arc<str>,
        column: Arc<str>,
        row: sqlite::Row,
        offset: usize,
    },
    /// Left behind in the free space of a database, after the row was deleted or changed.
    Ghost,
}

#[derive(Clone, Debug)]
pub struct Place {
    pub source: usize,
    pub at: At,
    /// Counted from 1. For a database, the row.
    pub line: usize,
    pub len: usize,
    pub cursed: Option<&'static str>,
}

#[derive(Clone, Debug)]
pub struct Finding {
    pub rule: &'static str,
    pub name: &'static str,
    pub confidence: Confidence,
    pub secret: Secret,
    pub prefix: usize,
    pub revoke: &'static str,
    pub places: Vec<Place>,
    /// Copies in ordinary text that were left out, because the value looks like a common word.
    pub elsewhere: usize,
}

impl Finding {
    pub fn preview(&self) -> String {
        self.secret.preview(self.prefix)
    }

    /// How many copies are risky to change.
    pub fn cursed(&self) -> usize {
        self.places.iter().filter(|p| p.cursed.is_some()).count()
    }
}

#[derive(Default)]
pub struct Report {
    pub sources: Vec<Source>,
    pub findings: Vec<Finding>,
    pub trouble: Vec<String>,
    pub bytes: u64,
    pub took: Duration,
}

/// Shared with whoever is watching. The scan stops soon after `cancel` is set.
#[derive(Default)]
pub struct Progress {
    pub total: AtomicU64,
    pub done: AtomicU64,
    pub found: AtomicUsize,
    pub cancel: AtomicBool,
}

impl Progress {
    pub fn share(&self) -> f64 {
        self.done.load(Relaxed) as f64 / self.total.load(Relaxed).max(1) as f64
    }
}

struct Raw {
    secret: Secret,
    rule: &'static str,
    confidence: Confidence,
    place: Place,
}

/// A piece of a source: some text, and how to name a position in it.
struct Piece<'a> {
    source: usize,
    buf: &'a [u8],
    base: u64,
    lines: usize,
    cell: Option<&'a sqlite::Cell<'a>>,
    cursed: Option<&'static str>,
}

impl Piece<'_> {
    /// Where a hit is and whether it's risky. None when it's machine text that only looked like a secret.
    fn place(&self, start: usize, len: usize) -> Option<(Place, bool)> {
        let (lo, hi) = if self.cell.is_some() { (0, self.buf.len()) } else { text::line_around(self.buf, start) };
        let record = &self.buf[lo..hi];
        let json = record.iter().find(|b| !b.is_ascii_whitespace()).is_some_and(|b| matches!(b, b'{' | b'['));
        let mut cursed = self.cursed;
        if json && let Some(spot) = json::spot(record, start - lo) {
            if json::is_machine_text(&spot.path) {
                return None;
            }
            if cursed.is_none() && memchr::memmem::find(record, b"ignature").or_else(|| memchr::memmem::find(record, b"ncrypted")).is_some() {
                let v = serde_json::from_slice(record).unwrap_or_default();
                cursed = json::is_signed(&v, &spot.path).then_some(SIGNED);
            }
        }
        let (at, line) = match self.cell {
            Some(c) => (
                At::Cell { table: c.table.name.clone(), column: c.column.clone(), row: c.row.clone(), offset: start },
                match c.row {
                    sqlite::Row::Id(n) => *n as usize,
                    sqlite::Row::Key(_) => 0,
                },
            ),
            None => (At::File { offset: self.base + start as u64 }, self.lines + memchr::memchr_iter(b'\n', &self.buf[..lo]).count() + 1),
        };
        // A binary cell can hold JSON anywhere, so escaping is taken off there too.
        let escaped = json || self.cell.is_some_and(|c| !c.is_text);
        Some((Place { source: self.source, at, line, len, cursed }, escaped))
    }
}

/// Reads what a task is about and calls `f` with each piece of it.
fn each_piece<T>(t: &Task, logins: bool, p: &Progress, buf: &mut Vec<u8>, mut f: impl FnMut(Piece, &mut Vec<T>)) -> Result<Done<T>> {
    let mut d = Done { items: vec![], lines: 0, trouble: vec![] };
    let (source, own) = (t.source, t.from.cursed);
    match t.what {
        What::Cells { n, of } => {
            let db = sqlite::open(&t.path, false)?;
            d.trouble = sqlite::cells(&db, (n, of), |c| {
                if logins || !(c.table.login || c.fixed) {
                    let cursed = if c.fixed { Some(KEYED) } else { own };
                    f(Piece { source, buf: c.bytes, base: 0, lines: 0, cell: Some(&c), cursed }, &mut d.items);
                }
                !p.cancel.load(Relaxed)
            })?;
        }
        What::Packed => text::pieces(text::unpack(&t.path)?, |buf, base, lines| {
            f(Piece { source, buf, base, lines, cell: None, cursed: own }, &mut d.items);
            !p.cancel.load(Relaxed)
        })?,
        What::Piece { n, of } | What::Raw { n, of } => {
            let (part, base) = text::piece(&t.path, n, of, buf)?;
            let buf = &buf[part];
            f(Piece { source, buf, base, lines: 0, cell: None, cursed: own }, &mut d.items);
            if n + 1 < of {
                d.lines = memchr::memchr_iter(b'\n', buf).count();
            }
        }
    }
    Ok(d)
}

impl Lined for Raw {
    fn after(&mut self, lines: usize) {
        self.place.after(lines);
    }
}

impl Lined for Place {
    fn after(&mut self, lines: usize) {
        if matches!(self.at, At::File { .. }) {
            self.line += lines;
        }
    }
}

/// What the second time through says about a value.
enum Copy {
    At(Place),
    /// It's in a row, wherever that is.
    InRow,
    /// It's somewhere in the file of a database.
    InFile,
}

impl Lined for (usize, Copy) {
    fn after(&mut self, lines: usize) {
        if let Copy::At(p) = &mut self.1 {
            p.after(lines);
        }
    }
}

/// Looks for anything that looks like a secret, and for every copy of it. `known` are values the person gave.
pub fn scan(sources: Vec<Source>, rules: Option<&Rules>, known: &[Secret], p: &Progress) -> Report {
    let began = Instant::now();
    let bytes: u64 = sources.iter().map(|s| s.size).sum();
    p.total.store(bytes * if rules.is_some() { 2 } else { 1 }, Relaxed);
    let mut trouble = Vec::new();
    let mut raws: Vec<Raw> = Vec::new();
    if let Some(rules) = rules {
        let found = over(&sources, false, p, &mut trouble, |t, buf| {
            each_piece(t, false, p, buf, |piece, out| {
                for Hit { start, end, rule, confidence } in rules.find(piece.buf) {
                    if let Some((place, escaped)) = piece.place(start, end - start) {
                        out.push(Raw { secret: Secret::new(&canonical(&piece.buf[start..end], escaped)), rule, confidence, place });
                        p.found.fetch_add(1, Relaxed);
                    }
                }
            })
        });
        raws = found.into_iter().map(|x| x.1).collect();
    }
    let mut findings = gather(raws, rules, known);
    findings.iter_mut().for_each(|f| tidy(&mut f.places));
    let guessed: Vec<Vec<Place>> = findings.iter().map(|f| f.places.clone()).collect();
    copies(&sources, &mut findings, p, &mut trouble);
    for (f, own) in findings.iter_mut().zip(guessed) {
        demote_if_common(f, own);
    }
    findings.retain(|f| !f.places.is_empty());
    findings.sort_by(|a, b| b.confidence.cmp(&a.confidence).then(b.places.len().cmp(&a.places.len())).then(a.name.cmp(b.name)));
    trouble.sort();
    trouble.dedup();
    Report { sources, findings, trouble, bytes, took: began.elapsed() }
}

/// A guess that turns up all over ordinary text is a word, not a secret. It keeps only the places where the text around
/// it said "secret", and says how many others there were.
fn demote_if_common(f: &mut Finding, own: Vec<Place>) {
    let guess = f.confidence < Confidence::Sure && f.rule != HUNTED;
    let strong = f.secret.len() >= 16 && judge::is_distinct(f.secret.bytes());
    if guess && !strong && f.places.len() >= 60 && f.places.len() > own.len() * 12 {
        f.confidence = Confidence::Maybe;
        f.elsewhere = f.places.len() - own.len();
        f.places = own;
    }
}

/// One finding per value, however many times it was seen.
fn gather(raws: Vec<Raw>, rules: Option<&Rules>, known: &[Secret]) -> Vec<Finding> {
    let mut by: HashMap<Secret, Finding> = HashMap::new();
    for k in known {
        let f = Finding {
            rule: HUNTED,
            name: "The one you're hunting",
            confidence: Confidence::Sure,
            secret: k.clone(),
            prefix: 0,
            revoke: "",
            places: vec![],
            elsewhere: 0,
        };
        by.insert(k.clone(), f);
    }
    for r in raws {
        let Some(rule) = rules.and_then(|x| x.get(r.rule)) else { continue };
        let f = by.entry(r.secret.clone()).or_insert_with(|| Finding {
            rule: rule.id,
            name: rule.name,
            confidence: r.confidence,
            secret: r.secret,
            prefix: rule.prefix,
            revoke: rule.revoke,
            places: vec![],
            elsewhere: 0,
        });
        if r.confidence > f.confidence {
            (f.rule, f.name, f.confidence, f.prefix, f.revoke) = (rule.id, rule.name, r.confidence, rule.prefix, rule.revoke);
        }
        f.places.push(r.place);
    }
    by.into_values().collect()
}

/// Whether finding this text somewhere else means it's the same secret, and not just the same word.
pub fn worth_following(f: &Finding) -> bool {
    f.rule == HUNTED || judge::is_distinct(f.secret.bytes()) || (f.confidence == Confidence::Sure && f.secret.len() >= 12)
}

/// Looks for all known values at once, the leftmost and longest first.
enum Net {
    Quick(Skipper),
    /// For values that are too short to skip over anything.
    Thorough(AhoCorasick),
}

impl Net {
    fn new(words: &[Vec<u8>]) -> Option<Net> {
        Skipper::new(words)
            .map(Net::Quick)
            .or_else(|| AhoCorasick::builder().match_kind(MatchKind::LeftmostLongest).build(words).ok().map(Net::Thorough))
    }

    fn find<'a>(&'a self, buf: &'a [u8]) -> impl Iterator<Item = Found> + 'a {
        let mut from = 0;
        std::iter::from_fn(move || {
            let m = match self {
                Net::Quick(s) => s.next(buf, from)?,
                Net::Thorough(ac) => ac.find(aho_corasick::Input::new(buf).range(from..)).map(|m| Found {
                    word: m.pattern().as_usize(),
                    start: m.start(),
                    end: m.end(),
                })?,
            };
            from = m.end;
            Some(m)
        })
    }
}

/// Finds every spelling of every known value in every source.
fn copies(sources: &[Source], findings: &mut [Finding], p: &Progress, trouble: &mut Vec<String>) {
    let (mut words, mut owner) = (Vec::new(), Vec::new());
    for (i, f) in findings.iter().enumerate().filter(|(_, f)| worth_following(f)) {
        for s in spellings(f.secret.bytes()) {
            words.push(s);
            owner.push(i);
        }
    }
    if words.is_empty() {
        return;
    }
    let Some(net) = Net::new(&words) else { return };
    // A short word also has to stand on its own.
    let fits = |buf: &[u8], start: usize, end: usize| {
        end - start >= 12
            || (!buf[start].is_ascii_alphanumeric() || word_edge_before(buf, start))
                && (!buf[end - 1].is_ascii_alphanumeric() || word_edge_after(buf, end))
    };
    let found = over(sources, true, p, trouble, |t, buf| {
        let raw = matches!(t.what, What::Raw { .. });
        // Whose value was seen in this task already, to say it only once.
        let mut seen: HashSet<usize> = HashSet::new();
        each_piece(t, true, p, buf, |piece, out| {
            for m in net.find(piece.buf) {
                let who = owner[m.word];
                if raw {
                    if fits(piece.buf, m.start, m.end) && seen.insert(who) {
                        out.push((who, Copy::InFile));
                    }
                    continue;
                }
                if piece.cell.is_some() && seen.insert(who) {
                    out.push((who, Copy::InRow));
                }
                if piece.cell.is_some_and(|c| c.table.login) || !fits(piece.buf, m.start, m.end) {
                    continue;
                }
                if let Some((place, _)) = piece.place(m.start, m.end - m.start) {
                    out.push((who, Copy::At(place)));
                }
            }
        })
    });
    // What's in the file of a database but in none of its rows was left behind.
    let (mut in_rows, mut in_files) = (HashSet::new(), BTreeSet::new());
    for (source, (who, copy)) in found {
        match copy {
            Copy::At(place) => findings[who].places.push(place),
            Copy::InRow => _ = in_rows.insert((source, who)),
            Copy::InFile => _ = in_files.insert((source, who)),
        }
    }
    for (source, who) in in_files.into_iter().filter(|x| !in_rows.contains(x)) {
        findings[who].places.push(Place { source, at: At::Ghost, line: 0, len: 0, cursed: sources[source].cursed });
    }
    for f in findings.iter_mut() {
        tidy(&mut f.places);
    }
}

/// Puts places in order and drops the ones that are inside another.
fn tidy(places: &mut Vec<Place>) {
    let mut by: BTreeMap<(usize, String), Vec<Place>> = BTreeMap::new();
    for p in places.drain(..) {
        let group = match &p.at {
            At::File { .. } => String::new(),
            At::Cell { table, column, row, .. } => format!("{table}\0{row:?}\0{column}"),
            At::Ghost => "\u{10ffff}".into(),
        };
        by.entry((p.source, group)).or_default().push(p);
    }
    let offset = |p: &Place| match p.at {
        At::File { offset } => offset,
        At::Cell { offset, .. } => offset as u64,
        At::Ghost => 0,
    };
    for (_, mut group) in by {
        group.sort_by_key(|p| (offset(p), std::cmp::Reverse(p.len)));
        let mut end = None;
        for p in group {
            if end.is_none_or(|e| offset(&p) >= e) {
                end = Some(offset(&p) + p.len.max(1) as u64);
                places.push(p);
            }
        }
    }
    places.sort_by_key(|p| p.source);
}

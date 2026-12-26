//! Turns chosen findings into X's, then goes back and proves they're gone.

mod sqlite;
mod text;

use crate::apps::{KEYED, Kind};
use crate::escape::{canonical, spellings};
use crate::live::Live;
use crate::scan::{self, At, Place, Progress, Report};
use crate::secret::Secret;
use anyhow::{Context, Result};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

pub const LIVE: &str = "its chat is open or was used in the last two minutes";

#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Also mask hits that could stop an app from continuing a chat.
    pub cursed: bool,
    /// Also touch logs that are in use.
    pub live: bool,
    /// Copy every log here first. The copies still hold the secrets.
    pub backup: Option<PathBuf>,
    /// Places to leave alone: the finding, and which of its places.
    pub spare: HashSet<(usize, usize)>,
}

/// One stretch of bytes to mask.
#[derive(Clone)]
pub struct Mark {
    pub offset: u64,
    pub len: usize,
    pub secret: Secret,
}

#[derive(Clone, Debug)]
pub struct Skipped {
    pub finding: usize,
    pub path: PathBuf,
    pub line: usize,
    pub why: String,
}

#[derive(Default, Debug)]
pub struct Outcome {
    /// Copies masked, for each finding by its number.
    pub wiped: BTreeMap<usize, usize>,
    pub skipped: Vec<Skipped>,
    pub notes: Vec<String>,
    pub files: usize,
    /// Copies the check afterwards still found, other than the skipped ones.
    pub survivors: usize,
}

impl Outcome {
    pub fn total(&self) -> usize {
        self.wiped.values().sum()
    }
}

/// X's, exactly as long as what was there. Real line ends stay, so lines keep their numbers.
pub fn blank(v: &[u8]) -> Vec<u8> {
    v.iter().map(|b| if matches!(b, b'\n' | b'\r') { *b } else { b'X' }).collect()
}

fn still_there(secret: &Secret, now: &[u8]) -> bool {
    now == secret.bytes() || canonical(now, true) == secret.bytes() || spellings(secret.bytes()).iter().any(|s| s == now)
}

struct Target<'a> {
    finding: usize,
    place: &'a Place,
    secret: &'a Secret,
}

fn save_copy(dir: &Path, path: &Path, kind: Kind, n: usize) -> Result<()> {
    let to = dir.join(format!("{n:04}-{}", path.file_name().unwrap_or_default().to_string_lossy()));
    if kind == Kind::Sqlite {
        scan::sqlite::open(path, false)?.execute("VACUUM INTO ?1", [to.to_string_lossy()])?;
    } else {
        std::fs::copy(path, &to)?;
    }
    Ok(())
}

fn private_folder(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Masks every copy of the chosen findings. `tick` is called with the finding whose copies in one log are done.
pub fn wipe(report: &Report, chosen: &[usize], opts: &Options, mut tick: impl FnMut(usize)) -> Result<Outcome> {
    let mut out = Outcome::default();
    let live = Live::now();
    let mut by: BTreeMap<usize, Vec<Target>> = BTreeMap::new();
    for &finding in chosen {
        let f = &report.findings[finding];
        for (_, place) in f.places.iter().enumerate().filter(|(i, _)| !opts.spare.contains(&(finding, *i))) {
            by.entry(place.source).or_default().push(Target { finding, place, secret: &f.secret });
        }
    }
    let mut touched = Vec::new();
    for (n, (s, mut targets)) in by.into_iter().enumerate() {
        let source = &report.sources[s];
        let skip = |out: &mut Outcome, t: &Target, why: &str| {
            out.skipped.push(Skipped { finding: t.finding, path: source.path.clone(), line: t.place.line, why: why.into() });
        };
        if !opts.live && live.has(&source.path) {
            targets.iter().for_each(|t| skip(&mut out, t, LIVE));
            continue;
        }
        targets.retain(|t| match t.place.cursed {
            Some(why) if !opts.cursed || why == KEYED => {
                skip(&mut out, t, why);
                false
            }
            _ => true,
        });
        if targets.is_empty() {
            continue;
        }
        if let Some(dir) = &opts.backup {
            private_folder(dir)?;
            save_copy(dir, &source.path, source.kind, n)
                .with_context(|| format!("couldn't back up {}, so nothing in it was changed", source.path.display()))?;
        }
        let (stay, note) = match one(source.kind, &source.path, &mut targets) {
            Ok(r) => r,
            Err(e) => (targets.iter().enumerate().map(|(i, _)| (i, format!("{e:#}"))).collect(), None),
        };
        if let Some(note) = note {
            out.notes.push(format!(
                "{}: old copies may linger in its free space until you close the app and run this again ({note})",
                source.path.display()
            ));
        }
        for (i, why) in &stay {
            skip(&mut out, &targets[*i], why);
        }
        if stay.len() < targets.len() {
            out.files += 1;
            touched.push(s);
        }
        for (i, t) in targets.iter().enumerate() {
            if !stay.iter().any(|(x, _)| *x == i) {
                *out.wiped.entry(t.finding).or_default() += 1;
                tick(t.finding);
            }
        }
    }
    out.survivors = survivors(report, &touched, &out, &opts.spare);
    Ok(out)
}

type Stay = (Vec<(usize, String)>, Option<String>);

fn one(kind: Kind, path: &Path, targets: &mut [Target]) -> Result<Stay> {
    if kind != Kind::Sqlite {
        let marks: Vec<Mark> = targets
            .iter()
            .map(|t| Mark { offset: if let At::File { offset } = t.place.at { offset } else { 0 }, len: t.place.len, secret: t.secret.clone() })
            .collect();
        return Ok((text::wipe(path, kind, &marks)?, None));
    }
    // Ghosts go with the cleaning up, which every change to a database ends with.
    let place = |t: &Target| match &t.place.at {
        At::Cell { table, column, row, offset } => (table.to_string(), column.to_string(), format!("{row:?}"), *offset),
        _ => (String::from("\u{10ffff}"), String::new(), String::new(), 0),
    };
    targets.sort_by_key(place);
    let marks: Vec<sqlite::CellMark> = targets
        .iter()
        .filter_map(|t| match &t.place.at {
            At::Cell { table, column, row, offset } => Some(sqlite::CellMark {
                table: table.to_string(),
                column: column.to_string(),
                row: row.clone(),
                mark: Mark { offset: *offset as u64, len: t.place.len, secret: t.secret.clone() },
            }),
            _ => None,
        })
        .collect();
    let done = sqlite::wipe(path, &marks)?;
    let mut stay = done.stay;
    if let Some(note) = &done.note {
        stay.extend((marks.len()..targets.len()).map(|i| (i, note.clone())));
    }
    Ok((stay, done.note))
}

/// Searches the changed logs again for the values that were wiped.
fn survivors(report: &Report, touched: &[usize], out: &Outcome, spare: &HashSet<(usize, usize)>) -> usize {
    let secrets: Vec<Secret> =
        out.wiped.keys().map(|f| &report.findings[*f]).filter(|f| f.elsewhere == 0 && scan::worth_following(f)).map(|f| f.secret.clone()).collect();
    let sources = touched.iter().map(|s| report.sources[*s].clone()).collect();
    let again = scan::scan(sources, None, &secrets, &Progress::default());
    let found: usize = again.findings.iter().map(|f| f.places.len()).sum();
    let paths: Vec<&PathBuf> = again.sources.iter().map(|s| &s.path).collect();
    let expected = out
        .skipped
        .iter()
        .filter(|s| out.wiped.contains_key(&s.finding) && scan::worth_following(&report.findings[s.finding]) && paths.contains(&&s.path))
        .count();
    let spared = spare.iter().filter(|(f, p)| out.wiped.contains_key(f) && touched.contains(&report.findings[*f].places[*p].source)).count();
    found.saturating_sub(expected + spared)
}

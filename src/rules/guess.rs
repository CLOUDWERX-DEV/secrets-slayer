//! Secrets without a shape of their own, found by the words around them: `password = "…"`, `--password …`, and the
//! way people really hand them over in a chat: "the pass is …".

use super::{Confidence, Hit, judge, quick};
use regex::bytes::Regex;
use std::sync::LazyLock;

pub const ASSIGNED: &str = "assigned";
pub const SPOKEN: &str = "spoken";

pub const KEYWORDS: &[&str] = &[
    "password",
    "passwd",
    "passphrase",
    "passcode",
    "pwd",
    "secret",
    "api_key",
    "apikey",
    "api-key",
    "api key",
    "access_key",
    "accesskey",
    "private_key",
    "_token",
    "-token",
    "token",
    "credential",
    "pass",
    " pw ",
    " pin ",
    "sshpass",
    "curl ",
];

static ASSIGN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?i)([a-z0-9_.-]{0,40}?(?:password|passwd|passphrase|passcode|pwd|secret|api[_-]?key|access[_-]?key|private[_-]?key|token|credential|(?:db|root|admin|user|smtp|sudo|redis|mysql|pg|vault)[_-]?pass)[a-z0-9_-]{0,24})(\\*["'`])?\s{0,3}(?::=|=>|[:=])\s{0,3}(\\*["'`])?"#,
    )
    .expect("pattern")
});

static FLAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)(?:--(?:password|passwd|pass|token|secret|api-key|access-token|client-secret)[= ]|\bsshpass\s+-p\s*|\s-u\s+\\*["']?[a-z0-9_.@-]{1,64}:)(\\*["'])?"#).expect("pattern")
});

static SPEECH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?i)\b(pass(?:word|phrase|code|wd)?|pwd|pw|pin(?:\s?code)?|secret(?:\s+key)?|token|api\s?key|credentials?)(?:\s+(?:for|to|on|of)\s+[a-z0-9 ._-]{1,30}?)?\s*(?:\s(?:is|was|are|=)|:|->)\s+(?:now\s+|still\s+)?(\\*["'`])?"#,
    )
    .expect("pattern")
});

/// Endings of names that hold something about a secret instead of the secret, when one of `HEADS` is in front of them.
const ABOUT: [&str; 32] = [
    "count", "hash", "digest", "path", "file", "name", "url", "uri", "id", "type", "length", "len", "hint", "label", "field", "env", "var", "limit",
    "usage", "budget", "prompt", "policy", "strength", "expires", "expiry", "at", "ttl", "manager", "required", "enabled", "mode", "store",
];
const HEADS: [&str; 6] = ["_", "credential", "secret", "-", "token", "password"];
const NOT_SECRET: [&str; 11] =
    ["public", "tokeniz", "element", "page_token", "next_token", "cancellation", "special_token", "eos_token", "bos_token", "pad_token", "per_token"];

/// `max_tokens`, `password_hash`, `token_count`. The name has to be lowercase.
fn about_a_secret(low: &[u8]) -> bool {
    let edge = |b: &u8| matches!(b, b'_' | b'-' | b'.');
    let from = low.iter().position(|b| !edge(b)).unwrap_or(low.len());
    let to = low.iter().rposition(|b| !edge(b)).map_or(from, |i| i + 1);
    let n = &low[from..to];
    let about = |e: &str| n.strip_suffix(e.as_bytes()).is_some_and(|rest| HEADS.iter().any(|h| rest.ends_with(h.as_bytes())));
    n.ends_with(b"tokens") || ABOUT.iter().any(|e| about(e)) || NOT_SECRET.iter().any(|x| n.windows(x.len()).any(|w| w == x.as_bytes()))
}

/// The end of a quoted value: up to the same quote, minus the backslashes that belong to it.
fn quoted_end(buf: &[u8], from: usize, quote: &[u8]) -> Option<usize> {
    let q = *quote.last()?;
    let depth = quote.len() - 1;
    let stop = buf.len().min(from + 400);
    let mut i = from;
    while i < stop {
        if buf[i] == b'\n' {
            return None;
        }
        if buf[i] == q {
            let slashes = buf[from..i].iter().rev().take_while(|b| **b == b'\\').count();
            if slashes <= depth {
                return Some(i - slashes);
            }
        }
        i += 1;
    }
    None
}

fn bare_end(buf: &[u8], from: usize) -> usize {
    let stop = buf.len().min(from + 400);
    let mut i = from;
    while i < stop && !buf[i].is_ascii_whitespace() && !b"\"'`\\,;<>(){}[]|".contains(&buf[i]) {
        i += 1;
    }
    while i > from && b".:!?".contains(&buf[i - 1]) && !judge::Mix::of(&buf[from..i - 1]).symbol {
        i -= 1;
    }
    i
}

/// Anything shorter isn't taken for a secret.
const SHORTEST: usize = 6;

fn grade(v: &[u8], quoted: bool, passwordish: bool) -> Option<Confidence> {
    if v.len() < SHORTEST || judge::is_stand_in(v) || judge::is_code(v) {
        return None;
    }
    let m = judge::Mix::of(v);
    if v.contains(&b' ') && !(m.digit && passwordish) {
        return None;
    }
    if passwordish && judge::is_distinct(v) {
        return Some(Confidence::Likely);
    }
    if v.len() >= 16 && m.digit && m.letter() && judge::entropy(v) >= 3.2 {
        return Some(Confidence::Likely);
    }
    (m.digit || quoted && passwordish).then_some(Confidence::Maybe)
}

/// `name = value`, in any config, shell or JSON spelling.
fn assigned(buf: &[u8], lo: usize, hi: usize, hits: &mut Vec<Hit>) {
    let mut found = Vec::new();
    if !quick::settings(buf, lo, hi, &mut found) {
        found = by_pattern(buf, lo, hi);
    }
    for s in found {
        let quote = &buf[s.quote..s.end];
        let end = if quote.is_empty() {
            bare_end(buf, s.end)
        } else {
            let Some(e) = quoted_end(buf, s.end, quote) else { continue };
            e
        };
        // A bare name with a call or an index after it is code.
        if quote.is_empty() && matches!(buf.get(end), Some(b'(' | b'[')) {
            continue;
        }
        // Most values are numbers or words, and that's quicker to see than what the name means.
        if end - s.end < SHORTEST {
            continue;
        }
        let low = buf[s.lo..s.hi].to_ascii_lowercase();
        if about_a_secret(&low) {
            continue;
        }
        let passwordish = low.windows(4).any(|w| w == b"pass") || low.windows(3).any(|w| w == b"pwd");
        if let Some(confidence) = grade(&buf[s.end..end], !quote.is_empty(), passwordish) {
            hits.push(Hit { start: s.end, end, rule: ASSIGNED, confidence });
        }
    }
}

/// The same settings by the book.
fn by_pattern(buf: &[u8], lo: usize, hi: usize) -> Vec<quick::Setting> {
    let found = ASSIGN.captures_iter(&buf[lo..hi]).filter_map(|c| {
        let (all, name) = (c.get(0)?, c.get(1)?);
        let end = lo + all.end();
        Some(quick::Setting { lo: lo + name.start(), hi: lo + name.end(), quote: c.get(3).map_or(end, |q| lo + q.start()), end })
    });
    found.collect()
}

fn flagged(buf: &[u8], lo: usize, hi: usize, hits: &mut Vec<Hit>) {
    for c in FLAG.captures_iter(&buf[lo..hi]) {
        let Some(all) = c.get(0) else { continue };
        let start = lo + all.end();
        let end = c.get(1).and_then(|q| quoted_end(buf, start, q.as_bytes())).unwrap_or_else(|| bare_end(buf, start));
        if let Some(confidence) = grade(&buf[start..end], c.get(1).is_some(), true) {
            hits.push(Hit { start, end, rule: ASSIGNED, confidence });
        }
    }
}

/// "the router pass is Lamp42 & moth71, so…": takes words for as long as they look like a password, not like speech.
fn spoken(buf: &[u8], lo: usize, hi: usize, hits: &mut Vec<Hit>) {
    for c in SPEECH.captures_iter(&buf[lo..hi]) {
        let (Some(all), Some(word)) = (c.get(0), c.get(1)) else { continue };
        let start = lo + all.end();
        let end = match c.get(2) {
            Some(q) => match quoted_end(buf, start, q.as_bytes()) {
                Some(e) => e,
                None => continue,
            },
            None => phrase_end(buf, start),
        };
        let v = &buf[start..end];
        let pin = word.as_bytes().to_ascii_lowercase().starts_with(b"pin");
        if pin && (4..=8).contains(&v.len()) && v.iter().all(u8::is_ascii_digit) {
            hits.push(Hit { start, end, rule: SPOKEN, confidence: Confidence::Maybe });
        } else if let Some(confidence) = grade(v, c.get(2).is_some(), word.as_bytes().to_ascii_lowercase().starts_with(b"p")) {
            hits.push(Hit { start, end, rule: SPOKEN, confidence });
        }
    }
}

fn phrase_end(buf: &[u8], start: usize) -> usize {
    let (mut end, mut at, mut before) = (start, start, start..start);
    for _ in 0..5 {
        let word_end = at + buf[at..].iter().take(200).take_while(|b| !b.is_ascii_whitespace() && !b"\"\\`<>".contains(b)).count();
        let mut word = &buf[at..word_end];
        let mut last = false;
        while let Some((tail, rest)) = word.split_last() {
            if !b",.;)".contains(tail) {
                break;
            }
            (word, last) = (rest, true);
        }
        let m = judge::Mix::of(word);
        if word.is_empty() || !(m.digit || m.symbol) || word.iter().all(|b| b.is_ascii_alphabetic() || *b == b'\'') {
            break;
        }
        // "Lamp42 & moth71" is one password, "abc123 v2" isn't: words only join up around a bare symbol.
        let bare = |w: &[u8]| !w.is_empty() && !w.iter().any(u8::is_ascii_alphanumeric);
        if end > start && !bare(word) && !bare(&buf[before.clone()]) {
            break;
        }
        end = at + word.len();
        // One symbol at the end is more likely "and" than part of it.
        let (joined, held) = (at..end, before.end);
        let goes_on = !last && buf.get(word_end) == Some(&b' ') && buf.get(word_end + 1).is_some_and(|b| !b.is_ascii_whitespace());
        let next = buf.get(word_end + 1..).map(|r| &r[..r.iter().take(200).take_while(|b| !b.is_ascii_whitespace()).count()]).unwrap_or_default();
        if before.end > start && word.len() == 1 && bare(word) && !(goes_on && next.iter().any(u8::is_ascii_digit)) {
            return held;
        }
        before = joined;
        if last || buf.get(word_end) != Some(&b' ') {
            break;
        }
        at = word_end + 1;
    }
    end
}

/// Tries every guess on the text around a keyword.
pub fn around(buf: &[u8], lo: usize, hi: usize, hits: &mut Vec<Hit>) {
    assigned(buf, lo, hi, hits);
    let odd = quick::has_odd_letter(&buf[lo..hi]);
    if odd || quick::may_have_flag(&buf[lo..hi]) {
        flagged(buf, lo, hi, hits);
    }
    if odd || quick::may_be_told(&buf[lo..hi]) {
        spoken(buf, lo, hi, hits);
    }
}

/// Holds the quick way next to the patterns. Says what's different.
#[cfg(test)]
pub fn differs(buf: &[u8]) -> Option<String> {
    let mut found = Vec::new();
    if quick::settings(buf, 0, buf.len(), &mut found) {
        let book = by_pattern(buf, 0, buf.len());
        if found != book {
            return Some(format!("settings {found:?} and {book:?}"));
        }
    }
    let odd = quick::has_odd_letter(buf);
    if !odd && !quick::may_have_flag(buf) && FLAG.is_match(buf) {
        return Some("flag".into());
    }
    (!odd && !quick::may_be_told(buf) && SPEECH.is_match(buf)).then(|| "speech".into())
}

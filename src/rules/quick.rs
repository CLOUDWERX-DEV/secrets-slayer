//! Quick looks at the text around a keyword. The patterns in `guess` say what counts, but running them costs far more
//! than finding out that there's nothing for them. So this either does their work by hand or tells when they're worth
//! running, and the tests hold it next to the patterns.

/// One `name = ` as the pattern for settings would find it: the name, the quote after the sign, and where the value starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setting {
    pub lo: usize,
    pub hi: usize,
    pub quote: usize,
    pub end: usize,
}

const SPACE: u8 = 1;
const QUOTE: u8 = 2;
const NAME: u8 = 4;
/// A space, or the start of something outside ASCII that may be one.
const GAP: u8 = 8;

/// What kind of letter each byte is.
static KIND: [u8; 256] = {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        let b = i as u8;
        if b == b' ' || (b >= 9 && b <= 13) {
            t[i] |= SPACE | GAP;
        }
        if matches!(b, b'"' | b'\'' | b'`') {
            t[i] |= QUOTE;
        }
        if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.') {
            t[i] |= NAME;
        }
        if b >= 0x80 {
            t[i] |= GAP;
        }
        i += 1;
    }
    t
};

fn is(b: u8, kind: u8) -> bool {
    KIND[usize::from(b)] & kind != 0
}
fn is_space(b: u8) -> bool {
    is(b, SPACE)
}
fn is_quote(b: u8) -> bool {
    is(b, QUOTE)
}
fn is_name(b: u8) -> bool {
    is(b, NAME)
}

/// Whether these letters are at `at`, in either case.
fn says(b: &[u8], at: usize, word: &str) -> bool {
    b.get(at..at + word.len()).is_some_and(|x| x.eq_ignore_ascii_case(word.as_bytes()))
}

/// There are two letters outside ASCII that count as an s and a k when case doesn't matter.
pub fn has_odd_letter(b: &[u8]) -> bool {
    !b.is_ascii() && b.windows(2).any(|w| w == [0xC5, 0xBF] || w == [0x84, 0xAA])
}

/// `head`, maybe a `_` or `-`, and `tail`. Returns the length, or 0.
fn pair(b: &[u8], at: usize, head: &str, tail: &str) -> usize {
    if !says(b, at, head) {
        return 0;
    }
    let mut i = at + head.len();
    if matches!(b.get(i), Some(b'_' | b'-')) {
        i += 1;
    }
    if says(b, i, tail) { i + tail.len() - at } else { 0 }
}

/// How long the word for a secret is that starts at `at`, or 0.
fn secret_word(b: &[u8], at: usize) -> usize {
    let one = |w: &str| if says(b, at, w) { w.len() } else { 0 };
    let pass = |w: &str| pair(b, at, w, "pass");
    match b[at] | 32 {
        b'p' => ["password", "passwd", "passphrase", "passcode", "pwd"]
            .iter()
            .map(|w| one(w))
            .find(|n| *n > 0)
            .unwrap_or_else(|| pair(b, at, "private", "key").max(pass("pg"))),
        b't' => one("token"),
        b'c' => one("credential"),
        b's' => one("secret").max(pass("smtp")).max(pass("sudo")),
        b'a' => pair(b, at, "api", "key").max(pair(b, at, "access", "key")).max(pass("admin")),
        b'd' => pass("db"),
        b'r' => pass("root").max(pass("redis")),
        b'u' => pass("user"),
        b'm' => pass("mysql"),
        b'v' => pass("vault"),
        _ => 0,
    }
}

/// Where the first word for a secret starts in a name, if the name may go on after it: what comes after the word is at
/// most 24 long and has no dot.
fn word_in(name: &[u8]) -> Option<usize> {
    let least = name.len().saturating_sub(24);
    let dot = name.iter().rposition(|b| *b == b'.').map_or(least, |i| least.max(i + 1));
    (0..name.len() - 2).find(|k| {
        // Most letters can't be the start of one, going by the next one.
        let next: &[u8] = match name[*k] | 32 {
            b'p' => b"awrg",
            b't' => b"o",
            b'c' => b"r",
            b's' => b"emu",
            b'a' => b"pcd",
            b'd' => b"b",
            b'r' => b"oe",
            b'u' => b"s",
            b'm' => b"y",
            b'v' => b"a",
            _ => return false,
        };
        if !next.contains(&(name[k + 1] | 32)) {
            return false;
        }
        let n = secret_word(name, *k);
        n > 0 && k + n >= dot
    })
}

/// Every `name = ` in `lo..hi`. False means it can't tell, and the pattern has to say.
pub fn settings(buf: &[u8], lo: usize, hi: usize, out: &mut Vec<Setting>) -> bool {
    let (mut done, mut j) = (lo, lo);
    while j < hi {
        let Some(sign) = memchr::memchr2(b':', b'=', &buf[j..hi]) else { return true };
        j += sign;
        let mut e = j;
        while e > done && j - e < 3 && is_space(buf[e - 1]) {
            e -= 1;
        }
        if e > done && is_quote(buf[e - 1]) {
            e -= 1;
            while e > done && buf[e - 1] == b'\\' {
                e -= 1;
            }
        }
        let mut r = e;
        while r > done && e - r < 80 && is_name(buf[r - 1]) {
            r -= 1;
        }
        if r > done && buf[r - 1] >= 0x80 && (r == e || has_odd_letter(&buf[done.max(r.saturating_sub(3))..r])) {
            return false;
        }
        let Some(k) = (if e - r < 3 { None } else { word_in(&buf[r..e]) }) else {
            j += 1;
            continue;
        };
        let mut at = j + 1;
        if at < hi && matches!((buf[j], buf[at]), (b':', b'=') | (b'=', b'>')) {
            at += 1;
        }
        let from = at;
        while at < hi && at - from < 3 && is_space(buf[at]) {
            at += 1;
        }
        // A space outside ASCII may start with one of these.
        if at < hi && at - from < 3 && matches!(buf[at], 0xC2 | 0xE1 | 0xE2 | 0xE3) {
            return false;
        }
        let q = at + buf[at..hi].iter().take_while(|b| **b == b'\\').count();
        let end = if q < hi && is_quote(buf[q]) { q + 1 } else { at };
        out.push(Setting { lo: r.max((r + k).saturating_sub(40)), hi: e, quote: at, end });
        (done, j) = (end, end);
    }
    true
}

/// Whether there may be a `--password ` or the like.
pub fn may_have_flag(b: &[u8]) -> bool {
    memchr::memchr_iter(b'-', b).any(|i| match b.get(i + 1) {
        Some(b'-') => ["pass", "token", "secret", "api-key", "access-token", "client-secret"].iter().any(|w| says(b, i + 2, w)),
        Some(b'u' | b'U') => i > 0 && (is_space(b[i - 1]) || b[i - 1] >= 0x80),
        Some(b'p' | b'P') => (0..i).any(|k| says(b, k, "sshpass")),
        _ => false,
    })
}

fn ends(b: &[u8], end: usize, word: &str) -> bool {
    end >= word.len() && says(b, end - word.len(), word)
}

/// Whether what's before `end` can be the start of "the password for the router …".
fn is_named(b: &[u8], end: usize) -> bool {
    const NAMES: [&str; 15] =
        ["pass", "word", "phrase", "code", "wd", "pw", "pin", "secret", "key", "token", "credential", "credentials", "for", "to", "on"];
    if NAMES.iter().any(|w| ends(b, end, w)) || ends(b, end, "of") {
        return true;
    }
    // Up to thirty characters after "for", "to", "on" or "of".
    let (mut i, mut n) = (end, 0);
    while i > 0 && n < 34 {
        let gap = is_space(b[i - 1]) || b[i - 1] >= 0x80;
        if !gap && !is_name(b[i - 1]) {
            return false;
        }
        if gap && ["for", "to", "on", "of"].iter().any(|w| ends(b, i - 1, w)) {
            return true;
        }
        if !gap || (i > 1 && !is_space(b[i - 2])) {
            n += 1;
        }
        i -= 1;
    }
    false
}

/// Whether somebody may be telling a password: "the pass is …", "pin: …".
pub fn may_be_told(b: &[u8]) -> bool {
    let gap = |c: u8| is(c, GAP);
    (1..b.len()).filter(|i| gap(b[*i])).any(|i| {
        // What's right in front of a space: a sign, or one of the little words.
        let mut end = match b[i - 1] {
            b':' => i - 1,
            b'>' if i >= 2 && b[i - 2] == b'-' => i - 2,
            b's' | b'S' | b'e' | b'E' | b'=' => {
                match ["is", "was", "are", "="].iter().find(|w| ends(b, i, w) && i > w.len() && gap(b[i - w.len() - 1])) {
                    Some(w) => i - w.len(),
                    None => return false,
                }
            }
            _ => return false,
        };
        while end > 0 && gap(b[end - 1]) {
            end -= 1;
        }
        is_named(b, end)
    })
}

/// Whether a Resend key goes on after its `re_`. Lots of names in code have that in them.
pub fn may_be_resend(buf: &[u8], at: usize) -> bool {
    buf.get(at..at + 9).is_some_and(|b| b[8] == b'_' && b[..8].iter().all(u8::is_ascii_alphanumeric))
}

/// Knows where the next address with a name and a password in it may be, so the ones without cost nothing.
#[derive(Default)]
pub struct Logins {
    next: usize,
    known: bool,
}

impl Logins {
    /// Whether an address between here and four thousand bytes on may have a login in it. `at` is right after a `://`.
    pub fn worth(&mut self, buf: &[u8], at: usize) -> bool {
        let hi = buf.len().min(at + 4096);
        if at > self.next || !self.known {
            (self.next, self.known) = (at, has_login(buf, at));
        }
        while !self.known && self.next < hi {
            let found = memchr::memmem::find(&buf[self.next..], b"://");
            self.next = found.map_or(buf.len(), |i| self.next + i + 3);
            self.known = found.is_none() || has_login(buf, self.next);
        }
        self.known && self.next < hi
    }
}

/// Whether the address goes on to an @ where a name and a password would end.
fn has_login(buf: &[u8], at: usize) -> bool {
    let stop = |b: &&u8| matches!(**b, b'@' | b'/' | b'\\' | b'<' | b'>') || is_quote(**b) || is_space(**b);
    buf[at..buf.len().min(at + 800)].iter().find(stop) == Some(&b'@')
}

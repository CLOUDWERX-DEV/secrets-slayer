//! Telling a real secret from a placeholder, a variable name or plain code.

const STAND_INS: &[&str] = &[
    "example",
    "placeholder",
    "changeme",
    "change-me",
    "change_me",
    "your",
    "xxxx",
    "****",
    "....",
    "••",
    "dummy",
    "redacted",
    "hidden",
    "insert",
    "replace",
    "goes-here",
    "goes_here",
    "sample",
    "1234567890",
    "abcdefgh",
    "abc123",
    "deadbeef",
    "foobar",
    "<",
    "${",
    "$(",
    "{{",
    "}}",
    "%s",
    "process.env",
    "os.environ",
    "getenv",
    "import.meta",
    "secrets.",
];

const PLAIN_WORDS: &[&str] = &[
    "true",
    "false",
    "null",
    "none",
    "undefined",
    "string",
    "str",
    "bool",
    "number",
    "optional",
    "required",
    "default",
    "unknown",
    "empty",
    "missing",
    "password",
    "secret",
    "token",
    "value",
    "text",
    "test",
    "todo",
    "bytes",
    "object",
    "array",
    "function",
    "return",
    "async",
    "await",
];

/// Names from the world of passwords that have digits in them, so they look like one.
const TERMS: &[&str] = &[
    "sha1",
    "sha2",
    "sha3",
    "sha5",
    "sha-",
    "aes",
    "pbkdf2",
    "hmac",
    "argon2",
    "bcrypt",
    "scrypt",
    "blake",
    "ed25519",
    "x25519",
    "rsa",
    "chacha",
    "base64",
    "base32",
    "md5",
    "oauth",
    "1password",
    "utf8",
    "utf-8",
    "uint8",
    "http",
    "ipv4",
    "ipv6",
    "2fa",
    "totp",
    "fido2",
    "passw0rd",
    "p@ssw0rd",
    "password",
    "hs256",
    "hunter2",
    "token1",
    "secret1",
];

/// Already wiped, or never filled in.
pub fn is_masked(v: &[u8]) -> bool {
    let x = v.iter().filter(|b| matches!(b, b'X' | b'x' | b'*' | b'.' | b'-' | b'_')).count();
    x * 10 >= v.len() * 8
}

pub fn is_stand_in(v: &[u8]) -> bool {
    if v.is_empty() || is_masked(v) {
        return true;
    }
    let low = String::from_utf8_lossy(v).to_ascii_lowercase();
    let rest = TERMS.iter().fold(low.to_string(), |s, t| s.replace(t, ""));
    let only_terms = rest.len() < low.len() && rest.bytes().filter(u8::is_ascii_alphanumeric).count() <= 3;
    if only_terms || low.contains("***") || low.contains(": ") {
        return true;
    }
    // Versions, sizes, times and other plain numbers.
    if v.len() < 24 && v.iter().all(|b| b.is_ascii_digit() || b" .,:%+-=^~<>v".contains(b)) {
        return true;
    }
    if STAND_INS.iter().any(|s| low.contains(s)) || PLAIN_WORDS.contains(&low.as_str()) {
        return true;
    }
    // One character over and over.
    let first = v[0];
    v.len() > 3 && v.iter().filter(|b| **b == first).count() * 10 >= v.len() * 8
}

/// Shannon entropy, in bits per byte.
pub fn entropy(v: &[u8]) -> f64 {
    let mut seen = [0usize; 256];
    v.iter().for_each(|b| seen[*b as usize] += 1);
    let n = v.len().max(1) as f64;
    seen.iter().filter(|c| **c > 0).map(|c| *c as f64 / n).map(|p| -p * p.log2()).sum()
}

#[derive(Clone, Copy)]
pub struct Mix {
    pub lower: bool,
    pub upper: bool,
    pub digit: bool,
    pub symbol: bool,
}

impl Mix {
    pub fn of(v: &[u8]) -> Mix {
        Mix {
            lower: v.iter().any(u8::is_ascii_lowercase),
            upper: v.iter().any(u8::is_ascii_uppercase),
            digit: v.iter().any(u8::is_ascii_digit),
            symbol: v.iter().any(|b| !b.is_ascii_alphanumeric()),
        }
    }

    pub fn letter(self) -> bool {
        self.lower || self.upper
    }

    pub fn kinds(self) -> usize {
        [self.lower, self.upper, self.digit, self.symbol].into_iter().filter(|x| *x).count()
    }
}

/// Code rather than a value: `getPassword()`, `config.password`, `PASSWORD_FIELD`, a path.
pub fn is_code(v: &[u8]) -> bool {
    let has = |c: u8| v.contains(&c);
    if has(b'(') || has(b'{') || has(b'[') || has(b';') || v.starts_with(b"/") || v.starts_with(b"~/") || v.starts_with(b"./") {
        return true;
    }
    if v.starts_with(b"$") && v[1..].iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_') && !v[1..].iter().any(u8::is_ascii_digit) {
        return true;
    }
    if v.windows(3).any(|w| w == b"://") || v.windows(2).any(|w| w == b"::" || w == b"->" || w == b"&&" || w == b"||") {
        return true;
    }
    // A path or a model name: words between slashes.
    let wordy = |s: &[u8]| s.len() >= 4 && s.iter().all(|b| b.is_ascii_lowercase() || matches!(b, b'-' | b'_'));
    if has(b'/') && v.split(|b| *b == b'/').any(wordy) {
        return true;
    }
    if v.windows(6).any(|w| w == b"flags.") {
        return true;
    }
    // words.joined.like_this or CamelCaseNames without a single digit
    let m = Mix::of(v);
    !m.digit && v.iter().all(|b| b.is_ascii_alphabetic() || matches!(b, b'_' | b'.' | b'-'))
}

/// Strong enough that finding the same text elsewhere can't be a coincidence.
pub fn is_distinct(v: &[u8]) -> bool {
    let m = Mix::of(v);
    v.len() >= 8 && ((m.digit && m.letter()) || (m.symbol && m.kinds() >= 3)) && entropy(v) >= 2.5 && !is_stand_in(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stand_ins_and_code_are_not_secrets() {
        for v in [
            "YOUR_API_KEY",
            "XXXXXXXX",
            "changeme",
            "${DB_PASS}",
            "aaaaaaaaaa",
            "<token>",
            "null",
            "Argon2id",
            "PBKDF2-SHA256",
            "SHA-256",
            "^4.21.0",
            "1password",
            "96.4, 12",
        ] {
            assert!(is_stand_in(v.as_bytes()), "{v}");
        }
        for v in ["getPassword()", "$PASSWORD", "config.password", "/run/secrets/db", "UserPasswordField", "models/some-model-7b", "flags.3?string"] {
            assert!(is_code(v.as_bytes()), "{v}");
        }
        for v in ["hT7!kq29zz", "Lamp42 & moth#9"] {
            assert!(!is_stand_in(v.as_bytes()) && !is_code(v.as_bytes()) && is_distinct(v.as_bytes()), "{v}");
        }
    }
}

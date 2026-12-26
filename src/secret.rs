//! A secret's value. It never prints itself, and it's wiped from memory when it's dropped.

use std::fmt;
use zeroize::Zeroizing;

#[derive(Clone, PartialEq, Eq)]
pub struct Secret(Zeroizing<Vec<u8>>);

impl Secret {
    pub fn new(bytes: &[u8]) -> Secret {
        Secret(Zeroizing::new(bytes.to_vec()))
    }

    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// What's safe to show: `ghp_••••••••` for a token (its public prefix), dots for anything else, and the length.
    pub fn preview(&self, prefix: usize) -> String {
        let shown: String = self.0.iter().take(prefix.min(self.len() / 3)).filter(|b| b.is_ascii_graphic()).map(|b| *b as char).collect();
        let dots = (self.len() - shown.len()).clamp(4, 14);
        format!("{shown}{}", "•".repeat(dots))
    }

    /// The real thing on one line, for when the person asks to see it.
    pub fn reveal(&self) -> String {
        let s = String::from_utf8_lossy(&self.0);
        s.chars()
            .map(|c| {
                if c == '\n' {
                    '⏎'
                } else if c.is_control() {
                    '·'
                } else {
                    c
                }
            })
            .collect()
    }

    /// Stands in for the value in the ignore list. Salted per install, so the list can't be used to look values up.
    pub fn fingerprint(&self, salt: &str) -> String {
        let key = blake3::derive_key("secrets-slayer ignore list v1", salt.as_bytes());
        blake3::keyed_hash(&key, &self.0).to_hex()[..32].to_string()
    }
}

impl std::hash::Hash for Secret {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.bytes().hash(state);
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Secret({} bytes)", self.len())
    }
}

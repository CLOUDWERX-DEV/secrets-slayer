//! The words around a secret, so you can tell what it is without opening a two hundred megabyte log.

use crate::apps::Kind;
use crate::escape::spellings;
use crate::scan::{At, Finding, Place, Report, sqlite, text};
use anyhow::{Context as _, Result};
use std::io::{Read, Seek, SeekFrom};

const AROUND: usize = 900;

pub struct Around {
    pub before: String,
    /// How the secret is written there. Shown only when asked for.
    pub secret: String,
    pub after: String,
}

/// Reads what's around a place. Every other secret in there comes back masked.
pub fn around(report: &Report, finding: &Finding, place: &Place) -> Result<Around> {
    let source = &report.sources[place.source];
    let (bytes, at) = match &place.at {
        At::Ghost => {
            return Ok(Around {
                before: "This copy is in the free space of the database, left behind by something the app deleted or changed. ".into(),
                secret: String::new(),
                after: String::new(),
            });
        }
        At::Cell { table, column, row, offset } => {
            let db = sqlite::open(&source.path, false)?;
            let t = sqlite::tables(&db)?.into_iter().find(|t| t.name == *table).context("its table is gone")?;
            (sqlite::read_cell(&db, &t, column, row)?.0, *offset)
        }
        At::File { offset } if source.kind == Kind::Zstd => {
            let mut all = Vec::new();
            text::open(&source.path, true)?.read_to_end(&mut all)?;
            (all, *offset as usize)
        }
        At::File { offset } => {
            let from = offset.saturating_sub(AROUND as u64);
            let mut f = std::fs::File::open(&source.path)?;
            f.seek(SeekFrom::Start(from))?;
            let mut part = Vec::new();
            f.take((AROUND * 2 + place.len) as u64).read_to_end(&mut part)?;
            (part, (offset - from) as usize)
        }
    };
    let end = at + place.len;
    let now = bytes.get(at..end).context("the log changed since the scan")?;
    let tidy = |part: &[u8]| readable(&hide(part, report, finding));
    Ok(Around { before: tidy(&bytes[at.saturating_sub(AROUND)..at]), secret: readable(now), after: tidy(&bytes[end..bytes.len().min(end + AROUND)]) })
}

/// Covers other known secrets, this one too if it's in there again.
fn hide(part: &[u8], report: &Report, shown: &Finding) -> Vec<u8> {
    let mut out = part.to_vec();
    for f in report.findings.iter().chain([shown]) {
        for s in spellings(f.secret.bytes()) {
            let hits: Vec<usize> = memchr::memmem::find_iter(&out, &s).collect();
            hits.into_iter().for_each(|i| out[i..i + s.len()].fill(b'*'));
        }
    }
    out
}

/// Takes off the escaping so a line reads like a line, and drops anything a terminal would act on.
fn readable(b: &[u8]) -> String {
    let s =
        String::from_utf8_lossy(b).replace("\\\\n", "\n").replace("\\n", "\n").replace("\\t", "  ").replace("\\\\\\\"", "\"").replace("\\\"", "\"");
    s.chars()
        .map(|c| {
            if c == '\n' {
                c
            } else if c.is_control() || c == '\u{fffd}' {
                ' '
            } else {
                c
            }
        })
        .collect()
}

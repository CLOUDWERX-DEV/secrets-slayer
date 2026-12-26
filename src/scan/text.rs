//! Reads a text log in pieces that always end at the end of a line, so a record is never cut in half.

use anyhow::Result;
use std::fs::File;
use std::io::Read;
use std::path::Path;

const PIECE: usize = 8 * 1024 * 1024;

/// Calls `f` with each piece, where it starts in the file, and how many lines came before it. Stops when `f` says so.
pub fn pieces(mut from: impl Read, mut f: impl FnMut(&[u8], u64, usize) -> bool) -> Result<()> {
    let (mut buf, mut base, mut lines) = (Vec::with_capacity(PIECE + 65536), 0u64, 0usize);
    loop {
        let had = buf.len();
        let got = (&mut from).take(PIECE as u64).read_to_end(&mut buf)?;
        let end = got < PIECE;
        let mut cut = if end { buf.len() } else { memchr::memrchr(b'\n', &buf).map_or(0, |i| i + 1) };
        // A private key can run over many lines: keep one that has begun but not ended for the next piece.
        if !end && let Some(open) = memchr::memmem::rfind(&buf[..cut], b"-----BEGIN ") {
            let closed = memchr::memmem::find(&buf[open..cut], b"-----END ").is_some();
            if !closed && cut - open < crate::rules::REACH && open > 0 {
                cut = memchr::memrchr(b'\n', &buf[..open]).map_or(cut, |i| i + 1);
            }
        }
        if cut > 0 {
            if !f(&buf[..cut], base, lines) {
                return Ok(());
            }
            lines += memchr::memchr_iter(b'\n', &buf[..cut]).count();
            base += cut as u64;
            buf.drain(..cut);
        }
        if end || (got == 0 && buf.len() == had) {
            return Ok(());
        }
    }
}

pub fn open(path: &Path, zstd: bool) -> Result<Box<dyn Read>> {
    let file = File::open(path)?;
    Ok(if zstd { Box::new(zstd::Decoder::new(file)?) } else { Box::new(file) })
}

/// The line around a byte: where it starts and ends in `buf`.
pub fn line_around(buf: &[u8], at: usize) -> (usize, usize) {
    let start = memchr::memrchr(b'\n', &buf[..at]).map_or(0, |i| i + 1);
    let end = memchr::memchr(b'\n', &buf[at..]).map_or(buf.len(), |i| at + i);
    (start, end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces_keep_lines_whole_and_count_them() {
        let line = format!("{}\n", "a".repeat(999));
        let text = line.repeat(20_000);
        let (mut total, mut at) = (0, Vec::new());
        pieces(text.as_bytes(), |b, base, lines| {
            assert!(b.ends_with(b"\n") && b.len() % 1000 == 0);
            at.push((base, lines));
            total += b.len();
            true
        })
        .unwrap();
        assert_eq!(total, text.len());
        assert!(at.len() > 1 && at.iter().all(|(b, l)| *b as usize == l * 1000));
    }
}

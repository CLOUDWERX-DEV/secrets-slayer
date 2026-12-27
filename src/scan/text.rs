//! Reads a text log in pieces that always end at the end of a line, so a record is never cut in half.

use crate::rules::REACH;
use anyhow::Result;
use memchr::{memchr, memchr_iter, memmem, memrchr};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::ops::Range;
use std::path::Path;

/// Small enough for the processor's cache, and so that a big log gets spread over all cores.
pub const PIECE: usize = 1 << 20;
/// How much more is read at first to get to the end of the last line.
const STEP: usize = 32 << 10;

/// A private key can run over many lines, and may not be cut in half. If one is open at the start of the line at `at`, this
/// is where it began. It only looks at the last bit of text, so that both sides of a cut come to the same answer.
fn before_key(buf: &[u8], at: usize) -> usize {
    let (near, far) = (at.saturating_sub(REACH), at.saturating_sub(2 * REACH));
    match memmem::rfind(&buf[near..at], b"-----BEGIN ").map(|i| near + i) {
        Some(open) if memmem::find(&buf[open..at], b"-----END ").is_none() => memrchr(b'\n', &buf[far..open]).map_or(at, |i| far + i + 1),
        _ => at,
    }
}

/// How many pieces a file of this size has.
pub fn count(size: u64) -> u64 {
    size.div_ceil(PIECE as u64).max(1)
}

/// Reads one piece of a file into `buf`: the lines that start in it, however long they are. Returns which part of `buf`
/// that is, and where it starts in the file. All pieces together are the whole file, and the last one goes on to the end.
pub fn piece(path: &Path, n: u64, of: u64, buf: &mut Vec<u8>) -> Result<(Range<usize>, u64)> {
    let mut file = File::open(path)?;
    let (from, last) = (n * PIECE as u64, n + 1 == of);
    // One more than the key needs: a line starts at `from` when there's a line end right before it.
    let base = from.saturating_sub(2 * REACH as u64 + 1);
    if base > 0 {
        file.seek(SeekFrom::Start(base))?;
    }
    buf.clear();
    buf.reserve(PIECE + 2 * REACH + 2 * STEP);
    let own = (from - base) as usize;
    let want = if last { u64::MAX } else { (own + PIECE - 1) as u64 };
    (&file).take(want).read_to_end(buf)?;
    let line = |buf: &[u8], at: usize| buf.get(at..).and_then(|b| memchr(b'\n', b)).map(|i| at + i + 1);
    let start = if n == 0 { Some(0) } else { line(buf, own - 1).map(|at| before_key(buf, at)) };
    let Some(start) = start else { return Ok((0..0, from)) };
    let mut step = STEP;
    let end = loop {
        let at = own + PIECE - 1;
        if last || buf.len() < at {
            break buf.len();
        }
        let had = buf.len();
        if (&file).take(step as u64).read_to_end(buf)? == 0 {
            break buf.len();
        }
        if let Some(i) = line(buf, had) {
            break before_key(buf, i);
        }
        step *= 2;
    };
    Ok((start..end.max(start), base + start as u64))
}

/// Calls `f` with each piece of something that can only be read from front to back, where it starts, and how many lines
/// came before it. Stops when `f` says so.
pub fn pieces(mut from: impl Read, mut f: impl FnMut(&[u8], u64, usize) -> bool) -> Result<()> {
    let (mut buf, mut base, mut lines) = (Vec::with_capacity(PIECE + 2 * REACH), 0u64, 0usize);
    loop {
        let got = (&mut from).take(PIECE as u64).read_to_end(&mut buf)?;
        let end = got < PIECE;
        let cut = if end { buf.len() } else { memrchr(b'\n', &buf).map_or(0, |i| before_key(&buf, i + 1)) };
        if cut > 0 {
            if !f(&buf[..cut], base, lines) {
                return Ok(());
            }
            lines += memchr_iter(b'\n', &buf[..cut]).count();
            base += cut as u64;
            buf.drain(..cut);
        }
        if end {
            return Ok(());
        }
    }
}

pub fn unpack(path: &Path) -> Result<impl Read> {
    Ok(zstd::Decoder::new(File::open(path)?)?)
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

    #[test]
    fn pieces_of_a_file_fit_together() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("log");
        let key = format!("-----BEGIN KEY-----\n{}-----END KEY-----\n", "k\n".repeat(9000));
        let long = "x".repeat(3 * PIECE + 5);
        let mut texts = vec![String::new(), "a".into(), "a\n".repeat(PIECE), long.clone(), format!("{long}\n{long}\nend"), format!("a\n{long}")];
        for at in [PIECE - 40, PIECE - 9000, PIECE - 18_000, PIECE] {
            texts.push(format!("{}{key}{}", "b\n".repeat(at / 2), "c\n".repeat(PIECE)));
        }
        for text in texts {
            std::fs::write(&path, &text).unwrap();
            let (n, mut buf, mut all) = (count(text.len() as u64), Vec::new(), Vec::new());
            for i in 0..n {
                let (part, base) = piece(&path, i, n, &mut buf).unwrap();
                assert!(part.is_empty() || base == all.len() as u64);
                assert!(part.is_empty() || base as usize + part.len() == text.len() || buf[part.end - 1] == b'\n');
                let part = String::from_utf8_lossy(&buf[part]).into_owned();
                assert_eq!(part.contains("BEGIN KEY"), part.contains("END KEY"));
                all.extend(part.into_bytes());
            }
            assert!(all == text.as_bytes());
        }
    }
}

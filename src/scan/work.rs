//! Cuts all the reading up into tasks and spreads them over all cores.

use super::{Progress, text};
use crate::apps::{Kind, Source};
use crate::clean::MAPPED;
use anyhow::Result;
use std::cmp::Reverse;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

#[derive(Clone, Copy, PartialEq)]
pub enum What {
    /// One piece of a text log.
    Piece { n: u64, of: u64 },
    /// A whole compressed log, those can only be read from front to back.
    Packed,
    /// Some of the rows of a database.
    Cells { n: i64, of: i64 },
    /// One piece of a database file as it is on disk, with what's left of deleted rows in it.
    Raw { n: u64, of: u64 },
}

pub struct Task<'a> {
    pub source: usize,
    pub what: What,
    pub path: PathBuf,
    pub from: &'a Source,
    size: u64,
}

/// What came out of a task.
pub struct Done<T> {
    pub items: Vec<T>,
    /// How many lines it read, for tasks that don't know how many came before.
    pub lines: usize,
    pub trouble: Vec<String>,
}

pub trait Lined {
    /// There were this many lines before it.
    fn after(&mut self, lines: usize);
}

/// Databases bigger than this are read in parts of about this size.
const BIG: u64 = 16 << 20;
/// How much room everyone gets for reading.
const ROOM: usize = if MAPPED == usize::MAX { 2 * text::PIECE } else { MAPPED };

fn len(path: &Path) -> u64 {
    path.metadata().map(|m| m.len()).unwrap_or(0)
}

/// Everything there is to do, with the biggest sources first.
fn plan(sources: &[Source], raw: bool) -> Vec<Task<'_>> {
    let mut order: Vec<usize> = (0..sources.len()).collect();
    order.sort_by_key(|i| Reverse(sources[*i].size));
    let mut tasks = Vec::new();
    for i in order {
        let (from, size) = (&sources[i], sources[i].size);
        let mut add = |what, path: &Path, size| tasks.push(Task { source: i, what, path: path.to_path_buf(), from, size });
        let split = |size: u64| {
            let of = text::count(size);
            (0..of).map(move |n| (n, of, if n + 1 == of { size - n * text::PIECE as u64 } else { text::PIECE as u64 }))
        };
        match from.kind {
            Kind::Text => split(size).for_each(|(n, of, size)| add(What::Piece { n, of }, &from.path, size)),
            Kind::Zstd => add(What::Packed, &from.path, size),
            Kind::Sqlite => {
                let of = (size / BIG).clamp(1, 32) as i64;
                // What's left over from dividing goes to the first one, so that it still adds up.
                let left = size % of as u64;
                (0..of).for_each(|n| add(What::Cells { n, of }, &from.path, size / of as u64 + if n == 0 { left } else { 0 }));
                let wal = from.path.with_file_name(format!("{}-wal", from.path.file_name().unwrap_or_default().to_string_lossy()));
                for file in [&from.path, &wal].into_iter().filter(|f| raw && f.exists()) {
                    split(len(file)).for_each(|(n, of, _)| add(What::Raw { n, of }, file, 0));
                }
            }
        }
    }
    tasks
}

/// Runs `f` on every task, on all cores, and gives back everything it found, source by source. `raw` also reads database
/// files as they are on disk.
pub fn over<T: Send + Lined>(
    sources: &[Source],
    raw: bool,
    p: &Progress,
    trouble: &mut Vec<String>,
    f: impl Fn(&Task, &mut Vec<u8>) -> Result<Done<T>> + Sync,
) -> Vec<(usize, T)> {
    let tasks = plan(sources, raw);
    // What can't be split goes first, or it's what everybody waits for at the end.
    let mut turns: Vec<usize> = (0..tasks.len()).collect();
    turns.sort_by_key(|i| Reverse(if matches!(tasks[*i].what, What::Cells { .. } | What::Packed) { tasks[*i].size } else { 0 }));
    let next = AtomicUsize::new(0);
    let done = rayon::broadcast(|_| {
        // The system only hands out memory once something is written to it. So this costs nothing until there's a very long
        // line, and it never has to grow and leave a hole behind.
        // The small one has to come first: glibc keeps the first thing a thread asks for with the thread's other memory.
        let (mut mine, mut buf) = (Vec::with_capacity(64), Vec::new());
        // Not getting it isn't bad, then it grows when it has to.
        let _ = buf.try_reserve_exact(ROOM);
        while let Some(i) = turns.get(next.fetch_add(1, Relaxed)) {
            if p.cancel.load(Relaxed) {
                break;
            }
            mine.push((*i, f(&tasks[*i], &mut buf)));
            p.done.fetch_add(tasks[*i].size, Relaxed);
        }
        mine
    });
    let mut done: Vec<_> = done.into_iter().flatten().collect();
    done.sort_by_key(|d| d.0);
    let (mut out, mut lines, mut last) = (Vec::new(), 0, usize::MAX);
    for (i, r) in done {
        let t = &tasks[i];
        if t.source != last {
            (last, lines) = (t.source, 0);
        }
        match r {
            Ok(d) => {
                out.extend(d.items.into_iter().map(|mut x| {
                    x.after(lines);
                    (t.source, x)
                }));
                lines += d.lines;
                trouble.extend(d.trouble.into_iter().map(|s| format!("{}: {s}", t.path.display())));
            }
            Err(e) => trouble.push(format!("{}: {e:#}", t.path.display())),
        }
    }
    out
}

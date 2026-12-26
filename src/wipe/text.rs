//! Masks secrets inside a text log. The file keeps its length, its place on disk and its date, so an app that has it
//! open, or that remembers where a record starts, never notices.

use super::{Mark, blank, still_there};
use crate::apps::Kind;
use crate::json::same_shape;
use crate::scan::text::line_around;
use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::fs::{File, FileTimes, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

/// Applies marks that share a line, if the record still reads the same afterwards. `was` is the log before any change.
fn apply(was: &[u8], all: &mut [u8], whole: Option<&Value>, marks: &[&Mark]) -> Result<(), String> {
    let range = |m: &Mark| m.offset as usize..m.offset as usize + m.len;
    for m in marks {
        if !was.get(range(m)).is_some_and(|now| still_there(&m.secret, now)) {
            return Err("the log changed since the scan".into());
        }
    }
    let (Some(first), Some(end)) = (marks.first(), marks.iter().map(|m| range(m).end).max()) else { return Ok(()) };
    let (lo, hi) = line_around(all, first.offset as usize);
    let hi = hi.max(end);
    let old = all[lo..hi].to_vec();
    for m in marks {
        all[range(m)].copy_from_slice(&blank(&was[range(m)]));
    }
    let broken = if let Ok(before) = serde_json::from_slice::<Value>(&old) {
        !serde_json::from_slice::<Value>(&all[lo..hi]).is_ok_and(|after| same_shape(&before, &after))
    } else if let Some(before) = whole {
        !serde_json::from_slice::<Value>(all).is_ok_and(|after| same_shape(before, &after))
    } else {
        false
    };
    if broken {
        all[lo..hi].copy_from_slice(&old);
        return Err("masking it would break the record it's in".into());
    }
    Ok(())
}

/// Masks every mark in one log. Returns the marks that had to stay, with the reason.
pub fn wipe(path: &Path, kind: Kind, marks: &[Mark]) -> Result<Vec<(usize, String)>> {
    let meta = path.metadata()?;
    let times = FileTimes::new().set_modified(meta.modified()?);
    let mut raw = Vec::new();
    File::open(path)?.read_to_end(&mut raw)?;
    let mut all = if kind == Kind::Zstd { zstd::decode_all(&raw[..])? } else { raw };
    let whole = path.extension().is_some_and(|x| x == "json").then(|| serde_json::from_slice::<Value>(&all).ok()).flatten();
    let was = all.clone();
    let mut order: Vec<usize> = (0..marks.len()).collect();
    order.sort_by_key(|i| marks[*i].offset);
    let (mut stay, mut writes) = (Vec::new(), Vec::new());
    for group in order.chunk_by(|a, b| !was.get(marks[*a].offset as usize..marks[*b].offset as usize).is_none_or(|gap| gap.contains(&b'\n'))) {
        let together: Vec<&Mark> = group.iter().map(|i| &marks[*i]).collect();
        if apply(&was, &mut all, whole.as_ref(), &together).is_ok() {
            writes.extend(group);
            continue;
        }
        for i in group {
            match apply(&was, &mut all, whole.as_ref(), &[&marks[*i]]) {
                Ok(()) => writes.push(*i),
                Err(why) => stay.push((*i, why)),
            }
        }
    }
    if writes.is_empty() {
        return Ok(stay);
    }
    if kind == Kind::Zstd {
        let dir = path.parent().context("no folder")?;
        let new = dir.join(format!(".slayer-{}.tmp", std::process::id()));
        let done = (|| -> Result<()> {
            let mut f = OpenOptions::new().write(true).create_new(true).open(&new)?;
            f.set_permissions(meta.permissions())?;
            f.write_all(&zstd::encode_all(&all[..], 3)?)?;
            f.set_times(times)?;
            f.sync_all()?;
            Ok(std::fs::rename(&new, path)?)
        })();
        if done.is_err() {
            let _ = std::fs::remove_file(&new);
        }
        return done.map(|_| stay);
    }
    let mut f = OpenOptions::new().read(true).write(true).open(path).context("can't write to it")?;
    if f.metadata()?.len() < meta.len() {
        bail!("the app rewrote this log just now; scan again");
    }
    for i in writes {
        let (offset, len) = (marks[i].offset as usize, marks[i].len);
        f.seek(SeekFrom::Start(offset as u64))?;
        f.write_all(&all[offset..offset + len])?;
    }
    f.sync_all()?;
    f.set_times(times)?;
    Ok(stay)
}

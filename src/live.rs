//! Finds out which logs an app has open right now, so nothing is changed under a chat that's still going.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// A log written this recently counts as in use, because most apps open it only for a moment to add a line.
const RECENT: Duration = Duration::from_secs(120);

pub struct Live {
    open: HashSet<PathBuf>,
}

impl Live {
    pub fn now() -> Live {
        Live { open: open_files() }
    }

    pub fn has(&self, path: &Path) -> bool {
        let real = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let side = |end: &str| {
            let mut p = real.clone().into_os_string();
            p.push(end);
            PathBuf::from(p)
        };
        if self.open.contains(&real) || self.open.contains(&side("-wal")) {
            return true;
        }
        [real.clone(), side("-wal")].iter().any(|p| {
            let written = p.metadata().ok().filter(|m| m.len() > 0).and_then(|m| m.modified().ok());
            written.and_then(|m| SystemTime::now().duration_since(m).ok()).is_some_and(|d| d < RECENT)
        })
    }
}

#[cfg(target_os = "linux")]
fn open_files() -> HashSet<PathBuf> {
    let me = std::process::id().to_string();
    let Ok(procs) = std::fs::read_dir("/proc") else { return HashSet::new() };
    procs
        .filter_map(Result::ok)
        .filter(|p| p.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit()) && p.file_name() != me.as_str())
        .filter_map(|p| std::fs::read_dir(p.path().join("fd")).ok())
        .flatten()
        .filter_map(|fd| std::fs::read_link(fd.ok()?.path()).ok())
        .filter(|p| p.is_absolute() && !p.starts_with("/dev") && !p.starts_with("/proc"))
        .collect()
}

#[cfg(not(target_os = "linux"))]
fn open_files() -> HashSet<PathBuf> {
    let me = std::process::id();
    let Ok(out) = std::process::Command::new("lsof").args(["-w", "-n", "-P", "-Fpn"]).output() else { return HashSet::new() };
    let mut mine = false;
    let mut files = HashSet::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        match line.split_at_checked(1) {
            Some(("p", pid)) => mine = pid.parse() == Ok(me),
            Some(("n", name)) if !mine && name.starts_with('/') => {
                files.insert(PathBuf::from(name));
            }
            _ => {}
        }
    }
    files
}

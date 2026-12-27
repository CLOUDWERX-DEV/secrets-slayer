//! Where each app keeps its chats. Only chat logs are listed here: logins, settings and key files are never opened.

use etcetera::BaseStrategy;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// A hit in one of these is left alone unless the person asks for it, and this says why.
pub const SNAPSHOT: &str = "a saved copy of one of your files: rewinding the chat would put X's in that file";
/// Why a copy can't be changed at all.
pub const KEYED: &str = "the database finds its rows by it, so it can't be changed";
/// Why copies of a shell's environment are risky to change.
pub const SHELL: &str = "a running chat may load its environment from here";
pub const SIGNED: &str = "signed reasoning: the chat still opens, but the app may refuse to continue it";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Plain text, or JSON with one record per line.
    Text,
    /// The same, compressed with zstd.
    Zstd,
    Sqlite,
}

#[derive(Clone, Debug)]
pub struct Source {
    pub app: usize,
    pub path: PathBuf,
    pub kind: Kind,
    pub what: &'static str,
    pub cursed: Option<&'static str>,
    /// How big it was when it was found.
    pub size: u64,
}

struct Place {
    /// Below the app's folder: a file, or a folder that's walked.
    path: &'static str,
    what: &'static str,
    /// File name endings that count. Empty takes every file.
    ends: &'static [&'static str],
    cursed: Option<&'static str>,
}

const fn at(path: &'static str, what: &'static str, ends: &'static [&'static str]) -> Place {
    Place { path, what, ends, cursed: None }
}

#[derive(Clone, Debug)]
pub struct App {
    pub id: String,
    pub name: String,
    pub roots: Vec<PathBuf>,
    pub installed: bool,
    pub on: bool,
    places: usize,
    globs: Vec<String>,
}

struct Known {
    id: &'static str,
    name: &'static str,
    /// An environment variable that moves the app's folder.
    env: &'static str,
    places: &'static [Place],
}

const KNOWN: &[Known] = &[
    Known {
        id: "claude",
        name: "Claude Code",
        env: "CLAUDE_CONFIG_DIR",
        places: &[
            at("projects", "chats", &[".jsonl", ".txt", ".json", ".md", ".log"]),
            at("history.jsonl", "prompt history", &[]),
            at("paste-cache", "pasted text", &[]),
            at("tasks", "tasks", &[".json"]),
            at("jobs", "tasks", &[".json", ".jsonl"]),
            at("plans", "plans", &[]),
            at("debug", "logs", &[]),
            at("telemetry", "telemetry", &[".json", ".jsonl"]),
            at("feedback", "feedback", &[]),
            Place { path: "shell-snapshots", what: "shell snapshots", ends: &[], cursed: Some(SHELL) },
            Place { path: "session-env", what: "shell snapshots", ends: &[], cursed: Some(SHELL) },
            Place { path: "file-history", what: "file snapshots", ends: &[], cursed: Some(SNAPSHOT) },
        ],
    },
    Known {
        id: "codex",
        name: "Codex",
        env: "CODEX_HOME",
        places: &[
            at("sessions", "chats", &[".jsonl", ".jsonl.zst"]),
            at("archived_sessions", "archived chats", &[".jsonl", ".jsonl.zst"]),
            at("history.jsonl", "prompt history", &[]),
            at("session_index.jsonl", "chat titles", &[]),
            at("", "database", &[".sqlite"]),
            Place { path: "shell_snapshots", what: "shell snapshots", ends: &[], cursed: Some(SHELL) },
        ],
    },
    Known {
        id: "agy",
        name: "Antigravity",
        env: "",
        places: &[
            at("conversations", "chats", &[".db"]),
            at("brain", "transcripts", &[".jsonl", ".txt", ".md", ".json", ".log"]),
            at("conversation_summaries.db", "chat list", &[]),
            at("history.jsonl", "prompt history", &[]),
            at("annotations", "chat notes", &[".pbtxt"]),
            at("log", "logs", &[".log"]),
        ],
    },
    Known {
        id: "opencode",
        name: "opencode",
        env: "",
        places: &[
            at("", "chats", &[".db"]),
            at("storage", "old chats", &[".json"]),
            at("tool-output", "tool output", &[]),
            at("shell", "tool output", &[".out"]),
            at("pty", "terminals", &[]),
            at("log", "logs", &[".log"]),
            at("prompt-history.jsonl", "prompt history", &[]),
        ],
    },
    Known {
        id: "hermes",
        name: "Hermes",
        env: "HERMES_HOME",
        places: &[
            at("state.db", "chats", &[]),
            at("sessions", "chats", &[".jsonl", ".json"]),
            at("kanban.db", "boards", &[]),
            at("projects.db", "projects", &[]),
            at("spawn-ledger.json", "background tasks", &[]),
            at("processes.json", "background tasks", &[]),
            at("pending", "waiting messages", &[]),
            at("pending_messages", "waiting messages", &[]),
            at("terminal-sessions", "terminals", &[]),
            at("cron", "scheduled tasks", &[".json", ".jsonl", ".md", ".log", ".txt"]),
            at(".hermes_history", "prompt history", &[]),
            at("memories", "memories", &[".md"]),
            at("logs", "logs", &[]),
        ],
    },
    Known { id: "pi", name: "Pi", env: "PI_CODING_AGENT_DIR", places: &[at("sessions", "chats", &[".jsonl"])] },
];

/// Folders of the person's own, from the settings file.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CustomApp {
    pub name: String,
    pub paths: Vec<String>,
}

fn roots(id: &str, home: &Path, var: &dyn Fn(&str) -> Option<PathBuf>) -> Vec<PathBuf> {
    let known = KNOWN.iter().find(|k| k.id == id);
    if let Some(dir) = known.filter(|k| !k.env.is_empty()).and_then(|k| var(k.env)) {
        return vec![dir];
    }
    let data = var("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"));
    let state = var("XDG_STATE_HOME").unwrap_or_else(|| home.join(".local/state"));
    match id {
        "claude" => vec![home.join(".claude")],
        "codex" => vec![home.join(".codex")],
        "agy" => vec![home.join(".gemini/antigravity-cli"), home.join(".gemini/antigravity")],
        "opencode" => vec![data.join("opencode"), state.join("opencode")],
        "hermes" => vec![home.join(".hermes")],
        "pi" => vec![home.join(".pi/agent")],
        _ => vec![],
    }
}

/// Every app this tool knows, with the ones on this computer marked. `home` is the real one except in a demo.
pub fn detect(home: Option<&Path>, custom: &[CustomApp], off: &[String]) -> Vec<App> {
    let own = etcetera::choose_base_strategy().map(|s| s.home_dir().to_path_buf()).unwrap_or_default();
    let real = home.is_none();
    let var = |k: &str| if real { std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from) } else { None };
    let home = home.map(Path::to_path_buf).unwrap_or(own);
    let mut apps: Vec<App> = KNOWN
        .iter()
        .enumerate()
        .map(|(i, k)| {
            let roots = roots(k.id, &home, &var);
            let installed =
                roots.iter().any(|r| k.places.iter().any(|p| !p.path.is_empty() && r.join(p.path).exists()) || r.join("opencode.db").exists());
            App { id: k.id.into(), name: k.name.into(), roots, installed, on: installed && !off.iter().any(|o| o == k.id), places: i, globs: vec![] }
        })
        .collect();
    if real {
        for c in custom {
            let id = c.name.to_lowercase().replace(' ', "-");
            let globs: Vec<String> =
                c.paths.iter().map(|p| p.strip_prefix("~/").map(|r| home.join(r).display().to_string()).unwrap_or(p.clone())).collect();
            let roots: Vec<PathBuf> = globs.iter().map(|g| glob_base(g)).collect();
            let installed = roots.iter().any(|r| r.exists());
            apps.push(App { on: installed && !off.contains(&id), id, name: c.name.clone(), roots, installed, places: usize::MAX, globs });
        }
    }
    apps
}

/// The part of a glob before its first wildcard.
fn glob_base(glob: &str) -> PathBuf {
    let mut base = PathBuf::new();
    for part in Path::new(glob).components() {
        if part.as_os_str().to_string_lossy().contains(['*', '?', '[', '{']) {
            break;
        }
        base.push(part);
    }
    base
}

fn kind_of(path: &Path) -> Option<Kind> {
    let name = path.file_name()?.to_string_lossy().to_lowercase();
    let skip = ["-wal", "-shm", "-journal", ".lock", ".png", ".jpg", ".jpeg", ".gif", ".webp", ".pdf", ".gz", ".zip", ".mp4", ".mp3", ".wav", ".pb"];
    if skip.iter().any(|s| name.ends_with(s)) {
        return None;
    }
    Some(match () {
        _ if name.ends_with(".zst") => Kind::Zstd,
        _ if [".db", ".sqlite", ".sqlite3"].iter().any(|s| name.ends_with(s)) => Kind::Sqlite,
        _ => Kind::Text,
    })
}

/// The files of one app, each of them once.
#[derive(Default)]
struct Found {
    files: Vec<Source>,
    paths: HashSet<PathBuf>,
}

impl Found {
    fn add(&mut self, app: usize, path: &Path, what: &'static str, cursed: Option<&'static str>) {
        let Some(kind) = kind_of(path) else { return };
        // A link could lead out of the app's folder, so it isn't followed.
        let Ok(m) = path.symlink_metadata() else { return };
        if m.is_file() && m.len() > 0 && self.paths.insert(path.to_path_buf()) {
            self.files.push(Source { app, path: path.to_path_buf(), kind, what, cursed, size: m.len() });
        }
    }
}

/// Every log file of the apps that are switched on.
pub fn sources(apps: &[App]) -> Vec<Source> {
    let mut out = Vec::new();
    for (i, app) in apps.iter().enumerate().filter(|(_, a)| a.on) {
        let mut found = Found::default();
        if let Some(known) = KNOWN.get(app.places) {
            for root in &app.roots {
                for p in known.places {
                    let path = root.join(p.path);
                    let depth = if p.path.is_empty() { 1 } else { 12 };
                    for e in WalkDir::new(&path).max_depth(depth).into_iter().filter_map(Result::ok).filter(|e| e.file_type().is_file()) {
                        let name = e.file_name().to_string_lossy();
                        if e.depth() == 0 || p.ends.is_empty() || p.ends.iter().any(|x| name.ends_with(x)) {
                            found.add(i, e.path(), p.what, p.cursed);
                        }
                    }
                }
            }
        }
        for g in &app.globs {
            let Ok(m) = globset::GlobBuilder::new(g).literal_separator(true).build().map(|g| g.compile_matcher()) else { continue };
            let base = glob_base(g);
            let whole = base.is_dir() && base == Path::new(g);
            for e in WalkDir::new(&base).into_iter().filter_map(Result::ok).filter(|e| e.file_type().is_file()) {
                if whole || m.is_match(e.path()) {
                    found.add(i, e.path(), "logs", None);
                }
            }
        }
        out.append(&mut found.files);
    }
    out
}

/// Chats these tools can't look inside: Antigravity's older format is encrypted.
pub fn sealed(apps: &[App]) -> usize {
    let agy = apps.iter().filter(|a| a.on && a.id == "agy").flat_map(|a| &a.roots);
    agy.flat_map(|r| WalkDir::new(r.join("conversations")).max_depth(1))
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "pb"))
        .count()
}

/// Tables that hold an app's own logins and keys. Changing those would sign the person out.
pub fn is_login_table(table: &str) -> bool {
    let t = table.to_lowercase();
    ["credential", "account", "env_secret", "machine", "remote_control_enrollments", "hosted_room_", "auth", "migration", "schema_version"]
        .iter()
        .any(|x| t.contains(x))
}

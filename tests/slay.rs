//! Slays the demo home and checks that every copy is gone and nothing else changed.

use rusqlite::Connection;
use serde_json::Value;
use slayer::apps::{SIGNED, SNAPSHOT, detect, sources};
use slayer::demo::{self, Fakes};
use slayer::rules::{Confidence, Rules};
use slayer::scan::{At, Progress, Report, scan};
use slayer::secret::Secret;
use slayer::wipe::{Options, wipe};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn look(home: &Path) -> Report {
    scan(sources(&detect(Some(home), &[], &[])), Some(&Rules::new(&[]).unwrap()), &[], &Progress::default())
}
fn hunt(home: &Path, what: &str) -> Report {
    scan(sources(&detect(Some(home), &[], &[])), None, &[Secret::new(what.as_bytes())], &Progress::default())
}
fn all(r: &Report) -> Vec<usize> {
    (0..r.findings.len()).collect()
}
fn list(f: &Fakes) -> Vec<(&'static str, &str)> {
    let key = f.key.split_once('\n').unwrap().1.rsplit_once("\n-----END").unwrap().0;
    vec![
        ("github", &f.github),
        ("openai", &f.openai),
        ("anthropic", &f.anthropic),
        ("aws", &f.aws),
        ("stripe", &f.stripe),
        ("database", &f.database),
        ("router", &f.router),
        ("nas", &f.nas),
        ("key", key),
    ]
}
fn files(home: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    walkdir::WalkDir::new(home)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .map(|e| (e.path().to_path_buf(), fs::read(e.path()).unwrap()))
        .collect()
}
fn has(hay: &[u8], needle: &str) -> bool {
    hay.windows(needle.len()).any(|w| w == needle.as_bytes())
}

#[test]
fn finds_every_demo_secret_in_every_app() {
    let home = tempfile::tempdir().unwrap();
    let f = demo::build(home.path()).unwrap();
    let r = look(home.path());
    assert_eq!(r.trouble, Vec::<String>::new());
    for (name, value) in list(&f) {
        let hit = r.findings.iter().find(|x| x.secret.bytes().trim_ascii() == value.trim().as_bytes());
        assert!(hit.is_some_and(|h| h.confidence >= Confidence::Likely), "{name} not found, or only maybe");
    }
    assert_eq!(r.findings.len(), 9, "{:?}", r.findings.iter().map(|x| (x.rule, x.secret.len())).collect::<Vec<_>>());
    let apps: std::collections::BTreeSet<usize> = r.findings.iter().flat_map(|x| &x.places).map(|p| r.sources[p.source].app).collect();
    assert_eq!(apps.len(), 6, "every app has something");
}

#[test]
fn slaying_leaves_no_copy_and_breaks_nothing() {
    let home = tempfile::tempdir().unwrap();
    let f = demo::build(home.path()).unwrap();
    let before = files(home.path());
    let dates: BTreeMap<_, _> = before.keys().map(|p| (p.clone(), p.metadata().unwrap().modified().unwrap())).collect();
    let r = look(home.path());
    let out = wipe(&r, &all(&r), &Options { cursed: true, ..Default::default() }, |_| {}).unwrap();
    assert!(out.skipped.is_empty() && out.notes.is_empty(), "{:?} {:?}", out.skipped, out.notes);
    assert_eq!(out.survivors, 0);
    assert!(look(home.path()).findings.is_empty());
    let after = files(home.path());
    for (path, now) in &after {
        let login = path.ends_with("opencode.db");
        let plain = if path.extension().is_some_and(|x| x == "zst") { zstd::decode_all(&now[..]).unwrap() } else { now.clone() };
        for (name, value) in list(&f).iter().filter(|x| !(login && x.0 == "openai")) {
            assert!(!has(&plain, value), "{name} is still in {}", path.display());
        }
        if path.extension().is_some_and(|x| x == "jsonl") {
            let was = &before[path];
            assert_eq!(was.len(), now.len(), "{} changed length", path.display());
            assert_eq!(dates[path], path.metadata().unwrap().modified().unwrap(), "{} changed date", path.display());
            assert!(now.split(|b| *b == b'\n').filter(|l| !l.is_empty()).all(|l| serde_json::from_slice::<Value>(l).is_ok()));
        }
    }
    let db = |p: &str| Connection::open(home.path().join(p)).unwrap();
    let one = |c: &Connection, q: &str| c.query_row(q, [], |r| r.get::<_, String>(0)).unwrap();
    // The app is still signed in, and its other messages are as they were.
    let oc = db(".local/share/opencode/opencode.db");
    assert_eq!(one(&oc, "SELECT value FROM credential"), f.openai);
    assert!(one(&oc, "SELECT data FROM session_part WHERE message_id = 'm2'").contains("wiring up the checkout"));
    // The search index knows the new text and forgot the old.
    let h = db(".hermes/state.db");
    let hits =
        |q: &str| h.query_row("SELECT count(*) FROM messages_fts WHERE messages_fts MATCH ?1", [format!("\"{q}\"")], |r| r.get::<_, i64>(0)).unwrap();
    assert_eq!((hits(&f.github), hits("push with")), (0, 1));
    h.execute_batch("INSERT INTO messages_fts(messages_fts, rank) VALUES('integrity-check', 1)").unwrap();
    // Every length in the binary format still adds up.
    let agy = db(".gemini/antigravity-cli/conversations/demo.db");
    let blob: Vec<u8> = agy.query_row("SELECT step_payload FROM steps WHERE idx = 0", [], |r| r.get(0)).unwrap();
    let text = std::str::from_utf8(&blob[3..]).unwrap();
    assert_eq!(demo::field(1, text.as_bytes()), blob);
    assert!(text.starts_with("use XXXX") && text.contains(" for the maps page and the db password: XXXX"));
}

#[test]
fn risky_copies_wait_for_a_yes() {
    let home = tempfile::tempdir().unwrap();
    demo::build(home.path()).unwrap();
    let r = look(home.path());
    let out = wipe(&r, &all(&r), &Options::default(), |_| {}).unwrap();
    let whys: Vec<&str> = out.skipped.iter().map(|s| s.why.as_str()).collect();
    assert_eq!((whys.iter().filter(|w| **w == SIGNED).count(), whys.iter().filter(|w| **w == SNAPSHOT).count()), (1, 2), "{whys:?}");
    assert_eq!(out.survivors, 0, "skipped ones aren't survivors");
}

#[test]
fn a_log_in_use_is_left_alone() {
    let home = tempfile::tempdir().unwrap();
    let f = demo::build(home.path()).unwrap();
    let chat = home.path().join(".pi/agent/sessions/--home-you-shop--/2026-12-01T10-00-00-000Z_demo.jsonl");
    let text = fs::read(&chat).unwrap();
    fs::write(&chat, &text).unwrap();
    let r = hunt(home.path(), &f.aws);
    let out = wipe(&r, &[0], &Options::default(), |_| {}).unwrap();
    assert_eq!(fs::read(&chat).unwrap(), text);
    assert!(out.skipped.iter().any(|s| s.path == chat));
    let out = wipe(&hunt(home.path(), &f.aws), &[0], &Options { live: true, ..Default::default() }, |_| {}).unwrap();
    assert!(out.skipped.is_empty() && !has(&fs::read(&chat).unwrap(), &f.aws));
}

#[test]
fn a_log_that_changed_since_the_scan_is_not_damaged() {
    let home = tempfile::tempdir().unwrap();
    let f = demo::build(home.path()).unwrap();
    let r = hunt(home.path(), &f.router);
    let chat = home.path().join(".claude/history.jsonl");
    let new = format!("{{\"display\":\"something else entirely, and longer\"}}\n{}", fs::read_to_string(&chat).unwrap());
    fs::write(&chat, &new).unwrap();
    let out = wipe(&r, &[0], &Options { live: true, cursed: true, ..Default::default() }, |_| {}).unwrap();
    assert_eq!(fs::read_to_string(&chat).unwrap(), new);
    assert!(out.skipped.iter().any(|s| s.why.contains("changed since the scan")));
}

#[test]
fn finds_what_a_deleted_message_left_behind() {
    let home = tempfile::tempdir().unwrap();
    let f = demo::build(home.path()).unwrap();
    let path = home.path().join(".hermes/state.db");
    let db = Connection::open(&path).unwrap();
    db.execute_batch("PRAGMA secure_delete = OFF; DELETE FROM messages WHERE id = 1; PRAGMA wal_checkpoint(TRUNCATE);").unwrap();
    drop(db);
    assert!(has(&fs::read(&path).unwrap(), &f.github), "SQLite leaves deleted text in the file");
    let r = hunt(home.path(), &f.github);
    assert!(r.findings[0].places.iter().any(|p| p.at == At::Ghost));
    let out = wipe(&r, &[0], &Options { live: true, cursed: true, ..Default::default() }, |_| {}).unwrap();
    assert_eq!(out.survivors, 0);
    assert!(!has(&fs::read(&path).unwrap(), &f.github));
}

#[test]
fn a_key_in_a_key_column_is_shown_but_never_changed() {
    let home = tempfile::tempdir().unwrap();
    let f = demo::build(home.path()).unwrap();
    let db = Connection::open(home.path().join(".local/share/opencode/opencode.db")).unwrap();
    db.execute("INSERT INTO session_part VALUES(?1, 0, 'text', '{}')", [&f.github]).unwrap();
    let r = hunt(home.path(), &f.github);
    assert!(!r.findings[0].places.iter().any(|p| p.at == At::Ghost), "it's in a row, not left over");
    let out = wipe(&r, &[0], &Options { live: true, cursed: true, ..Default::default() }, |_| {}).unwrap();
    assert_eq!((out.skipped.len(), out.survivors), (1, 0));
    assert_eq!(db.query_row("SELECT count(*) FROM session_part WHERE message_id = ?1", [&f.github], |r| r.get::<_, i64>(0)).unwrap(), 1);
}

#[test]
fn a_backup_is_only_made_when_asked_for() {
    let (home, safe) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let f = demo::build(home.path()).unwrap();
    let dir = safe.path().join("copies");
    wipe(&hunt(home.path(), &f.stripe), &[0], &Options { backup: Some(dir.clone()), ..Default::default() }, |_| {}).unwrap();
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
    assert!(files(&dir).values().any(|b| has(b, &f.stripe)));
}

#[test]
fn a_common_word_is_never_slain_everywhere() {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join(".codex/sessions");
    fs::create_dir_all(&dir).unwrap();
    let mut text = String::from("{\"text\":\"password: Zebra42kit\"}\n");
    (0..200).for_each(|_| text.push_str("{\"text\":\"we ship Zebra42kit on friday\"}\n"));
    fs::write(dir.join("a.jsonl"), text).unwrap();
    let r = look(home.path());
    assert_eq!((r.findings.len(), r.findings[0].places.len(), r.findings[0].confidence), (1, 1, Confidence::Maybe));
    assert_eq!(r.findings[0].elsewhere, 200);
    let out = wipe(&r, &[0], &Options { live: true, ..Default::default() }, |_| {}).unwrap();
    assert_eq!((out.total(), out.survivors), (1, 0));
}

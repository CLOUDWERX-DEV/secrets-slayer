//! Runs the real program against a pretend home, the way a script would.

use slayer::demo;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

struct Out {
    code: i32,
    text: String,
}

fn run(home: &Path, args: &[&str], input: &str) -> Out {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_slayer"));
    cmd.args(args).env_clear().env("HOME", home).env("XDG_CONFIG_HOME", home.join("conf"));
    let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    // It may leave before it reads this.
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    let o = child.wait_with_output().unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    let f = demo::fakes();
    for v in [&f.github, &f.openai, &f.anthropic, &f.aws, &f.stripe, &f.database, &f.router, &f.nas] {
        assert!(!text.contains(v.as_str()), "{args:?} printed a secret");
    }
    Out { code: o.status.code().unwrap_or(-1), text }
}

fn home() -> (tempfile::TempDir, demo::Fakes) {
    let h = tempfile::tempdir().unwrap();
    let f = demo::build(h.path()).unwrap();
    (h, f)
}

#[test]
fn scan_then_slay_then_clean() {
    let (h, _f) = home();
    let h = h.path();
    assert_eq!(run(h, &["scan"], "").code, 0);
    assert_eq!(run(h, &["scan", "--check", "--places"], "").code, 1);
    let json = run(h, &["scan", "--json"], "");
    let v: serde_json::Value = serde_json::from_str(&json.text).unwrap();
    assert_eq!(v["findings"].as_array().unwrap().len(), 9);
    assert!(run(h, &["slay", "--dry-run"], "").text.contains("Nothing was changed"));
    let shy = run(h, &["slay"], "");
    assert!(shy.code == 3 && shy.text.contains("--yes"), "{}", shy.text);
    assert_eq!(run(h, &["scan", "--check"], "").code, 1);
    let done = run(h, &["slay", "--yes", "--cursed"], "");
    assert!(done.code == 0 && done.text.contains("27 copies slain in 14 logs"), "{}", done.text);
    assert_eq!(run(h, &["scan", "--check", "--least", "maybe"], "").code, 0);
}

#[test]
fn hunting_from_stdin_and_a_file() {
    let (h, f) = home();
    let h = h.path();
    let one = run(h, &["hunt", "--stdin", "--yes", "--cursed"], &format!("{}\n", f.router));
    assert!(one.text.contains("3 copies slain"), "{}", one.text);
    let env = h.join("some.env");
    std::fs::write(&env, format!("# mine\nPORT=8080\nKEY=\"{}\"\nOTHER='{}'\n", f.stripe, f.aws)).unwrap();
    let many = run(h, &["hunt", "--env", env.to_str().unwrap(), "--yes"], "");
    assert!(many.text.contains("4 copies slain"), "{}", many.text);
    let short = run(h, &["hunt", "--stdin", "--yes"], "abc\n");
    assert!(short.code == 3 && short.text.contains("too short"));
}

#[test]
fn apps_can_be_switched_and_picked() {
    let (h, _f) = home();
    let h = h.path();
    assert!(run(h, &["apps", "off", "codex", "pi"], "").text.contains("off"));
    let some = run(h, &["scan", "--json"], "").text;
    assert!(!some.contains("rollout-") && some.contains(".claude"));
    assert!(run(h, &["scan", "--app", "codex", "--places"], "").text.contains("rollout-"));
    run(h, &["apps", "on", "codex"], "");
    assert!(run(h, &["scan", "--places"], "").text.contains("rollout-"));
    assert!(run(h, &["scan", "--app", "nope"], "").text.contains("Pick from: claude, codex"));
}

#[test]
fn your_own_rules_and_apps_work_like_the_guide_says() {
    let (h, _f) = home();
    let h = h.path();
    let guide = include_str!("../docs/SETTINGS.md");
    let blocks: Vec<&str> = guide.split("```toml\n").skip(1).map(|b| b.split("```").next().unwrap()).collect();
    assert_eq!(blocks.len(), 3);
    std::fs::create_dir_all(h.join("conf/secrets-slayer")).unwrap();
    std::fs::write(h.join("conf/secrets-slayer/config.toml"), blocks.join("\n")).unwrap();
    let chats = h.join(".mytool/chats/2026");
    std::fs::create_dir_all(&chats).unwrap();
    let token = format!("acme_{}", "k3x9".repeat(8));
    std::fs::write(chats.join("a.jsonl"), format!("{{\"text\":\"use {token} now\"}}\n")).unwrap();
    let found = run(h, &["scan", "--app", "my-tool", "--places"], "");
    assert!(found.text.contains("Acme token") && found.text.contains("a.jsonl:1"), "{}", found.text);
    run(h, &["slay", "--app", "my-tool", "--yes", "--live"], "");
    assert_eq!(std::fs::read_to_string(chats.join("a.jsonl")).unwrap(), format!("{{\"text\":\"use {} now\"}}\n", "X".repeat(token.len())));
    std::fs::write(h.join("conf/secrets-slayer/config.toml"), "gorre = 1").unwrap();
    assert!(run(h, &["scan"], "").text.contains("mistake"));
}

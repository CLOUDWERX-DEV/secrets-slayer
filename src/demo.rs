//! A pretend home folder with made-up chats for every app, to try the tool on. The secrets in it are put together here
//! at run time, so none of them is real and none of them is in the source.

use anyhow::Result;
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

pub struct Fakes {
    pub github: String,
    pub openai: String,
    pub anthropic: String,
    pub aws: String,
    pub stripe: String,
    pub database: String,
    pub router: String,
    pub nas: String,
    pub key: String,
}

fn mix(seed: usize, n: usize, alphabet: &str) -> String {
    let a: Vec<char> = alphabet.chars().collect();
    let mut x = seed * 7919 + 17;
    (0..n)
        .map(|_| {
            x = (x * 1_103_515_245 + 12_345) % 2_147_483_648;
            a[(x >> 8) % a.len()]
        })
        .collect()
}

const ALNUM: &str = "ABCDEFGHJKLMNPQRSTUVWXYZabcdefghjkmnpqrstuvwxyz23456789";

pub fn fakes() -> Fakes {
    let body: Vec<String> = (0..5).map(|i| mix(90 + i, 64, ALNUM)).collect();
    Fakes {
        github: format!("ghp_{}", mix(1, 36, ALNUM)),
        openai: format!("sk-proj-{}", mix(2, 64, ALNUM)),
        anthropic: format!("sk-ant-api03-{}", mix(3, 80, ALNUM)),
        aws: format!("AKIA{}", mix(4, 16, "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567")),
        stripe: format!("sk_live_{}", mix(5, 24, ALNUM)),
        database: format!("{}7!{}", mix(6, 7, ALNUM), mix(7, 4, ALNUM)),
        router: format!("{}3 & {}", mix(8, 7, ALNUM), mix(12, 5, ALNUM)),
        nas: format!("{}\"{}9\\{}", mix(9, 5, ALNUM), mix(10, 4, ALNUM), mix(11, 3, ALNUM)),
        key: format!("-----BEGIN OPENSSH {k}-----\n{}\n-----END OPENSSH {k}-----\n", body.join("\n"), k = "PRIVATE KEY"),
    }
}

fn write(path: &Path, text: &str) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    Ok(fs::write(path, text)?)
}

fn lines(path: &Path, records: &[Value]) -> Result<()> {
    write(path, &records.iter().map(|r| format!("{r}\n")).collect::<String>())
}

/// Builds the pretend home.
pub fn build(home: &Path) -> Result<Fakes> {
    let f = fakes();
    let env = format!("export GITHUB_TOKEN=\"{}\"\nDATABASE_URL=postgres://app:{}@db.internal:5432/shop\n", f.github, f.database);
    claude(home, &f, &env)?;
    codex(home, &f, &env)?;
    antigravity(home, &f)?;
    opencode(home, &f)?;
    hermes(home, &f)?;
    let said = |id: &str, parent: Value, role: &str, text: String| json!({"type": "message", "id": id, "parentId": parent, "message": {"role": role, "content": [{"type": "text", "text": text}]}});
    lines(
        &home.join(".pi/agent/sessions/--home-you-shop--/2026-12-01T10-00-00-000Z_demo.jsonl"),
        &[
            json!({"type": "session", "version": 3, "id": "demo", "cwd": "/home/you/shop"}),
            said("a1", Value::Null, "user", format!("deploy it with {} please", f.aws)),
            said("a2", json!("a1"), "assistant", "Deployed. All green.".into()),
        ],
    )?;
    age(home)?;
    Ok(f)
}

fn claude(home: &Path, f: &Fakes, env: &str) -> Result<()> {
    let dir = home.join(".claude");
    let chat = dir.join("projects/-home-you-shop/7d1c2f7e-0000-4000-8000-5ec7e75a1a7e.jsonl");
    let user = |id: &str, parent: Value, content: Value| json!({"type": "user", "uuid": id, "parentUuid": parent, "sessionId": "demo", "message": {"role": "user", "content": content}});
    lines(
        &chat,
        &[
            user("u1", Value::Null, json!(format!("sure, the router pass is {}, log in and have a look", f.router))),
            json!({"type": "assistant", "uuid": "u2", "parentUuid": "u1", "message": {"role": "assistant", "content": [
                {"type": "thinking", "thinking": format!("They gave me {} so I can unlock it.", f.router), "signature": mix(20, 120, ALNUM)},
                {"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "cat .env"}}]}}),
            user("u3", json!("u2"), json!([{"type": "tool_result", "tool_use_id": "t1", "content": env}])),
            json!({"type": "assistant", "uuid": "u4", "parentUuid": "u3", "message": {"role": "assistant", "content": [{"type": "text", "text": "Your .env has a GitHub token and a database URL."}]}}),
            user("u5", json!("u4"), json!(format!("the nas password is `{}` btw", f.nas))),
            user("u6", json!("u5"), json!(format!("and use this key\n{}", f.key))),
        ],
    )?;
    lines(
        &dir.join("history.jsonl"),
        &[json!({"display": format!("the router pass is {}", f.router), "timestamp": 1, "project": "/home/you/shop"})],
    )?;
    write(&dir.join("file-history/demo/1f0c@v1"), env)
}

fn codex(home: &Path, f: &Fakes, env: &str) -> Result<()> {
    let dir = home.join(".codex");
    let item = |n: usize, text: String| json!({"timestamp": "2026-12-01T10:00:00Z", "ordinal": n, "type": "response_item", "payload": {"type": "message", "role": "user", "content": [{"type": "input_text", "text": text}]}});
    let args = json!({"cmd": format!("curl -H 'Authorization: Bearer {}' https://api.openai.com/v1/models", f.openai)}).to_string();
    let records = [
        json!({"timestamp": "2026-12-01T10:00:00Z", "ordinal": 0, "type": "session_meta", "payload": {"id": "demo", "cwd": "/home/you/shop"}}),
        item(1, format!("here's the key {}", f.openai)),
        json!({"timestamp": "2026-12-01T10:00:02Z", "ordinal": 2, "type": "response_item", "payload": {"type": "function_call", "name": "shell", "arguments": args, "call_id": "c1"}}),
        json!({"timestamp": "2026-12-01T10:00:03Z", "ordinal": 3, "type": "response_item", "payload": {"type": "function_call_output", "call_id": "c1", "output": env}}),
    ];
    lines(&dir.join("sessions/2026/12/01/rollout-2026-12-01T10-00-00-demo.jsonl"), &records)?;
    let old: String = [item(0, format!("the stripe key: {}", f.stripe))].iter().map(|r| format!("{r}\n")).collect();
    let packed = dir.join("archived_sessions/rollout-2026-11-01T10-00-00-old.jsonl.zst");
    fs::create_dir_all(dir.join("archived_sessions"))?;
    fs::write(packed, zstd::encode_all(old.as_bytes(), 3)?)?;
    let db = Connection::open(dir.join("thread_history_1.sqlite"))?;
    db.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE thread_items(thread_id TEXT, item_id TEXT, item_json TEXT, PRIMARY KEY(thread_id, item_id)) WITHOUT ROWID;")?;
    db.execute(
        "INSERT INTO thread_items VALUES('demo','1',?1)",
        [json!({"type": "userMessage", "text": format!("here's the key {}", f.openai)}).to_string()],
    )?;
    Ok(())
}

/// A protobuf field holding text: a tag, the length, the text. The length is why masks can't be shorter.
pub fn field(tag: u8, text: &[u8]) -> Vec<u8> {
    let mut out = vec![tag << 3 | 2];
    let mut n = text.len();
    while n > 127 {
        out.push(n as u8 | 128);
        n >>= 7;
    }
    out.push(n as u8);
    out.extend_from_slice(text);
    out
}

fn antigravity(home: &Path, f: &Fakes) -> Result<()> {
    let dir = home.join(".gemini/antigravity-cli");
    fs::create_dir_all(dir.join("conversations"))?;
    let db = Connection::open(dir.join("conversations/demo.db"))?;
    db.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE steps(idx INTEGER PRIMARY KEY, step_type INTEGER, step_payload BLOB);")?;
    let ask = format!("use {} for the maps page and the db password: {}", f.anthropic, f.database);
    let call = json!({"cmd": format!("export ANTHROPIC_API_KEY={}", f.anthropic)}).to_string();
    for (i, payload) in [field(1, ask.as_bytes()), field(2, call.as_bytes())].iter().enumerate() {
        db.execute("INSERT INTO steps VALUES(?1, 1, ?2)", params![i as i64, payload])?;
    }
    let list = Connection::open(dir.join("conversation_summaries.db"))?;
    list.execute_batch("CREATE VIRTUAL TABLE conversations_fts USING fts5(conversation_id UNINDEXED, title, user_body);")?;
    list.execute("INSERT INTO conversations_fts VALUES('demo', 'Maps page', ?1)", [&ask])?;
    write(&dir.join("brain/demo/.system_generated/steps/3/output.txt"), &format!("ANTHROPIC_API_KEY={}\n", f.anthropic))
}

fn opencode(home: &Path, f: &Fakes) -> Result<()> {
    let dir = home.join(".local/share/opencode");
    fs::create_dir_all(&dir)?;
    let db = Connection::open(dir.join("opencode.db"))?;
    db.execute_batch(
        "PRAGMA journal_mode=WAL; CREATE TABLE credential(id TEXT PRIMARY KEY, value TEXT);
         CREATE TABLE session_part(message_id TEXT, ordinal INTEGER, type TEXT, data TEXT, PRIMARY KEY(message_id, ordinal));",
    )?;
    db.execute("INSERT INTO credential VALUES('login', ?1)", [&f.openai])?;
    let part = |t: String| json!({"type": "text", "text": t}).to_string();
    db.execute("INSERT INTO session_part VALUES('m1', 0, 'text', ?1)", [part(format!("stripe is {} and don't tell anyone", f.stripe))])?;
    db.execute("INSERT INTO session_part VALUES('m2', 0, 'text', ?1)", [part("Got it, wiring up the checkout.".into())])?;
    let said = json!({"text": format!("password for the db is {}", f.database), "mode": "build"});
    lines(&home.join(".local/state/opencode/prompt-history.jsonl"), &[said])
}

fn hermes(home: &Path, f: &Fakes) -> Result<()> {
    let dir = home.join(".hermes");
    fs::create_dir_all(&dir)?;
    let db = Connection::open(dir.join("state.db"))?;
    db.execute_batch(
        "PRAGMA journal_mode=WAL;
         CREATE TABLE messages(id INTEGER PRIMARY KEY, session_id TEXT, role TEXT, content TEXT);
         CREATE VIRTUAL TABLE messages_fts USING fts5(content, content='messages', content_rowid='id');
         CREATE TRIGGER fts_i AFTER INSERT ON messages BEGIN INSERT INTO messages_fts(rowid, content) VALUES(new.id, new.content); END;
         CREATE TRIGGER fts_u AFTER UPDATE OF content ON messages BEGIN
           INSERT INTO messages_fts(messages_fts, rowid, content) VALUES('delete', old.id, old.content);
           INSERT INTO messages_fts(rowid, content) VALUES(new.id, new.content); END;
         CREATE TRIGGER fts_d AFTER DELETE ON messages BEGIN INSERT INTO messages_fts(messages_fts, rowid, content) VALUES('delete', old.id, old.content); END;",
    )?;
    for (role, text) in [
        ("user", format!("push with {} when the tests pass", f.github)),
        ("assistant", "Pushed to main.".into()),
        ("user", format!("oh and the aws id is {}", f.aws)),
    ] {
        db.execute("INSERT INTO messages(session_id, role, content) VALUES('demo', ?1, ?2)", params![role, text])?;
    }
    write(&dir.join("memories/MEMORY.md"), &format!("- The shop runs on db.internal\n- database password: {}\n", f.database))
}

/// Makes the pretend logs a day old, so they don't look like they're in use.
fn age(home: &Path) -> Result<()> {
    let then = std::time::SystemTime::now() - std::time::Duration::from_secs(86_400);
    for e in walkdir::WalkDir::new(home).into_iter().filter_map(Result::ok).filter(|e| e.file_type().is_file()) {
        fs::File::options().write(true).open(e.path())?.set_times(fs::FileTimes::new().set_modified(then))?;
    }
    Ok(())
}

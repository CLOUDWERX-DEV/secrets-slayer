//! Fake secrets are put together at run time, so nothing in this repository looks like a leak to a scanner.

use super::*;

fn fill(alphabet: &str, n: usize) -> String {
    let a: Vec<char> = alphabet.chars().collect();
    (0..n).map(|i| a[(i * 7 + i * i * 3 + 5) % a.len()]).collect()
}
fn mixed(n: usize) -> String {
    fill("aB3dE5fG7hJ9kL2mN4pQ6rS8tU", n)
}
fn hex(n: usize) -> String {
    fill("0f1e2d3c4b5a69788796", n)
}

fn found(text: &str) -> Vec<(String, &'static str, Confidence)> {
    let r = Rules::new(&[]).unwrap();
    r.find(text.as_bytes()).into_iter().map(|h| (text[h.start..h.end].to_string(), h.rule, h.confidence)).collect()
}
fn only(text: &str, want: &str, rule: &str) {
    let f = found(text);
    assert_eq!(f.iter().map(|x| (x.0.as_str(), x.1)).collect::<Vec<_>>(), vec![(want, rule)], "in {text:?}");
}

#[test]
fn known_shapes() {
    for (rule, prefix, body) in [
        ("anthropic", "sk-ant-api03-", mixed(80)),
        ("openai", "sk-proj-", mixed(60)),
        ("github", "ghp_", mixed(36)),
        ("google", "AIza", mixed(35)),
        ("aws-id", "AKIA", fill("ABCDEFGHJKLMNPQRSTUVWXYZ234567", 16)),
        ("huggingface", "hf_", mixed(34)),
        ("stripe", "sk_live_", mixed(24)),
        ("tailscale", "tskey-auth-", mixed(30)),
        ("digitalocean", "dop_v1_", hex(64)),
        ("npm", "npm_", mixed(36)),
    ] {
        let t = format!("{prefix}{body}");
        only(&format!("use {t} please"), &t, rule);
        only(&format!(r#"{{"text":"line\n{t}\nnext"}}"#), &t, rule);
        only(&format!(r#"{{"env":"KEY=\"{t}\""}}"#), &t, rule);
    }
}

#[test]
fn every_shape_can_be_read() {
    assert!(Rules::new(&[]).unwrap().list.iter().all(|r| matches!(r.pattern, Pattern::None) || r.pattern.get().is_some()));
}

#[test]
fn passwords_in_settings() {
    let p = format!("{}!q", mixed(9));
    only(&format!("DB_PASSWORD={p}\n"), &p, "assigned");
    only(&format!(r#"{{"password": "{p}"}}"#), &p, "assigned");
    only(&format!(r#"{{"a":"{{\"password\":\"{p}\"}}"}}"#), &p, "assigned");
    only(&format!("mysql --password={p} -h db"), &p, "assigned");
    only(&format!("postgres://app:{p}@db.local/x"), &p, "url-password");
}

#[test]
fn passwords_told_in_chat() {
    let odd = format!("{} & moth71", mixed(8));
    only(&format!("sure, the router pass is {odd}, log in and look"), &odd, "spoken");
    let p = format!("{}9", mixed(9));
    only(&format!("my password for the nas is {p}. thanks"), &p, "spoken");
    only(&format!("password is `{p}` ok"), &p, "spoken");
    only(&format!("the password is {p} & then you restart it"), &p, "spoken");
    let framed = format!("## {p} ##");
    only(&format!("the password is {framed} I think"), &framed, "spoken");
}

#[test]
fn a_private_key_is_one_secret() {
    let body = format!("\\n{}\\n{}\\n", mixed(64), mixed(40));
    let text = format!("{{\"t\":\"-----BEGIN OPENSSH {k}-----{body}-----END OPENSSH {k}-----\"}}", k = "PRIVATE KEY");
    let f = found(&text);
    assert_eq!((f.len(), f[0].1), (1, "private-key"));
}

#[test]
fn ordinary_talk_and_code_stay() {
    for t in [
        "the password is required for this step",
        "password = getPassword()",
        "const token = await fetchToken(user);",
        r#"{"input_tokens":123456,"max_tokens":8192,"cache_creation_input_tokens":99812}"#,
        "export API_KEY=$OPENAI_API_KEY",
        "api_key: YOUR_API_KEY_HERE",
        "password: XXXXXXXXXXXX",
        "https://example.com:8080/path@2x.png",
        "secret: process.env.SECRET",
        "sk-learn and task-oriented-dialogue-systems",
        "token_count: 18273645, password_hash: 9f8e7d6c5b4a39281706",
        "the api key is stored in your keyring",
        "passwords: PBKDF2-SHA256, tokens = \"^4.21.0\"",
        "const token = randomBytes32(16)",
        "\"credentialID\": \"cred_08a3f61b2c94KqWz\"",
        "\"element_token\":\"s12345678:9\"",
        "git@github.com:user/repo.git",
    ] {
        assert_eq!(found(t), vec![], "in {t:?}");
    }
}

#[test]
fn your_own_rules_count() {
    let r = Rules::new(&[CustomRule { name: "ticket".into(), pattern: r"ACME-(\d{6})".into() }]).unwrap();
    let f = r.find(b"see ACME-123456 now");
    assert_eq!((f[0].start, f[0].end, f[0].rule), (9, 15, "ticket"));
    assert!(Rules::new(&[CustomRule { name: "bad".into(), pattern: "(".into() }]).is_err());
}

/// Nonsense that's made of just the right pieces.
struct Dice(u64);
impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) % n as u64) as usize
    }
    fn text(&mut self, pieces: &[&str], most: usize) -> String {
        (0..self.below(most) + 1).map(|_| pieces[self.below(pieces.len())]).collect()
    }
}

#[test]
fn guessing_by_hand_finds_what_the_patterns_find() {
    let pieces = [
        "password",
        "Passwd",
        "passphrase",
        "passcode",
        "pwd",
        "PWD",
        "secret",
        "api",
        "key",
        "access",
        "private",
        "token",
        "tokens",
        "credential",
        "db",
        "root",
        "admin",
        "user",
        "smtp",
        "sudo",
        "redis",
        "mysql",
        "pg",
        "vault",
        "pass",
        "pin",
        "pw",
        "code",
        "_",
        "-",
        "_",
        "-",
        ".",
        " ",
        " ",
        "  ",
        "    ",
        "\t",
        "\n",
        "\r",
        "\u{b}",
        "\\",
        "\\\\",
        "\"",
        "\"",
        "'",
        "`",
        ":",
        ":",
        "=",
        "=",
        ":=",
        "=>",
        "=:",
        "->",
        ">",
        "--",
        " --",
        " -u ",
        "-u",
        "sshpass",
        " -p ",
        "@",
        ",",
        "is",
        " is ",
        " was ",
        " are ",
        "for",
        " for the ",
        " to ",
        " on ",
        " of ",
        "now ",
        "still ",
        "a",
        "x9",
        "Hunter2",
        "max",
        "count",
        "aaaaaaaaaaaaaaaaaaaaaaa",
        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        "1",
        "(",
        "{",
        "é",
        "ſ",
        "\u{212a}",
        "\u{a0}",
        "\u{2003}",
        "\u{85}",
        "\u{3000}",
        "日",
        "--token=",
        "--client-secret ",
        "my_password",
        "s",
        "S",
        "k",
        "-U ",
    ];
    let mut dice = Dice(20261227);
    for _ in 0..60_000 {
        let t = dice.text(&pieces, 14);
        assert_eq!(guess::differs(t.as_bytes()), None, "in {t:?}");
    }
}

#[test]
fn a_key_at_the_end_of_a_search_is_found_whole() {
    let key = mixed(60);
    let r = Rules::new(&[]).unwrap();
    for far in 4000..4200 {
        let text = format!("bearer {}bearer {key} and more", "w ".repeat(far / 2));
        let hits = r.find(text.as_bytes());
        assert_eq!(hits.iter().map(|h| &text[h.start..h.end]).collect::<Vec<_>>(), vec![key.as_str()], "{far} away");
    }
}

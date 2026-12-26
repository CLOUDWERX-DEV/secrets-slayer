//! Finds out where in a JSON record a byte sits, without rebuilding the record.

use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Key(String),
    Index(usize),
}

pub struct Spot {
    pub path: Vec<Step>,
    pub in_string: bool,
}

/// Walks the record up to `at` and says which value it's in. None when the record isn't JSON.
pub fn spot(line: &[u8], at: usize) -> Option<Spot> {
    let mut path: Vec<Step> = Vec::new();
    // For every open object or array: true for an object.
    let mut open: Vec<bool> = Vec::new();
    let mut key_next = false;
    let mut i = 0;
    while i < line.len() {
        match line[i] {
            b'"' => {
                let end = string_end(line, i + 1)?;
                if at > i && at < end {
                    return Some(Spot { path, in_string: true });
                }
                if key_next && *open.last()? {
                    let key = serde_json::from_slice::<String>(&line[i..=end]).ok()?;
                    path.push(Step::Key(key));
                    key_next = false;
                }
                i = end;
            }
            c @ (b'{' | b'[') => {
                open.push(c == b'{');
                key_next = c == b'{';
                if c == b'[' {
                    path.push(Step::Index(0));
                }
            }
            c @ (b'}' | b']') => {
                open.pop()?;
                // An empty object never pushed a key.
                if c == b']' || !key_next {
                    path.pop();
                }
                key_next = false;
            }
            b',' => match open.last()? {
                true => {
                    path.pop();
                    key_next = true;
                }
                false => {
                    if let Some(Step::Index(n)) = path.last_mut() {
                        *n += 1;
                    }
                }
            },
            _ => {}
        }
        if i >= at {
            return Some(Spot { path, in_string: false });
        }
        i += 1;
    }
    None
}

fn string_end(line: &[u8], from: usize) -> Option<usize> {
    let mut i = from;
    loop {
        i += memchr::memchr2(b'"', b'\\', line.get(i..)?)?;
        if line[i] == b'"' {
            return Some(i);
        }
        i += 2;
    }
}

/// Machine text that only looks like it holds something: signatures, encrypted blobs, images, hashes.
pub fn is_machine_text(path: &[Step]) -> bool {
    let key = path.iter().rev().find_map(|s| match s {
        Step::Key(k) => Some(k.as_str()),
        Step::Index(_) => None,
    });
    matches!(
        key,
        Some("signature" | "thinkingSignature" | "encrypted_content" | "hash" | "contentHash" | "uuid" | "parentUuid" | "sessionId" | "blob")
    ) || (key == Some("data") && path.iter().any(|s| *s == Step::Key("source".into())))
}

const SEALS: &[&str] = &["signature", "thinkingSignature", "encrypted_content", "reasoningEncryptedContent"];

fn has_seal(v: &Value, depth: usize) -> bool {
    match v {
        Value::Object(o) => {
            o.iter().any(|(k, x)| SEALS.contains(&k.as_str()) && x.as_str().is_some_and(|s| s.len() >= 64) || depth > 0 && has_seal(x, depth - 1))
        }
        _ => false,
    }
}

/// Whether the text belongs to a reasoning block with a signature over it: the signature sits beside the text, or in
/// the block's metadata.
pub fn is_signed(record: &Value, path: &[Step]) -> bool {
    let mut v = record;
    for step in path {
        let next = match step {
            Step::Key(k) => v.get(k),
            Step::Index(i) => v.get(i),
        };
        if let (Value::Object(o), Step::Key(k)) = (v, step)
            && ["thinking", "text", "reasoning", "summary"].contains(&k.as_str())
        {
            let beside = o.iter().any(|(k, x)| SEALS.contains(&k.as_str()) && x.as_str().is_some_and(|s| s.len() >= 64));
            if beside || ["metadata", "providerMetadata", "state"].iter().any(|m| o.get(*m).is_some_and(|x| has_seal(x, 2))) {
                return true;
            }
        }
        let Some(next) = next else { return false };
        v = next;
    }
    false
}

/// Same keys, same lists, same types, same numbers: only text may differ, and only in what it says.
pub fn same_shape(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.values().zip(y.values()).all(|(p, q)| same_shape(p, q)),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same_shape(p, q)),
        (Value::String(_), Value::String(_)) => true,
        _ => a == b,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_path_to_a_byte() {
        let line = br#"{"a":[1,{"b":"x\"y"},{}],"c":{"d":"needle"},"e":[]}"#;
        let at = |s: &str| line.windows(s.len()).position(|w| w == s.as_bytes()).unwrap();
        let p = spot(line, at("needle")).unwrap();
        assert_eq!(p.path, vec![Step::Key("c".into()), Step::Key("d".into())]);
        assert!(p.in_string);
        let p = spot(line, at("y\"")).unwrap();
        assert_eq!(p.path, vec![Step::Key("a".into()), Step::Index(1), Step::Key("b".into())]);
        assert!(!spot(line, at("1,")).unwrap().in_string);
    }

    #[test]
    fn knows_signed_reasoning() {
        let sig = "s".repeat(80);
        let line =
            format!(r#"{{"message":{{"content":[{{"type":"thinking","thinking":"abc","signature":"{sig}"}},{{"type":"text","text":"def"}}]}}}}"#);
        let v: Value = serde_json::from_str(&line).unwrap();
        let signed = |s: &str| is_signed(&v, &spot(line.as_bytes(), line.find(s).unwrap()).unwrap().path);
        assert!(signed("abc") && !signed("def"));
    }
}

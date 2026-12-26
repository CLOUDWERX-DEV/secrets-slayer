//! The same secret can sit in a log in several spellings: plain, inside a JSON string, inside JSON inside JSON, URL
//! encoded. These helpers go back and forth between them.

use base64::Engine;

/// Undoes one level of JSON string escaping. None when there's nothing to undo or it isn't valid escaping.
fn unescape_once(raw: &[u8]) -> Option<Vec<u8>> {
    if !raw.contains(&b'\\') {
        return None;
    }
    let mut quoted = Vec::with_capacity(raw.len() + 2);
    quoted.push(b'"');
    quoted.extend_from_slice(raw);
    quoted.push(b'"');
    serde_json::from_slice::<String>(&quoted).ok().map(String::into_bytes)
}

/// The value as the person knows it, with up to three levels of JSON escaping taken off.
pub fn canonical(raw: &[u8], json: bool) -> Vec<u8> {
    let mut v = raw.to_vec();
    if json {
        for _ in 0..3 {
            match unescape_once(&v) {
                Some(next) if !next.is_empty() => v = next,
                _ => break,
            }
        }
    }
    v
}

fn json_escape(v: &[u8]) -> Option<Vec<u8>> {
    let quoted = serde_json::to_vec(std::str::from_utf8(v).ok()?).ok()?;
    Some(quoted[1..quoted.len() - 1].to_vec())
}

/// Like `json_escape`, for writers that keep their output pure ASCII or safe for HTML.
fn json_escape_ascii(v: &[u8], html: bool) -> Option<Vec<u8>> {
    let mut out = String::new();
    for c in String::from_utf8(json_escape(v)?).ok()?.chars() {
        if c.is_ascii() && !(html && matches!(c, '<' | '>' | '&' | '\'')) {
            out.push(c);
        } else {
            for unit in c.encode_utf16(&mut [0; 2]) {
                out.push_str(&format!("\\u{unit:04x}"));
            }
        }
    }
    Some(out.into_bytes())
}

fn url_encode(v: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for &b in v {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b);
        } else {
            out.extend_from_slice(format!("%{b:02X}").as_bytes());
        }
    }
    out
}

/// Every spelling worth looking for, the plain one first, without repeats.
pub fn spellings(v: &[u8]) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = vec![v.to_vec()];
    let mut add = |x: Option<Vec<u8>>| {
        if let Some(x) = x
            && !x.is_empty()
            && !out.contains(&x)
        {
            out.push(x);
        }
    };
    let mut level = Some(v.to_vec());
    for _ in 0..4 {
        level = level.and_then(|l| json_escape(&l));
        add(level.clone());
    }
    for html in [false, true] {
        let once = json_escape_ascii(v, html);
        add(once.clone());
        add(once.and_then(|o| json_escape_ascii(&o, html)));
    }
    add(Some(url_encode(v)));
    if v.len() >= 8 {
        add(Some(base64::engine::general_purpose::STANDARD.encode(v).into_bytes()));
    }
    out
}

/// Bytes that mean "this character is really the tail of an escape", so `\nsk-…` still starts at a word edge.
pub fn word_edge_before(buf: &[u8], at: usize) -> bool {
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    if at == 0 || !word(buf[at - 1]) {
        return true;
    }
    let before = &buf[at.saturating_sub(14)..at];
    let n = before.len();
    let slash = |i: usize| i < n && before[i] == b'\\';
    // \n \t \r \b \f
    if n >= 2 && b"ntrbf".contains(&before[n - 1]) && slash(n - 2) {
        return true;
    }
    // \u0022 and friends
    if n >= 6 && before[n - 5] == b'u' && slash(n - 6) && before[n - 4..].iter().all(u8::is_ascii_hexdigit) {
        return true;
    }
    // A terminal colour code: ESC [ 3 2 m
    if before[n - 1] == b'm' {
        let digits = before[..n - 1].iter().rev().take_while(|b| b.is_ascii_digit() || **b == b';').count();
        return n >= digits + 2 && before[n - 2 - digits] == b'[';
    }
    false
}

pub fn word_edge_after(buf: &[u8], end: usize) -> bool {
    end >= buf.len() || !(buf[end].is_ascii_alphanumeric() || buf[end] == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_off_nested_escaping() {
        assert_eq!(canonical(br#"a\\\"b"#, true), br#"a"b"#);
        assert_eq!(canonical(br"C:\new", false), br"C:\new");
    }

    #[test]
    fn finds_every_spelling() {
        let s = spellings("p\"é w".as_bytes());
        for want in ["p\"é w", "p\\\"é w", "p\\\\\\\"é w", "p\\\"\\u00e9 w", "p%22%C3%A9%20w"] {
            assert!(s.iter().any(|x| x == want.as_bytes()), "missing {want}");
        }
        assert_eq!(spellings(b"plain12").len(), 1);
    }

    #[test]
    fn knows_where_a_word_starts() {
        assert!(word_edge_before(br"line\nsk-1", 6));
        assert!(word_edge_before(b"\\u001b[32msk-1", 10));
        assert!(!word_edge_before(b"task-1", 2));
        assert!(!word_edge_before(b"brown", 4));
    }
}

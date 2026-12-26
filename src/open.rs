//! Opens a log in an editor, shows it in the file manager, or opens a page.

use anyhow::{Context, Result, bail};
use std::path::Path;
use std::process::{Command, Stdio};

/// Editors that draw in the terminal, so the screen has to be handed over to them.
const IN_TERMINAL: &[&str] = &["vim", "nvim", "vi", "nano", "micro", "hx", "helix", "emacs", "kak", "joe", "ne", "mcedit", "less"];
/// Editors that take `+LINE FILE`.
const PLUS: &[&str] = &["vim", "nvim", "vi", "nano", "micro", "emacs", "kak", "joe", "ne", "less", "gedit", "gnome-text-editor", "kate"];
/// Editors that take `-g FILE:LINE`.
const GOTO: &[&str] = &["code", "codium", "code-insiders", "cursor", "windsurf"];
/// Editors that take `FILE:LINE`.
const COLON: &[&str] = &["hx", "helix", "zed", "zeditor", "subl"];

pub struct Editor {
    pub command: Command,
    pub in_terminal: bool,
}

const DESKTOP: &str = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };

/// How to open a log at a line: with the editor from the settings, $VISUAL, $EDITOR, or whatever the desktop uses.
pub fn editor(chosen: &str, path: &Path, line: usize) -> Editor {
    let var = |k| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
    let line_text = if chosen.trim().is_empty() { var("VISUAL").or_else(|| var("EDITOR")).unwrap_or_default() } else { chosen.to_string() };
    let mut words = line_text.split_whitespace();
    let program = words.next().unwrap_or(DESKTOP);
    let name = Path::new(program).file_name().unwrap_or_default().to_string_lossy().to_string();
    let mut command = Command::new(program);
    command.args(words);
    let is = |list: &[&str]| list.contains(&name.as_str());
    let at = format!("{}:{}", path.display(), line.max(1));
    if is(GOTO) {
        command.arg("-g").arg(at);
    } else if is(COLON) {
        command.arg(at);
    } else {
        if is(PLUS) {
            command.arg(format!("+{}", line.max(1)));
        }
        command.arg(path);
    }
    Editor { command, in_terminal: is(IN_TERMINAL) }
}

/// Starts a program that lives on its own, without its chatter on our screen.
pub fn detached(command: &mut Command) -> Result<()> {
    let name = command.get_program().to_string_lossy().to_string();
    let mut child =
        command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().with_context(|| format!("couldn't start {name}"))?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

pub fn page(url: &str) -> Result<()> {
    if !url.starts_with("https://") {
        bail!("there's no page for this one");
    }
    detached(Command::new(DESKTOP).arg(url))
}

/// Shows the file in the file manager, selected when the desktop can do that.
pub fn folder(path: &Path) -> Result<()> {
    if cfg!(target_os = "macos") {
        return detached(Command::new("open").arg("-R").arg(path));
    }
    let uri: String = path
        .to_string_lossy()
        .bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect();
    let asked = Command::new("gdbus")
        .args(["call", "--session", "--dest", "org.freedesktop.FileManager1", "--object-path", "/org/freedesktop/FileManager1"])
        .args(["--method", "org.freedesktop.FileManager1.ShowItems", &format!("['file://{uri}']"), ""])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if asked.is_ok_and(|s| s.success()) {
        return Ok(());
    }
    detached(Command::new(DESKTOP).arg(path.parent().context("no folder")?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editors_go_to_the_line() {
        let args = |e: &str| editor(e, Path::new("/a/b.jsonl"), 7).command.get_args().map(|a| a.to_string_lossy().to_string()).collect::<Vec<_>>();
        assert_eq!(args("nvim"), ["+7", "/a/b.jsonl"]);
        assert_eq!(args("code --wait"), ["--wait", "-g", "/a/b.jsonl:7"]);
        assert_eq!(args("/usr/bin/hx"), ["/a/b.jsonl:7"]);
        assert_eq!(args("something-else"), ["/a/b.jsonl"]);
        assert!(editor("nvim", Path::new("/a"), 1).in_terminal && !editor("code", Path::new("/a"), 1).in_terminal);
    }
}

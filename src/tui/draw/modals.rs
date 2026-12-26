//! What opens over the main screen.

use super::{Pen, fit, on, row};
use crate::apps::{SHELL, SIGNED, SNAPSHOT};
use crate::art::canvas::Canvas;
use crate::art::theme::*;
use crate::art::{self, letters};
use crate::commands::{plural, short};
use crate::config;
use crate::context::Around;
use crate::tui::state::{Act, Overlay, State};
use crate::wipe::{LIVE, Outcome};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};
use std::collections::BTreeMap;
use unicode_width::UnicodeWidthChar;

fn dim(c: Color, plain: Rgb) -> Color {
    match c {
        Color::Rgb(r, g, b) => ink(mix((r, g, b), PIT, 0.7)),
        Color::Indexed(_) => ink(mix(plain, PIT, 0.4)),
        c => c,
    }
}

/// Clears a box in the middle and puts blood along its top. Returns the inside.
fn slab(p: &mut Pen, area: Rect, w: u16, h: u16, name: &str) -> Rect {
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            // What's behind goes dark.
            let cell = &mut p.buf[(x, y)];
            let (fg, bg) = (dim(cell.fg, DUST), dim(cell.bg, PIT));
            cell.set_fg(fg).set_bg(bg);
        }
    }
    p.hit(area, Act::Close);
    let (w, h) = (w.min(area.width - 2), h.min(area.height - 2));
    let r = Rect::new(area.x + (area.width - w) / 2, area.y + (area.height - h) / 2, w, h);
    p.fill(r, CRYPT);
    p.hit(r, Act::Scroll(0));
    for y in r.top()..r.bottom() {
        p.text(r.x, y, r.right(), "▌", on(mix(BLOOD, SCAB, (y - r.y) as f32 / r.height as f32), CRYPT));
    }
    p.title(r, name, "", true);
    let x = r.right() - 3;
    let close = Rect::new(x, r.y, 3, 1);
    let bg = if p.hot(close) { BLOOD } else { SCAB };
    p.text(x, r.y, r.right(), " x ", on(BONE, bg));
    p.hit(close, Act::Close);
    Rect { x: r.x + 2, y: r.y + 1, width: r.width - 4, height: r.height - 1 }
}

pub fn draw(p: &mut Pen, area: Rect, s: &mut State) {
    let Some(o) = s.overlay.take() else { return };
    match &o {
        Overlay::Help => s.scroll = help(p, area, s.scroll),
        Overlay::Settings(at) => settings(p, area, s, *at),
        Overlay::Hunt(text) => hunt(p, area, text.chars().count()),
        Overlay::Confirm { cursed, live, in_use } => {
            let stakes = s.stakes(*cursed, *live, in_use);
            confirm(p, area, stakes, (*cursed, *live), s.doomed().len());
        }
        Overlay::Result { outcome, revoke, passwords } => s.scroll = result(p, area, outcome, revoke, *passwords, s.scroll),
        Overlay::Look { around, title, revealed } => s.scroll = look(p, area, around, title, *revealed, s.scroll),
    }
    s.overlay = Some(o);
}

/// Breaks text into lines that fit.
pub fn wrap(text: &str, w: usize) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split(' ') {
            if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > w {
                out.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        out.push(line);
    }
    out
}

fn confirm(p: &mut Pen, area: Rect, (n, risky, busy, logs): (usize, usize, usize, usize), (cursed, live): (bool, bool), secrets: usize) {
    // Small windows get the words without the picture.
    let roomy = area.width >= 74 && area.height >= 18;
    let w = 72.min(area.width as usize - 2) - 4 - if roomy { 16 } else { 0 };
    let title = format!("Slay {} of {}?", plural(n, "copy", "copies"), plural(secrets, "secret", "secrets"));
    let mut say = wrap(&format!("In {}. They turn into X's and there's no undo.", plural(logs, "log", "logs")), w);
    if roomy {
        say.extend(["".into(), "Your chats keep working, and stay where they are".into(), "in the list.".into()]);
    }
    let head = if roomy { 9 } else { say.len() as u16 + 2 };
    let asks = (risky > 0) as u16 + (busy > 0) as u16;
    let r = slab(p, area, 72, head + asks * if roomy { 3 } else { 2 } + 4 - roomy as u16, "LAST WORDS");
    let (x, right) = (r.x + if roomy { 16 } else { 0 }, r.right());
    if roomy {
        let art = Rect { y: r.y + 1, width: 15, height: 7, ..r };
        let mut c = Canvas::over(art);
        art::sprite(&mut c, art::MARK, 0, 0, 1.0);
        c.draw(p.buf, art);
    }
    let top = r.y + roomy as u16 * 2;
    p.text(x, top, right, &title, on(BONE, CRYPT).add_modifier(Modifier::BOLD));
    for (i, l) in say.iter().enumerate() {
        p.text(x, top + 1 + i as u16, right, l, on(ASH, CRYPT));
    }
    let mut y = r.y + head;
    let rows = [
        (risky, cursed, "c", format!("Also the {risky} cursed"), "Signed reasoning, or saved copies of your files.", Act::Cursed),
        (busy, live, "l", format!("Also the {busy} in open chats"), "The app may write them back. Closing it first is better.", Act::Live),
    ];
    for (count, checked, key, label, why, a) in rows {
        if count == 0 {
            continue;
        }
        let line = Rect::new(r.x, y, r.width, 2);
        let bg = if p.hot(line) { SCAB } else { SLAB };
        p.fill(line, bg);
        p.text(r.x + 1, y, right, if checked { "■" } else { "□" }, on(FRESH, bg));
        let at = p.text(r.x + 3, y, right, key, on(FRESH, bg).add_modifier(Modifier::BOLD));
        p.text(at + 1, y, right, &label, on(BONE, bg));
        p.text(r.x + 5, y + 1, right, why, on(ASH, bg));
        p.hit(line, a);
        y += if roomy { 3 } else { 2 };
    }
    let x = p.button(r.x, r.bottom() - 2, right, "enter", "SLAY THEM", Act::Strike, n > 0);
    p.button(x, r.bottom() - 2, right, "esc", "spare them", Act::Close, false);
}

fn hunt(p: &mut Pen, area: Rect, typed: usize) {
    let r = slab(p, area, 66, 11, "HUNT ONE");
    p.text(r.x, r.y + 1, r.right(), "Type or paste a secret you know. It finds every copy,", on(BONE, CRYPT));
    p.text(r.x, r.y + 2, r.right(), "also where it's escaped inside JSON or a command.", on(BONE, CRYPT));
    let field = Rect::new(r.x, r.y + 4, r.width, 1);
    p.fill(field, SLAB);
    let w = field.width as usize - 3;
    let x = p.text(field.x + 1, field.y, field.right(), &"•".repeat(typed.min(w)), on(EMBER, SLAB));
    p.text(x, field.y, field.right(), "█", on(FRESH, SLAB));
    p.text(r.x, r.y + 6, r.right(), "It never shows, and it isn't saved anywhere.", on(ASH, CRYPT));
    p.text(r.x, r.bottom() - 2, r.right(), "enter hunts, ctrl+u empties it, esc leaves", on(DUST, CRYPT));
}

fn settings(p: &mut Pen, area: Rect, s: &State, at: usize) {
    let r = slab(p, area, 66, 16, "SETTINGS");
    let gore = ["none", "a few drips", "bloody", "massacre"][s.cfg.gore as usize];
    let file = config::path().map(|p| short(&p)).unwrap_or_default();
    let rows = [
        ("Gore", format!("{} {gore}", ["▯▯▯", "▮▯▯", "▮▮▯", "▮▮▮"][s.cfg.gore as usize]), "How much blood there is on screen.", Act::Gore(1)),
        ("Motion", if s.cfg.motion { "on".into() } else { "off".into() }, "Off keeps everything still.", Act::Motion),
        ("Ignored", s.cfg.ignored.len().to_string(), "Things you said are fine. Enter forgets them all.", Act::Forgive),
        ("Settings file", "open".into(), "Your editor, your own rules and your own apps.", Act::EditConfig),
    ];
    for (i, (name, value, why, a)) in rows.into_iter().enumerate() {
        let line = Rect { height: 2, ..row(r, 1 + i as u16 * 3) };
        let bg = if at == i {
            SCAB
        } else if p.hot(line) {
            SLAB
        } else {
            CRYPT
        };
        p.fill(line, bg);
        p.text(line.x, line.y, line.right(), if at == i { "▌" } else { " " }, on(FRESH, bg));
        p.text(line.x + 2, line.y, line.right(), name, on(BONE, bg).add_modifier(Modifier::BOLD));
        p.right(Rect { width: line.width - 1, ..line }, line.y, &value, on(FRESH, bg));
        p.text(line.x + 2, line.y + 1, line.right(), why, on(ASH, bg));
        p.hit(line, a);
    }
    p.text(r.x, r.bottom() - 2, r.right(), &fit(&file, r.width as usize, true), on(DUST, CRYPT));
}

/// Draws lines that can be scrolled. Returns where the scrolling really is.
fn page(p: &mut Pen, r: Rect, lines: &[Vec<(String, Rgb, bool)>], scroll: usize) -> usize {
    let h = r.height as usize;
    let top = scroll.min(lines.len().saturating_sub(h));
    for (y, l) in lines.iter().skip(top).take(h).enumerate() {
        let mut x = r.x;
        for (text, color, bold) in l {
            x = p.text(
                x,
                r.y + y as u16,
                r.right() - 1,
                text,
                on(*color, CRYPT).add_modifier(if *bold { Modifier::BOLD } else { Modifier::empty() }),
            );
        }
    }
    p.scrollbar(Rect { width: r.width + 1, ..r }, top, lines.len());
    top
}

fn help(p: &mut Pen, area: Rect, scroll: usize) -> usize {
    let keys: &[(&str, &str)] = &[
        ("", "THE KILL"),
        ("space", "mark or spare the row you're on (right click does it too)"),
        ("a", "mark them all, or none"),
        ("s", "slay everything that's marked"),
        ("h", "hunt one secret you know"),
        ("i", "not a secret: never show it again"),
        ("", "LOOKING AROUND"),
        ("tab, arrows", "move between the panels and rows"),
        ("1 to 9", "switch an app on or off"),
        ("c", "how sure it has to be"),
        ("/", "filter by name, app or file"),
        ("r", "scan again"),
        ("", "WHERE IT HIDES"),
        ("v", "look at the words around it"),
        ("e", "open the log in your editor, at that line"),
        ("f", "show the log in your file manager"),
        ("o", "open the page where you can revoke it"),
        ("", "WORDS"),
        (
            "cursed",
            "a copy that's risky to change. In signed reasoning, the app may refuse to continue the chat. In a saved copy of a file, rewinding would put X's in your file.",
        ),
        ("ghost", "a copy in the free space of a database, left by something the app deleted. Slaying cleans that up too."),
        ("", ""),
        (",", "settings: gore, motion, your own rules"),
        ("q", "leave"),
    ];
    let mut lines = vec![vec![]];
    let w = 78.min(area.width as usize - 2) - 20;
    for (k, what) in keys {
        if k.is_empty() {
            if lines.len() > 1 && !what.is_empty() {
                lines.push(vec![]);
            }
            lines.push(vec![(what.to_string(), FRESH, true)]);
            continue;
        }
        for (i, l) in wrap(what, w).into_iter().enumerate() {
            lines.push(vec![(format!("{:<13}", if i == 0 { k } else { "" }), EMBER, true), (l, BONE, false)]);
        }
    }
    let r = slab(p, area, 78, lines.len() as u16 + 3, "HOW TO KILL");
    page(p, Rect { height: r.height - 1, ..r }, &lines, scroll)
}

fn result(p: &mut Pen, area: Rect, o: &Outcome, revoke: &[(&'static str, &'static str)], passwords: bool, scroll: usize) -> usize {
    let mut whys: BTreeMap<&str, usize> = BTreeMap::new();
    o.skipped.iter().for_each(|s| *whys.entry(&s.why).or_default() += 1);
    let w = 76.min(area.width as usize - 2) - 4;
    let mut lines: Vec<Vec<(String, Rgb, bool)>> = Vec::new();
    let add = |lines: &mut Vec<_>, text: &str, c: Rgb, b: bool| wrap(text, w - 1).into_iter().for_each(|l| lines.push(vec![(l, c, b)]));
    let checked = if o.survivors == 0 { "Looked again afterwards: they're gone." } else { "" };
    add(&mut lines, &format!("Out of {}. {checked}", plural(o.files, "log", "logs")), BONE, false);
    if o.survivors > 0 {
        add(
            &mut lines,
            &format!("{} came back while it was looking. An app is still writing. Close it and slay again.", plural(o.survivors, "copy", "copies")),
            EMBER,
            true,
        );
    }
    for (why, n) in &whys {
        let hint = match *why {
            LIVE => " Close the app and scan again.",
            SIGNED | SNAPSHOT | SHELL => " Press c in the last question to take those too.",
            _ => "",
        };
        add(&mut lines, &format!("{} left: {why}.{hint}", plural(*n, "copy", "copies")), ASH, false);
    }
    o.notes.iter().for_each(|n| add(&mut lines, n, EMBER, false));
    lines.push(vec![]);
    add(&mut lines, "NOW CHANGE THEM", FRESH, true);
    add(&mut lines, "They were in plain text and went to a model. X's only clean up this computer.", ASH, false);
    let links = lines.len();
    revoke.iter().for_each(|(name, url)| {
        lines.push(vec![(format!("{:<24} ", fit(name, 24, false)), BONE, true), (fit(url, w.saturating_sub(26), false), EMBER, false)])
    });
    if passwords {
        add(&mut lines, "And the passwords, wherever you use them.", BONE, false);
    }
    let roomy = area.height >= 22 && area.width >= 56;
    let head = if roomy { 8 } else { 2 };
    let r = slab(p, area, 76, lines.len() as u16 + head + 4, "IT IS DONE");
    if roomy {
        let art = Rect { y: r.y + 1, height: 7, ..r };
        let mut c = Canvas::over(art);
        art::sprite(&mut c, art::MARK, 0, 0, 0.0);
        letters::small(&mut c, &o.total().to_string(), 17, 1, |_, y| mix(BONE, EMBER, y as f32 / 5.0));
        letters::small(&mut c, "SLAIN", 17, 7, |_, y| mix(FRESH, GORE, y as f32 / 5.0));
        c.draw(p.buf, art);
    } else {
        p.text(r.x, r.y + 1, r.right(), &format!("{} slain", plural(o.total(), "copy", "copies")), on(FRESH, CRYPT).add_modifier(Modifier::BOLD));
    }
    let body = Rect { y: r.y + head, height: r.height.saturating_sub(head + 3), ..r };
    let top = page(p, body, &lines, scroll);
    for i in 0..revoke.len() {
        if let Some(y) = (links + i).checked_sub(top).filter(|y| *y < body.height as usize) {
            p.hit(row(body, y as u16), Act::Revoke(i));
        }
    }
    p.button(r.x, r.bottom() - 2, r.right(), "enter", "done", Act::Close, true);
    top
}

fn look(p: &mut Pen, area: Rect, a: &Around, title: &str, revealed: bool, scroll: usize) -> usize {
    let r = slab(p, area, area.width * 5 / 6, area.height * 4 / 5, "THE SCENE");
    p.text(r.x, r.y + 1, r.right(), &fit(title, r.width as usize, true), on(EMBER, CRYPT));
    let secret = if revealed { a.secret.clone() } else { "█".repeat(a.secret.chars().count().min(40)) };
    let w = r.width as usize - 2;
    let mut lines: Vec<Vec<(String, Rgb, bool)>> = vec![vec![]];
    let (mut used, mut target) = (0, 0);
    for (part, color, bold) in [(a.before.as_str(), ASH, false), (secret.as_str(), FRESH, true), (a.after.as_str(), ASH, false)] {
        if bold {
            target = lines.len();
        }
        let mut run = String::new();
        let push = |lines: &mut Vec<Vec<(String, Rgb, bool)>>, text: String| {
            if let Some(l) = lines.last_mut() {
                l.push((text, color, bold));
            }
        };
        for ch in part.chars() {
            let cw = ch.width().unwrap_or(0);
            if ch == '\n' || used + cw > w {
                push(&mut lines, std::mem::take(&mut run));
                lines.push(vec![]);
                used = 0;
            }
            if ch != '\n' {
                run.push(ch);
                used += cw;
            }
        }
        push(&mut lines, run);
    }
    let body = Rect { y: r.y + 3, height: r.height.saturating_sub(6), ..r };
    // It opens with the secret in the middle.
    let top = page(p, body, &lines, if scroll == usize::MAX { target.saturating_sub(body.height as usize / 2) } else { scroll });
    let x = p.button(r.x, r.bottom() - 2, r.right(), "x", if revealed { "cover it" } else { "uncover it" }, Act::Reveal, false);
    p.button(x, r.bottom() - 2, r.right(), "esc", "back", Act::Close, false);
    top
}

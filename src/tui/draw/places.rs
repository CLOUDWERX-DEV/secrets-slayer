//! Where a secret hides: every copy, and what can be done with it.

use super::{Pen, fit, on, row, window};
use crate::apps::Kind;
use crate::art::theme::*;
use crate::commands::plural;
use crate::rules::Confidence;
use crate::scan::{At, HUNTED};
use crate::tui::state::{Act, Pane, State};
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use unicode_width::UnicodeWidthStr;

pub fn draw(p: &mut Pen, r: Rect, s: &mut State) {
    p.fill(r, CRYPT);
    p.hits.panes.push((r, Pane::Places));
    let focus = s.pane == Pane::Places;
    let Some(i) = s.current() else {
        p.title(r, "WHERE IT HIDES", "", focus);
        return;
    };
    let places = s.places(i);
    s.place = s.place.min(places.len().saturating_sub(1));
    p.title(r, "WHERE IT HIDES", &format!("{} of {}", s.place + 1, places.len()), focus);
    let f = &s.report.findings[i];
    let (x, right) = (r.x + 1, r.right() - 1);
    let mut y = r.y + 1;
    let at = p.text(x, y, right, f.name, on(BONE, CRYPT).add_modifier(Modifier::BOLD));
    p.text(at + 2, y, right, &f.preview(), on(EMBER, CRYPT));
    y += 1;
    let why = match f.confidence {
        _ if f.rule == HUNTED => "The exact thing you typed.",
        Confidence::Sure => "Shaped exactly like a real one.",
        Confidence::Likely => "The words around it say so.",
        Confidence::Maybe => "Might be just a word, look first.",
    };
    p.text(x, y, right, &format!("{} characters. {why}", f.secret.len()), on(ASH, CRYPT));
    y += 1;
    if f.elsewhere > 0 {
        let text = format!("{} left out where it reads like a plain word. Hunt it to get those.", plural(f.elsewhere, "more place", "more places"));
        p.text(x, y, right, &fit(&text, r.width as usize - 2, false), on(EMBER, CRYPT));
        y += 1;
    }
    let foot = r.bottom() - 1;
    let area = Rect { y: y + 1, height: foot.saturating_sub(y + 2), ..r };
    let h = area.height as usize;
    let top = window(s.place, places.len(), h);
    let w = r.width - (places.len() > h) as u16;
    for (n, pi) in places.iter().enumerate().skip(top).take(h) {
        let place = &f.places[*pi];
        let source = &s.report.sources[place.source];
        let line = Rect { width: w, ..row(area, (n - top) as u16) };
        let here = s.place == n;
        let bg = match () {
            _ if here && focus => SCAB,
            _ if p.hot(line) => SLAB,
            _ => CRYPT,
        };
        p.fill(line, bg);
        p.hit(line, Act::PickPlace(n));
        let spared = s.spared.contains(&(i, *pi)) || !s.marked.contains(&i);
        p.text(line.x, line.y, line.right(), if here { "▌" } else { " " }, on(FRESH, bg));
        p.text(
            line.x + 1,
            line.y,
            line.right(),
            if spared { "·" } else { "†" },
            on(if spared { DUST } else { FRESH }, bg).add_modifier(Modifier::BOLD),
        );
        let what = format!("{} {}", s.apps[source.app].id, source.what);
        let a = p.text(line.x + 3, line.y, line.right(), &format!("{:<20} ", fit(&what, 20, false)), on(ASH, bg));
        let tail = match (&place.at, place.cursed) {
            (_, Some(_)) => " cursed",
            (At::Ghost, _) => " ghost",
            _ => "",
        };
        let spot = if place.line > 0 { format!(":{}", place.line) } else { String::new() };
        let room = (line.right() - a) as usize;
        let name = source.path.file_name().unwrap_or_default().to_string_lossy();
        let name = fit(&name, room.saturating_sub(spot.width() + tail.len() + 1), true);
        let a = p.text(a, line.y, line.right(), &name, on(if spared { DUST } else { BONE }, bg));
        p.text(a, line.y, line.right(), &spot, on(EMBER, bg));
        p.right(Rect { width: line.width - 1, ..line }, line.y, tail, on(EMBER, bg));
    }
    p.scrollbar(area, top, places.len());
    let here = places.get(s.place).map(|x| &f.places[*x]);
    let editable = here.is_some_and(|x| s.report.sources[x.source].kind == Kind::Text);
    let has_page = !f.revoke.is_empty();
    let mut x = r.x;
    for (k, label, a, show) in [
        ("v", "look", Act::Look, true),
        ("e", "edit", Act::Edit, editable),
        ("f", "folder", Act::Folder, true),
        ("i", "ignore", Act::Ignore, f.rule != HUNTED),
        ("o", "revoke page", Act::RevokeThis, has_page),
    ] {
        if show {
            x = p.button(x, foot, r.right(), k, label, a, false);
        }
    }
}

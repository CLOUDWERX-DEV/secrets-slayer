//! The apps, the line that says what's going on, and the buttons at the bottom.

use super::{Pen, fit, on, row};
use crate::art::canvas::Canvas;
use crate::art::letters::{small, small_width};
use crate::art::theme::*;
use crate::commands::plural;
use crate::rules::Confidence;
use crate::tui::state::{Act, Job, Pane, State};
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use std::sync::atomic::Ordering::Relaxed;

pub fn sure(c: Confidence) -> (&'static str, Rgb) {
    match c {
        Confidence::Sure => ("▮▮▮", FRESH),
        Confidence::Likely => ("▮▮▯", EMBER),
        Confidence::Maybe => ("▮▯▯", DUST),
    }
}

/// How many copies each app has in the list, whether it's on or not.
fn tally(s: &State) -> Vec<usize> {
    let mut n = vec![0; s.apps.len()];
    for f in s.report.findings.iter().filter(|f| f.confidence >= s.least) {
        f.places.iter().for_each(|p| {
            if let Some(x) = n.get_mut(s.report.sources[p.source].app) {
                *x += 1;
            }
        });
    }
    n
}

pub fn apps(p: &mut Pen, r: Rect, s: &State) {
    p.fill(r, CRYPT);
    p.hits.panes.push((r, Pane::Apps));
    let focus = s.pane == Pane::Apps;
    p.title(r, "HUNTING GROUNDS", "", focus);
    let n = tally(s);
    for (i, a) in s.apps.iter().enumerate().take(r.height.saturating_sub(2) as usize) {
        let line = row(r, i as u16 + 1);
        let here = focus && s.app == i;
        let bg = if here {
            SCAB
        } else if p.hot(line) {
            SLAB
        } else {
            CRYPT
        };
        p.fill(line, bg);
        p.hit(line, Act::PickApp(i));
        let color = if a.on { BONE } else { DUST };
        p.text(line.x, line.y, line.right(), if here { "▌" } else { " " }, on(FRESH, bg));
        p.text(line.x + 1, line.y, line.right(), &format!("{}", i + 1), on(DUST, bg));
        p.text(line.x + 3, line.y, line.right(), if a.on { "■" } else { "□" }, on(if a.on { FRESH } else { DUST }, bg));
        p.text(line.x + 5, line.y, line.right() - 1, &fit(&a.name, 13, false), on(color, bg));
        let note = if !a.installed {
            "not here".into()
        } else if !a.on {
            "off".into()
        } else {
            n[i].to_string()
        };
        p.right(Rect { width: line.width - 1, ..line }, line.y, &note, on(if a.on && n[i] > 0 { FRESH } else { DUST }, bg));
    }
    let mut y = r.y + 2 + s.apps.len() as u16;
    let left = |y: u16| r.bottom().saturating_sub(y);
    if left(y) >= 2 {
        let line = Rect::new(r.x, y, r.width, 1);
        let bg = if p.hot(line) { SLAB } else { CRYPT };
        p.fill(line, bg);
        let (glyph, color) = sure(s.least);
        let x = p.text(r.x + 1, y, r.right(), "c ", on(FRESH, bg).add_modifier(Modifier::BOLD));
        let x = p.text(x, y, r.right(), glyph, on(color, bg));
        let what = match s.least {
            Confidence::Sure => " only sure ones",
            Confidence::Likely => " likely or better",
            Confidence::Maybe => " even a maybe",
        };
        p.text(x, y, r.right(), what, on(ASH, bg));
        p.hit(line, Act::Least);
        y += 2;
    }
    let notes = [
        (s.ignored > 0).then(|| format!("{} ignored", s.ignored)),
        (s.sealed > 0).then(|| format!("{} old agy chats are", s.sealed)),
        (s.sealed > 0).then(|| "encrypted, can't look in".to_string()),
    ];
    for n in notes.into_iter().flatten() {
        if left(y) > 6 {
            p.text(r.x + 1, y, r.right(), &n, on(DUST, CRYPT));
            y += 1;
        }
    }
    if left(y) >= 5 {
        let digits = s.cfg.body_count.to_string();
        let box_ = Rect { y: r.bottom() - 5, height: 5, ..r };
        p.text(box_.x + 1, box_.y, box_.right(), "BODY COUNT", on(ASH, CRYPT).add_modifier(Modifier::BOLD));
        if small_width(&digits) <= r.width as i32 - 2 {
            let mut c = Canvas::over(Rect { y: box_.y + 1, height: 4, ..box_ });
            small(&mut c, &digits, 1, 1, |_, y| mix(FRESH, CLOT, y as f32 / 5.0));
            c.draw(p.buf, Rect { y: box_.y + 1, height: 4, ..box_ });
        }
    }
}

/// The apps in a row, for narrow windows. Returns how many lines they took.
pub fn chips(p: &mut Pen, r: Rect, s: &State) -> u16 {
    let (mut x, mut y) = (r.x + 1, r.y);
    let n = tally(s);
    for (i, a) in s.apps.iter().enumerate().filter(|(_, a)| a.installed) {
        let label = format!(" {} {} {} ", if a.on { "■" } else { "□" }, a.id, if a.on { n[i].to_string() } else { "off".into() });
        let w = label.chars().count() as u16;
        if x + w >= r.right() {
            (x, y) = (r.x + 1, y + 1);
        }
        if y >= r.y + 2 {
            break;
        }
        let spot = Rect::new(x, y, w, 1);
        let bg = if p.hot(spot) || (s.pane == Pane::Apps && s.app == i) { SCAB } else { SLAB };
        p.text(x, y, r.right(), &label, on(if a.on { BONE } else { DUST }, bg));
        p.hit(spot, Act::PickApp(i));
        x += w + 1;
    }
    y - r.y + 1
}

pub fn status(p: &mut Pen, r: Rect, s: &State) {
    match &s.job {
        Some(Job::Scan { progress, hunt, .. }) => {
            let what = if *hunt { "tracking it down" } else { "hunting" };
            p.bar(r, progress.share(), &format!("{what}  {:.0}%  {} seen", progress.share().min(1.0) * 100.0, progress.found.load(Relaxed)));
        }
        Some(Job::Slay { total, dead, .. }) => p.bar(r, *dead as f64 / (*total).max(1) as f64, &format!("slaying  {dead} of {total}")),
        None => {
            if let Some((t, _)) = &s.toast {
                p.fill(r, SCAB);
                p.text(r.x + 1, r.y, r.right() - 1, &fit(t, r.width as usize - 2, false), on(BONE, SCAB));
            } else if s.typing || !s.filter.is_empty() {
                p.fill(r, SLAB);
                let x = p.text(r.x + 1, r.y, r.right(), "/ ", on(FRESH, SLAB).add_modifier(Modifier::BOLD));
                let x = p.text(x, r.y, r.right(), &s.filter, on(BONE, SLAB));
                if s.typing {
                    p.text(x, r.y, r.right(), "█", on(FRESH, SLAB));
                }
                p.right(
                    Rect { width: r.width - 1, ..r },
                    r.y,
                    if s.typing { "Enter keeps it, Esc clears it" } else { "Esc clears it" },
                    on(DUST, SLAB),
                );
                p.hit(r, Act::Filter);
            }
        }
    }
}

pub fn footer(p: &mut Pen, r: Rect, s: &State) {
    p.fill(r, PIT);
    let n = s.copies();
    let mut x =
        p.button(r.x, r.y, r.right(), "s", &if n > 0 { format!("SLAY {}", plural(n, "copy", "copies")) } else { "SLAY".into() }, Act::Slay, n > 0);
    let first = r.right().saturating_sub(10);
    for (k, label, a) in [
        ("space", "mark", Act::Mark),
        ("a", "all", Act::MarkAll),
        ("h", "hunt one", Act::Hunt),
        ("v", "look", Act::Look),
        ("r", "rescan", Act::Rescan),
        ("/", "filter", Act::Filter),
        (",", "settings", Act::Settings),
        ("q", "quit", Act::Quit),
    ] {
        x = p.button(x, r.y, first, k, label, a, false);
    }
    p.button(r.right() - 9, r.y, r.right() + 1, "?", "help", Act::Help, false);
}

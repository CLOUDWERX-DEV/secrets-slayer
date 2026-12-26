//! Paints the screen, and remembers what's where so clicks land.

mod list;
mod modals;
mod panels;
mod places;
mod splash;

use super::state::{Act, Pane, State};
use crate::art::canvas::Canvas;
use crate::art::theme::*;
use crate::art::{self, letters};
use crate::commands::plural;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

#[derive(Default)]
pub struct Hits {
    spots: Vec<(Rect, Act)>,
    panes: Vec<(Rect, Pane)>,
    pub pointer: Option<(u16, u16)>,
}

impl Hits {
    pub fn at(&self, x: u16, y: u16) -> Option<Act> {
        self.spots.iter().rev().find(|(r, _)| r.contains((x, y).into())).map(|h| h.1)
    }
    pub fn pane(&self, x: u16, y: u16) -> Option<Pane> {
        self.panes.iter().find(|(r, _)| r.contains((x, y).into())).map(|h| h.1)
    }
}

/// What the parts draw with.
pub struct Pen<'a> {
    pub buf: &'a mut Buffer,
    pub hits: &'a mut Hits,
}

pub fn on(fg: Rgb, bg: Rgb) -> Style {
    Style::new().fg(ink(fg)).bg(ink(bg))
}

pub fn row(r: Rect, y: u16) -> Rect {
    Rect { y: r.y + y, height: (y < r.height) as u16, ..r }
}

/// Shortens text to fit, from the front or the back.
pub fn fit(s: &str, w: usize, keep_end: bool) -> String {
    if s.width() <= w {
        return s.to_string();
    }
    if w == 0 {
        return String::new();
    }
    let (mut out, mut used) = (Vec::new(), 1);
    let chars: Box<dyn Iterator<Item = char>> = if keep_end { Box::new(s.chars().rev()) } else { Box::new(s.chars()) };
    for c in chars {
        used += c.width().unwrap_or(0);
        if used > w {
            break;
        }
        out.push(c);
    }
    if keep_end { std::iter::once('…').chain(out.into_iter().rev()).collect() } else { out.into_iter().chain(['…']).collect() }
}

impl Pen<'_> {
    pub fn fill(&mut self, r: Rect, bg: Rgb) {
        let r = r.intersection(self.buf.area);
        for y in r.top()..r.bottom() {
            for x in r.left()..r.right() {
                self.buf[(x, y)].reset();
                self.buf[(x, y)].set_bg(ink(bg));
            }
        }
    }

    /// Writes on one line and returns the column after it.
    pub fn text(&mut self, x: u16, y: u16, right: u16, s: &str, style: Style) -> u16 {
        if y >= self.buf.area.bottom() || x >= right.min(self.buf.area.right()) {
            return x;
        }
        self.buf.set_stringn(x, y, s, (right.min(self.buf.area.right()) - x) as usize, style).0
    }

    pub fn right(&mut self, r: Rect, y: u16, s: &str, style: Style) {
        let w = s.width() as u16;
        if w <= r.width {
            self.text(r.right() - w, y, r.right(), s, style);
        }
    }

    pub fn hot(&self, r: Rect) -> bool {
        self.hits.pointer.is_some_and(|p| r.contains(p.into()))
    }

    pub fn hit(&mut self, r: Rect, a: Act) {
        self.hits.spots.push((r, a));
    }

    /// A key and what it does. Returns the column after it, or the same one when there was no room.
    #[allow(clippy::too_many_arguments)]
    pub fn button(&mut self, x: u16, y: u16, right: u16, key: &str, label: &str, a: Act, loud: bool) -> u16 {
        let w = (key.width() + label.width() + 3) as u16;
        if x + w > right {
            return x;
        }
        let r = Rect::new(x, y, w, 1);
        let hot = self.hot(r);
        let bg = match (loud, hot) {
            (true, false) => GORE,
            (true, true) => BLOOD,
            (false, false) => SLAB,
            (false, true) => SCAB,
        };
        let bold = Modifier::BOLD | if colorless() { Modifier::REVERSED } else { Modifier::empty() };
        let at = self.text(x, y, right, &format!(" {key}"), on(if loud { BONE } else { FRESH }, bg).add_modifier(bold));
        self.text(at, y, right, &format!(" {label} "), on(BONE, bg));
        self.hit(r, a);
        x + w + 1
    }

    /// The bar on top of a panel: solid, then breaking up the way ANSI art does.
    pub fn title(&mut self, r: Rect, name: &str, note: &str, focus: bool) {
        self.fill(row(r, 0), CRYPT);
        let c = if focus { GORE } else { SCAB };
        let bold = if focus && colorless() { Modifier::BOLD | Modifier::REVERSED } else { Modifier::BOLD };
        let x = self.text(r.x, r.y, r.right(), &format!(" {name} "), on(if focus { BONE } else { ASH }, c).add_modifier(bold));
        self.text(x, r.y, r.right(), "▓▒░", on(c, CRYPT));
        if x + 4 + note.width() as u16 <= r.right() {
            self.right(Rect { width: r.width - 1, ..r }, r.y, note, on(ASH, CRYPT));
        }
    }

    /// Shows how far down a list is. `len` rows, `top` the first one shown.
    pub fn scrollbar(&mut self, r: Rect, top: usize, len: usize) {
        let h = r.height as usize;
        if len <= h || h == 0 {
            return;
        }
        let size = (h * h / len).max(1);
        let at = top * (h - size) / (len - h).max(1);
        for y in 0..h {
            let inside = y >= at && y < at + size;
            self.text(r.right() - 1, r.y + y as u16, r.right(), if inside { "█" } else { "░" }, on(if inside { GORE } else { SCAB }, CRYPT));
        }
    }

    /// A bar of blood, with the text on it.
    pub fn bar(&mut self, r: Rect, share: f64, label: &str) {
        let full = share.clamp(0.0, 1.0) * r.width as f64;
        for i in 0..r.width {
            let part = full - i as f64;
            let ch = if part >= 1.0 {
                "█"
            } else if part > 0.6 {
                "▓"
            } else if part > 0.3 {
                "▒"
            } else if part > 0.0 {
                "░"
            } else {
                " "
            };
            let c = mix(CLOT, BLOOD, i as f32 / r.width.max(1) as f32);
            self.text(r.x + i, r.y, r.right(), ch, on(c, SLAB));
        }
        for (i, ch) in label.chars().enumerate() {
            let x = r.x + 1 + i as u16;
            if x < r.right() {
                let under = if ((x - r.x) as f64) < full { mix(CLOT, BLOOD, (x - r.x) as f32 / r.width as f32) } else { SLAB };
                self.text(x, r.y, r.right(), &ch.to_string(), on(BONE, under).add_modifier(Modifier::BOLD));
            }
        }
    }
}

/// First row to show so that `at` stays in sight.
pub fn window(at: usize, len: usize, h: usize) -> usize {
    if len <= h { 0 } else { at.saturating_sub(h / 2).min(len - h) }
}

pub fn draw(buf: &mut Buffer, area: Rect, s: &mut State, hits: &mut Hits) {
    hits.spots.clear();
    hits.panes.clear();
    let mut p = Pen { buf, hits };
    p.fill(area, PIT);
    if area.width < 44 || area.height < 12 {
        p.text(area.x + 1, area.y + 1, area.right(), "Too small for a proper killing.", on(BONE, PIT));
        p.text(area.x + 1, area.y + 2, area.right(), "Make this window bigger.", on(ASH, PIT));
        return;
    }
    if s.splash.is_some() {
        splash::draw(&mut p, area, s);
        s.blood.over(p.buf, area, false);
        return;
    }
    let head = if area.height >= 28 { 7 } else { 2 };
    let body = Rect { y: area.y + head, height: area.height - head - 2, ..area };
    header(&mut p, Rect { height: head, ..area }, s);
    let gap = 1;
    if area.width >= 84 {
        let left = Rect { width: 26, ..body };
        panels::apps(&mut p, left, s);
        let rest = Rect { x: left.right() + gap, width: body.width - left.width - gap, ..body };
        if area.width >= 132 {
            let w = rest.width * 11 / 20;
            list::draw(&mut p, Rect { width: w, ..rest }, s);
            places::draw(&mut p, Rect { x: rest.x + w + gap, width: rest.width - w - gap, ..rest }, s);
        } else {
            split(&mut p, rest, s);
        }
    } else {
        let h = panels::chips(&mut p, body, s);
        split(&mut p, Rect { y: body.y + h, height: body.height - h, ..body }, s);
    }
    panels::status(&mut p, Rect { y: area.bottom() - 2, height: 1, ..area }, s);
    panels::footer(&mut p, Rect { y: area.bottom() - 1, height: 1, ..area }, s);
    s.blood.stains(p.buf);
    if s.overlay.is_some() {
        modals::draw(&mut p, area, s);
    }
    s.blood.over(p.buf, area, s.overlay.is_some());
}

/// The list above, where it hides below.
fn split(p: &mut Pen, r: Rect, s: &mut State) {
    if r.height < 15 {
        // No room for both: the one you're in gets it all.
        if s.pane == Pane::Places {
            places::draw(p, r, s)
        } else {
            list::draw(p, r, s)
        }
        return;
    }
    let h = r.height * 11 / 20;
    list::draw(p, Rect { height: h, ..r }, s);
    places::draw(p, Rect { y: r.y + h, height: r.height - h, ..r }, s);
}

fn header(p: &mut Pen, r: Rect, s: &mut State) {
    s.blood.curtain(p.buf, r);
    let copies: usize = s.list().iter().map(|i| s.places(*i).len()).sum();
    let took = if s.report.took.as_secs() > 0 { format!(" in {:.1}s", s.report.took.as_secs_f32()) } else { String::new() };
    let size = match s.report.bytes {
        b if b >= 1_000_000_000 => format!("{:.1} GB", b as f64 / 1e9),
        b if b >= 1_000_000 => format!("{:.0} MB", b as f64 / 1e6),
        b => format!("{} KB", b.div_ceil(1000)),
    };
    let facts = [
        (plural(s.list().len(), "secret", "secrets"), BONE),
        (plural(copies, "copy", "copies"), FRESH),
        (format!("{}, {size}{took}", plural(s.report.sources.len(), "log", "logs")), ASH),
    ];
    if r.height < 7 {
        p.text(r.x + 1, r.y + 1, r.right(), " † SECRETS SLAYER † ", on(FRESH, PIT).add_modifier(Modifier::BOLD));
        p.right(Rect { width: r.width - 1, ..r }, r.y + 1, &format!(" {} · {} ", facts[0].0, facts[1].0), on(BONE, PIT));
        return;
    }
    let scanning = s.job.is_some();
    let glow = if scanning { (s.started.elapsed().as_secs_f32() * 6.0).sin() * 0.5 + 0.5 } else { 0.8 };
    let mut c = Canvas::over(r);
    art::sprite(&mut c, art::MARK, 2, 0, glow);
    let shade = |_: i32, y: i32| mix(FRESH, GORE, y as f32 / 5.0);
    letters::small(&mut c, "SECRETS", 18, 2, shade);
    letters::small(&mut c, "SLAYER", 18, 8, shade);
    c.halo(PIT);
    c.draw(p.buf, r);
    for (i, (text, color)) in facts.iter().enumerate() {
        let weight = if i < 2 { Modifier::BOLD } else { Modifier::empty() };
        if r.width as usize > 64 + text.width() {
            p.right(Rect { width: r.width - 2, ..r }, r.y + 2 + i as u16, &format!(" {text} "), on(*color, PIT).add_modifier(weight));
        }
    }
}

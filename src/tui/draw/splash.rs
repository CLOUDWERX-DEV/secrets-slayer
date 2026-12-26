//! The way in: the name, the blood, and how far the first hunt is.

use super::{Pen, on};
use crate::art::canvas::Canvas;
use crate::art::letters::{self, big_width, small_width};
use crate::art::theme::*;
use crate::art::{self, SKULL};
use crate::tui::state::{Job, State};
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use std::sync::atomic::Ordering::Relaxed;

const GREETS: &str = "CLOUDWERX LAB PRESENTS  ▓▒░  SECRETS SLAYER  ░▒▓  digital food for the analog soul  ···  it reads your chat logs so nobody else gets to  ···  \
greets to everyone who ever pasted a password into a chat and said \"i'll change it later\"  ···  nothing leaves this computer  ···  rotate your keys  ···  ";

pub fn draw(p: &mut Pen, area: Rect, s: &mut State) {
    let t = s.splash.map(|t| t.elapsed().as_secs_f32()).unwrap_or(9.0);
    let t = if s.cfg.motion { t } else { 9.0 };
    dust(p, area, t);
    s.blood.curtain(p.buf, Rect { height: area.height * 2 / 5, ..area });
    let mut c = Canvas::over(area);
    let (skull_w, skull_h) = art::size(SKULL);
    let (name_w, tall) = (big_width("SECRETS"), c.h > skull_h + 8);
    let glow = (t * 5.0).sin() * 0.5 + 0.5;
    let shade = |x: i32, y: i32| {
        let shine = ((x - y * 2) as f32 - (t * 90.0) % 260.0).abs();
        let base = if (x + y) % 2 == 0 { mix(FRESH, CLOT, y as f32 / 15.0) } else { mix(FRESH, GORE, y as f32 / 13.0) };
        if shine < 5.0 { mix(base, BONE, 0.7 - shine / 8.0) } else { base }
    };
    let drop = ((1.0 - t * 2.2).max(0.0).powi(2) * -(c.h as f32)) as i32;
    let (bottom, bar_x, bar_w) = if c.w >= name_w + 4 {
        let with_skull = tall && c.w >= skull_w + name_w + 10;
        let left = (c.w - name_w - if with_skull { skull_w + 6 } else { 0 }) / 2;
        let mid = c.h / 2 - 2;
        if with_skull {
            art::sprite(&mut c, SKULL, left, (mid - skull_h / 2 + 2 + drop).max(-60), glow);
        }
        let x = left + if with_skull { skull_w + 6 } else { 0 };
        letters::big(&mut c, "SECRETS", x, mid - 17, shade);
        letters::big(&mut c, "SLAYER", x + 6, mid, shade);
        for i in 0..big_width("SLAYER") / 4 {
            // Blood runs off the letters, a little longer every second.
            let at = i * 4 + i * 7 % 3;
            let long = ((t - 0.5) * (1.0 + (i * 5 % 7) as f32)).clamp(0.0, 1.0 + (i * i % 7) as f32) as i32;
            if c.get(x + 6 + at, mid + 12).is_some() {
                (0..long).for_each(|y| c.set(x + 6 + at, mid + 13 + y, if y == long - 1 { FRESH } else { GORE }));
            }
        }
        ((mid + 23) / 2, x as u16, name_w as u16)
    } else {
        let w = small_width("SECRETS");
        let (mark_w, mark_h) = art::size(art::MARK);
        let y = c.h / 2 - 20;
        if y > 2 {
            art::sprite(&mut c, art::MARK, (area.width as i32 - mark_w) / 2, y, glow);
        }
        let mark_h = if y > 2 { mark_h } else { 6 };
        let y = y.max(0);
        letters::small(&mut c, "SECRETS", (area.width as i32 - w) / 2, y + mark_h + 2, |_, y| mix(FRESH, GORE, y as f32 / 5.0));
        letters::small(&mut c, "SLAYER", (area.width as i32 - w) / 2 + 3, y + mark_h + 8, |_, y| mix(FRESH, GORE, y as f32 / 5.0));
        let w = area.width.min(48) - 4;
        ((y + mark_h + 16) / 2, (area.width - w) / 2, w)
    };
    c.halo(PIT);
    c.draw(p.buf, area);
    let y = (area.y as i32 + bottom).clamp(0, area.bottom() as i32 - 5) as u16;
    let (share, seen) = match &s.job {
        Some(Job::Scan { progress, .. }) => (progress.share().min(1.0), progress.found.load(Relaxed)),
        _ => (1.0, s.report.findings.iter().map(|f| f.places.len()).sum()),
    };
    let (w, r) = (bar_w, Rect::new(area.x + bar_x, y + 1, bar_w, 1));
    p.fill(Rect { y: r.y - 1, height: 3, ..r }, PIT);
    let label = if share < 1.0 { format!("hunting  {:.0}%", share * 100.0) } else { "the hunt is done".into() };
    p.bar(r, share, &label);
    let line = format!("{seen} suspects  ·  any key to go in");
    p.text(r.x + (w.saturating_sub(line.chars().count() as u16)) / 2, r.y + 1, r.right(), &line, on(ASH, PIT));
    greets(p, Rect { y: area.bottom() - 1, height: 1, ..area }, t);
    let v = format!(" v{} ", env!("CARGO_PKG_VERSION"));
    p.right(area, area.bottom() - 2, &v, on(DUST, PIT));
}

/// Shading in the corners, the way old ANSI screens filled their edges.
fn dust(p: &mut Pen, area: Rect, t: f32) {
    let (w, h) = (area.width as f32, area.height as f32);
    for y in 0..area.height {
        for x in 0..area.width {
            let (dx, dy) = ((x as f32 / w - 0.5).abs() * 2.0, (y as f32 / h - 0.5).abs() * 2.0);
            let wave = (x as f32 * 0.35 + y as f32 * 0.8 + t * 0.6).sin() * 0.10 + (x as f32 * 0.11 - y as f32 * 0.5).cos() * 0.08;
            let v = dx * dx * 0.75 + dy * dy * 0.45 + wave;
            let (ch, c) = match () {
                _ if v > 1.05 => ("▓", mix(PIT, SCAB, 0.9)),
                _ if v > 0.88 => ("▒", mix(PIT, SCAB, 0.8)),
                _ if v > 0.70 => ("░", mix(PIT, SCAB, 0.8)),
                _ => continue,
            };
            p.text(area.x + x, area.y + y, area.right(), ch, on(c, PIT));
        }
    }
}

fn greets(p: &mut Pen, r: Rect, t: f32) {
    p.fill(r, SCAB);
    let line: Vec<char> = GREETS.chars().collect();
    let off = (t * 14.0) as usize;
    let text: String = (0..r.width as usize).map(|i| line[(i + off) % line.len()]).collect();
    p.text(r.x, r.y, r.right(), &text, on(BONE, SCAB).add_modifier(Modifier::BOLD));
}

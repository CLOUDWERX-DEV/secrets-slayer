//! Everything that drips, sprays and dries.

use super::canvas::Canvas;
use super::theme::*;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use std::collections::HashMap;

/// A small generator, so effects need nothing from outside and can be repeated in tests.
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Dice {
        Dice(seed | 1)
    }
    /// From 0 up to 1.
    pub fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.roll()
    }
}

struct Run {
    x: i32,
    len: f32,
    max: f32,
    speed: f32,
    wide: bool,
    /// Below zero it waits.
    wait: f32,
}

struct Drop {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    size: f32,
    life: f32,
    /// Runs down behind the words, not over them.
    quiet: bool,
}

/// The blood on screen. Positions are pixels, so half a cell high.
pub struct Blood {
    pub gore: u8,
    dice: Dice,
    runs: Vec<Run>,
    width: i32,
    drops: Vec<Drop>,
    stains: HashMap<(u16, u16), f32>,
    slash: Option<f32>,
}

const SLASH: f32 = 0.42;

impl Blood {
    pub fn new(gore: u8, seed: u64) -> Blood {
        Blood { gore, dice: Dice::new(seed), runs: vec![], width: 0, drops: vec![], stains: HashMap::new(), slash: None }
    }

    fn fill(&mut self, width: i32, deep: f32) {
        self.width = width;
        self.runs.clear();
        let gap = [999.0, 11.0, 6.0, 3.5][self.gore as usize];
        let mut x = self.dice.between(0.0, gap);
        while (x as i32) < width {
            let max = self.dice.between(2.0, deep) * if self.dice.roll() < 0.25 { 1.0 } else { 0.55 };
            let (speed, len) = (self.dice.between(1.5, 6.0), self.dice.roll() * max);
            self.runs.push(Run { x: x as i32, len, max, speed, wide: self.dice.roll() < 0.4, wait: 0.0 });
            x += self.dice.between(gap * 0.5, gap * 1.6).max(2.0);
        }
    }

    /// Moves everything on by `dt` seconds. `floor` is the height of the screen in pixels.
    pub fn step(&mut self, dt: f32, floor: f32) {
        let mut falling = Vec::new();
        for r in &mut self.runs {
            if r.wait > 0.0 {
                r.wait -= dt;
                continue;
            }
            r.len += r.speed * dt * (1.1 - r.len / r.max).max(0.08);
            if r.len >= r.max {
                falling.push((r.x as f32, r.len + 1.0));
                r.len = r.max * 0.45;
                r.wait = self.dice.between(0.6, 5.0);
            }
        }
        if self.gore > 1 {
            falling.iter().for_each(|(x, y)| self.drops.push(Drop { x: *x, y: *y, vx: 0.0, vy: 6.0, size: 1.0, life: 3.0, quiet: true }));
        }
        let stains = &mut self.stains;
        self.drops.retain_mut(|d| {
            d.vy += 90.0 * dt;
            d.x += d.vx * dt;
            d.y += d.vy * dt;
            d.life -= dt;
            let on = d.life > 0.0 && d.y < floor && d.x >= 0.0;
            if !on && d.x >= 0.0 {
                let s = stains.entry((d.x as u16, (d.y.min(floor - 1.0).max(0.0) / 2.0) as u16)).or_default();
                *s = (*s + 0.35 * d.size).min(0.9);
            }
            on
        });
        self.stains.retain(|_, s| {
            *s -= dt * 0.22;
            *s > 0.0
        });
        if let Some(t) = &mut self.slash {
            *t += dt;
            if *t > SLASH {
                self.slash = None;
            }
        }
    }

    /// Whether something is moving fast enough to need a high frame rate.
    pub fn busy(&self) -> bool {
        !self.drops.is_empty() || self.slash.is_some()
    }

    /// A burst at a cell.
    pub fn splatter(&mut self, col: u16, row: u16, force: f32) {
        let n = [0.0, 0.0, 16.0, 42.0][self.gore as usize] * force;
        for _ in 0..n as usize {
            let (angle, v) = (self.dice.between(0.0, std::f32::consts::TAU), self.dice.between(6.0, 70.0) * force.max(0.5));
            let (size, life) = (self.dice.between(0.4, 1.4), self.dice.between(0.25, 0.9));
            self.drops.push(Drop {
                x: col as f32,
                y: row as f32 * 2.0,
                vx: angle.cos() * v * 1.5,
                vy: angle.sin() * v - 18.0,
                size,
                life,
                quiet: false,
            });
        }
        if self.gore > 1 {
            for _ in 0..(n / 3.0) as usize {
                let (dx, dy) = (self.dice.between(-9.0, 10.0) * force, self.dice.between(-2.0, 3.0) * force);
                let s = self.dice.between(0.3, 0.8);
                self.stains.insert(((col as f32 + dx).max(0.0) as u16, (row as f32 + dy).max(0.0) as u16), s);
            }
        }
    }

    pub fn swing(&mut self) {
        if self.gore > 0 {
            self.slash = Some(0.0);
        }
    }

    /// The blood that hangs from the top edge of `area`.
    pub fn curtain(&mut self, buf: &mut Buffer, area: Rect) {
        if self.gore == 0 || area.is_empty() {
            return;
        }
        if self.width != area.width as i32 {
            self.fill(area.width as i32, area.height as f32 * 2.0 - 1.0);
        }
        let mut c = Canvas::over(area);
        for x in 0..c.w {
            let edge = (x as f32 * 0.31).sin() + (x as f32 * 0.13 + 2.0).sin() * 1.2;
            (0..(1.0 + edge.max(0.0)) as i32 + 1).for_each(|y| c.set(x, y, mix(BLOOD, GORE, y as f32 / 3.0)));
        }
        for r in &self.runs {
            let end = r.len as i32;
            for y in 0..=end {
                let shade = mix(GORE, BLOOD, y as f32 / r.max);
                c.set(r.x, y, shade);
                if r.wide && y < end - 1 {
                    c.set(r.x + 1, y, mix(shade, CLOT, 0.4));
                }
            }
            c.set(r.x, end, FRESH);
        }
        c.draw(buf, area);
    }

    /// Dried blood tints the background, so what's written on it stays readable.
    pub fn stains(&self, buf: &mut Buffer) {
        for ((x, y), s) in &self.stains {
            // Only bare floor gets stained, so rows and buttons keep their colour.
            if let Some(cell) = buf.cell_mut((*x, *y)).filter(|c| c.bg == ink(CRYPT) && !colorless()) {
                cell.set_bg(ink(mix(CRYPT, GORE, *s)));
            }
        }
    }

    /// Flying drops and the blade, over everything else. `calm` leaves out the drips, for when there's a question to read.
    pub fn over(&self, buf: &mut Buffer, area: Rect, calm: bool) {
        if self.drops.is_empty() && self.slash.is_none() {
            return;
        }
        let mut c = Canvas::over(area);
        for d in &self.drops {
            let under = (area.x + d.x.max(0.0) as u16, area.y + (d.y.max(0.0) / 2.0) as u16);
            if d.quiet && (calm || buf.cell(under).is_none_or(|c| c.symbol() != " ")) {
                continue;
            }
            let color = if d.size > 1.0 { FRESH } else { BLOOD };
            c.set(d.x as i32, d.y as i32, color);
            if d.size > 1.1 {
                c.set(d.x as i32 + 1, d.y as i32, GORE);
            }
        }
        if let Some(t) = self.slash {
            let (w, h) = (c.w as f32, c.h as f32);
            let head = (t / (SLASH * 0.45)).min(1.0);
            let tail = ((t - SLASH * 0.3) / (SLASH * 0.7)).clamp(0.0, 1.0);
            for i in (tail * w) as i32..(head * w) as i32 {
                let u = i as f32 / w;
                let y = h * (0.86 - 0.72 * u) - (u * std::f32::consts::PI).sin() * h * 0.10;
                let thick = ((u * std::f32::consts::PI).sin() * 3.2 * (1.0 - tail * 0.7)) as i32;
                for k in -thick - 1..=thick + 1 {
                    let edge = k.abs() as f32 / (thick + 1) as f32;
                    c.set(i, y as i32 + k, if edge < 0.45 { BONE } else { mix(FRESH, GORE, edge) });
                }
            }
        }
        c.draw(buf, area);
    }
}

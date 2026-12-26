//! A picture made of half blocks. Pixels nobody drew leave what was in the cell alone.

use super::theme::{Rgb, ink};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

pub struct Canvas {
    pub w: i32,
    pub h: i32,
    px: Vec<Option<Rgb>>,
}

impl Canvas {
    /// A canvas that covers `area`: as wide, and twice as high.
    pub fn over(area: Rect) -> Canvas {
        let (w, h) = (area.width as i32, area.height as i32 * 2);
        Canvas { w, h, px: vec![None; (w * h) as usize] }
    }

    pub fn set(&mut self, x: i32, y: i32, c: Rgb) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize] = Some(c);
        }
    }

    pub fn get(&self, x: i32, y: i32) -> Option<Rgb> {
        if x >= 0 && y >= 0 && x < self.w && y < self.h { self.px[(y * self.w + x) as usize] } else { None }
    }

    /// Puts an edge around everything drawn so far, so it stands out from what's behind it.
    pub fn halo(&mut self, c: Rgb) {
        let was = self.px.clone();
        for y in 0..self.h {
            for x in 0..self.w {
                let near = |dx: i32, dy: i32| {
                    let (a, b) = (x + dx, y + dy);
                    a >= 0 && b >= 0 && a < self.w && b < self.h && was[(b * self.w + a) as usize].is_some()
                };
                if was[(y * self.w + x) as usize].is_none() && [(-1, 0), (1, 0), (0, -1), (0, 1), (-2, 0), (2, 0)].iter().any(|(a, b)| near(*a, *b)) {
                    self.px[(y * self.w + x) as usize] = Some(c);
                }
            }
        }
    }

    pub fn draw(&self, buf: &mut Buffer, area: Rect) {
        for row in 0..area.height.min((self.h / 2) as u16) {
            for col in 0..area.width.min(self.w as u16) {
                let (top, low) = (self.get(col as i32, row as i32 * 2), self.get(col as i32, row as i32 * 2 + 1));
                let Some(cell) = buf.cell_mut((area.x + col, area.y + row)) else { continue };
                match (top, low) {
                    (None, None) => {}
                    (Some(a), Some(b)) if a == b => {
                        cell.set_char('█').set_fg(ink(a));
                    }
                    (Some(a), Some(b)) => {
                        cell.set_char('▀').set_fg(ink(a)).set_bg(ink(b));
                    }
                    (Some(a), None) => {
                        cell.set_char('▀').set_fg(ink(a));
                    }
                    (None, Some(b)) => {
                        cell.set_char('▄').set_fg(ink(b));
                    }
                }
            }
        }
    }
}

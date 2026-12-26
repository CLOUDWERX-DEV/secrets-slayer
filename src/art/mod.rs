//! Pixel art for a terminal: every character cell is two pixels, one on top of the other.

pub mod blood;
pub mod canvas;
pub mod letters;
pub mod theme;

use canvas::Canvas;
use theme::*;

/// The whole skull with a key-shaped sword through it, 27 by 51.
pub const SKULL: &str = include_str!("sprites/skull.txt");
/// Just the head, 13 by 13.
pub const MARK: &str = include_str!("sprites/mark.txt");

pub fn size(sprite: &str) -> (i32, i32) {
    (sprite.lines().map(str::len).max().unwrap_or(0) as i32, sprite.lines().count() as i32)
}

/// Draws a sprite. `glow` lights up the eyes, from 0 to 1.
pub fn sprite(c: &mut Canvas, art: &str, x: i32, y: i32, glow: f32) {
    for (dy, line) in art.lines().enumerate() {
        for (dx, ch) in line.bytes().enumerate() {
            let color = match ch {
                b'o' => (111, 95, 82),
                b'b' => (217, 204, 180),
                b'w' => (255, 246, 226),
                b's' => (160, 141, 120),
                b'k' => (20, 7, 10),
                b'e' => mix(CLOT, FRESH, glow),
                b'g' => (122, 90, 30),
                b'y' => (217, 164, 65),
                b'h' => (58, 16, 22),
                b'H' => (92, 26, 34),
                b't' => (169, 180, 189),
                b'T' => (228, 235, 239),
                b'd' => (102, 114, 124),
                b'r' => GORE,
                b'R' => FRESH,
                _ => continue,
            };
            c.set(x + dx as i32, y + dy as i32, color);
        }
    }
}

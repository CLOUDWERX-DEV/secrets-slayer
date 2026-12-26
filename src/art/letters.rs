//! Two pixel fonts: a big spiky one that only knows the name, and a small one for counters.

use super::canvas::Canvas;
use super::theme::Rgb;

const BIG: &str = include_str!("sprites/letters.txt");
const SMALL: &str = include_str!("sprites/small.txt");

pub const BIG_HEIGHT: i32 = 14;

pub fn big_width(word: &str) -> i32 {
    word.len() as i32 * 13 - 1
}

pub fn small_width(word: &str) -> i32 {
    word.len() as i32 * 6 - 1
}

/// Draws a word. `color` gets the pixel's place in the word, so letters can be shaded.
pub fn big(c: &mut Canvas, word: &str, x: i32, y: i32, color: impl Fn(i32, i32) -> Rgb) {
    let lines: Vec<&str> = BIG.lines().collect();
    for (i, ch) in word.chars().enumerate() {
        let Some(at) = lines.iter().position(|l| l.len() == 1 && l.starts_with(ch)) else { continue };
        for (dy, line) in lines[at + 1..].iter().take(BIG_HEIGHT as usize).enumerate() {
            for (dx, _) in line.bytes().enumerate().filter(|(_, b)| *b == b'#') {
                let (px, py) = (i as i32 * 13 + dx as i32, dy as i32);
                c.set(x + px, y + py, color(px, py));
            }
        }
    }
}

pub fn small(c: &mut Canvas, word: &str, x: i32, y: i32, color: impl Fn(i32, i32) -> Rgb) {
    for (i, ch) in word.chars().enumerate() {
        let Some(glyph) = SMALL.lines().find(|l| l.starts_with(ch)) else { continue };
        for (n, _) in glyph.bytes().skip(1).enumerate().filter(|(_, b)| *b == b'#') {
            let (px, py) = (i as i32 * 6 + n as i32 % 5, n as i32 / 5);
            c.set(x + px, y + py, color(px, py));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_is_whole() {
        assert!(SMALL.lines().all(|l| l.len() == 26));
        let lines: Vec<&str> = BIG.lines().collect();
        for ch in "SECRETSSLAYER".chars() {
            let at = lines.iter().position(|l| l.len() == 1 && l.starts_with(ch)).unwrap();
            assert!(lines[at + 1..].iter().take(14).all(|l| l.len() == 12), "{ch}");
        }
    }
}

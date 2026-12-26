//! Every colour there is. Nothing else in the program names one.

use ratatui::style::Color;
use std::sync::OnceLock;

pub type Rgb = (u8, u8, u8);

pub const PIT: Rgb = (10, 6, 7);
pub const CRYPT: Rgb = (19, 10, 12);
pub const SLAB: Rgb = (33, 16, 20);
pub const SCAB: Rgb = (62, 14, 20);
pub const CLOT: Rgb = (92, 15, 24);
pub const GORE: Rgb = (139, 15, 27);
pub const BLOOD: Rgb = (196, 22, 33);
pub const FRESH: Rgb = (239, 43, 45);
pub const EMBER: Rgb = (240, 138, 62);
pub const BONE: Rgb = (232, 220, 200);
pub const ASH: Rgb = (168, 148, 142);
pub const DUST: Rgb = (118, 96, 92);
pub const STEEL: Rgb = (185, 196, 205);

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t.clamp(0.0, 1.0)) as u8;
    (f(a.0, b.0), f(a.1, b.1), f(a.2, b.2))
}

#[derive(Clone, Copy, PartialEq)]
enum Depth {
    Full,
    Table,
    None,
}

fn depth() -> Depth {
    static D: OnceLock<Depth> = OnceLock::new();
    *D.get_or_init(|| {
        let var = |k: &str| std::env::var(k).unwrap_or_default();
        let term = var("TERM");
        if !var("NO_COLOR").is_empty() {
            Depth::None
        } else if ["truecolor", "24bit"].contains(&var("COLORTERM").as_str())
            || ["direct", "kitty", "ghostty", "alacritty", "wezterm", "foot"].iter().any(|t| term.contains(t))
        {
            Depth::Full
        } else {
            Depth::Table
        }
    })
}

/// Whether there's any colour at all. Without it, what's selected has to show another way.
pub fn colorless() -> bool {
    depth() == Depth::None
}

pub fn ink(c: Rgb) -> Color {
    match depth() {
        Depth::Full => Color::Rgb(c.0, c.1, c.2),
        Depth::Table => Color::Indexed(nearest(c)),
        Depth::None => Color::Reset,
    }
}

/// The closest of the 256 colours: the cube, or the greys for the near blacks.
fn nearest(c: Rgb) -> u8 {
    const STEPS: [i32; 6] = [0, 95, 135, 175, 215, 255];
    let near = |v: u8| (0..6).min_by_key(|i| (STEPS[*i] - v as i32).abs()).unwrap_or(0);
    let far = |a: [i32; 3]| (a[0] - c.0 as i32).pow(2) + (a[1] - c.1 as i32).pow(2) + (a[2] - c.2 as i32).pow(2);
    let (r, g, b) = (near(c.0), near(c.1), near(c.2));
    let grey = ((c.0 as i32 + c.1 as i32 + c.2 as i32) / 3 - 8).clamp(0, 230) / 10;
    let level = 8 + grey * 10;
    if far([level; 3]) < far([STEPS[r], STEPS[g], STEPS[b]]) { 232 + grey as u8 } else { (16 + 36 * r + 6 * g + b) as u8 }
}

#[cfg(test)]
mod tests {
    #[test]
    fn falls_back_to_the_nearest_of_256() {
        assert_eq!(super::nearest((255, 0, 0)), 196);
        assert_eq!(super::nearest((10, 8, 9)), 232);
    }
}

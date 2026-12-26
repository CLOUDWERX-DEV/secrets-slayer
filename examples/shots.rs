//! Draws the real screens, with the demo's made-up secrets, into SVG files for the README.
//!
//!     cargo run --release --example shots -- FOLDER [WIDTH HEIGHT]

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};
use slayer::config::Config;
use slayer::demo;
use slayer::tui::draw::{Hits, draw};
use slayer::tui::handle;
use slayer::tui::state::State;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

const W: usize = 9;
const H: usize = 18;

struct Stage {
    s: State,
    hits: Hits,
    area: Rect,
    out: PathBuf,
    film: usize,
}

fn hex(c: Color, other: &str) -> String {
    if let Color::Rgb(r, g, b) = c { format!("#{r:02x}{g:02x}{b:02x}") } else { other.into() }
}

fn svg(b: &Buffer) -> String {
    let (w, h) = (b.area.width as usize * W, b.area.height as usize * H);
    let mut o = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" shape-rendering=\"crispEdges\"><rect width=\"100%\" height=\"100%\" fill=\"#0a0607\"/>"
    );
    let mut words = String::new();
    for y in 0..b.area.height {
        for x in 0..b.area.width {
            let c = &b[(x, y)];
            let (px, py) = (x as usize * W, y as usize * H);
            let (fg, bg) = (hex(c.fg, "#e8dcc8"), hex(c.bg, "#0a0607"));
            let mut bar = |x: usize, y: usize, w: usize, h: usize, c: &str, a: f32| {
                let _ = write!(o, "<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" fill=\"{c}\" fill-opacity=\"{a}\"/>");
            };
            bar(px, py, W, H, &bg, 1.0);
            match c.symbol() {
                " " => {}
                "█" => bar(px, py, W, H, &fg, 1.0),
                "▀" => bar(px, py, W, H / 2, &fg, 1.0),
                "▄" => bar(px, py + H / 2, W, H / 2, &fg, 1.0),
                "▌" => bar(px, py, W / 2, H, &fg, 1.0),
                "■" => bar(px, py + 5, 8, 8, &fg, 1.0),
                "▮" => bar(px + 1, py + 4, 6, 10, &fg, 1.0),
                "▯" => bar(px + 1, py + 4, 6, 10, &fg, 0.28),
                s @ ("░" | "▒" | "▓") => {
                    let n = if s == "░" {
                        4
                    } else if s == "▒" {
                        2
                    } else {
                        1
                    };
                    for i in 0..W / 3 * H / 3 {
                        let (dx, dy) = (i % 3, i / 3);
                        if n == 1 && (dx + dy) % 4 != 3 || n == 2 && (dx + dy) % 2 == 0 || n == 4 && dy % 2 == 0 && (dx + dy / 2) % 2 == 0 {
                            bar(px + dx * 3, py + dy * 3, 3, 3, &fg, 1.0);
                        }
                    }
                }
                s => {
                    let bold = if c.modifier.contains(Modifier::BOLD) { " font-weight=\"700\"" } else { "" };
                    let s = s.replace('&', "&amp;").replace('<', "&lt;");
                    let _ = write!(words, "<text x=\"{px}\" y=\"{}\" fill=\"{fg}\"{bold}>{s}</text>", py + 14);
                }
            }
        }
    }
    let _ = write!(o, "<g font-family=\"JetBrains Mono, JetBrainsMono Nerd Font, DejaVu Sans Mono, monospace\" font-size=\"15\">{words}</g></svg>");
    o
}

impl Stage {
    fn frame(&mut self, dt: f32) -> Buffer {
        let mut b = Buffer::empty(self.area);
        self.s.blood.step(dt, self.area.height as f32 * 2.0);
        draw(&mut b, self.area, &mut self.s, &mut self.hits);
        b
    }
    fn shot(&mut self, name: &str) {
        let b = self.frame(0.03);
        std::fs::write(self.out.join(format!("{name}.svg")), svg(&b)).unwrap();
    }
    /// Plays for a while. With a name, every frame is kept.
    fn play(&mut self, seconds: f32, name: Option<&str>) {
        for _ in 0..(seconds * 20.0) as usize {
            self.s.listen();
            let b = self.frame(0.05);
            if let Some(n) = name {
                std::fs::write(self.out.join(format!("{n}-{:04}.svg", self.film)), svg(&b)).unwrap();
                self.film += 1;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    fn keys(&mut self, keys: &str) {
        for c in keys.chars() {
            let code = match c {
                '\n' => KeyCode::Enter,
                '\t' => KeyCode::Tab,
                '\u{1b}' => KeyCode::Esc,
                c => KeyCode::Char(c),
            };
            handle(&mut self.s, &mut self.hits, Event::Key(KeyEvent::new(code, KeyModifiers::NONE)));
            self.frame(0.0);
        }
    }
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = Path::new(args.first().map(String::as_str).unwrap_or("shots")).to_path_buf();
    let n = |i: usize, d| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(d);
    let film = args.iter().any(|a| a == "film");
    std::fs::create_dir_all(&out)?;
    let home = tempfile::tempdir()?;
    demo::build(home.path())?;
    let s = State::new(Config::demo(home.path()))?;
    let mut t = Stage { s, hits: Hits::default(), area: Rect::new(0, 0, n(1, 140), n(2, 42)), out, film: 0 };
    let f = |name| film.then_some(name);
    t.play(2.4, f("film"));
    t.shot("splash");
    t.keys("\u{1b}");
    t.play(1.6, f("film"));
    t.shot("main");
    t.keys("v");
    t.shot("look");
    t.keys("\u{1b}h");
    "hunter-of-secrets".chars().for_each(|c| t.keys(&c.to_string()));
    t.shot("hunt");
    t.keys("\u{1b}?");
    t.shot("help");
    t.keys("\u{1b},");
    t.shot("settings");
    t.keys("\u{1b}jjj\t");
    t.play(0.6, f("film"));
    t.shot("places");
    t.keys("s");
    t.play(0.9, f("film"));
    t.shot("confirm");
    t.keys("c\n");
    t.play(0.25, f("film"));
    t.shot("slaying");
    t.play(2.2, f("film"));
    t.shot("result");
    t.keys("\u{1b}");
    t.play(0.8, f("film"));
    t.shot("clean");
    Ok(())
}

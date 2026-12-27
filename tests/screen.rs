//! Drives the full-screen version without a terminal: many sizes, every key, and a whole kill from start to end.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;
use slayer::art::blood::Blood;
use slayer::config::Config;
use slayer::demo;
use slayer::tui::draw::{Hits, draw};
use slayer::tui::handle;
use slayer::tui::state::{Overlay, State};
use std::time::{Duration, Instant};

struct Screen {
    s: State,
    hits: Hits,
    area: Rect,
    home: tempfile::TempDir,
}

impl Screen {
    fn new(w: u16, h: u16) -> Screen {
        let home = tempfile::tempdir().unwrap();
        demo::build(home.path()).unwrap();
        let mut cfg = Config::demo(home.path());
        cfg.motion = false;
        // Drops land anywhere, also on the words a test looks for.
        cfg.gore = 0;
        let mut x = Screen { s: State::new(cfg).unwrap(), hits: Hits::default(), area: Rect::new(0, 0, w, h), home };
        x.wait();
        x.key(KeyCode::Esc);
        x
    }
    fn wait(&mut self) {
        let began = Instant::now();
        while self.s.job.is_some() && began.elapsed() < Duration::from_secs(20) {
            self.s.listen();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(self.s.job.is_none(), "it never finished");
    }
    fn draw(&mut self) -> String {
        let mut b = Buffer::empty(self.area);
        self.s.blood.step(0.05, self.area.height as f32 * 2.0);
        draw(&mut b, self.area, &mut self.s, &mut self.hits);
        (0..self.area.height).map(|y| (0..self.area.width).map(|x| b[(x, y)].symbol()).collect::<String>() + "\n").collect()
    }
    fn key(&mut self, k: KeyCode) -> String {
        handle(&mut self.s, &mut self.hits, Event::Key(KeyEvent::new(k, KeyModifiers::NONE)));
        self.draw()
    }
    fn click(&mut self, what: &str) -> String {
        let text = self.draw();
        let (y, line) = text.lines().enumerate().find(|(_, l)| l.contains(what)).unwrap_or_else(|| panic!("no {what:?} on screen:\n{text}"));
        let column = line[..line.find(what).unwrap()].chars().count() as u16;
        let kind = MouseEventKind::Down(MouseButton::Left);
        handle(&mut self.s, &mut self.hits, Event::Mouse(MouseEvent { kind, column, row: y as u16, modifiers: KeyModifiers::NONE }));
        self.draw()
    }
}

#[test]
fn a_whole_kill_with_the_mouse() {
    let mut x = Screen::new(140, 42);
    let first = x.draw();
    assert!(first.contains("9 of 9 marked") && first.contains("SLAY 27 copies"), "{first}");
    let asked = x.click("SLAY 27");
    assert!(asked.contains("Slay 24 copies of 9 secrets?"), "{asked}");
    assert!(x.click("Also the 3 cursed").contains("Slay 27 copies of 9 secrets?"));
    x.click("SLAY THEM");
    x.wait();
    x.wait();
    let end = x.draw();
    assert!(end.contains("they're gone") && end.contains("https://github.com/settings/tokens"), "{end}");
    x.click("done");
    assert!(x.draw().contains("No secrets in your logs"));
    assert_eq!(x.s.cfg.body_count, 27);
}

#[test]
fn no_secret_is_ever_on_screen_unless_uncovered() {
    let mut x = Screen::new(140, 42);
    let f = demo::fakes();
    for _ in 0..9 {
        let all = x.draw() + &x.key(KeyCode::Char('v'));
        for v in [&f.github, &f.openai, &f.anthropic, &f.aws, &f.stripe, &f.database, &f.router] {
            assert!(!all.contains(v.as_str()));
        }
        x.key(KeyCode::Esc);
        x.key(KeyCode::Down);
    }
    x.key(KeyCode::Home);
    x.key(KeyCode::Char('v'));
    let bare: String = x.key(KeyCode::Char('x'));
    assert!(bare.contains(&f.anthropic[..40]));
}

#[test]
fn apps_and_spared_places_are_left_alone() {
    let mut x = Screen::new(140, 42);
    let text = x.click("Codex");
    assert!(text.contains("SLAY 21 copies"), "{text}");
    // Spare one of the places of the first one.
    x.key(KeyCode::Tab);
    x.click("KILL LIST");
    x.key(KeyCode::Home);
    x.key(KeyCode::Tab);
    let spared = x.key(KeyCode::Char(' '));
    assert!(spared.contains("SLAY 20 copies"), "{spared}");
    x.key(KeyCode::Char('s'));
    x.key(KeyCode::Char('c'));
    x.key(KeyCode::Enter);
    x.wait();
    x.wait();
    assert!(matches!(&x.s.overlay, Some(Overlay::Result { outcome, .. }) if outcome.total() == 20 && outcome.survivors == 0));
    let codex = x.home.path().join(".codex/sessions/2026/12/01/rollout-2026-12-01T10-00-00-demo.jsonl");
    assert!(std::fs::read_to_string(codex).unwrap().contains(&demo::fakes().openai));
}

#[test]
fn hunting_finds_every_spelling() {
    let mut x = Screen::new(100, 30);
    x.key(KeyCode::Char('h'));
    for c in demo::fakes().nas.chars() {
        let text = x.key(KeyCode::Char(c));
        assert!(!text.contains(&demo::fakes().nas));
    }
    x.key(KeyCode::Enter);
    x.wait();
    assert!(x.draw().contains("1 of 1 marked"));
}

#[test]
fn any_size_and_any_key_is_fine() {
    let keys = ['j', 'k', ' ', 'a', 'v', 'x', 's', 'c', 'l', '\t', 'h', '/', ',', '?', 'i', 'c', '1', '2', 'g', 'G', '\u{1b}', '\u{1b}'];
    let mut roll = 7u32;
    for (w, h) in [(1, 1), (20, 5), (44, 12), (50, 16), (62, 20), (80, 24), (84, 28), (100, 30), (132, 40), (300, 90)] {
        let mut x = Screen::new(w, h);
        x.s.cfg.gore = 3;
        x.s.blood = Blood::new(3, 7);
        for _ in 0..150 {
            roll = roll.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let c = keys[(roll >> 16) as usize % keys.len()];
            x.key(if c == '\t' {
                KeyCode::Tab
            } else if c == '\u{1b}' {
                KeyCode::Esc
            } else {
                KeyCode::Char(c)
            });
            x.s.listen();
        }
        x.area = Rect::new(0, 0, h, w);
        x.draw();
    }
}

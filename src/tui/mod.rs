//! The full-screen version.

pub mod act;
pub mod draw;
pub mod state;

use crate::config::Config;
use crate::open::{Editor, detached};
use anyhow::Result;
use draw::Hits;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, DisableFocusChange, DisableMouseCapture, EnableBracketedPaste, EnableFocusChange, EnableMouseCapture, Event,
    KeyEventKind, MouseButton, MouseEventKind,
};
use ratatui::crossterm::execute;
use state::{Act, Overlay, Pane, State};
use std::io::stdout;
use std::time::{Duration, Instant};

fn enter() -> Result<DefaultTerminal> {
    let t = ratatui::try_init()?;
    execute!(stdout(), EnableMouseCapture, EnableBracketedPaste, EnableFocusChange)?;
    Ok(t)
}

fn leave() {
    let _ = execute!(stdout(), DisableMouseCapture, DisableBracketedPaste, DisableFocusChange);
    ratatui::restore();
}

pub fn run(cfg: Config) -> Result<()> {
    let mut s = State::new(cfg)?;
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        let _ = execute!(stdout(), DisableMouseCapture, DisableBracketedPaste, DisableFocusChange);
        hook(p);
    }));
    let mut term = enter()?;
    let done = turn(&mut term, &mut s);
    leave();
    done
}

/// How long to wait for a key before drawing again.
fn pace(s: &State, awake: bool) -> Duration {
    let ms = match () {
        _ if s.cfg.motion && awake && (s.splash.is_some() || s.blood.busy() || !s.dying.is_empty()) => 33,
        _ if s.job.is_some() || s.splash.is_some() => 80,
        _ if s.cfg.motion && awake && s.cfg.gore > 0 => 90,
        _ => 1000,
    };
    Duration::from_millis(ms)
}

fn turn(term: &mut DefaultTerminal, s: &mut State) -> Result<()> {
    let mut hits = Hits::default();
    let mut awake = true;
    let mut last = Instant::now();
    while !s.quit {
        s.listen();
        tidy(s);
        let dt = last.elapsed().as_secs_f32().min(0.1);
        last = Instant::now();
        term.draw(|f| {
            let area = f.area();
            if s.cfg.motion {
                s.blood.step(dt, area.height as f32 * 2.0);
            }
            draw::draw(f.buffer_mut(), area, s, &mut hits);
        })?;
        if !event::poll(pace(s, awake))? {
            continue;
        }
        loop {
            match event::read()? {
                Event::FocusLost => awake = false,
                Event::FocusGained => awake = true,
                e => {
                    if let Some(editor) = handle(s, &mut hits, e) {
                        launch(term, s, editor)?;
                    }
                }
            }
            if s.quit || !event::poll(Duration::ZERO)? {
                break;
            }
        }
    }
    Ok(())
}

/// Lets old things go: the splash, messages, and rows that finished dying.
fn tidy(s: &mut State) {
    if s.toast.as_ref().is_some_and(|t| t.1.elapsed() > Duration::from_secs(6)) {
        s.toast = None;
    }
    if s.splash.is_some_and(|t| s.job.is_none() && (!s.cfg.motion || t.elapsed() > Duration::from_millis(2600))) {
        s.splash = None;
        s.swing();
    }
}

/// One event from the terminal.
pub fn handle(s: &mut State, hits: &mut Hits, e: Event) -> Option<Editor> {
    match e {
        Event::Key(k) if k.kind != KeyEventKind::Release => {
            if s.splash.is_none() && act::typed(s, k) {
                return None;
            }
            let what = act::key(s, k).or(s.splash.map(|_| Act::Close))?;
            act::act(s, what)
        }
        Event::Paste(text) => {
            act::pasted(s, text);
            None
        }
        Event::Mouse(m) => {
            hits.pointer = Some((m.column, m.row));
            match m.kind {
                MouseEventKind::Down(MouseButton::Left) => {
                    if s.splash.is_some() {
                        return act::act(s, Act::Close);
                    }
                    let what = hits.at(m.column, m.row).or(hits.pane(m.column, m.row).map(Act::Go))?;
                    // A second click on the row you're on opens it.
                    let again = match what {
                        Act::PickKill(i) => s.pane == Pane::Kills && s.kill == i,
                        Act::PickPlace(i) => s.pane == Pane::Places && s.place == i,
                        _ => false,
                    };
                    act::act(s, if again { Act::Enter } else { what })
                }
                MouseEventKind::Down(MouseButton::Right) => {
                    let what = hits.at(m.column, m.row)?;
                    if matches!(what, Act::PickKill(_) | Act::PickPlace(_)) {
                        act::act(s, what);
                        return act::act(s, Act::Mark);
                    }
                    None
                }
                MouseEventKind::ScrollDown | MouseEventKind::ScrollUp => {
                    let by = if m.kind == MouseEventKind::ScrollDown { 1 } else { -1 };
                    if s.overlay.is_none()
                        && let Some(p) = hits.pane(m.column, m.row)
                    {
                        s.pane = p;
                    }
                    if !matches!(s.overlay, Some(Overlay::Settings(_))) {
                        act::act(s, Act::Scroll(by));
                    }
                    None
                }
                _ => None,
            }
        }
        _ => None,
    }
}

fn launch(term: &mut DefaultTerminal, s: &mut State, mut e: Editor) -> Result<()> {
    if !e.in_terminal {
        if let Err(e) = detached(&mut e.command) {
            s.say(format!("{e:#}"));
        }
        return Ok(());
    }
    leave();
    let ran = e.command.status();
    *term = enter()?;
    term.clear()?;
    if let Err(err) = ran {
        s.say(format!("Couldn't start {}: {err}", e.command.get_program().to_string_lossy()));
    }
    Ok(())
}

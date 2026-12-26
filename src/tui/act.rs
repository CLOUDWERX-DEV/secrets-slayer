//! Turns keys and clicks into what they mean, and does it.

use super::state::{Act, Overlay, Pane, State};
use crate::apps::Kind;
use crate::config;
use crate::open::{self, Editor};
use crate::rules::Confidence;
use crate::scan::At;
use crate::secret::Secret;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::path::PathBuf;
use std::time::Instant;
use zeroize::Zeroize;

/// What a key means here. Typing is handled before this.
pub fn key(s: &State, k: KeyEvent) -> Option<Act> {
    use KeyCode::*;
    if k.modifiers.contains(KeyModifiers::CONTROL) {
        return match k.code {
            Char('c') => Some(Act::Quit),
            Char('d') => Some(Act::Move(10)),
            Char('u') => Some(Act::Move(-10)),
            _ => None,
        };
    }
    if let Some(o) = &s.overlay {
        return match (o, k.code) {
            (_, Esc | Char('q')) => Some(Act::Close),
            (Overlay::Confirm { .. }, Enter | Char('y')) => Some(Act::Strike),
            (Overlay::Confirm { .. }, Char('c')) => Some(Act::Cursed),
            (Overlay::Confirm { .. }, Char('l')) => Some(Act::Live),
            (Overlay::Confirm { .. }, Char('n')) => Some(Act::Close),
            (Overlay::Look { .. }, Char('x')) => Some(Act::Reveal),
            (Overlay::Look { .. }, Char('v')) => Some(Act::Close),
            (Overlay::Settings(_), Left | Char('h')) => Some(Act::Gore(-1)),
            (Overlay::Settings(_), Right | Char('l') | Enter | Char(' ')) => Some(Act::Enter),
            (Overlay::Help, Char('?')) | (Overlay::Help | Overlay::Result { .. } | Overlay::Look { .. }, Enter) => Some(Act::Close),
            (_, Up | Char('k')) => Some(Act::Move(-1)),
            (_, Down | Char('j')) => Some(Act::Move(1)),
            (_, PageUp) => Some(Act::Move(-10)),
            (_, PageDown) => Some(Act::Move(10)),
            _ => None,
        };
    }
    Some(match k.code {
        Char('q') => Act::Quit,
        Esc => Act::Close,
        Up | Char('k') => Act::Move(-1),
        Down | Char('j') => Act::Move(1),
        PageUp => Act::Move(-10),
        PageDown => Act::Move(10),
        Home | Char('g') => Act::Edge(false),
        End | Char('G') => Act::Edge(true),
        Tab => Act::NextPane(1),
        BackTab => Act::NextPane(-1),
        Right if s.pane != Pane::Places => Act::NextPane(1),
        Left if s.pane != Pane::Apps => Act::NextPane(-1),
        Enter => Act::Enter,
        Char(' ') => Act::Mark,
        Char('a') => Act::MarkAll,
        Char('s') => Act::Slay,
        Char('r') => Act::Rescan,
        Char('h') => Act::Hunt,
        Char('/') => Act::Filter,
        Char('c') => Act::Least,
        Char('v') => Act::Look,
        Char('e') => Act::Edit,
        Char('f') => Act::Folder,
        Char('o') => Act::RevokeThis,
        Char('i') => Act::Ignore,
        Char(',') => Act::Settings,
        Char('?') | F(1) => Act::Help,
        Char(n @ '1'..='9') => Act::PickApp(n as usize - '1' as usize),
        _ => return None,
    })
}

/// Text for the filter or the hunt. Returns whether the key was used up.
pub fn typed(s: &mut State, k: KeyEvent) -> bool {
    let plain = !k.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
    if let Some(Overlay::Hunt(text)) = &mut s.overlay {
        match k.code {
            KeyCode::Char('u') if k.modifiers.contains(KeyModifiers::CONTROL) => text.zeroize(),
            KeyCode::Char(c) if plain => text.push(c),
            KeyCode::Backspace => {
                text.pop();
            }
            KeyCode::Enter => hunt(s),
            _ => return false,
        }
        return true;
    }
    if s.typing && s.overlay.is_none() {
        match k.code {
            KeyCode::Char(c) if plain => s.filter.push(c),
            KeyCode::Backspace => {
                s.filter.pop();
            }
            KeyCode::Enter => s.typing = false,
            KeyCode::Esc => {
                s.typing = false;
                s.filter.clear();
            }
            _ => return false,
        }
        (s.kill, s.place) = (0, 0);
        return true;
    }
    false
}

/// Text pasted into the terminal.
pub fn pasted(s: &mut State, mut text: String) {
    if let Some(Overlay::Hunt(field)) = &mut s.overlay {
        field.push_str(text.trim_end_matches(['\r', '\n']));
    } else if s.typing {
        s.filter.push_str(text.lines().next().unwrap_or_default());
    }
    text.zeroize();
}

fn hunt(s: &mut State) {
    let Some(Overlay::Hunt(text)) = &mut s.overlay else { return };
    if text.len() < 6 {
        return s.say("That's too short. It would hit ordinary words too.");
    }
    let prey = Secret::new(text.as_bytes());
    text.zeroize();
    s.overlay = None;
    s.scan(Some(prey));
}

fn step(at: usize, by: i32, len: usize) -> usize {
    (at as i64 + by as i64).clamp(0, len.saturating_sub(1) as i64) as usize
}

fn save(s: &mut State) {
    if let Err(e) = s.cfg.save() {
        s.say(format!("Couldn't save that: {e:#}"));
    }
}

/// Does it. Gives back an editor when one has to be started.
pub fn act(s: &mut State, a: Act) -> Option<Editor> {
    if s.splash.take().is_some() {
        s.swing();
        if a != Act::Quit {
            return None;
        }
    }
    match a {
        Act::Quit if matches!(s.job, Some(super::state::Job::Slay { .. })) => s.say("Let it finish, it's in the middle of a kill."),
        Act::Quit => s.quit = true,
        Act::Close => {
            if let Some(Overlay::Hunt(text)) = &mut s.overlay {
                text.zeroize();
            }
            if s.overlay.take().is_none() {
                s.filter.clear();
                s.toast = None;
            }
        }
        Act::Go(p) => s.pane = p,
        Act::NextPane(by) => {
            let all = [Pane::Apps, Pane::Kills, Pane::Places];
            let at = all.iter().position(|p| *p == s.pane).unwrap_or(1) as i32;
            s.pane = all[(at + by).rem_euclid(3) as usize];
        }
        Act::Move(by) | Act::Scroll(by) => shift(s, by),
        Act::Edge(end) => shift(s, if end { i32::MAX } else { i32::MIN }),
        Act::PickApp(i) => {
            s.app = i.min(s.apps.len().saturating_sub(1));
            toggle_app(s, i);
        }
        Act::PickKill(i) => {
            (s.pane, s.kill, s.place) = (Pane::Kills, i, 0);
        }
        Act::PickPlace(i) => (s.pane, s.place) = (Pane::Places, i),
        Act::Mark => mark(s),
        Act::MarkAll => {
            let list = s.list();
            if list.iter().all(|i| s.marked.contains(i)) {
                list.iter().for_each(|i| {
                    s.marked.remove(i);
                });
            } else {
                s.marked.extend(list);
            }
        }
        Act::Enter => match (&s.overlay, s.pane) {
            (Some(Overlay::Settings(row)), _) => return setting(s, *row, 1),
            (None, Pane::Kills) => s.pane = Pane::Places,
            (None, Pane::Places) => s.look(),
            (None, Pane::Apps) => toggle_app(s, s.app),
            _ => {}
        },
        Act::Least => {
            s.least = match s.least {
                Confidence::Likely => Confidence::Maybe,
                Confidence::Maybe => Confidence::Sure,
                Confidence::Sure => Confidence::Likely,
            };
            (s.kill, s.place) = (0, 0);
        }
        Act::Filter => s.typing = true,
        Act::Rescan => s.scan(None),
        Act::Hunt => s.overlay = Some(Overlay::Hunt(String::with_capacity(256))),
        Act::Slay => s.ask(),
        Act::Strike => s.strike(),
        Act::Cursed => {
            if let Some(Overlay::Confirm { cursed, .. }) = &mut s.overlay {
                *cursed = !*cursed;
            }
        }
        Act::Live => {
            if let Some(Overlay::Confirm { live, .. }) = &mut s.overlay {
                *live = !*live;
            }
        }
        Act::Look => s.look(),
        Act::Reveal => {
            if let Some(Overlay::Look { revealed, .. }) = &mut s.overlay {
                *revealed = !*revealed;
            }
        }
        Act::Edit => return edit(s),
        Act::Folder => {
            if let Some(path) = path(s)
                && let Err(e) = open::folder(&path)
            {
                s.say(format!("{e:#}"));
            }
        }
        Act::RevokeThis => {
            let url = s.current().map(|i| s.report.findings[i].revoke).unwrap_or_default();
            if url.is_empty() {
                s.say("No page for this one. Change it wherever you use it.");
            } else if let Err(e) = open::page(url) {
                s.say(format!("{e:#}"));
            }
        }
        Act::Revoke(i) => {
            if let Some(Overlay::Result { revoke, .. }) = &s.overlay
                && let Some((_, url)) = revoke.get(i)
                && let Err(e) = open::page(url)
            {
                s.say(format!("{e:#}"));
            }
        }
        Act::Ignore => ignore(s),
        Act::Settings => s.overlay = Some(Overlay::Settings(0)),
        Act::Help => {
            s.scroll = 0;
            s.overlay = Some(Overlay::Help);
        }
        Act::Gore(by) => {
            let row = if let Some(Overlay::Settings(r)) = &s.overlay { *r } else { 0 };
            return setting(s, row, by);
        }
        Act::Motion => return setting(s, 1, 1),
        Act::Forgive => return setting(s, 2, 1),
        Act::EditConfig => return setting(s, 3, 1),
    }
    None
}

fn shift(s: &mut State, by: i32) {
    if let Some(Overlay::Settings(row)) = &mut s.overlay {
        *row = step(*row, by, 4);
        return;
    }
    if s.overlay.is_some() {
        s.scroll = (s.scroll as i64 + by as i64).clamp(0, 5000) as usize;
        return;
    }
    match s.pane {
        Pane::Apps => s.app = step(s.app, by, s.apps.len()),
        Pane::Kills => (s.kill, s.place) = (step(s.kill, by, s.list().len()), 0),
        Pane::Places => s.place = step(s.place, by, s.current().map(|f| s.places(f).len()).unwrap_or(0)),
    }
}

fn toggle_app(s: &mut State, i: usize) {
    let Some(a) = s.apps.get(i) else { return };
    if !a.installed {
        let name = a.name.clone();
        return s.say(format!("{name} has no logs on this computer."));
    }
    let (id, on) = (a.id.clone(), !a.on);
    s.apps[i].on = on;
    s.cfg.switch(&id, on);
    save(s);
    (s.kill, s.place) = (0, 0);
    if on && !s.scanned.contains(&i) {
        s.scan(None);
    }
}

fn mark(s: &mut State) {
    match s.pane {
        Pane::Apps => toggle_app(s, s.app),
        Pane::Kills => {
            if let Some(i) = s.current() {
                if !s.marked.remove(&i) {
                    s.marked.insert(i);
                }
                shift(s, 1);
            }
        }
        Pane::Places => {
            if let Some(h) = s.here() {
                if !s.spared.remove(&h) {
                    s.spared.insert(h);
                }
                shift(s, 1);
            }
        }
    }
}

fn path(s: &State) -> Option<PathBuf> {
    let (f, p) = s.here()?;
    Some(s.report.sources[s.report.findings[f].places[p].source].path.clone())
}

fn edit(s: &mut State) -> Option<Editor> {
    let (f, p) = s.here()?;
    let place = &s.report.findings[f].places[p];
    let source = &s.report.sources[place.source];
    if source.kind != Kind::Text || place.at == At::Ghost {
        // An editor can't do anything with a database.
        s.look();
        return None;
    }
    Some(open::editor(&s.cfg.editor, &source.path, place.line))
}

fn ignore(s: &mut State) {
    let Some(i) = s.current() else { return };
    s.cfg.ignore(&s.report.findings[i].secret.clone());
    save(s);
    let mut report = crate::scan::Report {
        sources: s.report.sources.clone(),
        findings: s.report.findings.clone(),
        trouble: vec![],
        bytes: s.report.bytes,
        took: s.report.took,
    };
    report.findings.remove(i);
    s.marked = s.marked.iter().filter(|m| **m != i).map(|m| if *m > i { m - 1 } else { *m }).collect();
    s.spared = s.spared.iter().filter(|m| m.0 != i).map(|m| (if m.0 > i { m.0 - 1 } else { m.0 }, m.1)).collect();
    s.report = report.into();
    s.ignored += 1;
    s.kill = step(s.kill, 0, s.list().len());
    s.place = 0;
    s.say("Not a secret, then. It won't come up again.");
}

fn setting(s: &mut State, row: usize, by: i32) -> Option<Editor> {
    match row {
        0 => {
            s.cfg.gore = (s.cfg.gore as i32 + by).rem_euclid(4) as u8;
            s.blood = crate::art::blood::Blood::new(s.cfg.gore, Instant::now().elapsed().as_nanos() as u64 + 99);
        }
        1 => s.cfg.motion = !s.cfg.motion,
        2 => {
            s.cfg.ignored.clear();
            s.say("Forgotten. Rescan to see them again.");
        }
        _ => {
            save(s);
            if s.cfg.home.is_some() {
                s.say("This is a demo, it doesn't touch your settings.");
                return None;
            }
            return config::path().ok().map(|p| open::editor(&s.cfg.editor, &p, 1));
        }
    }
    save(s);
    None
}

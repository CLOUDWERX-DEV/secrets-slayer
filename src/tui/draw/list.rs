//! The kill list.

use super::{Pen, fit, on, row, window};
use crate::art::canvas::Canvas;
use crate::art::theme::*;
use crate::art::{self, letters};
use crate::commands::plural;
use crate::tui::draw::panels::sure;
use crate::tui::state::{Act, Job, Pane, State};
use ratatui::layout::Rect;
use ratatui::style::Modifier;

pub fn draw(p: &mut Pen, r: Rect, s: &mut State) {
    p.fill(r, CRYPT);
    p.hits.panes.push((r, Pane::Kills));
    let list = s.list();
    let marked = list.iter().filter(|i| s.marked.contains(i)).count();
    let note = if list.is_empty() { String::new() } else { format!("{marked} of {} marked", list.len()) };
    p.title(r, if s.hunting { "THE HUNTED" } else { "KILL LIST" }, &note, s.pane == Pane::Kills);
    let r = Rect { y: r.y + 1, height: r.height - 1, ..r };
    if list.is_empty() {
        return empty(p, r, s);
    }
    let h = r.height as usize;
    s.kill = s.kill.min(list.len() - 1);
    let top = window(s.kill, list.len(), h);
    let w = r.width - (list.len() > h) as u16;
    let wide = w >= 74;
    for (y, i) in list.iter().enumerate().skip(top).take(h) {
        let line = Rect { width: w, ..row(r, (y - top) as u16) };
        let f = &s.report.findings[*i];
        let (here, on_mark) = (s.kill == y, s.marked.contains(i));
        let bg = match () {
            _ if here && s.pane == Pane::Kills => SCAB,
            _ if here || p.hot(line) => SLAB,
            _ => CRYPT,
        };
        p.fill(line, bg);
        p.hit(line, Act::PickKill(y));
        p.text(line.x, line.y, line.right(), if here { "▌" } else { " " }, on(FRESH, bg));
        p.text(
            line.x + 1,
            line.y,
            line.right(),
            if on_mark { "†" } else { "·" },
            on(if on_mark { FRESH } else { DUST }, bg).add_modifier(Modifier::BOLD),
        );
        let (glyph, color) = sure(f.confidence);
        p.text(line.x + 3, line.y, line.right(), glyph, on(color, bg));
        let places = s.places(*i);
        let count = plural(places.len(), "copy", "copies");
        let ends = if wide { line.right() - 24 } else { line.right() - 1 };
        p.right(Rect { width: ends - line.x, ..line }, line.y, &count, on(if on_mark { BONE } else { ASH }, bg));
        let room = (ends - line.x) as usize - 8 - 12;
        let name_w = if room > 44 { 28 } else { (room * 3 / 5).max(12) };
        let dead = s.dying.iter().find(|d| d.0 == *i).map(|d| d.1.elapsed().as_secs_f32());
        let name = fit(f.name, name_w - 1, false);
        let value = fit(&f.preview(), room.saturating_sub(name_w), false);
        let style = on(if on_mark { BONE } else { ASH }, bg);
        if let Some(t) = dead {
            let cut = (t * 60.0) as usize;
            let bleed =
                |text: &str, from: usize| text.chars().enumerate().map(|(n, c)| if n + from < cut && c != ' ' { 'X' } else { c }).collect::<String>();
            let red = on(mix(BONE, FRESH, t * 3.0), mix(BLOOD, bg, t * 1.5)).add_modifier(Modifier::BOLD);
            p.text(line.x + 7, line.y, line.right(), &bleed(&format!("{name:<w$}", w = name_w), 0), red);
            p.text(line.x + 7 + name_w as u16, line.y, line.right(), &bleed(&value, name_w), red);
            if s.cfg.motion && s.burst.insert(*i) {
                s.blood.splatter(line.x + 10 + name_w as u16, line.y, 1.0);
            }
            continue;
        }
        p.text(line.x + 7, line.y, ends, &name, style.add_modifier(if on_mark { Modifier::BOLD } else { Modifier::empty() }));
        p.text(line.x + 7 + name_w as u16, line.y, ends, &value, on(if on_mark { EMBER } else { DUST }, bg));
        if wide {
            let mut who: Vec<&str> = places.iter().map(|x| s.apps[s.report.sources[f.places[*x].source].app].id.as_str()).collect();
            who.sort_unstable();
            who.dedup();
            p.text(line.right() - 22, line.y, line.right(), &fit(&who.join(" "), 21, false), on(DUST, bg));
        }
    }
    p.scrollbar(r, top, list.len());
}

fn empty(p: &mut Pen, r: Rect, s: &State) {
    let scanning = matches!(s.job, Some(Job::Scan { .. }));
    let (big, lines) = match () {
        _ if scanning => ("", vec!["Going through your logs..."]),
        _ if !s.apps.iter().any(|a| a.installed) => {
            ("", vec!["None of the apps it knows has logs here.", "You can add your own folders in the settings file."])
        }
        _ if !s.apps.iter().any(|a| a.on) => ("", vec!["Every app is switched off.", "Press 1 to 9 to switch one on."]),
        _ if !s.filter.is_empty() => ("", vec!["Nothing matches that. Esc clears it."]),
        _ if s.hunting => ("CLEAN", vec!["No trace of it in any log.", "R goes back to the full list."]),
        _ => ("CLEAN", vec!["No secrets in your logs. Nice.", "Press c to see the ones it isn't sure about,", "or h to hunt for one you know."]),
    };
    let (mw, mh) = art::size(art::MARK);
    let art_rows = (mh as u16).div_ceil(2);
    let roomy = r.height >= art_rows + lines.len() as u16 + 5;
    let mut y = r.y + 1 + if roomy { (r.height - art_rows - lines.len() as u16 - 5) / 2 } else { 0 };
    if roomy {
        let spot = Rect { y, height: art_rows + 4, ..r };
        let mut c = Canvas::over(spot);
        let glow = if scanning { (s.started.elapsed().as_secs_f32() * 6.0).sin() * 0.5 + 0.5 } else { 0.0 };
        art::sprite(&mut c, art::MARK, (r.width as i32 - mw) / 2, 0, glow);
        let w = letters::small_width(big);
        letters::small(&mut c, big, (r.width as i32 - w) / 2, mh + 1, |_, y| mix(FRESH, GORE, y as f32 / 5.0));
        c.draw(p.buf, spot);
        y += art_rows + if big.is_empty() { 1 } else { 4 };
    }
    for l in lines {
        let x = r.x + (r.width.saturating_sub(l.len() as u16)) / 2;
        p.text(x, y, r.right(), l, on(ASH, CRYPT));
        y += 1;
    }
}

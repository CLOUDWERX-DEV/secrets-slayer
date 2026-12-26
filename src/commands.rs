//! The commands that print and leave, for scripts and quick looks.

use crate::apps::{self, App};
use crate::cli::{AppsCmd, HuntArgs, Least, ScanArgs, SlayArgs, WipeArgs};
use crate::config::Config;
use crate::rules::{Confidence, judge};
use crate::scan::{Progress, Report, scan};
use crate::secret::Secret;
use crate::wipe::{self, Options};
use anyhow::{Context, Result, bail};
use serde_json::json;
use std::io::{IsTerminal, Write};
use std::path::Path;
use std::process::ExitCode;
use std::sync::atomic::Ordering::Relaxed;

fn paint(code: &str, text: &str) -> String {
    let plain = !std::io::stdout().is_terminal() || std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
    if plain { text.to_string() } else { format!("\x1b[{code}m{text}\x1b[0m") }
}
fn red(t: &str) -> String {
    paint("1;38;2;214;32;44", t)
}
fn dim(t: &str) -> String {
    paint("38;2;140;120;120", t)
}
fn bone(t: &str) -> String {
    paint("38;2;232;220;200", t)
}

pub fn plural(n: usize, one: &str, many: &str) -> String {
    let digits: Vec<char> = n.to_string().chars().rev().collect();
    let grouped: Vec<String> = digits.chunks(3).map(|c| c.iter().collect()).collect();
    format!("{} {}", grouped.join(",").chars().rev().collect::<String>(), if n == 1 { one } else { many })
}

pub fn short(path: &Path) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    match path.strip_prefix(&home) {
        Ok(rest) if !home.is_empty() => format!("~/{}", rest.display()),
        _ => path.display().to_string(),
    }
}

/// The apps to go through: the ones named, or every one that's switched on.
fn choose(c: &Config, names: &[String]) -> Result<Vec<App>> {
    let mut list = c.detect();
    if names.is_empty() {
        return Ok(list);
    }
    for n in names {
        let Some(a) = list.iter().find(|a| a.id == *n) else {
            bail!("there's no app called {n:?}. Pick from: {}", list.iter().map(|a| a.id.as_str()).collect::<Vec<_>>().join(", "));
        };
        if !a.installed {
            bail!("{} has no logs on this computer", a.name);
        }
    }
    list.iter_mut().for_each(|a| a.on = names.contains(&a.id));
    Ok(list)
}

fn watched(what: &str, quiet: bool, run: impl FnOnce(&Progress) -> Report + Send) -> Report {
    let p = Progress::default();
    if quiet || !std::io::stderr().is_terminal() {
        return run(&p);
    }
    std::thread::scope(|s| {
        let job = s.spawn(|| run(&p));
        while !job.is_finished() {
            let n = (p.share().min(1.0) * 24.0) as usize;
            eprint!("\r  {what} {}{} {:>3.0}%  {} seen ", "█".repeat(n), "░".repeat(24 - n), p.share().min(1.0) * 100.0, p.found.load(Relaxed));
            std::thread::sleep(std::time::Duration::from_millis(80));
        }
        eprint!("\r\x1b[2K");
        job.join().unwrap_or_default()
    })
}

fn least(l: Least) -> Confidence {
    match l {
        Least::Sure => Confidence::Sure,
        Least::Likely => Confidence::Likely,
        Least::Maybe => Confidence::Maybe,
    }
}

fn table(r: &Report, apps: &[App], places: bool) {
    for f in &r.findings {
        let mut who: Vec<&str> = f.places.iter().map(|p| apps[r.sources[p.source].app].name.as_str()).collect();
        who.dedup();
        let cursed = if f.cursed() > 0 { dim(&format!("  ({} cursed)", f.cursed())) } else { String::new() };
        println!(
            "  {} {:<28} {:<20} {:>12}  {}{cursed}",
            red("†"),
            bone(f.name),
            f.preview(),
            plural(f.places.len(), "copy", "copies"),
            dim(&who.join(", "))
        );
        if f.elsewhere > 0 {
            println!(
                "      {}",
                dim(&format!(
                    "left out {} where it looks like an ordinary word. If it's a real secret, use `slayer hunt`.",
                    plural(f.elsewhere, "more place", "more places")
                ))
            );
        }
        if places {
            for p in &f.places {
                let at = if p.line > 0 { format!(":{}", p.line) } else { String::new() };
                println!("      {}{at}{}", short(&r.sources[p.source].path), p.cursed.map(|w| dim(&format!("  cursed: {w}"))).unwrap_or_default());
            }
        }
    }
}

fn troubles(r: &Report, list: &[App]) {
    for t in &r.trouble {
        eprintln!("  {} {t}", red("couldn't read"));
    }
    let sealed = apps::sealed(list);
    if sealed > 0 {
        eprintln!(
            "  {}",
            dim(&format!("{} from older Antigravity versions are encrypted, so nobody can look inside them.", plural(sealed, "chat", "chats")))
        );
    }
}

fn as_json(r: &Report, apps: &[App]) -> serde_json::Value {
    let findings: Vec<_> = r
        .findings
        .iter()
        .map(|f| {
            let places: Vec<_> = f
                .places
                .iter()
                .map(|p| json!({"app": apps[r.sources[p.source].app].id, "file": r.sources[p.source].path, "what": r.sources[p.source].what, "line": p.line, "cursed": p.cursed}))
                .collect();
            json!({"rule": f.rule, "name": f.name, "confidence": f.confidence, "length": f.secret.len(), "revoke": f.revoke, "copies": f.places.len(), "left_out": f.elsewhere, "places": places})
        })
        .collect();
    json!({"files": r.sources.len(), "bytes": r.bytes, "seconds": r.took.as_secs_f64(), "findings": findings, "trouble": r.trouble})
}

pub fn run_scan(c: &Config, a: &ScanArgs) -> Result<ExitCode> {
    let list = choose(c, &a.apps)?;
    let rules = c.rules()?;
    let mut r = watched("hunting", a.json, |p| scan(apps::sources(&list), Some(&rules), &[], p));
    let ignored = c.drop_ignored(&mut r);
    let faint = r.findings.iter().filter(|f| f.confidence < least(a.least)).count();
    r.findings.retain(|f| f.confidence >= least(a.least));
    let code = if a.check && !r.findings.is_empty() { ExitCode::from(1) } else { ExitCode::SUCCESS };
    if a.json {
        println!("{}", serde_json::to_string_pretty(&as_json(&r, &list))?);
        return Ok(code);
    }
    table(&r, &list, a.places);
    troubles(&r, &list);
    let copies: usize = r.findings.iter().map(|f| f.places.len()).sum();
    println!(
        "\n  {} in {}  {}",
        red(&plural(r.findings.len(), "secret", "secrets")),
        plural(copies, "place", "places"),
        dim(&format!("({}, {:.0} MB, {:.1}s)", plural(r.sources.len(), "log", "logs"), r.bytes as f64 / 1e6, r.took.as_secs_f64()))
    );
    if faint > 0 {
        println!("  {}", dim(&format!("{} more it isn't sure about: add --least maybe", faint)));
    }
    if ignored > 0 {
        println!("  {}", dim(&format!("{ignored} ignored")));
    }
    Ok(code)
}

pub fn run_slay(c: &mut Config, a: &SlayArgs) -> Result<ExitCode> {
    let list = choose(c, &a.apps)?;
    let rules = c.rules()?;
    let mut r = watched("hunting", false, |p| scan(apps::sources(&list), Some(&rules), &[], p));
    c.drop_ignored(&mut r);
    r.findings.retain(|f| f.confidence >= least(a.least));
    finish(c, &r, &list, &a.wipe)
}

pub fn run_hunt(c: &mut Config, a: &HuntArgs) -> Result<ExitCode> {
    let list = choose(c, &a.apps)?;
    let prey = prey(a)?;
    let r = watched("hunting", false, |p| scan(apps::sources(&list), None, &prey, p));
    finish(c, &r, &list, &a.wipe)
}

/// The values to hunt. Too short ones would match half of every chat, so they're refused.
fn prey(a: &HuntArgs) -> Result<Vec<Secret>> {
    let text = zeroize::Zeroizing::new(if let Some(file) = &a.env {
        std::fs::read_to_string(file).with_context(|| file.display().to_string())?
    } else if a.stdin || !std::io::stdin().is_terminal() {
        std::io::read_to_string(std::io::stdin())?
    } else {
        rpassword::prompt_password("  The secret to hunt (it won't show): ")?
    });
    let values: Vec<&str> = match a.env {
        Some(_) => env_values(&text),
        None => text.lines().map(|l| l.trim_end_matches('\r')).filter(|l| !l.trim().is_empty()).collect(),
    };
    if let Some(v) = values.iter().find(|v| v.len() < 6 && a.env.is_none()) {
        bail!("{} characters is too short: it would hit ordinary words too", v.len());
    }
    let out: Vec<Secret> = values.iter().filter(|v| a.env.is_none() || judge::is_distinct(v.as_bytes())).map(|v| Secret::new(v.as_bytes())).collect();
    if out.is_empty() {
        bail!("there's nothing to hunt for");
    }
    Ok(out)
}

fn env_values(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .map(|(_, v)| v.trim())
        .map(|v| {
            v.strip_prefix('"').and_then(|x| x.strip_suffix('"')).or_else(|| v.strip_prefix('\'').and_then(|x| x.strip_suffix('\''))).unwrap_or(v)
        })
        .collect()
}

fn finish(c: &mut Config, r: &Report, list: &[App], a: &WipeArgs) -> Result<ExitCode> {
    table(r, list, a.dry_run);
    troubles(r, list);
    if r.findings.is_empty() {
        println!("  {}", bone("Nothing to slay. Your logs are clean."));
        return Ok(ExitCode::SUCCESS);
    }
    let copies: usize = r.findings.iter().map(|f| f.places.len()).sum();
    if a.dry_run {
        println!("\n  {}", dim(&format!("Would mask up to {}. Nothing was changed.", plural(copies, "copy", "copies"))));
        return Ok(ExitCode::SUCCESS);
    }
    if !a.yes {
        if !std::io::stdin().is_terminal() {
            bail!("there's nobody here to say yes. Add --yes to go ahead");
        }
        print!("\n  Slay {}? There's no undo. [y/N] ", red(&plural(copies, "copy", "copies")));
        std::io::stdout().flush()?;
        let mut s = String::new();
        std::io::stdin().read_line(&mut s)?;
        if !matches!(s.trim().to_lowercase().as_str(), "y" | "yes") {
            println!("  Nothing was changed.");
            return Ok(ExitCode::SUCCESS);
        }
    }
    let all: Vec<usize> = (0..r.findings.len()).collect();
    let out = wipe::wipe(r, &all, &Options { cursed: a.cursed, live: a.live, backup: a.backup.clone(), ..Default::default() }, |_| {})?;
    c.body_count += out.total() as u64;
    c.save()?;
    println!("\n  {} in {}", red(&format!("{} slain", plural(out.total(), "copy", "copies"))), plural(out.files, "log", "logs"));
    let mut whys: std::collections::BTreeMap<&str, usize> = Default::default();
    out.skipped.iter().for_each(|s| *whys.entry(&s.why).or_default() += 1);
    for (why, n) in &whys {
        let hint = match *why {
            wipe::LIVE => " (close it, or add --live)",
            apps::SIGNED | apps::SNAPSHOT | apps::SHELL => " (add --cursed)",
            _ => "",
        };
        println!("  {} {} left: {why}{hint}", dim("·"), plural(*n, "copy", "copies"));
    }
    out.notes.iter().for_each(|n| println!("  {} {n}", dim("·")));
    if out.survivors > 0 {
        println!(
            "  {} still turned up when it looked again. An app may be writing them back: close it and run this again.",
            red(&plural(out.survivors, "copy", "copies"))
        );
    }
    let revoke: std::collections::BTreeSet<(&str, &str)> = r.findings.iter().filter(|f| !f.revoke.is_empty()).map(|f| (f.name, f.revoke)).collect();
    println!("\n  {}", bone("These were in plain text and went to a model, so change them too:"));
    revoke.iter().for_each(|(name, url)| println!("    {name:<26} {}", dim(url)));
    if r.findings.iter().any(|f| f.revoke.is_empty()) {
        println!("    {}", dim("and any password in the list above, wherever you use it"));
    }
    Ok(if out.survivors > 0 { ExitCode::from(2) } else { ExitCode::SUCCESS })
}

pub fn run_apps(c: &mut Config, change: &Option<AppsCmd>) -> Result<ExitCode> {
    if let Some(change) = change {
        let (names, on) = match change {
            AppsCmd::On { apps } => (apps, true),
            AppsCmd::Off { apps } => (apps, false),
        };
        choose(c, names)?;
        names.iter().for_each(|n| c.switch(n, on));
        c.save()?;
    }
    for a in c.detect() {
        let state = if !a.installed {
            dim("not here")
        } else if a.on {
            red("on")
        } else {
            dim("off")
        };
        let mut one = [a.clone()];
        one[0].on = true;
        let logs = if a.installed { plural(apps::sources(&one).len(), "log", "logs") } else { String::new() };
        println!("  {:<12} {:<14} {:<10} {}", a.id, bone(&a.name), state, dim(&logs));
    }
    Ok(ExitCode::SUCCESS)
}

pub fn run_rules(c: &Config) -> Result<ExitCode> {
    for r in &c.rules()?.list {
        println!("  {:<16} {:<32} {:<7} {}", r.id, bone(r.name), r.confidence.label(), dim(r.revoke));
    }
    Ok(ExitCode::SUCCESS)
}

//! What's on screen and what can be done to it. Nothing in here draws.

use crate::apps::{self, App as Source, KEYED};
use crate::art::blood::Blood;
use crate::config::Config;
use crate::context::{Around, around};
use crate::live::Live;
use crate::rules::{Confidence, Rules};
use crate::scan::{Finding, Place, Progress, Report, scan};
use crate::secret::Secret;
use crate::wipe::{self, Options, Outcome};
use anyhow::Result;
use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pane {
    Apps,
    Kills,
    Places,
}

/// Everything a key or a click can ask for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Quit,
    Close,
    Go(Pane),
    NextPane(i32),
    Move(i32),
    Edge(bool),
    PickApp(usize),
    PickKill(usize),
    PickPlace(usize),
    Mark,
    MarkAll,
    Enter,
    Least,
    Filter,
    Rescan,
    Hunt,
    Slay,
    Strike,
    Cursed,
    Live,
    Look,
    Reveal,
    Edit,
    Folder,
    Revoke(usize),
    RevokeThis,
    Ignore,
    Settings,
    Help,
    Gore(i32),
    Motion,
    Forgive,
    EditConfig,
    Scroll(i32),
}

pub enum Overlay {
    Help,
    Settings(usize),
    Hunt(String),
    Confirm { cursed: bool, live: bool, in_use: HashSet<usize> },
    Result { outcome: Outcome, revoke: Vec<(&'static str, &'static str)>, passwords: bool },
    Look { around: Around, title: String, revealed: bool },
}

pub enum News {
    Struck(usize),
    Over(Result<Outcome>),
}

pub enum Job {
    Scan { progress: Arc<Progress>, done: Receiver<Report>, hunt: bool },
    Slay { news: Receiver<News>, total: usize, dead: usize },
}

pub struct State {
    pub cfg: Config,
    pub rules: Arc<Rules>,
    pub apps: Vec<Source>,
    pub sealed: usize,
    pub report: Arc<Report>,
    /// Which apps the report covers.
    pub scanned: HashSet<usize>,
    pub hunting: bool,
    pub ignored: usize,
    pub least: Confidence,
    pub filter: String,
    pub typing: bool,
    pub marked: HashSet<usize>,
    pub spared: HashSet<(usize, usize)>,
    pub pane: Pane,
    pub app: usize,
    pub kill: usize,
    pub place: usize,
    pub overlay: Option<Overlay>,
    pub scroll: usize,
    pub job: Option<Job>,
    pub splash: Option<Instant>,
    pub blood: Blood,
    /// Findings that were just hit, and when.
    pub dying: Vec<(usize, Instant)>,
    /// The ones whose blood already flew.
    pub burst: HashSet<usize>,
    pub toast: Option<(String, Instant)>,
    pub started: Instant,
    pub quit: bool,
}

impl State {
    pub fn new(cfg: Config) -> Result<State> {
        let rules = Arc::new(cfg.rules()?);
        let apps = cfg.detect();
        let now = Instant::now();
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7);
        let app = apps.iter().position(|a| a.installed).unwrap_or(0);
        let mut s = State {
            blood: Blood::new(cfg.gore, seed),
            sealed: apps::sealed(&apps),
            cfg,
            rules,
            apps,
            report: Arc::default(),
            scanned: HashSet::new(),
            hunting: false,
            ignored: 0,
            least: Confidence::Likely,
            filter: String::new(),
            typing: false,
            marked: HashSet::new(),
            spared: HashSet::new(),
            pane: Pane::Kills,
            app,
            kill: 0,
            place: 0,
            overlay: None,
            scroll: 0,
            job: None,
            splash: Some(now),
            dying: vec![],
            burst: HashSet::new(),
            toast: None,
            started: now,
            quit: false,
        };
        s.scan(None);
        Ok(s)
    }

    pub fn say(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), Instant::now()));
    }

    /// The blade across the screen. Without motion nothing would ever take it away again.
    pub fn swing(&mut self) {
        if self.cfg.motion {
            self.blood.swing();
        }
    }

    /// Starts looking: for everything, or for one value the person typed.
    pub fn scan(&mut self, prey: Option<Secret>) {
        if matches!(self.job, Some(Job::Slay { .. })) {
            return;
        }
        if let Some(Job::Scan { progress, .. }) = &self.job {
            progress.cancel.store(true, Relaxed);
        }
        self.apps = self.cfg.detect();
        self.scanned = (0..self.apps.len()).filter(|i| self.apps[*i].on).collect();
        let (sources, rules, progress) = (apps::sources(&self.apps), self.rules.clone(), Arc::new(Progress::default()));
        let (tx, done) = channel();
        let (watch, hunt) = (progress.clone(), prey.is_some());
        std::thread::spawn(move || {
            let known: Vec<Secret> = prey.into_iter().collect();
            let _ = tx.send(scan(sources, if known.is_empty() { Some(&rules) } else { None }, &known, &watch));
        });
        self.job = Some(Job::Scan { progress, done, hunt });
    }

    /// Whether a place counts right now: its app is on.
    pub fn on(&self, p: &Place) -> bool {
        self.report.sources.get(p.source).is_some_and(|s| self.apps.get(s.app).is_some_and(|a| a.on))
    }

    pub fn places(&self, finding: usize) -> Vec<usize> {
        let Some(f) = self.report.findings.get(finding) else { return vec![] };
        (0..f.places.len()).filter(|i| self.on(&f.places[*i])).collect()
    }

    fn matches(&self, f: &Finding) -> bool {
        let q = self.filter.to_lowercase();
        q.is_empty()
            || f.name.to_lowercase().contains(&q)
            || f.rule.contains(&q)
            || f.places.iter().any(|p| {
                let s = &self.report.sources[p.source];
                self.apps.get(s.app).is_some_and(|a| a.name.to_lowercase().contains(&q)) || s.path.to_string_lossy().to_lowercase().contains(&q)
            })
    }

    /// The findings in the list, by their number in the report.
    pub fn list(&self) -> Vec<usize> {
        let fits = |f: &Finding| f.confidence >= self.least && f.places.iter().any(|p| self.on(p)) && self.matches(f);
        self.report.findings.iter().enumerate().filter(|(_, f)| fits(f)).map(|(i, _)| i).collect()
    }

    pub fn current(&self) -> Option<usize> {
        self.list().get(self.kill).copied()
    }

    /// What would be slain: marked, in the list, in apps that are on, and not spared.
    pub fn doomed(&self) -> Vec<(usize, Vec<usize>)> {
        let all = self.list().into_iter().filter(|i| self.marked.contains(i));
        all.map(|i| (i, self.places(i).into_iter().filter(|p| !self.spared.contains(&(i, *p))).collect::<Vec<_>>()))
            .filter(|d| !d.1.is_empty())
            .collect()
    }

    pub fn copies(&self) -> usize {
        self.doomed().iter().map(|d| d.1.len()).sum()
    }

    /// Checks on the work in the background. Returns whether anything changed.
    pub fn listen(&mut self) -> bool {
        let mut fresh = false;
        match &mut self.job {
            Some(Job::Scan { done, hunt, .. }) => {
                let hunt = *hunt;
                if let Ok(mut report) = done.try_recv() {
                    self.job = None;
                    self.ignored = self.cfg.drop_ignored(&mut report);
                    self.arrive(report, hunt);
                    return true;
                }
            }
            Some(Job::Slay { news, dead, .. }) => {
                let batch: Vec<News> = news.try_iter().collect();
                for n in batch {
                    fresh = true;
                    match n {
                        News::Struck(f) => {
                            *dead += 1;
                            if !self.dying.iter().any(|d| d.0 == f) {
                                self.dying.push((f, Instant::now()));
                            }
                        }
                        News::Over(r) => {
                            self.job = None;
                            self.aftermath(r);
                            return true;
                        }
                    }
                }
            }
            None => {}
        }
        fresh
    }

    fn arrive(&mut self, report: Report, hunt: bool) {
        self.hunting = hunt;
        if let Some(t) = report.trouble.first() {
            let more = if report.trouble.len() > 1 { format!(" (and {} more)", report.trouble.len() - 1) } else { String::new() };
            self.say(format!("Couldn't read {t}{more}"));
        }
        self.report = Arc::new(report);
        self.spared.clear();
        self.dying.clear();
        self.burst.clear();
        self.marked = (0..self.report.findings.len()).filter(|i| self.report.findings[*i].confidence >= Confidence::Likely).collect();
        (self.kill, self.place) = (0, 0);
        if hunt {
            self.say(if self.report.findings.is_empty() {
                "No trace of it. It's not in any log.".to_string()
            } else {
                "Found it. S slays every copy, R goes back to the full list.".to_string()
            });
        }
    }

    fn aftermath(&mut self, r: Result<Outcome>) {
        match r {
            Ok(outcome) => {
                self.cfg.body_count += outcome.total() as u64;
                if let Err(e) = self.cfg.save() {
                    self.say(format!("Couldn't save the body count: {e:#}"));
                }
                let hit: Vec<&Finding> = outcome.wiped.keys().map(|i| &self.report.findings[*i]).collect();
                let revoke: BTreeSet<_> = hit.iter().filter(|f| !f.revoke.is_empty()).map(|f| (f.name, f.revoke)).collect();
                let passwords = hit.iter().any(|f| f.revoke.is_empty());
                self.scroll = 0;
                self.overlay = Some(Overlay::Result { outcome, revoke: revoke.into_iter().collect(), passwords });
                self.scan(None);
            }
            Err(e) => self.say(format!("Stopped: {e:#}")),
        }
    }

    pub fn ask(&mut self) {
        if self.job.is_some() {
            return self.say("Hold on, still busy.");
        }
        if self.copies() == 0 {
            return self.say("Nothing is marked. Space marks the one you're on, A marks them all.");
        }
        let live = Live::now();
        let sources: HashSet<usize> =
            self.doomed().iter().flat_map(|(f, ps)| ps.iter().map(|p| self.report.findings[*f].places[*p].source)).collect();
        let in_use = sources.into_iter().filter(|s| live.has(&self.report.sources[*s].path)).collect();
        self.scroll = 0;
        self.overlay = Some(Overlay::Confirm { cursed: false, live: false, in_use });
    }

    /// Counts for the question: copies to slay, cursed ones, ones in use, and logs.
    pub fn stakes(&self, cursed: bool, live: bool, in_use: &HashSet<usize>) -> (usize, usize, usize, usize) {
        let (mut n, mut risky, mut busy, mut logs) = (0, 0, 0, HashSet::new());
        for (f, places) in self.doomed() {
            for p in places {
                let p = &self.report.findings[f].places[p];
                if p.cursed == Some(KEYED) {
                    continue;
                }
                let used = in_use.contains(&p.source);
                risky += p.cursed.is_some() as usize;
                busy += used as usize;
                if (cursed || p.cursed.is_none()) && (live || !used) {
                    n += 1;
                    logs.insert(p.source);
                }
            }
        }
        (n, risky, busy, logs.len())
    }

    pub fn strike(&mut self) {
        let Some(Overlay::Confirm { cursed, live, in_use }) = &self.overlay else { return };
        let (cursed, live) = (*cursed, *live);
        let total = self.stakes(cursed, live, in_use).0;
        if total == 0 {
            return self.say("There's nothing left to slay with those left out.");
        }
        let doomed = self.doomed();
        let chosen: Vec<usize> = doomed.iter().map(|d| d.0).collect();
        let spare =
            doomed.iter().flat_map(|(f, keep)| (0..self.report.findings[*f].places.len()).filter(|p| !keep.contains(p)).map(|p| (*f, p))).collect();
        let opts = Options { cursed, live, backup: None, spare };
        let (tx, news) = channel();
        let report = self.report.clone();
        let slow = self.cfg.motion;
        std::thread::spawn(move || {
            let r = wipe::wipe(&report, &chosen, &opts, |f| {
                let _ = tx.send(News::Struck(f));
            });
            if slow {
                std::thread::sleep(Duration::from_millis(900));
            }
            let _ = tx.send(News::Over(r));
        });
        self.overlay = None;
        self.swing();
        self.job = Some(Job::Slay { news, total, dead: 0 });
    }

    pub fn look(&mut self) {
        let Some((f, p)) = self.here() else { return };
        let finding = &self.report.findings[f];
        let place = &finding.places[p];
        match around(&self.report, finding, place) {
            Ok(around) => {
                let s = &self.report.sources[place.source];
                let at = if place.line > 0 { format!(":{}", place.line) } else { String::new() };
                self.scroll = usize::MAX;
                self.overlay = Some(Overlay::Look {
                    around,
                    title: format!("{}{at}", s.path.file_name().unwrap_or_default().to_string_lossy()),
                    revealed: false,
                });
            }
            Err(e) => self.say(format!("Can't show it: {e:#}")),
        }
    }

    /// The finding and place the cursor is on.
    pub fn here(&self) -> Option<(usize, usize)> {
        let f = self.current()?;
        Some((f, *self.places(f).get(self.place)?))
    }
}

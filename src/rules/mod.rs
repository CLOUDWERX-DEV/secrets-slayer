//! What counts as a secret. A quick keyword pass decides where to look, then the patterns decide what's there.

mod guess;
pub mod judge;
mod keywords;
mod quick;
mod tokens;

use crate::escape::{word_edge_after, word_edge_before};
use anyhow::{Context, Result};
use regex::bytes::Regex;
use serde::{Deserialize, Serialize};
use std::ops::Range;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    Maybe,
    Likely,
    Sure,
}

impl Confidence {
    pub fn label(self) -> &'static str {
        match self {
            Confidence::Sure => "sure",
            Confidence::Likely => "likely",
            Confidence::Maybe => "maybe",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Hit {
    pub start: usize,
    pub end: usize,
    pub rule: &'static str,
    pub confidence: Confidence,
}

enum Pattern {
    /// Made when it's first needed: most scans only run into a few of them.
    Shape(&'static str, OnceLock<Option<Regex>>),
    Own(Regex),
    /// The guesswork does it.
    None,
}

impl Pattern {
    fn get(&self) -> Option<&Regex> {
        match self {
            Pattern::Shape(p, made) => made.get_or_init(|| Regex::new(p).ok()).as_ref(),
            Pattern::Own(r) => Some(r),
            Pattern::None => None,
        }
    }
}

pub struct Rule {
    pub id: &'static str,
    pub name: &'static str,
    pub confidence: Confidence,
    pub prefix: usize,
    pub revoke: &'static str,
    pattern: Pattern,
}

/// A rule the person added to their settings file.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CustomRule {
    pub name: String,
    pub pattern: String,
}

pub struct Rules {
    pub list: Vec<Rule>,
    keywords: keywords::Keywords,
    /// Which rule each keyword belongs to. None is the guesswork.
    owner: Vec<Option<usize>>,
    custom: Vec<usize>,
}

/// The longest secret the patterns look for (a private key), and so how much two pieces of a file have to overlap.
pub const REACH: usize = 24 * 1024;
const LEAD: usize = 96;

impl Rules {
    pub fn new(custom: &[CustomRule]) -> Result<Rules> {
        let (mut list, mut words, mut owner) = (Vec::new(), Vec::new(), Vec::new());
        for t in tokens::SHAPES {
            for k in t.keywords {
                words.push(*k);
                owner.push(Some(list.len()));
            }
            list.push(Rule {
                id: t.id,
                name: t.name,
                confidence: t.confidence,
                prefix: t.prefix,
                revoke: t.revoke,
                pattern: Pattern::Shape(t.pattern, OnceLock::new()),
            });
        }
        for (id, name) in [(guess::ASSIGNED, "Password in a setting"), (guess::SPOKEN, "Password told in chat")] {
            list.push(Rule { id, name, confidence: Confidence::Likely, prefix: 0, revoke: "", pattern: Pattern::None });
        }
        for k in guess::KEYWORDS {
            words.push(*k);
            owner.push(None);
        }
        let mut own = Vec::new();
        for c in custom {
            let pattern = Regex::new(&c.pattern).with_context(|| format!("the pattern of your rule {:?}", c.name))?;
            own.push(list.len());
            // Lives as long as the program: there's one set of rules per run.
            let name: &'static str = Box::leak(c.name.clone().into_boxed_str());
            list.push(Rule { id: name, name, confidence: Confidence::Sure, prefix: 0, revoke: "", pattern: Pattern::Own(pattern) });
        }
        Ok(Rules { list, keywords: keywords::Keywords::new(&words), owner, custom: own })
    }

    pub fn get(&self, id: &str) -> Option<&Rule> {
        self.list.iter().find(|r| r.id == id)
    }

    /// Every secret in a piece of text, without overlaps, in order.
    pub fn find(&self, buf: &[u8]) -> Vec<Hit> {
        let mut hits = Vec::new();
        // The last place each rule already looked at, so a repeated keyword doesn't search the same text again.
        let mut seen: Vec<usize> = Vec::new();
        let mut guessed = 0;
        let mut logins = quick::Logins::default();
        self.keywords.each(buf, |k| {
            let Some(i) = self.owner[k.word] else {
                if k.start >= guessed {
                    let hi = buf.len().min(k.end + 160);
                    guess::around(buf, guessed.max(k.start.saturating_sub(64)), hi, &mut hits);
                    guessed = k.end + 1;
                }
                return;
            };
            if seen.is_empty() {
                seen.resize(self.list.len(), 0);
            }
            let rule = &self.list[i];
            let lo = k.start.saturating_sub(LEAD).max(seen[i]);
            let pointless = match rule.id {
                "url-password" => !logins.worth(buf, k.end),
                "resend" => !quick::may_be_resend(buf, k.end),
                _ => false,
            };
            if k.end <= seen[i] || pointless {
                return;
            }
            let hi = buf.len().min(k.end + if rule.id == "private-key" { REACH - LEAD } else { 4096 });
            seen[i] = self.shape(rule, buf, lo..hi, k.end, &mut hits).max(k.end);
        });
        for i in &self.custom {
            self.shape(&self.list[*i], buf, 0..buf.len(), buf.len(), &mut hits);
        }
        let order = |h: &Hit| self.list.iter().position(|r| r.id == h.rule);
        settle(hits, order)
    }

    /// Runs one pattern over part of the text, and says how far it got. `own` is where the keyword ends that it's for.
    fn shape(&self, rule: &Rule, buf: &[u8], part: Range<usize>, own: usize, hits: &mut Vec<Hit>) -> usize {
        let (lo, hi) = (part.start, part.end);
        let Some(re) = rule.pattern.get() else { return hi };
        let mut far = 0;
        for c in re.captures_iter(&buf[lo..hi]) {
            let (Some(all), Some(m)) = (c.get(0), c.get(1).or_else(|| c.get(0))) else { continue };
            // It may go on after the end of this part. It has a keyword of its own, and that one gets all of it.
            if lo + all.end() == hi && hi < buf.len() && lo + all.start() > own {
                break;
            }
            let (start, end) = (lo + m.start(), lo + m.end());
            let custom = rule.confidence == Confidence::Sure && rule.prefix == 0 && rule.revoke.is_empty();
            let whole = c.get(1).is_none();
            if start == end || (whole && !custom && !(word_edge_before(buf, start) && word_edge_after(buf, end))) {
                continue;
            }
            let v = &buf[start..end];
            let fake = judge::is_masked(v) || (!custom && judge::is_stand_in(&v[rule.prefix.min(v.len())..]));
            let weak = matches!(rule.id, "sk-key" | "crates" | "bearer") && (!judge::is_distinct(v) || judge::is_code(v));
            let code = rule.id == "url-password" && judge::is_code(v);
            if !fake && !weak && !code {
                hits.push(Hit { start, end, rule: rule.id, confidence: rule.confidence });
            }
            far = lo + all.end();
        }
        far
    }
}

/// Keeps the best of any hits that overlap: the surest, then the longest, then the one whose rule comes first.
fn settle(mut hits: Vec<Hit>, order: impl Fn(&Hit) -> Option<usize>) -> Vec<Hit> {
    hits.sort_by(|a, b| {
        b.confidence
            .cmp(&a.confidence)
            .then((b.end - b.start).cmp(&(a.end - a.start)))
            .then(a.start.cmp(&b.start))
            .then_with(|| order(a).cmp(&order(b)))
    });
    let mut kept: Vec<Hit> = Vec::new();
    for h in hits {
        if !kept.iter().any(|k| h.start < k.end && k.start < h.end) {
            kept.push(h);
        }
    }
    kept.sort_by_key(|h| h.start);
    kept
}

#[cfg(test)]
mod tests;

//! Looks for all known values at once.

use super::skip::Skipper;
use crate::teddy::{Found, Teddy};
use aho_corasick::{AhoCorasick, MatchKind};

/// Values this long are worth jumping for. One shorter one would make all jumps short, so those are looked for on their own.
const LONG: usize = 16;

pub enum Net {
    Quick {
        long: Option<Skipper>,
        short: Option<Box<Teddy>>,
        /// Which word each of them has, by number.
        longs: Vec<usize>,
        shorts: Vec<usize>,
    },
    /// For values that are too short for either.
    Thorough(AhoCorasick),
}

impl Net {
    pub fn new(words: &[Vec<u8>]) -> Option<Net> {
        if words.iter().any(|w| w.len() < 4) {
            return AhoCorasick::builder().match_kind(MatchKind::LeftmostLongest).build(words).ok().map(Net::Thorough);
        }
        let (longs, shorts): (Vec<usize>, Vec<usize>) = (0..words.len()).partition(|i| words[*i].len() >= LONG);
        let pick = |which: &[usize]| which.iter().map(|i| words[*i].clone()).collect::<Vec<_>>();
        let short = (!shorts.is_empty()).then(|| Box::new(Teddy::new(&pick(&shorts), true)));
        Some(Net::Quick { long: Skipper::new(&pick(&longs)), short, longs, shorts })
    }

    /// The matches from left to right, of the ones that start at the same place the longest, and none inside another.
    pub fn find(&self, buf: &[u8]) -> Vec<Found> {
        let mut all = Vec::new();
        match self {
            Net::Quick { long, short, longs, shorts } => {
                if let Some(s) = long {
                    s.each(buf, |m| all.push(Found { word: longs[m.word], ..m }));
                }
                if let Some(t) = short {
                    t.each(buf, |m| all.push(Found { word: shorts[m.word], ..m }));
                }
            }
            Net::Thorough(ac) => return ac.find_iter(buf).map(|m| Found { word: m.pattern().as_usize(), start: m.start(), end: m.end() }).collect(),
        }
        all.sort_unstable_by_key(|m| (m.start, std::cmp::Reverse(m.end), m.word));
        let mut end = 0;
        all.retain(|m| {
            let free = m.start >= end;
            if free {
                end = m.end;
            }
            free
        });
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_same_words_as_the_thorough_way() {
        let mut dice = 7u64;
        let mut roll = |n: usize| {
            dice = dice.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((dice >> 33) % n as u64) as usize
        };
        let mut seen = 0;
        for round in 0..8000 {
            // Short ones, long ones, and both.
            let (least, more) = [(4, 5), (16, 9), (4, 20), (30, 20)][round % 4];
            let mut words: Vec<Vec<u8>> = (0..roll(9) + 1).map(|_| (0..roll(more) + least).map(|_| b"abxB"[roll(4)]).collect()).collect();
            // Some that are inside others.
            for i in 0..words.len() {
                let w = words[i].clone();
                let from = roll(w.len() - 3);
                words.push(w[from..].to_vec());
            }
            let mut text = Vec::new();
            while text.len() < 600 {
                if roll(3) == 0 { text.extend(&words[roll(words.len())]) } else { text.push(b"abxB "[roll(5)]) }
            }
            let ac = AhoCorasick::builder().match_kind(MatchKind::LeftmostLongest).build(&words).unwrap();
            let want: Vec<_> = ac.find_iter(&text).map(|m| (m.start(), m.end(), &words[m.pattern().as_usize()])).collect();
            let got = Net::new(&words).unwrap().find(&text);
            assert_eq!(got.iter().map(|m| (m.start, m.end, &words[m.word])).collect::<Vec<_>>(), want);
            seen += got.len();
        }
        assert!(seen > 10_000);
    }
}

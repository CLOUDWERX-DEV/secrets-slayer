//! Finds copies of known values. None of them is shorter than a few bytes, so most of the text can be jumped over: a look at
//! three bytes tells how far away the nearest value could start.

const SPOTS: usize = 1 << 16;
const NONE: u32 = u32::MAX;

pub struct Skipper {
    /// How much of every word is looked at: as much as the shortest one has, up to 32.
    least: usize,
    /// How far to jump, by the last three of those bytes.
    jump: Vec<u8>,
    /// The words by their first bytes, longest first.
    first: Vec<u32>,
    more: Vec<u32>,
    words: Vec<Vec<u8>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    pub word: usize,
    pub start: usize,
    pub end: usize,
}

fn spot(b: &[u8]) -> usize {
    let x = u32::from(b[0]) | u32::from(b[1]) << 8 | u32::from(b[2]) << 16;
    (x.wrapping_mul(2654435761) >> 16) as usize
}

impl Skipper {
    /// None when there's a word that's too short to jump over anything.
    pub fn new(words: &[Vec<u8>]) -> Option<Skipper> {
        let least = words.iter().map(Vec::len).min()?.min(32);
        if least < 4 {
            return None;
        }
        let mut s =
            Skipper { least, jump: vec![least as u8 - 2; SPOTS], first: vec![NONE; SPOTS], more: vec![NONE; words.len()], words: words.to_vec() };
        // The longest is put in last and so looked at first, and of the same ones the first.
        let mut order: Vec<usize> = (0..words.len()).collect();
        order.sort_by_key(|i| (words[*i].len(), std::cmp::Reverse(*i)));
        for i in order {
            let w = &words[i];
            for k in 2..least {
                let far = &mut s.jump[spot(&w[k - 2..=k])];
                *far = (*far).min((least - 1 - k) as u8);
            }
            s.more[i] = std::mem::replace(&mut s.first[spot(w)], i as u32);
        }
        Some(s)
    }

    /// The first match from `from` on, and of the ones that start there the longest.
    pub fn next(&self, buf: &[u8], from: usize) -> Option<Found> {
        let last = self.least - 1;
        let mut i = from + last;
        while let Some(three) = buf.get(i.wrapping_sub(2)..=i) {
            let far = self.jump[spot(three)];
            if far > 0 {
                i += far as usize;
                continue;
            }
            let start = i - last;
            let mut w = self.first[spot(&buf[start..])];
            while w != NONE {
                let word = &self.words[w as usize];
                if buf[start..].starts_with(word) {
                    return Some(Found { word: w as usize, start, end: start + word.len() });
                }
                w = self.more[w as usize];
            }
            i += 1;
        }
        None
    }
}

impl Drop for Skipper {
    fn drop(&mut self) {
        zeroize::Zeroize::zeroize(&mut self.words);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aho_corasick::{AhoCorasick, MatchKind};

    #[test]
    fn finds_the_same_words_as_the_thorough_way() {
        let mut dice = 7u64;
        let mut roll = |n: usize| {
            dice = dice.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((dice >> 33) % n as u64) as usize
        };
        let mut seen = 0;
        for _ in 0..5000 {
            let words: Vec<Vec<u8>> = (0..roll(9) + 1).map(|_| (0..roll(5) + 4).map(|_| b"abx"[roll(3)]).collect()).collect();
            let text: Vec<u8> = (0..roll(300)).map(|_| b"abxabxA"[roll(7)]).collect();
            let (s, ac) = (Skipper::new(&words).unwrap(), AhoCorasick::builder().match_kind(MatchKind::LeftmostLongest).build(&words).unwrap());
            let mut from = 0;
            for m in ac.find_iter(&text) {
                let got = s.next(&text, from).unwrap();
                assert_eq!((got.start, got.end, &words[got.word]), (m.start(), m.end(), &words[m.pattern().as_usize()]));
                from = got.end;
                seen += 1;
            }
            assert_eq!(s.next(&text, from), None);
        }
        assert!(seen > 1000);
    }
}

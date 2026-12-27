//! Finds copies of known values. None of them is shorter than a few bytes, so most of the text can be jumped over: a look at
//! three bytes tells how far away the nearest value could start.

use crate::teddy::Found;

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

    /// Every match, also the ones inside others, from left to right.
    pub fn each(&self, buf: &[u8], mut f: impl FnMut(Found)) {
        let last = self.least - 1;
        let mut i = last;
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
                    f(Found { word: w as usize, start, end: start + word.len() });
                }
                w = self.more[w as usize];
            }
            i += 1;
        }
    }
}

impl Drop for Skipper {
    fn drop(&mut self) {
        zeroize::Zeroize::zeroize(&mut self.words);
    }
}

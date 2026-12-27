//! Finds a lot of words at once. It looks at 32 letters at a time for ones that could start a word, and only looks closer at
//! those.

const NONE: u16 = u16::MAX;
const SPOTS: usize = 4096;
/// How many places are looked at before looking closer.
const BLOCK: usize = 1024;

pub struct Teddy {
    /// For the first three letters of a word: which groups of words have a letter with these low and high bits there.
    /// There are sixteen groups, eight in each half.
    low: [[[u8; 16]; 3]; 2],
    high: [[[u8; 16]; 3]; 2],
    /// The words by their first three letters, big and small ones together.
    first: Vec<u16>,
    more: Vec<u16>,
    words: Vec<Vec<u8>>,
    exact: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    pub word: usize,
    pub start: usize,
    pub end: usize,
}

/// Where a word is listed, by three letters. Big and small ones get the same place.
fn spot(b: &[u8]) -> usize {
    let x = (u32::from(b[0]) | u32::from(b[1]) << 8 | u32::from(b[2]) << 16) | 0x20_2020;
    (x.wrapping_mul(2654435761) >> 20) as usize
}

/// How common a letter is in chats and code, more or less.
fn weights() -> [f32; 256] {
    const COMMON: &[u8] = b" etaoinsrhldcum\"fpg/wyb,vk.:-_0x1j=2q{}[]3z4#()5\\6789'*+$@<>;!%&?|~^`";
    let mut w = [0.0005; 256];
    for (i, b) in COMMON.iter().enumerate() {
        let at = &mut w[usize::from(b | 32)];
        *at = f32::max(*at, 1.0 / (i as f32 + 3.0));
    }
    w
}

/// Splits the first three letters of all words into groups, so that as little other text as possible looks like one of
/// them. A group can't tell which low bits go with which high bits, so what's in it should be alike.
fn groups(starts: &[[u8; 3]]) -> Vec<Vec<[u8; 3]>> {
    let w = weights();
    // How often text looks like a group, given the bits it has at each place.
    let cost = |bits: &[(u16, u16); 3]| -> f32 {
        let one = |(low, high): (u16, u16)| -> f32 {
            let on = |set: u16| (0..16usize).filter(move |i| set >> i & 1 == 1);
            on(high).flat_map(|h| on(low).map(move |l| h << 4 | l)).map(|b| w[b]).sum()
        };
        bits.iter().map(|b| one(*b)).product()
    };
    let with = |bits: &[(u16, u16); 3], s: &[u8; 3]| std::array::from_fn(|i| (bits[i].0 | 1 << (s[i] & 15), bits[i].1 | 1 << (s[i] >> 4)));
    let mut order = starts.to_vec();
    order.sort_by(|a, b| {
        let common = |s: &[u8; 3]| s.iter().map(|b| w[usize::from(*b)]).product::<f32>();
        common(b).total_cmp(&common(a)).then(a.cmp(b))
    });
    let mut all: Vec<Vec<[u8; 3]>> = vec![Vec::new(); 16];
    // Once to place them, and once more to move the ones that turned out to be in the wrong place.
    for round in 0..2 {
        for s in &order {
            if round > 0 {
                all.iter_mut().for_each(|g| g.retain(|x| x != s));
            }
            let extra = |g: &Vec<[u8; 3]>| {
                let bits = g.iter().fold([(0, 0); 3], |bits, x| with(&bits, x));
                cost(&with(&bits, s)) - if g.is_empty() { 0.0 } else { cost(&bits) }
            };
            let costs: Vec<f32> = all.iter().map(extra).collect();
            let best = (0..16).min_by(|a, b| costs[*a].total_cmp(&costs[*b])).unwrap_or(0);
            all[best].push(*s);
        }
    }
    all
}

impl Teddy {
    /// They have to be at least three letters long. Without `exact` they also have to be lowercase, and count in either case.
    pub fn new(words: &[impl AsRef<[u8]>], exact: bool) -> Teddy {
        let mut k = Teddy {
            exact,
            low: [[[0; 16]; 3]; 2],
            high: [[[0; 16]; 3]; 2],
            first: vec![NONE; SPOTS],
            more: vec![NONE; words.len()],
            words: words.iter().map(|w| w.as_ref().to_vec()).collect(),
        };
        let mut starts: Vec<[u8; 3]> = k.words.iter().map(|w| [w[0] | 32, w[1] | 32, w[2] | 32]).collect();
        starts.sort_unstable();
        starts.dedup();
        for (i, group) in groups(&starts).iter().enumerate() {
            for (at, b) in group.iter().flat_map(|s| s.iter().enumerate()) {
                k.low[i / 8][at][usize::from(b & 15)] |= 1 << (i % 8);
                k.high[i / 8][at][usize::from(b >> 4)] |= 1 << (i % 8);
            }
        }
        for i in (0..words.len()).rev() {
            let at = spot(&k.words[i]);
            k.more[i] = std::mem::replace(&mut k.first[at], i as u16);
        }
        k
    }

    /// Every match, also the ones inside others: by where they end, the longest first.
    pub fn each(&self, buf: &[u8], mut f: impl FnMut(Found)) {
        // Matches that are found but not told yet, because a shorter one that ends sooner may follow.
        let mut held: Vec<Found> = Vec::new();
        let mut tell = |held: &mut Vec<Found>, upto: usize| {
            while held.first().is_some_and(|h| h.end <= upto) {
                f(held.remove(0));
            }
        };
        self.candidates(buf, |i, w| {
            if !held.is_empty() {
                tell(&mut held, i + 3);
            }
            let mut w = w;
            while w != NONE {
                let word = &self.words[usize::from(w)];
                if buf.get(i..i + word.len()).is_some_and(|b| if self.exact { b == word } else { b.eq_ignore_ascii_case(word) }) {
                    let m = Found { word: usize::from(w), start: i, end: i + word.len() };
                    let at = held.partition_point(|h| (h.end, h.start, h.word) < (m.end, m.start, m.word));
                    held.insert(at, m);
                }
                w = self.more[usize::from(w)];
            }
        });
        tell(&mut held, usize::MAX);
    }

    /// Places where a word could start, and the first keyword to try there. There are always three more letters.
    #[inline(always)]
    fn candidates(&self, buf: &[u8], mut f: impl FnMut(usize, u16)) {
        let end = buf.len().saturating_sub(2);
        let mut found = [0u16; BLOCK + 4];
        let mut at = 0;
        while at < end {
            let block = &buf[at..buf.len().min(at + BLOCK + 2)];
            let (n, done) = self.look(block, &mut found);
            for i in found[..n].iter().map(|i| usize::from(*i)).chain(done..block.len() - 2) {
                let w = self.first[spot(&block[i..i + 3])];
                if w != NONE {
                    f(at + i, w);
                }
            }
            at += BLOCK;
        }
    }

    /// Writes down which places in a block look right. Returns how many, and how far it got.
    fn look(&self, block: &[u8], found: &mut [u16; BLOCK + 4]) -> (usize, usize) {
        #[cfg(target_arch = "x86_64")]
        if std::arch::is_x86_feature_detected!("avx2") {
            // SAFETY: the processor was just asked whether it can.
            return unsafe { self.avx2(block, found) };
        }
        #[cfg(target_arch = "aarch64")]
        // SAFETY: every 64 bit ARM processor has NEON.
        return unsafe { self.neon(block, found) };
        #[allow(unreachable_code)]
        (0, 0)
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2")]
    unsafe fn avx2(&self, buf: &[u8], found: &mut [u16; BLOCK + 4]) -> (usize, usize) {
        use std::arch::x86_64::*;
        // SAFETY: a table has 16 bytes, and `i + 34 <= buf.len()` holds for everything that's loaded.
        unsafe {
            let table = |t: &[u8; 16]| _mm256_broadcastsi128_si256(_mm_loadu_si128(t.as_ptr().cast()));
            let tables = |t: &[[[u8; 16]; 3]; 2]| t.each_ref().map(|half| half.each_ref().map(table));
            let (low, high) = (tables(&self.low), tables(&self.high));
            let (four, small, zero) = (_mm256_set1_epi8(15), _mm256_set1_epi8(32), _mm256_setzero_si256());
            let (mut i, mut n) = (0, 0);
            while i + 34 <= buf.len() {
                let load = |at: usize| {
                    let b = _mm256_or_si256(_mm256_loadu_si256(buf.as_ptr().add(i + at).cast()), small);
                    (_mm256_and_si256(b, four), _mm256_and_si256(_mm256_srli_epi16(b, 4), four))
                };
                let text = [load(0), load(1), load(2)];
                let half = |n: usize| {
                    let look =
                        |at: usize| _mm256_and_si256(_mm256_shuffle_epi8(low[n][at], text[at].0), _mm256_shuffle_epi8(high[n][at], text[at].1));
                    _mm256_and_si256(_mm256_and_si256(look(0), look(1)), look(2))
                };
                let any = _mm256_or_si256(half(0), half(1));
                let mut hits = !(_mm256_movemask_epi8(_mm256_cmpeq_epi8(any, zero)) as u32);
                // Writes four at a time, whether there are that many or not: guessing how many costs more.
                let more = n + hits.count_ones() as usize;
                while n < more {
                    for slot in &mut found[n..n + 4] {
                        *slot = (i + hits.trailing_zeros() as usize) as u16;
                        hits &= hits.wrapping_sub(1);
                    }
                    n += 4;
                }
                n = more;
                i += 32;
            }
            (n, i)
        }
    }

    #[cfg(target_arch = "aarch64")]
    #[target_feature(enable = "neon")]
    unsafe fn neon(&self, buf: &[u8], found: &mut [u16; BLOCK + 4]) -> (usize, usize) {
        use std::arch::aarch64::*;
        // SAFETY: a table has 16 bytes, and `i + 18 <= buf.len()` holds for everything that's loaded.
        unsafe {
            let tables = |t: &[[[u8; 16]; 3]; 2]| t.each_ref().map(|half| half.each_ref().map(|t| vld1q_u8(t.as_ptr())));
            let (low, high) = (tables(&self.low), tables(&self.high));
            let (mut i, mut n) = (0, 0);
            while i + 18 <= buf.len() {
                let load = |at: usize| {
                    let b = vorrq_u8(vld1q_u8(buf.as_ptr().add(i + at)), vdupq_n_u8(32));
                    (vandq_u8(b, vdupq_n_u8(15)), vshrq_n_u8::<4>(b))
                };
                let text = [load(0), load(1), load(2)];
                let half = |n: usize| {
                    let look = |at: usize| vandq_u8(vqtbl1q_u8(low[n][at], text[at].0), vqtbl1q_u8(high[n][at], text[at].1));
                    vandq_u8(vandq_u8(look(0), look(1)), look(2))
                };
                let any = vorrq_u8(half(0), half(1));
                let some = vtstq_u8(any, any);
                // Four bits for every letter.
                let mut hits = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(vreinterpretq_u16_u8(some)))) & 0x8888_8888_8888_8888;
                while hits != 0 {
                    found[n] = (i + hits.trailing_zeros() as usize / 4) as u16;
                    n += 1;
                    hits &= hits - 1;
                }
                i += 16;
            }
            (n, i)
        }
    }
}

impl Drop for Teddy {
    fn drop(&mut self) {
        // They can be secrets.
        zeroize::Zeroize::zeroize(&mut self.words);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aho_corasick::AhoCorasick;

    #[test]
    fn finds_what_the_thorough_way_finds_in_the_same_order() {
        let mut dice = 11u64;
        let mut roll = |n: usize| {
            dice = dice.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((dice >> 33) % n as u64) as usize
        };
        let words = ["pass", "password", "sword", "://", "re_", "word", "cio", " pw ", "asswo", "_token", "token", "-token", "ass", "re_x"];
        let pieces = [
            "pass",
            "PASS",
            "word",
            "s",
            "://",
            "re_",
            "Re_",
            "x",
            " ",
            "pw",
            " pw ",
            "cio",
            "tok",
            "en",
            "_",
            "-",
            "\x7f",
            "@",
            "é",
            "zzzzzzzzzzzzzzzz",
        ];
        let (mine, book) = (Teddy::new(&words, false), AhoCorasick::builder().ascii_case_insensitive(true).build(words).unwrap());
        let mut seen = 0;
        for _ in 0..20_000 {
            let text: String = (0..roll(40)).map(|_| pieces[roll(pieces.len())]).collect();
            let mut got = Vec::new();
            mine.each(text.as_bytes(), |m| got.push((m.word, m.start, m.end)));
            let want: Vec<_> = book.find_overlapping_iter(&text).map(|m| (m.pattern().as_usize(), m.start(), m.end())).collect();
            assert_eq!(got, want, "in {text:?}");
            seen += got.len();
        }
        assert!(seen > 10_000);
    }
}

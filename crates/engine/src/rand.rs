//! mulberry32: the generators' random numbers (PLAN.md §3).
//!
//! Bit for bit the prototype's `rng(seed)` (retraject,
//! `prototypes/generators/gen.js`), so a prototype seed gives the same
//! stream:
//!
//! ```js
//! a = (a + 0x6d2b79f5) | 0;
//! let t = Math.imul(a ^ (a >>> 15), 1 | a);
//! t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
//! return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
//! ```
//!
//! JavaScript's `| 0`, `Math.imul` and `>>> 0` are 32-bit wrapping integer
//! operations, so the same bits come out of `u32` arithmetic.

/// A mulberry32 stream.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mulberry32 {
    state: u32,
}

impl Mulberry32 {
    /// The prototype's `rng(seed)` with `seed >>> 0`.
    pub const fn new(seed: u32) -> Self {
        Self { state: seed }
    }

    pub fn next_u32(&mut self) -> u32 {
        self.state = self.state.wrapping_add(0x6d2b_79f5);
        let a = self.state;
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        t ^ (t >> 14)
    }

    /// In [0, 1): the prototype's `r()`. Exact, since a `u32` and 2³² are
    /// both exact in an f64.
    pub fn next_f64(&mut self) -> f64 {
        self.next_u32() as f64 / 4_294_967_296.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first four outputs of the prototype's `rng(seed)` in Node, times
    /// 2³², for seeds 0, 1, 42, 1234 and 2³² − 1.
    const PROTOTYPE: [(u32, [u32; 4]); 5] = [
        (0, [1144304738, 1416247, 958946056, 627933444]),
        (1, [2693262067, 11749833, 2265367787, 4213581821]),
        (42, [2581720956, 1925393290, 3661312704, 2876485805]),
        (1234, [314799534, 3021131492, 3877737075, 4168477787]),
        (0xffff_ffff, [3850105811, 813802916, 3073704848, 4054706436]),
    ];

    #[test]
    fn matches_the_prototype() {
        for (seed, expected) in PROTOTYPE {
            let mut r = Mulberry32::new(seed);
            for e in expected {
                assert_eq!(r.next_u32(), e, "seed {seed}");
            }
        }
    }

    #[test]
    fn floats_match_the_prototype() {
        // rng(1)'s first two values in Node, as printed there.
        let mut r = Mulberry32::new(1);
        assert_eq!(r.next_f64(), 0.6270739405881613);
        assert_eq!(r.next_f64(), 0.002735721180215478);
    }
}

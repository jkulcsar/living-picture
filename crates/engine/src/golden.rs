//! The golden fingerprint (PLAN.md §3): proof that every build of the engine
//! computes the same bits, on the Mac, in V8, in Safari and on the Pi 1.
//!
//! Two parts, computed in this order:
//!
//! 1. **mulberry32.** For each seed of [`MULBERRY32_SEEDS`], its first
//!    `sizes.mulberry32` outputs; one FNV-1a hash over all of them, each as
//!    four bytes, little-endian.
//! 2. **The maths probe.** For each of libm's `sin`, `cos`, `exp`, `ln`
//!    (`libm::log`), `atan2`, `pow` and `hypot`, `sizes.samples` inputs made
//!    by [`Inputs`]. Two FNV-1a hashes per function: one over the inputs
//!    (x, then y for the two-argument functions) and one over the results,
//!    each value as its eight bytes, little-endian. Every NaN counts as
//!    `0x7ff8_0000_0000_0000`: WebAssembly leaves the sign and payload of a
//!    NaN to the machine, so only "NaN" itself is comparable. The inputs'
//!    hash separates a difference in how the inputs were made (integer and
//!    IEEE arithmetic) from one in libm.
//!
//! The fingerprint is a resumable [`Job`], so the golden test also shows
//! that a job's result doesn't depend on its step sizes. `golden.json`, next
//! to this crate's `Cargo.toml`, holds the expected fingerprint and the
//! engine version it belongs to.

use alloc::string::String;
use alloc::vec::Vec;
use core::f64::consts::{FRAC_PI_2, PI};
use core::fmt::Write as _;

use crate::hash::Fnv1a32;
use crate::job::{Job, Progress};
use crate::rand::Mulberry32;

/// The test picture, which the golden test will take up.
pub mod picture;

/// The expected fingerprint, with the engine version it belongs to.
pub const GOLDEN_JSON: &str = include_str!("../golden.json");

/// mulberry32's seeds in the fingerprint: small, typical and edge values.
pub const MULBERRY32_SEEDS: [u32; 8] = [0, 1, 2, 42, 1234, 0x7fff_ffff, 0x8000_0000, 0xffff_ffff];

/// How much the fingerprint computes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sizes {
    /// Outputs of mulberry32 per seed.
    pub mulberry32: u32,
    /// Inputs per maths function.
    pub samples: u32,
}

impl Sizes {
    /// The sizes `golden.json` was made with.
    pub const GOLDEN: Sizes = Sizes { mulberry32: 100_000, samples: 100_000 };
    /// The most a fingerprint takes of either, so its units fit in a `u32`.
    pub const MAX: u32 = 50_000_000;

    /// Units of work in all: one per mulberry32 output and one per sample.
    pub const fn total(self) -> u32 {
        MULBERRY32_SEEDS.len() as u32 * self.mulberry32 + Function::ALL.len() as u32 * self.samples
    }

    pub const fn is_valid(self) -> bool {
        self.mulberry32 <= Self::MAX && self.samples <= Self::MAX
    }
}

/// The functions of the maths probe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Function {
    Sin,
    Cos,
    Exp,
    Ln,
    Atan2,
    Pow,
    Hypot,
}

impl Function {
    /// In the fingerprint's order.
    pub const ALL: [Function; 7] =
        [Function::Sin, Function::Cos, Function::Exp, Function::Ln, Function::Atan2, Function::Pow, Function::Hypot];

    pub const fn name(self) -> &'static str {
        match self {
            Function::Sin => "sin",
            Function::Cos => "cos",
            Function::Exp => "exp",
            Function::Ln => "ln",
            Function::Atan2 => "atan2",
            Function::Pow => "pow",
            Function::Hypot => "hypot",
        }
    }

    /// Its position in [`Function::ALL`].
    pub const fn index(self) -> u32 {
        self as u32
    }

    pub fn from_index(i: u32) -> Option<Function> {
        Function::ALL.get(i as usize).copied()
    }

    pub fn from_name(name: &str) -> Option<Function> {
        Function::ALL.into_iter().find(|f| f.name() == name)
    }

    /// 1 or 2.
    pub const fn arity(self) -> usize {
        match self {
            Function::Atan2 | Function::Pow | Function::Hypot => 2,
            _ => 1,
        }
    }

    /// libm's function; `y` is ignored by the one-argument functions. For
    /// atan2 the arguments are libm's: `atan2(x, y)` here is the angle of the
    /// point (y, x).
    pub fn eval(self, x: f64, y: f64) -> f64 {
        match self {
            Function::Sin => libm::sin(x),
            Function::Cos => libm::cos(x),
            Function::Exp => libm::exp(x),
            Function::Ln => libm::log(x),
            Function::Atan2 => libm::atan2(x, y),
            Function::Pow => libm::pow(x, y),
            Function::Hypot => libm::hypot(x, y),
        }
    }

    /// The seed of the function's input stream: sin 1, cos 2, … hypot 7.
    const fn seed(self) -> u32 {
        self as u32 + 1
    }
}

/// A float's bits, with every NaN as one quiet NaN.
#[inline]
pub fn canonical_bits(x: f64) -> u64 {
    if x.is_nan() { 0x7ff8_0000_0000_0000 } else { x.to_bits() }
}

/// The biased exponent of 1.0.
const E0: u32 = 1023;

/// The one-argument functions' first inputs: zeros, subnormals, the smallest
/// normal, small integers, π/2, π, 3π/2 and 2π (where range reduction
/// cancels), the largest finite, infinities and NaN.
const SPECIALS_1: [f64; 22] = [
    0.0,
    -0.0,
    5e-324,
    -5e-324,
    f64::MIN_POSITIVE,
    -f64::MIN_POSITIVE,
    0.5,
    -0.5,
    1.0,
    -1.0,
    2.0,
    -2.0,
    PI,
    -PI,
    FRAC_PI_2,
    3.0 * FRAC_PI_2,
    2.0 * PI,
    f64::MAX,
    -f64::MAX,
    f64::INFINITY,
    f64::NEG_INFINITY,
    f64::NAN,
];

/// The two-argument functions' first inputs are every pair of these, x
/// first: 256 pairs, with the edge cases of atan2's quadrants and pow's
/// special rules (a zero, infinite or −1 base with negative and odd
/// exponents, a negative base with a non-integer exponent, exponents beyond
/// 2³¹, and 2³² on a base within 2⁻²⁰ of 1).
const SPECIALS_2: [f64; 16] = [
    0.0,
    -0.0,
    5e-324,
    0.5,
    1.0,
    -1.0,
    2.0,
    -2.0,
    3.0,
    -3.0,
    4_294_967_296.0,
    1.0 + 1.0 / 1_073_741_824.0,
    f64::MAX,
    f64::INFINITY,
    f64::NEG_INFINITY,
    f64::NAN,
];

/// The maths probe's inputs for one function: the special values, then an
/// endless stream drawn from mulberry32 (seeded with the function's number:
/// sin 1, cos 2, … hypot 7).
///
/// The drawn inputs take turns between four kinds, so each function sees
/// the ranges it's used in and its hard cases. With `u` the next
/// [`Mulberry32::next_f64`], `uniform(a, b)` is `a + (b − a)·u`.
/// `bits(signed, lo, hi)` builds a float from its fields: the biased exponent
/// `lo + next_u32() % (hi − lo + 1)` (0 is subnormal, 1023 is 2⁰), the top 20
/// bits of the mantissa from the low bits of the next `next_u32()`, its low
/// 32 bits from the one after, and if signed, the sign from the top bit of
/// one more. Arguments are drawn left to right.
///
/// | | kind 0 | kind 1 | kind 2 | kind 3 |
/// |---|---|---|---|---|
/// | sin, cos | uniform(−2π, 2π) | uniform(−10⁴, 10⁴) | bits(±, 1023 ± 30) | bits(±, 0, 2046): huge arguments test range reduction |
/// | exp | uniform(−1, 1) | uniform(−745.5, 710): underflow, subnormal results, overflow | uniform(−50, 50) | bits(±, 0, 1033) |
/// | ln | uniform(0.5, 2) | uniform(0, 10⁶) | bits(+, 1, 2046) | bits(+, 0, 1): subnormals and the smallest normals |
/// | atan2 | uniform(−1, 1) twice | uniform(−10³, 10³), uniform(−10⁻³, 10⁻³) | bits(±, 1023 ± 60) twice | bits(±, 0, 2046) twice |
/// | pow | uniform(0, 4), uniform(−10, 10) | uniform(0.9, 1.1), uniform(−10⁴, 10⁴) | bits(+, 1023 ± 100), uniform(−8, 8) | uniform(−10, 10), an integer −20…20 (`next_u32() % 41 − 20`) |
/// | hypot | uniform(−10, 10) twice | bits(±, 1, 2046) twice | bits(±, 0, 60) twice | bits(±, 1023 ± 30), bits(±, 963, 993) |
#[derive(Clone, Debug)]
pub struct Inputs {
    function: Function,
    rng: Mulberry32,
    i: u32,
}

impl Inputs {
    pub fn new(function: Function) -> Self {
        Self { function, rng: Mulberry32::new(function.seed()), i: 0 }
    }

    /// How many special values come first.
    pub const fn specials(function: Function) -> u32 {
        if function.arity() == 1 { SPECIALS_1.len() as u32 } else { (SPECIALS_2.len() * SPECIALS_2.len()) as u32 }
    }

    fn uniform(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.rng.next_f64()
    }

    fn bits(&mut self, signed: bool, lo: u32, hi: u32) -> f64 {
        let exponent = lo + self.rng.next_u32() % (hi - lo + 1);
        let mantissa_hi = (self.rng.next_u32() & 0x000f_ffff) as u64;
        let mantissa_lo = self.rng.next_u32() as u64;
        let sign = if signed { (self.rng.next_u32() >> 31) as u64 } else { 0 };
        f64::from_bits(sign << 63 | (exponent as u64) << 52 | mantissa_hi << 32 | mantissa_lo)
    }

    fn draw(&mut self, kind: u32) -> (f64, f64) {
        use Function::*;
        match (self.function, kind) {
            (Sin | Cos, 0) => (self.uniform(-2.0 * PI, 2.0 * PI), 0.0),
            (Sin | Cos, 1) => (self.uniform(-1e4, 1e4), 0.0),
            (Sin | Cos, 2) => (self.bits(true, E0 - 30, E0 + 30), 0.0),
            (Sin | Cos, _) => (self.bits(true, 0, 2046), 0.0),
            (Exp, 0) => (self.uniform(-1.0, 1.0), 0.0),
            (Exp, 1) => (self.uniform(-745.5, 710.0), 0.0),
            (Exp, 2) => (self.uniform(-50.0, 50.0), 0.0),
            (Exp, _) => (self.bits(true, 0, E0 + 10), 0.0),
            (Ln, 0) => (self.uniform(0.5, 2.0), 0.0),
            (Ln, 1) => (self.uniform(0.0, 1e6), 0.0),
            (Ln, 2) => (self.bits(false, 1, 2046), 0.0),
            (Ln, _) => (self.bits(false, 0, 1), 0.0),
            (Atan2, 0) => (self.uniform(-1.0, 1.0), self.uniform(-1.0, 1.0)),
            (Atan2, 1) => (self.uniform(-1e3, 1e3), self.uniform(-1e-3, 1e-3)),
            (Atan2, 2) => (self.bits(true, E0 - 60, E0 + 60), self.bits(true, E0 - 60, E0 + 60)),
            (Atan2, _) => (self.bits(true, 0, 2046), self.bits(true, 0, 2046)),
            (Pow, 0) => (self.uniform(0.0, 4.0), self.uniform(-10.0, 10.0)),
            (Pow, 1) => (self.uniform(0.9, 1.1), self.uniform(-1e4, 1e4)),
            (Pow, 2) => (self.bits(false, E0 - 100, E0 + 100), self.uniform(-8.0, 8.0)),
            (Pow, _) => (self.uniform(-10.0, 10.0), (self.rng.next_u32() % 41) as f64 - 20.0),
            (Hypot, 0) => (self.uniform(-10.0, 10.0), self.uniform(-10.0, 10.0)),
            (Hypot, 1) => (self.bits(true, 1, 2046), self.bits(true, 1, 2046)),
            (Hypot, 2) => (self.bits(true, 0, 60), self.bits(true, 0, 60)),
            (Hypot, _) => (self.bits(true, E0 - 30, E0 + 30), self.bits(true, E0 - 60, E0 - 30)),
        }
    }
}

impl Iterator for Inputs {
    type Item = (f64, f64);

    fn next(&mut self) -> Option<(f64, f64)> {
        let i = self.i;
        self.i = self.i.wrapping_add(1);
        let specials = Inputs::specials(self.function);
        Some(if i >= specials {
            self.draw((i - specials) % 4)
        } else if self.function.arity() == 1 {
            (SPECIALS_1[i as usize], 0.0)
        } else {
            let n = SPECIALS_2.len();
            (SPECIALS_2[i as usize / n], SPECIALS_2[i as usize % n])
        })
    }
}

/// One function's part of the fingerprint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FunctionPrint {
    pub function: Function,
    /// FNV-1a over the inputs.
    pub inputs: u32,
    /// FNV-1a over the results.
    pub outputs: u32,
}

/// One function's probe, part way through.
#[derive(Clone, Debug)]
struct FunctionProbe {
    function: Function,
    inputs: Inputs,
    inputs_hash: Fnv1a32,
    outputs_hash: Fnv1a32,
}

impl FunctionProbe {
    fn new(function: Function) -> Self {
        Self { function, inputs: Inputs::new(function), inputs_hash: Fnv1a32::new(), outputs_hash: Fnv1a32::new() }
    }

    fn run(&mut self, n: u32) {
        let two = self.function.arity() == 2;
        for (x, y) in self.inputs.by_ref().take(n as usize) {
            self.inputs_hash.write_u64(canonical_bits(x));
            if two {
                self.inputs_hash.write_u64(canonical_bits(y));
            }
            self.outputs_hash.write_u64(canonical_bits(self.function.eval(x, y)));
        }
    }

    fn print(&self) -> FunctionPrint {
        FunctionPrint {
            function: self.function,
            inputs: self.inputs_hash.finish(),
            outputs: self.outputs_hash.finish(),
        }
    }
}

/// One function's probe in one go, as the fingerprint computes it.
pub fn probe(function: Function, samples: u32) -> FunctionPrint {
    let mut p = FunctionProbe::new(function);
    p.run(samples);
    p.print()
}

/// The whole fingerprint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fingerprint {
    pub sizes: Sizes,
    /// FNV-1a over mulberry32's outputs.
    pub mulberry32: u32,
    /// In the order of [`Function::ALL`].
    pub maths: Vec<FunctionPrint>,
}

impl Fingerprint {
    /// As JSON, the form `golden.json` keeps under `"fingerprint"`. Hashes
    /// are eight lowercase hex digits.
    pub fn to_json(&self) -> String {
        let mut s = String::new();
        s.push_str("{\"mulberry32\":{\"seeds\":[");
        for (i, seed) in MULBERRY32_SEEDS.iter().enumerate() {
            let _ = write!(s, "{}{seed}", if i > 0 { "," } else { "" });
        }
        let _ = write!(
            s,
            "],\"count\":{},\"fnv\":\"{:08x}\"}},\"maths\":{{\"samples\":{},\"functions\":{{",
            self.sizes.mulberry32, self.mulberry32, self.sizes.samples
        );
        for (i, p) in self.maths.iter().enumerate() {
            let _ = write!(
                s,
                "{}\"{}\":{{\"inputs\":\"{:08x}\",\"outputs\":\"{:08x}\"}}",
                if i > 0 { "," } else { "" },
                p.function.name(),
                p.inputs,
                p.outputs
            );
        }
        s.push_str("}}}");
        s
    }
}

#[derive(Clone, Debug)]
enum Stage {
    Mulberry32 { seed: usize, rng: Mulberry32, left: u32 },
    Maths { index: usize, probe: FunctionProbe, left: u32 },
    Done,
}

/// The fingerprint as a resumable job. A unit of work is one mulberry32
/// output or one maths sample.
#[derive(Clone, Debug)]
pub struct GoldenJob {
    sizes: Sizes,
    done: u32,
    stage: Stage,
    mulberry32: Fnv1a32,
    maths: Vec<FunctionPrint>,
}

impl GoldenJob {
    /// Panics if a size is over [`Sizes::MAX`].
    pub fn new(sizes: Sizes) -> Self {
        assert!(sizes.is_valid(), "fingerprint sizes over {}: {sizes:?}", Sizes::MAX);
        let mut job = Self {
            sizes,
            done: 0,
            stage: Stage::Mulberry32 { seed: 0, rng: Mulberry32::new(MULBERRY32_SEEDS[0]), left: sizes.mulberry32 },
            mulberry32: Fnv1a32::new(),
            maths: Vec::with_capacity(Function::ALL.len()),
        };
        job.settle();
        job
    }

    /// Moves past every stage that has no work left.
    fn settle(&mut self) {
        loop {
            self.stage = match core::mem::replace(&mut self.stage, Stage::Done) {
                Stage::Mulberry32 { seed, left: 0, .. } => match MULBERRY32_SEEDS.get(seed + 1) {
                    Some(&s) => {
                        Stage::Mulberry32 { seed: seed + 1, rng: Mulberry32::new(s), left: self.sizes.mulberry32 }
                    }
                    None => {
                        Stage::Maths { index: 0, probe: FunctionProbe::new(Function::ALL[0]), left: self.sizes.samples }
                    }
                },
                Stage::Maths { index, probe, left: 0 } => {
                    self.maths.push(probe.print());
                    match Function::ALL.get(index + 1) {
                        Some(&f) => {
                            Stage::Maths { index: index + 1, probe: FunctionProbe::new(f), left: self.sizes.samples }
                        }
                        None => Stage::Done,
                    }
                }
                busy => {
                    self.stage = busy;
                    return;
                }
            };
        }
    }

    pub fn progress(&self) -> Progress {
        Progress {
            done: self.done,
            total: self.sizes.total(),
            finished: matches!(self.stage, Stage::Done),
            part: self.part(),
        }
    }

    /// Which part the job is in: mulberry32 is 0, the functions 1 to 7, and
    /// done 8. Within a part, a unit costs about the same.
    fn part(&self) -> u32 {
        match self.stage {
            Stage::Mulberry32 { .. } => 0,
            Stage::Maths { index, .. } => 1 + index as u32,
            Stage::Done => 1 + Function::ALL.len() as u32,
        }
    }
}

impl Job for GoldenJob {
    type Output = Fingerprint;

    /// Ends early where a new part begins (the maths, and each function),
    /// since a unit's cost changes there.
    fn step(&mut self, n: u32) -> Progress {
        let mut budget = n;
        let part = self.part();
        while budget > 0 && self.part() == part {
            let k = match &mut self.stage {
                Stage::Mulberry32 { rng, left, .. } => {
                    let k = budget.min(*left);
                    for _ in 0..k {
                        self.mulberry32.write_u32(rng.next_u32());
                    }
                    *left -= k;
                    k
                }
                Stage::Maths { probe, left, .. } => {
                    let k = budget.min(*left);
                    probe.run(k);
                    *left -= k;
                    k
                }
                Stage::Done => break,
            };
            budget -= k;
            self.done += k;
            self.settle();
        }
        self.progress()
    }

    fn finish(mut self) -> Fingerprint {
        while !self.progress().finished {
            self.step(u32::MAX);
        }
        Fingerprint { sizes: self.sizes, mulberry32: self.mulberry32.finish(), maths: self.maths }
    }
}

/// The fingerprint in one go.
pub fn fingerprint(sizes: Sizes) -> Fingerprint {
    GoldenJob::new(sizes).finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec;

    fn golden() -> serde_json::Value {
        serde_json::from_str(GOLDEN_JSON).expect("golden.json parses")
    }

    #[test]
    fn golden_json_is_for_this_engine_version() {
        assert_eq!(golden()["engine"], crate::VERSION, "golden.json belongs to another engine version");
    }

    /// The golden test, natively. Its twins run in V8 and Safari
    /// (app/src/golden) and on the Pi (`lp golden`).
    #[test]
    fn fingerprint_matches_golden_json() {
        let got: serde_json::Value = serde_json::from_str(&fingerprint(Sizes::GOLDEN).to_json()).unwrap();
        assert_eq!(got, golden()["fingerprint"], "the fingerprint differs from golden.json:\n{got:#}");
    }

    #[test]
    fn to_json_is_valid_json() {
        let small = fingerprint(Sizes { mulberry32: 3, samples: 30 });
        let v: serde_json::Value = serde_json::from_str(&small.to_json()).unwrap();
        assert_eq!(v["mulberry32"]["count"], 3);
        assert_eq!(v["maths"]["samples"], 30);
        assert_eq!(v["maths"]["functions"].as_object().unwrap().len(), 7);
        assert_eq!(v["mulberry32"]["seeds"].as_array().unwrap().len(), MULBERRY32_SEEDS.len());
    }

    #[test]
    fn the_result_does_not_depend_on_the_step_size() {
        // Sizes that put stage boundaries off any step's grid, past the
        // two-argument functions' 256 specials.
        let sizes = Sizes { mulberry32: 1_001, samples: 1_237 };
        let once = fingerprint(sizes);
        for n in [1, 2, 7, 255, 256, 1_000, 1_001, 4_096, 1_000_000] {
            let mut job = GoldenJob::new(sizes);
            let mut last = job.progress();
            assert_eq!(last, Progress { done: 0, total: sizes.total(), finished: false, part: 0 });
            while !last.finished {
                let p = job.step(n);
                assert_eq!(p.total, last.total);
                assert!(p.done > last.done && p.done - last.done <= n, "step {n}: {last:?} → {p:?}");
                last = p;
            }
            assert_eq!(last.done, last.total);
            assert_eq!(job.finish(), once, "step size {n}");
        }
    }

    #[test]
    fn a_step_ends_where_a_part_begins() {
        let sizes = Sizes { mulberry32: 10, samples: 10 };
        let mut job = GoldenJob::new(sizes);
        let mut ends = vec::Vec::new();
        while !job.progress().finished {
            ends.push(job.step(1_000).done);
        }
        // mulberry32's 8 seeds in one step (same cost), then one per function.
        assert_eq!(ends, [80, 90, 100, 110, 120, 130, 140, 150]);
    }

    #[test]
    fn a_step_that_ends_exactly_at_a_part_reports_the_new_part() {
        // 125 × 8 = 1,000 units of mulberry32: a step of 1,000 isn't short.
        let mut job = GoldenJob::new(Sizes { mulberry32: 125, samples: 100_000 });
        assert_eq!(job.step(0).part, 0);
        let p = job.step(1_000);
        assert_eq!((p.done, p.part, p.finished), (1_000, 1, false));
        assert_eq!(job.step(100_000).part, 2);
    }

    #[test]
    fn stepping_zero_only_reports() {
        let mut job = GoldenJob::new(Sizes { mulberry32: 10, samples: 10 });
        job.step(5);
        let p = job.progress();
        assert_eq!(job.step(0), p);
        assert_eq!(p.done, 5);
    }

    #[test]
    fn finish_runs_what_is_left() {
        let sizes = Sizes { mulberry32: 50, samples: 200 };
        let mut job = GoldenJob::new(sizes);
        job.step(333);
        assert_eq!(job.finish(), fingerprint(sizes));
    }

    #[test]
    fn empty_sizes_finish_at_once() {
        let job = GoldenJob::new(Sizes { mulberry32: 0, samples: 0 });
        assert_eq!(job.progress(), Progress { done: 0, total: 0, finished: true, part: 8 });
        let f = job.finish();
        assert_eq!(f.mulberry32, Fnv1a32::new().finish());
        assert_eq!(f.maths.len(), 7);
        // Only mulberry32, or only maths.
        assert!(
            GoldenJob::new(Sizes { mulberry32: 0, samples: 3 })
                .finish()
                .maths
                .iter()
                .all(|p| p.outputs != Fnv1a32::new().finish())
        );
        assert_eq!(fingerprint(Sizes { mulberry32: 3, samples: 0 }).maths[0].outputs, Fnv1a32::new().finish());
    }

    #[test]
    #[should_panic(expected = "fingerprint sizes over")]
    fn oversized_jobs_are_refused() {
        GoldenJob::new(Sizes { mulberry32: Sizes::MAX + 1, samples: 0 });
    }

    #[test]
    fn probe_matches_the_job() {
        let sizes = Sizes { mulberry32: 1, samples: 500 };
        let f = fingerprint(sizes);
        for (p, &function) in f.maths.iter().zip(Function::ALL.iter()) {
            assert_eq!(*p, probe(function, 500));
        }
    }

    #[test]
    fn mulberry32_part_hashes_every_seed_in_order() {
        let count = 17;
        let mut h = Fnv1a32::new();
        for seed in MULBERRY32_SEEDS {
            let mut r = Mulberry32::new(seed);
            for _ in 0..count {
                h.write_u32(r.next_u32());
            }
        }
        assert_eq!(fingerprint(Sizes { mulberry32: count, samples: 0 }).mulberry32, h.finish());
    }

    #[test]
    fn specials_come_first() {
        let sin: vec::Vec<_> = Inputs::new(Function::Sin).take(22).collect();
        assert_eq!(sin[0].0.to_bits(), 0.0f64.to_bits());
        assert_eq!(sin[1].0.to_bits(), (-0.0f64).to_bits());
        assert!(sin[21].0.is_nan());
        assert_eq!(sin[16], (2.0 * PI, 0.0));
        let pow: vec::Vec<_> = Inputs::new(Function::Pow).take(256).collect();
        assert_eq!(pow[1].0.to_bits(), 0.0f64.to_bits());
        assert_eq!(pow[1].1.to_bits(), (-0.0f64).to_bits());
        assert_eq!(pow[16], (-0.0, 0.0));
        assert_eq!(pow[11 * 16 + 10], (1.0 + 1.0 / 1_073_741_824.0, 4_294_967_296.0));
        assert!(pow[255].0.is_nan() && pow[255].1.is_nan());
    }

    #[test]
    fn drawn_inputs_stay_in_their_ranges() {
        let take = |f| Inputs::new(f).skip(Inputs::specials(f) as usize).take(40_000).collect::<vec::Vec<_>>();
        let biased = |x: f64| ((x.to_bits() >> 52) & 0x7ff) as u32;
        for (k, (x, _)) in take(Function::Sin).into_iter().enumerate() {
            assert!(x.is_finite());
            match k % 4 {
                0 => assert!(x.abs() <= 2.0 * PI),
                2 => assert!((E0 - 30..=E0 + 30).contains(&biased(x))),
                _ => {}
            }
        }
        let ln = take(Function::Ln);
        assert!(ln.iter().all(|&(x, _)| x >= 0.0 && !x.is_sign_negative()));
        assert!(ln.iter().skip(3).step_by(4).any(|&(x, _)| biased(x) == 0), "subnormals are drawn");
        let pow = take(Function::Pow);
        assert!(pow.iter().skip(3).step_by(4).all(|&(_, y)| y == libm::trunc(y) && y.abs() <= 20.0));
    }

    #[test]
    fn every_nan_hashes_alike() {
        let quiet = f64::NAN;
        let negative = f64::from_bits(0xfff8_0000_0000_0000);
        let payload = f64::from_bits(0x7ff0_0000_0000_0001);
        assert_eq!(canonical_bits(quiet), canonical_bits(negative));
        assert_eq!(canonical_bits(quiet), canonical_bits(payload));
        assert_ne!(canonical_bits(0.0), canonical_bits(-0.0));
    }

    #[test]
    fn functions_round_trip() {
        for (i, f) in Function::ALL.into_iter().enumerate() {
            assert_eq!(Function::from_index(i as u32), Some(f));
            assert_eq!(Function::from_name(f.name()), Some(f));
            assert_eq!(f.index(), i as u32);
        }
        assert_eq!(Function::from_index(7), None);
        assert_eq!(Function::from_name("tan"), None);
    }
}

//! The fingerprint's generator part (PLAN.md §3: "an FNV hash over every
//! byte of the frozen paths of each generator family"): for each family,
//! its defaults, then `vary(seed)` for each of [`SEEDS`], drawn in the
//! golden profile's picture (the kit's A3 picture, 404 × 281 mm at
//! (8, 8) mm; [`picture::profile`]), then through the compose job with no
//! caption and the golden options ([`picture::options`]).
//!
//! For each picture the fingerprint holds:
//! - the generator's raw paths: counts and a hash of their `paths.bin`;
//! - the composed paths: the same;
//! - the composed picture's ledger, measured from its paths: the fullest
//!   cell, the cells over the cap (none, or the composer is wrong: the S1
//!   gate), a hash of every cell, and whether the compose job's own ledger
//!   agrees.
//!
//! Neither the plan nor the ink preview: the picture part checks those,
//! and here they would cost the Pi 1 about a second a picture.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write as _;

use super::picture::{self, COMPOSE_PARTS, LedgerPrint, PathsPrint};
use crate::generators::{Family, Generator, GeneratorJob, chladni};
use crate::job::{Job, Progress};
use crate::paths::Paths;
use crate::picture::ComposeJob;
use crate::profile::Profile;

/// The seeds each family's `vary` is drawn with, after its defaults. For
/// Chladni: seed 1 gives modes 5 and 8 with 5 levels, seed 2 modes 2 and
/// 9 with 6 (the defaults: 3 and 7 with 7).
pub const SEEDS: [u32; 2] = [1, 2];

/// The most pictures per family: the defaults and one per seed.
pub const MAX_PICTURES: u32 = 1 + SEEDS.len() as u32;

/// The pictures of `per_family` a family, in the fingerprint's order: each
/// family's defaults (no seed), then its seeds.
pub fn pictures(per_family: u32) -> impl Iterator<Item = (Family, Option<u32>)> {
    let seeds = core::iter::once(None).chain(SEEDS.iter().map(|&s| Some(s)));
    let seeds: Vec<Option<u32>> = seeds.take(per_family as usize).collect();
    Family::ALL.into_iter().flat_map(move |f| seeds.clone().into_iter().map(move |s| (f, s)))
}

/// A picture's generator: the family's defaults, or its `vary(seed)`.
pub fn generator(family: Family, seed: Option<u32>) -> Generator {
    match seed {
        Some(s) => family.vary(s),
        None => family.defaults(),
    }
}

/// One generator picture in the fingerprint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratorPrint {
    pub seed: Option<u32>,
    pub generator: Generator,
    pub raw: PathsPrint,
    pub composed: PathsPrint,
    pub ledger: LedgerPrint,
}

impl GeneratorPrint {
    fn json(&self, s: &mut String) {
        let _ = write!(s, "{{\"family\":\"{}\",\"seed\":", self.generator.family().name());
        match self.seed {
            Some(seed) => {
                let _ = write!(s, "{seed}");
            }
            None => s.push_str("null"),
        }
        match self.generator {
            Generator::Chladni(chladni::Params { n, m, levels }) => {
                let _ = write!(s, ",\"params\":{{\"n\":{n},\"m\":{m},\"levels\":{levels}}}");
            }
        }
        s.push_str(",\"raw\":");
        self.raw.json(s);
        s.push_str(",\"composed\":");
        self.composed.json(s);
        s.push_str(",\"ledger\":");
        self.ledger.json(s);
        s.push('}');
    }
}

/// The fingerprint's generator part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratorsPrint {
    pub per_family: u32,
    /// In the order of [`pictures`].
    pub pictures: Vec<GeneratorPrint>,
}

impl GeneratorsPrint {
    pub fn json(&self, s: &mut String) {
        let a = picture::profile().picture;
        let _ = write!(
            s,
            "{{\"area_um\":[{},{},{},{}],\"per_family\":{},\"pictures\":[",
            a.x0, a.y0, a.x1, a.y1, self.per_family
        );
        for (i, p) in self.pictures.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            p.json(s);
        }
        s.push_str("]}");
    }
}

/// The parts of one family: its generator's, then the compose job's.
const fn family_parts(f: Family) -> u32 {
    f.parts() + COMPOSE_PARTS
}

/// The part where a family's parts begin.
fn base(f: Family) -> u32 {
    Family::ALL.iter().take_while(|&&g| g != f).map(|&g| family_parts(g)).sum()
}

/// The finished job's part: after every family's.
pub const PART_DONE: u32 = {
    let mut sum = 0;
    let mut i = 0;
    while i < Family::ALL.len() {
        sum += family_parts(Family::ALL[i]);
        i += 1;
    }
    sum
};

/// Each family's part names, in [`Family::ALL`]'s order: its generator's
/// parts ([`Family::part_name`]), then the compose job's
/// ([`ComposeJob::part_name`]), after the family's name.
const NAMES: [&str; PART_DONE as usize] = [
    "chladni: values",
    "chladni: contours",
    "chladni: clip, simplify, cap",
    "chladni: merge",
    "chladni: greedy order",
    "chladni: 2-opt lists",
    "chladni: 2-opt",
    "chladni: join",
];

/// The names of the generator part's parts; "done" past them.
pub fn part_name(part: u32) -> &'static str {
    NAMES.get(part as usize).copied().unwrap_or("done")
}

/// The units of a picture's compose job, estimated from its generator's
/// own: about seven points of contour a unit (the golden Chladni pictures
/// make 6.7 to 8.1), and the order job's first estimate for a path in a
/// hundred points.
fn compose_estimate(generator_units: u32) -> u32 {
    let points = generator_units.saturating_mul(7);
    points.saturating_add(crate::order::OrderJob::first_total(points / 100, picture::options().order))
}

/// A picture's units, estimated before it is made: its generator's own
/// (known from its parameters) and an estimate of its compose job's.
fn picture_estimate(family: Family, seed: Option<u32>) -> u32 {
    let units = GeneratorJob::units(generator(family, seed), picture::profile().picture);
    let g = units.expect("the golden generators run");
    g.saturating_add(compose_estimate(g))
}

/// The generator part's units for `per_family` pictures a family,
/// estimated before any is made.
pub fn estimate(per_family: u32) -> u32 {
    pictures(per_family).map(|(f, s)| picture_estimate(f, s)).fold(0, u32::saturating_add)
}

#[derive(Clone, Debug)]
enum Stage {
    Generate { index: usize, job: Box<GeneratorJob> },
    Compose { index: usize, raw: PathsPrint, job: Box<ComposeJob> },
    Done,
    Moving,
}

/// The generator part as a resumable job. Units: each generator's, then
/// its compose job's, picture after picture. A picture's parts are its
/// family's ([`part_name`]), so they come round again for each picture.
/// The step that ends a generator also hashes its paths and builds the
/// compose job; the one that ends the compose job measures the ledger.
#[derive(Clone, Debug)]
pub struct GeneratorsJob {
    per_family: u32,
    list: Vec<(Family, Option<u32>)>,
    profile: Profile,
    stage: Stage,
    prints: Vec<GeneratorPrint>,
    /// Units done in the stages left.
    done_before: u32,
}

impl GeneratorsJob {
    /// Panics if `per_family` is over [`MAX_PICTURES`].
    pub fn new(per_family: u32) -> Self {
        assert!(per_family <= MAX_PICTURES, "{per_family} generator pictures a family: at most {MAX_PICTURES}");
        let list: Vec<(Family, Option<u32>)> = pictures(per_family).collect();
        let mut job = GeneratorsJob {
            per_family,
            list,
            profile: picture::profile(),
            stage: Stage::Moving,
            prints: Vec::new(),
            done_before: 0,
        };
        job.stage = job.start(0);
        job.settle();
        job
    }

    /// The stage that makes picture `index`, or done.
    fn start(&self, index: usize) -> Stage {
        match self.list.get(index) {
            Some(&(f, s)) => {
                let job = GeneratorJob::new(generator(f, s), self.profile.picture).expect("the golden generators run");
                Stage::Generate { index, job: Box::new(job) }
            }
            None => Stage::Done,
        }
    }

    pub fn part(&self) -> u32 {
        let family = |index: usize| self.list[index].0;
        match &self.stage {
            Stage::Generate { index, job } => {
                let f = family(*index);
                base(f) + job.progress().part.min(f.parts() - 1)
            }
            Stage::Compose { index, job, .. } => {
                let f = family(*index);
                base(f) + f.parts() + job.progress().part.min(COMPOSE_PARTS - 1)
            }
            Stage::Done => PART_DONE,
            Stage::Moving => unreachable!(),
        }
    }

    pub fn progress(&self) -> Progress {
        // The pictures not yet started, estimated.
        let later = |next: usize| -> u32 {
            self.list[next..].iter().map(|&(f, s)| picture_estimate(f, s)).fold(0, u32::saturating_add)
        };
        let (done, total) = match &self.stage {
            Stage::Generate { index, job } => {
                let p = job.progress();
                let left =
                    (p.total - p.done).saturating_add(compose_estimate(p.total)).saturating_add(later(index + 1));
                (self.done_before + p.done, (self.done_before + p.done).saturating_add(left))
            }
            Stage::Compose { index, job, .. } => {
                let p = job.progress();
                let left = (p.total - p.done).saturating_add(later(index + 1));
                (self.done_before + p.done, (self.done_before + p.done).saturating_add(left))
            }
            Stage::Done => (self.done_before, self.done_before),
            Stage::Moving => unreachable!(),
        };
        Progress { done, total, finished: matches!(self.stage, Stage::Done), part: self.part() }
    }

    /// Moves past every stage that has no work left.
    fn settle(&mut self) {
        loop {
            self.stage = match core::mem::replace(&mut self.stage, Stage::Moving) {
                Stage::Generate { index, job } if job.progress().finished => {
                    self.done_before += job.progress().done;
                    let raw: Paths = (*job).finish();
                    let print = PathsPrint::of(&raw);
                    let job = ComposeJob::new(raw, Paths::new(), &self.profile, picture::options())
                        .expect("the generators draw with the profile's pens");
                    Stage::Compose { index, raw: print, job: Box::new(job) }
                }
                Stage::Compose { index, raw, job } if job.progress().finished => {
                    self.done_before += job.progress().done;
                    let (composed, handed_back) = (*job).finish_with_ledger();
                    let (family, seed) = self.list[index];
                    self.prints.push(GeneratorPrint {
                        seed,
                        generator: generator(family, seed),
                        raw,
                        composed: PathsPrint::of(&composed),
                        ledger: LedgerPrint::of_composed(&composed, &handed_back, &self.profile),
                    });
                    self.start(index + 1)
                }
                busy => {
                    self.stage = busy;
                    return;
                }
            };
        }
    }

    /// Runs at most `n` units, but for the compose job, which prepares a
    /// path whole; ends early where a part begins.
    pub fn step(&mut self, n: u32) -> Progress {
        match &mut self.stage {
            Stage::Generate { job, .. } => {
                job.step(n);
            }
            Stage::Compose { job, .. } => {
                job.step(n);
            }
            Stage::Done => {}
            Stage::Moving => unreachable!(),
        }
        self.settle();
        self.progress()
    }

    pub fn finish(mut self) -> GeneratorsPrint {
        while !matches!(self.stage, Stage::Done) {
            self.step(u32::MAX);
        }
        GeneratorsPrint { per_family: self.per_family, pictures: self.prints }
    }
}

/// The generator part in one go.
pub fn generators_print(per_family: u32) -> GeneratorsPrint {
    GeneratorsJob::new(per_family).finish()
}

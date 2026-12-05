//! The generators (PLAN.md §4.1): pictures from mathematics and physics,
//! each a pure function of its family's parameters and its area, ported
//! from retraject's prototype (`prototypes/generators/gen.js`). A seed
//! enters through a family's `vary(seed)`, which draws parameters from
//! mulberry32 as the prototype does, so a prototype seed gives the same
//! picture.
//!
//! So far one family, [`Family::Chladni`] ([`chladni`]), on the shared
//! contour tracer ([`contours`]); the other six follow (S1 item 4).
//!
//! A generator computes in f64 millimetres, as the prototype does, and
//! rounds each point once to integer micrometres at the end
//! ([`Point::from_mm`](crate::geom::Point::from_mm)). Its paths are raw:
//! they go through the composer ([`crate::picture::ComposeJob`]) like any
//! other picture, which clips them to the picture's rectangle, simplifies
//! them and holds them to the ink cap.
//!
//! [`GeneratorJob`] runs any family as a resumable job. Its parts are the
//! family's: for Chladni, the contour tracer's (0 the grid's values, a unit
//! a row of the grid; 1 the contours, a unit a row of cells at one level).

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use crate::geom::{Point, Rect};
use crate::job::{Job, Progress};
use crate::paths::Paths;

pub mod chladni;
pub mod contours;

use contours::ContourJob;

/// The smallest side of an area a generator draws in: 10 mm.
pub const MIN_SIDE_UM: i32 = 10_000;
/// The largest: 1,200 mm, A0's long side. At Chladni's 1.5 mm step that is
/// a grid of 800 cells a side: 5 MB of values, and 10 MB of the tracer's
/// slots for its edges.
pub const MAX_SIDE_UM: i32 = 1_200_000;

/// A parameter of a family, for an interface that asks for it (the app's
/// inputs, through `engine-wasm`): its name, as the family's errors spell
/// it, and the range its family's `check` holds it to. A family's `check`
/// may refuse more than a range (Chladni's equal modes). Every parameter so
/// far is a whole number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Param {
    pub name: &'static str,
    pub min: u32,
    pub max: u32,
}

/// A generator family.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Chladni,
}

impl Family {
    pub const ALL: [Family; 1] = [Family::Chladni];

    /// Its name, as `lp` and the app spell it.
    pub const fn name(self) -> &'static str {
        match self {
            Family::Chladni => "chladni",
        }
    }

    pub fn from_name(name: &str) -> Option<Family> {
        Family::ALL.into_iter().find(|f| f.name() == name)
    }

    /// Its position in [`Family::ALL`].
    pub const fn index(self) -> u32 {
        self as u32
    }

    /// Its parameters, in the order [`Generator::values`] gives them.
    pub const fn params(self) -> &'static [Param] {
        match self {
            Family::Chladni => &chladni::PARAMS,
        }
    }

    /// The prototype's defaults.
    pub const fn defaults(self) -> Generator {
        match self {
            Family::Chladni => Generator::Chladni(chladni::Params::DEFAULT),
        }
    }

    /// The prototype's `vary(seed)`: parameters drawn from mulberry32.
    pub fn vary(self, seed: u32) -> Generator {
        match self {
            Family::Chladni => Generator::Chladni(chladni::Params::vary(seed)),
        }
    }

    /// The name of a part of its job, as [`GeneratorJob::progress`]
    /// numbers them; "done" past the last.
    pub fn part_name(self, part: u32) -> &'static str {
        match (self, part) {
            (Family::Chladni, contours::PART_VALUES) => "values",
            (Family::Chladni, contours::PART_TRACE) => "contours",
            _ => "done",
        }
    }

    /// The parts of its job, done not counted.
    pub const fn parts(self) -> u32 {
        match self {
            Family::Chladni => contours::PART_DONE,
        }
    }
}

/// A family with its parameters: what a generator draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Generator {
    Chladni(chladni::Params),
}

impl Generator {
    pub const fn family(&self) -> Family {
        match self {
            Generator::Chladni(_) => Family::Chladni,
        }
    }

    /// Refuses parameters that make no figure or more than the engine
    /// should draw (each family's `check`).
    pub fn check(&self) -> Result<(), GeneratorError> {
        match self {
            Generator::Chladni(p) => p.check(),
        }
    }

    /// What the caption says of it, in ASCII; the caller adds the seed and
    /// the date.
    pub fn label(&self) -> String {
        match self {
            Generator::Chladni(p) => p.label(),
        }
    }

    /// Its parameters' values, in its family's [`Family::params`] order.
    pub fn values(&self) -> Vec<u32> {
        match self {
            Generator::Chladni(p) => p.values().to_vec(),
        }
    }

    /// A family's generator from values in its [`Family::params`] order,
    /// unchecked ([`Generator::check`]); `None` if there are not as many
    /// values as the family has parameters.
    pub fn from_values(family: Family, values: &[u32]) -> Option<Generator> {
        match family {
            Family::Chladni => Some(Generator::Chladni(chladni::Params::from_values(values.try_into().ok()?))),
        }
    }
}

/// Why a generator can't run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeneratorError {
    /// The area is empty, under [`MIN_SIDE_UM`] or over [`MAX_SIDE_UM`] on
    /// a side, or reaches past ±[`MAX_COORD`](crate::geom::MAX_COORD).
    Area(Rect),
    /// A parameter out of its range.
    Range { name: &'static str, value: u32, min: u32, max: u32 },
    /// Chladni's modes are equal: the wave is zero everywhere, so there is
    /// no figure.
    SameModes { mode: u32 },
}

impl fmt::Display for GeneratorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            GeneratorError::Area(r) => {
                let mm = |v: i64| v as f64 / 1_000.0;
                let (w, h) = (r.x1 as i64 - r.x0 as i64, r.y1 as i64 - r.y0 as i64);
                write!(
                    f,
                    "the area, {} by {} mm from ({}, {}) mm: a generator takes {} to {} mm a side, within ±2^30 µm",
                    mm(w),
                    mm(h),
                    mm(r.x0 as i64),
                    mm(r.y0 as i64),
                    mm(MIN_SIDE_UM as i64),
                    mm(MAX_SIDE_UM as i64)
                )
            }
            GeneratorError::Range { name, value, min, max } => write!(f, "{name} = {value}: it takes {min} to {max}"),
            GeneratorError::SameModes { mode } => {
                write!(f, "n = m = {mode}: equal modes cancel everywhere, so there is no figure")
            }
        }
    }
}

/// Refuses an area that is empty, under [`MIN_SIDE_UM`] or over
/// [`MAX_SIDE_UM`] on a side, or past ±[`MAX_COORD`](crate::geom::MAX_COORD).
pub fn check_area(area: Rect) -> Result<(), GeneratorError> {
    let in_range = Point::new(area.x0, area.y0).in_range() && Point::new(area.x1, area.y1).in_range();
    let side = |a: i32, b: i32| (MIN_SIDE_UM as i64..=MAX_SIDE_UM as i64).contains(&(b as i64 - a as i64));
    if in_range && side(area.x0, area.x1) && side(area.y0, area.y1) { Ok(()) } else { Err(GeneratorError::Area(area)) }
}

#[derive(Clone, Debug)]
enum State {
    Chladni(ContourJob<chladni::Field>),
}

/// A generator over an area, as a resumable job. Its units and parts are
/// its family's ([`Family::part_name`]); a step ends early where a part
/// begins. The result, raw paths in µm, doesn't depend on the step sizes.
#[derive(Clone, Debug)]
pub struct GeneratorJob {
    generator: Generator,
    state: State,
}

impl GeneratorJob {
    /// Refuses an area [`check_area`] refuses and parameters the family's
    /// `check` refuses.
    pub fn new(generator: Generator, area: Rect) -> Result<Self, GeneratorError> {
        check_area(area)?;
        generator.check()?;
        let state = match generator {
            Generator::Chladni(p) => State::Chladni(chladni::job(p, area)?),
        };
        Ok(GeneratorJob { generator, state })
    }

    pub fn generator(&self) -> Generator {
        self.generator
    }

    /// The units a job of `generator` over `area` has in all
    /// ([`Progress::total`]), without making it; refuses what
    /// [`GeneratorJob::new`] refuses.
    pub fn units(generator: Generator, area: Rect) -> Result<u32, GeneratorError> {
        check_area(area)?;
        match generator {
            Generator::Chladni(p) => chladni::units(p, area),
        }
    }

    pub fn progress(&self) -> Progress {
        match &self.state {
            State::Chladni(job) => job.progress(),
        }
    }

    /// The paths made so far: whole contours, level by level.
    pub fn paths(&self) -> &Paths {
        match &self.state {
            State::Chladni(job) => job.paths(),
        }
    }
}

impl Job for GeneratorJob {
    type Output = Paths;

    fn step(&mut self, n: u32) -> Progress {
        match &mut self.state {
            State::Chladni(job) => job.step(n),
        }
    }

    fn finish(self) -> Paths {
        match self.state {
            State::Chladni(job) => job.finish(),
        }
    }
}

/// A generator's paths over `area` in one go.
pub fn generate(generator: Generator, area: Rect) -> Result<Paths, GeneratorError> {
    Ok(GeneratorJob::new(generator, area)?.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::MAX_COORD;
    use crate::profile::Profile;
    use std::vec::Vec;

    fn kit() -> Rect {
        Profile::a3().picture
    }

    #[test]
    fn the_result_does_not_depend_on_the_step_size() {
        let g = Family::Chladni.vary(4);
        let once = generate(g, kit()).unwrap();
        assert!(once.len() > 100);
        // 404 / 1.5 → 269 cells across, 281 / 1.5 → 187 down: 188 rows of
        // values, then 13 levels of 187 rows of cells.
        let total = 188 + 13 * 187;
        for n in [1, 2, 7, 187, 188, 189, 269, 1_000, 65_521, u32::MAX] {
            let mut job = GeneratorJob::new(g, kit()).unwrap();
            let mut last = job.step(0);
            assert_eq!(last, Progress { done: 0, total, finished: false, part: 0 });
            assert_eq!(GeneratorJob::units(g, kit()), Ok(total));
            let mut parts = std::vec![last.part];
            while !last.finished {
                let p = job.step(n);
                assert!(p.done > last.done, "step {n}: {last:?} → {p:?}");
                assert!(p.done - last.done <= n, "step {n}: {last:?} → {p:?}");
                assert_eq!(p.total, total);
                // A step never runs into the next part.
                assert!(last.part == p.part || p.done == 188 || p.finished, "step {n}: {last:?} → {p:?}");
                if parts.last() != Some(&p.part) {
                    parts.push(p.part);
                }
                last = p;
            }
            assert_eq!(parts, [0, 1, 2], "step {n}");
            assert_eq!(last.done, total);
            assert_eq!(job.finish(), once, "step size {n}");
        }
        // Finishing part way through runs the rest.
        let mut job = GeneratorJob::new(g, kit()).unwrap();
        // The values, then two levels and a bit.
        assert_eq!(job.step(500).done, 188);
        assert_eq!(job.step(400).done, 588);
        let made = job.paths().len();
        assert!(made > 0 && made < once.len());
        assert_eq!(job.finish(), once);
    }

    #[test]
    fn the_paths_stay_in_the_area() {
        for g in [Family::Chladni.defaults(), Family::Chladni.vary(1)] {
            let area = Rect::new(-12_345, 6_789, 150_000, 99_999);
            let paths = generate(g, area).unwrap();
            assert!(!paths.is_empty());
            assert!(paths.iter().all(|p| p.pen == 0 && p.points.iter().all(|&q| area.contains(q))));
            // The grid's edges are the area's: some lines end on them.
            let b = paths.bounds().unwrap();
            assert_eq!((b.x0, b.y0, b.x1, b.y1), (area.x0, area.y0, area.x1, area.y1));
        }
    }

    #[test]
    fn areas_out_of_range_are_refused() {
        let at = |w: i32, h: i32| Rect::new(1_000, 2_000, 1_000 + w, 2_000 + h);
        let g = Family::Chladni.defaults();
        for ok in [at(MIN_SIDE_UM, MIN_SIDE_UM), at(MAX_SIDE_UM, MAX_SIDE_UM), kit()] {
            assert_eq!(check_area(ok), Ok(()), "{ok:?}");
            // units() is the job's total, without making it.
            let job = GeneratorJob::new(g, ok).unwrap();
            assert_eq!(GeneratorJob::units(g, ok), Ok(job.progress().total), "{ok:?}");
        }
        let far = Rect::new(MAX_COORD - 20_000, 0, MAX_COORD + 1, 20_000);
        for bad in [at(MIN_SIDE_UM - 1, 50_000), at(50_000, MAX_SIDE_UM + 1), at(-20_000, 20_000), at(0, 0), far] {
            assert_eq!(check_area(bad), Err(GeneratorError::Area(bad)), "{bad:?}");
            assert_eq!(GeneratorJob::new(g, bad).unwrap_err(), GeneratorError::Area(bad));
            // units() refuses what new() refuses, though a 9.999 mm side
            // still makes a grid.
            assert_eq!(GeneratorJob::units(g, bad), Err(GeneratorError::Area(bad)), "{bad:?}");
        }
        // Past i32's range in width, without overflowing.
        assert!(check_area(Rect::new(i32::MIN, 0, i32::MAX, 20_000)).is_err());
        assert_eq!(
            std::format!("{}", GeneratorError::Area(at(9_500, 400_000))),
            "the area, 9.5 by 400 mm from (1, 2) mm: a generator takes 10 to 1200 mm a side, within ±2^30 µm"
        );
    }

    #[test]
    fn parameters_are_checked_before_the_job_starts() {
        let bad = Generator::Chladni(chladni::Params { n: 2, m: 2, levels: 3 });
        assert_eq!(GeneratorJob::new(bad, kit()).unwrap_err(), GeneratorError::SameModes { mode: 2 });
        assert_eq!(generate(bad, kit()).unwrap_err(), bad.check().unwrap_err());
        // units() refuses them too (lp gen checks with it before it prints
        // anything), each with new()'s error.
        let range = |name, value, min, max| GeneratorError::Range { name, value, min, max };
        for (params, error) in [
            ((2, 2, 3), GeneratorError::SameModes { mode: 2 }),
            ((0, 7, 7), range("n", 0, 1, chladni::MAX_MODE)),
            ((3, 21, 7), range("m", 21, 1, chladni::MAX_MODE)),
            ((3, 7, 21), range("levels", 21, 0, chladni::MAX_LEVELS)),
        ] {
            let (n, m, levels) = params;
            let g = Generator::Chladni(chladni::Params { n, m, levels });
            assert_eq!(GeneratorJob::new(g, kit()).unwrap_err(), error, "{params:?}");
            assert_eq!(GeneratorJob::units(g, kit()), Err(error), "{params:?}");
        }
    }

    #[test]
    fn families_name_themselves_and_their_parts() {
        for (i, f) in Family::ALL.into_iter().enumerate() {
            assert_eq!(Family::from_name(f.name()), Some(f));
            assert_eq!(f.index(), i as u32);
            assert_eq!(f.defaults().family(), f);
            assert_eq!(f.vary(7).family(), f);
            let names: Vec<&str> = (0..=f.parts()).map(|p| f.part_name(p)).collect();
            assert_eq!(names.last(), Some(&"done"));
            assert!(names[..names.len() - 1].iter().all(|n| *n != "done"));
        }
        assert_eq!(Family::from_name("cylinder"), None);
        assert_eq!(Family::Chladni.part_name(0), "values");
        assert_eq!(Family::Chladni.part_name(1), "contours");
        assert_eq!(Family::Chladni.defaults(), Generator::Chladni(chladni::Params::DEFAULT));
        assert_eq!(Family::Chladni.vary(1).label(), "Chladni, modes n = 5, m = 8, 11 contour levels");
    }

    #[test]
    fn a_family_s_parameters_are_its_check_s() {
        for f in Family::ALL {
            let defaults = f.defaults();
            let values = defaults.values();
            assert_eq!(values.len(), f.params().len());
            assert_eq!(Generator::from_values(f, &values), Some(defaults));
            assert_eq!(Generator::from_values(f, &values[1..]), None);
            assert_eq!(Generator::from_values(f, &[values.as_slice(), &[1]].concat()), None);
            // Each parameter's bounds are what check() holds it to, the
            // others at their defaults.
            for (i, p) in f.params().iter().enumerate() {
                let with = |v: u32| {
                    let mut values = values.clone();
                    values[i] = v;
                    Generator::from_values(f, &values).unwrap().check()
                };
                assert_eq!(with(p.min), Ok(()), "{p:?}");
                assert_eq!(with(p.max), Ok(()), "{p:?}");
                let range = |value| Err(GeneratorError::Range { name: p.name, value, min: p.min, max: p.max });
                if p.min > 0 {
                    assert_eq!(with(p.min - 1), range(p.min - 1), "{p:?}");
                }
                assert_eq!(with(p.max + 1), range(p.max + 1), "{p:?}");
            }
        }
        let names: Vec<&str> = Family::Chladni.params().iter().map(|p| p.name).collect();
        assert_eq!(names, ["n", "m", "levels"]);
        assert_eq!(Generator::Chladni(chladni::Params { n: 2, m: 9, levels: 6 }).values(), [2, 9, 6]);
    }
}

//! A picture's way through the engine (PLAN.md §3): its paths and its
//! caption through the composer (clip, simplify, cap) and order, as one
//! resumable job, [`ComposeJob`]. The motion planner ([`crate::plan`]) and
//! the ink preview ([`crate::ink`]) take its result.

use core::fmt;

use crate::compose::{ComposeOptions, Prepare};
use crate::geom::Point;
use crate::job::{Job, Progress};
use crate::ledger::Ledger;
use crate::order::{OrderJob, OrderOptions};
use crate::paths::{Paths, Pen};
use crate::profile::Profile;

/// How a picture is composed and ordered. The caption is neither simplified
/// nor held to the minimum run: its strokes are set to the micrometre
/// already, and most are shorter than the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub compose: ComposeOptions,
    pub order: OrderOptions,
}

impl Options {
    pub const DEFAULT: Options = Options { compose: ComposeOptions::DEFAULT, order: OrderOptions::DEFAULT };
}

impl Default for Options {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Why a picture can't be composed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComposeError {
    /// The profile can't be used ([`Profile::check`]).
    Profile(&'static str),
    /// A path uses a pen the profile doesn't have.
    Pen { pen: Pen, pens: usize },
}

impl fmt::Display for ComposeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            ComposeError::Profile(why) => write!(f, "the profile: {why}"),
            ComposeError::Pen { pen, pens } => {
                write!(f, "pen {pen}: the profile has {pens} pen{}", if pens == 1 { "" } else { "s" })
            }
        }
    }
}

#[derive(Clone, Debug)]
enum Stage {
    /// Clip, simplify and cap, path by path: first the caption's paths into
    /// the area, so that its ink is counted before the picture's and the
    /// picture can't crowd it out, then the picture's into the picture's
    /// rectangle.
    Prepare(Preparing),
    Order(OrderJob),
    /// Only while moving from one stage to the next.
    Moving,
}

#[derive(Clone, Debug)]
struct Preparing {
    picture: Paths,
    caption: Paths,
    /// The next path, counting the caption's and then the picture's.
    next: usize,
    /// The points of the paths before `next`.
    done: u32,
    /// The paths the caption made, once it is prepared (0 before).
    caption_made: usize,
    for_picture: Prepare,
    for_caption: Prepare,
    ledger: Ledger,
    out: Paths,
}

impl Preparing {
    fn paths(&self) -> usize {
        self.picture.len() + self.caption.len()
    }

    fn points(&self) -> u32 {
        clamp(self.picture.point_count() + self.caption.point_count())
    }

    /// The next path's points.
    fn cost(&self) -> usize {
        let i = self.next;
        if i < self.caption.len() {
            self.caption.path(i).points.len()
        } else {
            self.picture.path(i - self.caption.len()).points.len()
        }
    }

    /// The paths the order job will be given, estimated: the caption's
    /// count until it is prepared, then the paths it made; and the picture's
    /// count until its first path is prepared, then the paths it made so far
    /// projected over its points. Apart, since a caption makes a path every
    /// few points and a picture far fewer.
    fn projected(&self) -> u32 {
        if self.next < self.caption.len() {
            return clamp(self.paths());
        }
        let picture_done = (self.done as u64).saturating_sub(self.caption.point_count() as u64);
        let made = (self.out.len() - self.caption_made) as u64;
        // Before the picture's first path, its count.
        let picture =
            (made * self.picture.point_count() as u64).checked_div(picture_done).unwrap_or(self.picture.len() as u64);
        (self.caption_made as u64 + picture).min(u32::MAX as u64) as u32
    }

    fn prepare_next(&mut self) {
        let i = self.next;
        let (prepare, p) = if i < self.caption.len() {
            (&mut self.for_caption, self.caption.path(i))
        } else {
            (&mut self.for_picture, self.picture.path(i - self.caption.len()))
        };
        prepare.path(p.pen, p.points, &mut self.ledger, &mut self.out);
        self.done = self.done.saturating_add(clamp(p.points.len()));
        self.next += 1;
        if self.next == self.caption.len() {
            self.caption_made = self.out.len();
        }
    }
}

/// A picture through the composer and order, in steps.
///
/// Part 0 prepares the paths: a unit is one input point, and a path is
/// never split, so a step that starts on a path with more than `n` points
/// runs that path whole and reports more than `n` units. The order job's
/// parts follow, numbered from 1 ([`OrderJob`]'s part + 1). The result is
/// the picture in drawing order, no 5 mm cell over its ink cap.
#[derive(Clone, Debug)]
pub struct ComposeJob {
    stage: Stage,
    /// Units done in the prepare stage, once it is left.
    prepared: u32,
    from: Point,
    to: Point,
    options: OrderOptions,
}

impl ComposeJob {
    /// The picture's paths and the caption's (set in its box already, as
    /// [`crate::caption::caption`] does), for `profile`. Refuses a profile
    /// that fails [`Profile::check`] and a pen the profile doesn't have.
    pub fn new(picture: Paths, caption: Paths, profile: &Profile, options: Options) -> Result<Self, ComposeError> {
        profile.check().map_err(ComposeError::Profile)?;
        for p in picture.iter().chain(caption.iter()) {
            if profile.pen(p.pen).is_none() {
                return Err(ComposeError::Pen { pen: p.pen, pens: profile.pens.len() });
            }
        }
        let caption_options = ComposeOptions { simplify_um: 0, min_run_um: 0 };
        let out = Paths::with_capacity(picture.len() + caption.len(), picture.point_count() + caption.point_count());
        let mut job = ComposeJob {
            stage: Stage::Prepare(Preparing {
                picture,
                caption,
                next: 0,
                done: 0,
                caption_made: 0,
                for_picture: Prepare::new(profile.picture, options.compose),
                for_caption: Prepare::new(profile.area, caption_options),
                ledger: profile.ledger(),
                out,
            }),
            prepared: 0,
            from: profile.start,
            to: profile.park,
            options: options.order,
        };
        job.settle();
        Ok(job)
    }

    /// The name of a part, as [`ComposeJob::progress`] numbers them: part 0
    /// prepares, then the order job's parts.
    pub fn part_name(part: u32) -> &'static str {
        match part {
            0 => "clip, simplify, cap",
            1 => "merge",
            2 => "greedy order",
            3 => "2-opt lists",
            4 => "2-opt",
            5 => "join",
            _ => "done",
        }
    }

    /// Moves on to the order job once every path is prepared.
    fn settle(&mut self) {
        if let Stage::Prepare(p) = &self.stage
            && p.next == p.paths()
        {
            let Stage::Prepare(p) = core::mem::replace(&mut self.stage, Stage::Moving) else { unreachable!() };
            self.prepared = p.done;
            self.stage = Stage::Order(OrderJob::new(p.out, p.ledger, self.from, Some(self.to), self.options));
        }
    }

    pub fn progress(&self) -> Progress {
        match &self.stage {
            Stage::Prepare(p) => {
                // The order job's units, as it will count them at first, for
                // the paths this stage is on course to make: so the total
                // hardly moves when the order job takes over.
                let order = OrderJob::first_total(p.projected(), self.options);
                Progress { done: p.done, total: p.points().saturating_add(order), finished: false, part: 0 }
            }
            Stage::Order(job) => {
                let p = job.progress();
                Progress {
                    done: self.prepared.saturating_add(p.done),
                    total: self.prepared.saturating_add(p.total),
                    finished: p.finished,
                    part: 1 + p.part,
                }
            }
            Stage::Moving => unreachable!(),
        }
    }

    /// Runs what is left, and returns the result with its ledger: the ink
    /// of every 5 mm cell, exactly that of the result.
    pub fn finish_with_ledger(mut self) -> (Paths, Ledger) {
        while matches!(self.stage, Stage::Prepare(_)) {
            self.step(u32::MAX);
        }
        let Stage::Order(job) = self.stage else { unreachable!() };
        job.finish_with_ledger()
    }
}

fn clamp(n: usize) -> u32 {
    n.min(u32::MAX as usize) as u32
}

impl Job for ComposeJob {
    type Output = Paths;

    /// Ends early where the order job begins, and where its parts change.
    fn step(&mut self, n: u32) -> Progress {
        match &mut self.stage {
            Stage::Prepare(p) => {
                let mut left = n as usize;
                let mut first = true;
                while p.next < p.paths() {
                    let cost = p.cost();
                    // A path is never split: one longer than the step runs
                    // whole, if it comes first.
                    if cost > left && !(first && left > 0) {
                        break;
                    }
                    p.prepare_next();
                    left = left.saturating_sub(cost);
                    first = false;
                }
                self.settle();
            }
            Stage::Order(job) => {
                job.step(n);
            }
            Stage::Moving => unreachable!(),
        }
        self.progress()
    }

    fn finish(self) -> Paths {
        self.finish_with_ledger().0
    }
}

/// A picture composed and ordered in one go.
pub fn compose(picture: Paths, caption: Paths, profile: &Profile, options: Options) -> Result<Paths, ComposeError> {
    Ok(ComposeJob::new(picture, caption, profile, options)?.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Rect;
    use crate::golden::picture::{profile, test_caption, test_picture};
    use crate::ledger::Ledger;
    use std::vec::Vec;

    fn job(walks: u32) -> ComposeJob {
        let p = profile();
        ComposeJob::new(test_picture(walks), test_caption(&p), &p, Options::DEFAULT).unwrap()
    }

    #[test]
    fn the_result_does_not_depend_on_the_step_size() {
        let (once, ledger) = job(150).finish_with_ledger();
        assert!(once.len() > 100);
        let longest = test_picture(150).iter().map(|p| p.points.len() as u32).max().unwrap();
        for n in [1, 2, 13, 199, 200, 1_000, 65_521, u32::MAX] {
            let mut j = job(150);
            let mut last = j.step(0);
            assert_eq!((last.done, last.part, last.finished), (0, 0, false));
            while !last.finished {
                let p = j.step(n);
                assert!(p.done > last.done || p.part != last.part, "step {n}: {last:?} → {p:?}");
                assert!(p.done - last.done <= n.max(longest), "step {n}: {last:?} → {p:?}");
                last = p;
            }
            assert_eq!(last.done, last.total);
            let (paths, l) = j.finish_with_ledger();
            assert_eq!(paths, once, "step size {n}");
            assert_eq!(l, ledger, "step size {n}");
        }
    }

    #[test]
    fn the_result_is_inside_the_picture_or_the_caption_box_and_within_the_cap() {
        let p = profile();
        let caption = test_caption(&p);
        let caption_box = caption.bounds().unwrap();
        let (out, ledger) = job(300).finish_with_ledger();
        let inside = |r: Rect, q: &[Point]| q.iter().all(|&q| r.contains(q));
        for path in out.iter() {
            assert!(inside(p.picture, path.points) || inside(caption_box, path.points), "{path:?}");
        }
        let measured = Ledger::measure(p.grid(), &p.caps(), &out);
        assert_eq!(measured, ledger, "the ledger handed back is the result's");
        assert_eq!(measured.cells_over(), 0);
        // The test picture's centre goes to the cap.
        assert!(measured.max_fill() > crate::ledger::FULL * 9 / 10, "{}", measured.max_fill());
        // Pens one after the other.
        let pens: Vec<Pen> = out.iter().map(|q| q.pen).collect();
        assert!(pens.windows(2).all(|w| w[0] <= w[1]));
        // Every caption stroke is drawn: the caption isn't in the picture's
        // cells, and isn't simplified.
        let caption_points: usize = out.iter().filter(|q| inside(caption_box, q.points)).map(|q| q.points.len()).sum();
        assert!(caption_points >= caption.point_count() - caption.len(), "{caption_points}");
    }

    #[test]
    fn a_pen_the_profile_lacks_is_refused() {
        let p = profile();
        let mut picture = Paths::new();
        picture.push(0, &[Point::new(10_000, 10_000), Point::new(20_000, 20_000)]);
        picture.push(7, &[Point::new(10_000, 10_000)]);
        let e = ComposeJob::new(picture, Paths::new(), &p, Options::DEFAULT).unwrap_err();
        assert_eq!(e, ComposeError::Pen { pen: 7, pens: 2 });
        assert_eq!(std::format!("{e}"), "pen 7: the profile has 2 pens");
        let mut caption = Paths::new();
        caption.push(2, &[Point::new(10_000, 291_000)]);
        assert!(ComposeJob::new(Paths::new(), caption, &p, Options::DEFAULT).is_err());
    }

    #[test]
    fn a_profile_that_can_t_be_used_is_refused() {
        let refused = |change: fn(&mut Profile)| {
            let mut p = profile();
            change(&mut p);
            ComposeJob::new(Paths::new(), Paths::new(), &p, Options::DEFAULT).unwrap_err()
        };
        assert_eq!(refused(|p| p.cell = 0), ComposeError::Profile("its ink cell has no size"));
        assert_eq!(refused(|p| p.area = Rect::new(10, 0, 0, 10)), ComposeError::Profile("its area is empty"));
        assert_eq!(refused(|p| p.pens[1].cap_um = 0), ComposeError::Profile("a pen has an ink cap of 0"));
        assert_eq!(std::format!("{}", refused(|p| p.cell = -5)), "the profile: its ink cell has no size");
    }

    #[test]
    fn the_caption_s_ink_is_counted_first() {
        // A profile whose picture reaches into the caption's cells, and a
        // picture that fills them to the cap: the caption, prepared first,
        // keeps every stroke, and the picture is capped around it.
        let mut p = profile();
        p.picture.y1 = 293_000;
        // The caption in pen 0, whose cap is 45 mm a cell; the picture in
        // pen 1, 500 mm a cell, over its cap of 300.
        let caption = crate::caption::caption("Seed 2026, cap first", p.caption, 2_500, crate::caption::Align::Left, 0);
        let mut picture = Paths::new();
        for k in 0..100 {
            picture.push(1, &[Point::new(8_000, 290_100 + 20 * k), Point::new(412_000, 290_100 + 20 * k)]);
        }
        let length = |paths: &Paths, pen: Pen| -> f64 {
            let pen_paths = paths.iter().filter(|q| q.pen == pen);
            pen_paths.flat_map(|q| q.points.windows(2).map(|w| w[0].dist(w[1]))).sum()
        };
        let (out, ledger) = compose_with_ledger(picture, caption.clone(), &p);
        assert!(length(&out, 0) >= length(&caption, 0), "{} of {}", length(&out, 0), length(&caption, 0));
        assert!(length(&out, 1) < 0.7 * 100.0 * 404_000.0);
        assert_eq!(ledger.cells_over(), 0);
        // Filled to within a minimum run of the cap.
        assert!(ledger.max_fill() > crate::ledger::FULL * 9 / 10, "{}", ledger.max_fill());
    }

    #[test]
    fn the_caption_has_no_minimum_run() {
        // With a cap so small the caption alone reaches it, the caption
        // keeps every run the cap leaves, however short: more than the
        // picture's options would keep.
        let mut p = profile();
        p.pens[0].cap_um = 4_000;
        let caption = crate::caption::caption("Seed 2026", p.caption, 2_500, crate::caption::Align::Left, 0);
        let length =
            |paths: &Paths| -> f64 { paths.iter().flat_map(|q| q.points.windows(2).map(|w| w[0].dist(w[1]))).sum() };
        let (out, _) = compose_with_ledger(Paths::new(), caption.clone(), &p);
        let as_picture = {
            let (mut ledger, mut kept) = (p.ledger(), Paths::new());
            let mut prepare = Prepare::new(p.area, ComposeOptions { simplify_um: 0, ..ComposeOptions::DEFAULT });
            for q in caption.iter() {
                prepare.path(q.pen, q.points, &mut ledger, &mut kept);
            }
            kept
        };
        assert!(length(&out) > length(&as_picture), "{} against {}", length(&out), length(&as_picture));
        assert!(length(&out) < length(&caption));
    }

    fn compose_with_ledger(picture: Paths, caption: Paths, p: &Profile) -> (Paths, Ledger) {
        ComposeJob::new(picture, caption, p, Options::DEFAULT).unwrap().finish_with_ledger()
    }

    #[test]
    fn the_total_stays_steady_while_preparing() {
        // The caption makes a path every few points and the picture far
        // fewer: projected apart, the total stays within a fifth of the
        // order job's first, through the caption and the picture.
        for walks in [3, 40, 300] {
            let mut j = job(walks);
            let mut totals = Vec::new();
            let mut p = j.step(0);
            while p.part == 0 {
                totals.push(p.total);
                p = j.step(1);
            }
            for t in totals {
                let ratio = t as f64 / p.total as f64;
                assert!((0.8..1.25).contains(&ratio), "{walks} walks: {t} against {}", p.total);
            }
        }
    }

    #[test]
    fn the_total_hardly_moves_when_the_order_job_takes_over() {
        for walks in [40, 300] {
            let mut j = job(walks);
            let mut last = j.step(0);
            while last.part == 0 {
                let p = j.step(1);
                if p.part != 0 {
                    let change = (p.total as f64 - last.total as f64) / last.total as f64;
                    assert!(change.abs() < 0.01, "{walks} walks: {last:?} → {p:?}");
                }
                last = p;
            }
        }
    }

    #[test]
    fn nothing_in_gives_nothing_out() {
        let p = profile();
        let mut j = ComposeJob::new(Paths::new(), Paths::new(), &p, Options::DEFAULT).unwrap();
        // Nothing to prepare, and nothing to order.
        assert!(j.progress().part >= 1);
        while !j.step(100).finished {}
        assert!(j.finish().is_empty());
        assert!(compose(Paths::new(), Paths::new(), &p, Options::DEFAULT).unwrap().is_empty());
    }

    #[test]
    fn a_path_longer_than_the_step_runs_whole() {
        let p = profile();
        let mut picture = Paths::new();
        let long: Vec<Point> = (0..500).map(|i| Point::new(20_000 + 100 * i, 20_000 + (i % 7) * 300)).collect();
        picture.push(0, &[Point::new(30_000, 30_000), Point::new(31_000, 30_000)]);
        picture.push(0, &long);
        picture.push(0, &[Point::new(40_000, 40_000), Point::new(41_000, 40_000)]);
        let mut j = ComposeJob::new(picture, Paths::new(), &p, Options::DEFAULT).unwrap();
        // The first path fits; the long one waits for the next step.
        assert_eq!(j.step(10).done, 2);
        // Then it runs whole, though longer than the step.
        assert_eq!(j.step(10).done, 502);
        assert_eq!(j.step(10).done, 504);
        assert_eq!(j.progress().part, 1);
    }

    #[test]
    fn compose_is_the_job_in_one_go() {
        let p = profile();
        let a = compose(test_picture(80), test_caption(&p), &p, Options::DEFAULT).unwrap();
        assert_eq!(a, job(80).finish());
    }
}

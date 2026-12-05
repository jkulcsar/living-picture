//! The fingerprint's picture part: a test picture made from mulberry32 and
//! libm, through the compose job, the motion planner and the ink preview.
//!
//! Its profile and options are written out here rather than taken from
//! [`Profile::a3`] and the defaults, which are S1's assumptions and will be
//! refitted (S2, S5): the fingerprint checks the arithmetic, so it shouldn't
//! move when they do.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use core::f64::consts::TAU;
use core::fmt::Write as _;

use super::canonical_bits;
use crate::caption::{self, Align};
use crate::compose::ComposeOptions;
use crate::geom::{Point, Rect};
use crate::hash::{Fnv1a32, fnv1a32};
use crate::ink;
use crate::job::{Job, Progress};
use crate::ledger::FULL;
use crate::ledger::Ledger;
use crate::order::{self, OrderOptions};
use crate::paths::{Paths, Pen};
use crate::picture::{ComposeJob, Options};
use crate::plan;
use crate::profile::{Ink, Limits, Motion, PenProfile, Profile};
use crate::rand::Mulberry32;

/// The test picture's seed.
pub const SEED: u32 = 2026;

/// The caption set under the test picture.
pub const CAPTION: &str = "Living Picture, golden test picture, seed 2026";

/// The caption's cap height, µm.
pub const CAPTION_HEIGHT_UM: u32 = 2_500;

/// The ink preview's resolution.
pub const PX_PER_MM: u32 = 2;

/// The fingerprint's profile: an A3 sheet with S1's assumed pens, paper and
/// motion, written out.
pub fn profile() -> Profile {
    let area = Rect::mm(0, 0, 420, 297);
    Profile {
        area,
        picture: area.inset(8_000),
        caption: Rect::mm(8, 290, 404, 5),
        cell: 5_000,
        pens: alloc::vec![
            PenProfile { width_um: 300, cap_um: 45_000, ink: Ink { absorb: [2.395, 2.395, 2.391] } },
            PenProfile { width_um: 350, cap_um: 300_000, ink: Ink { absorb: [2.700, 2.292, 0.496] } },
        ],
        paper: [248, 247, 243],
        motion: Motion {
            draw: Limits { v: 50.0, a: 200.0 },
            travel: Limits { v: 60.0, a: 400.0 },
            junction_deviation: 0.05,
            pen_down: 0.12,
            pen_up: 0.12,
        },
        start: Point::new(0, 297_000),
        park: Point::new(0, 297_000),
    }
}

/// The fingerprint's options: S1's defaults, written out. Order keeps every
/// path, as the app's compose job does, so dots go through order, the plan
/// and the preview; the drop stage gets its own print ([`DROP_UM`]).
pub fn options() -> Options {
    Options {
        compose: ComposeOptions { simplify_um: 100, min_run_um: 2_000 },
        order: OrderOptions { merge_um: 50, min_length_um: 0, join_um: 300, neighbours: 16 },
    }
}

/// The drop print's bound: the composed picture less its paths under
/// 0.5 mm, as order's drop stage leaves it ([`order::drop_short`]).
pub const DROP_UM: u32 = 500;

/// Makes the test picture walk by walk. Walk `i` (mulberry32 from [`SEED`],
/// drawn in this order):
/// - a dot (one point) when `i % 13 == 12`, anywhere in the picture's
///   rectangle;
/// - otherwise a walk that starts uniformly within ±240 × ±168 mm of the
///   area's centre, so that some start outside the picture and are clipped,
///   and takes 20–199 points with steps of 0.2–2 mm, turning by up to ±0.4
///   radians a step;
/// - but every tenth (`i % 10 == 7`, so pen 0) starts within ±3 × ±2.1 mm
///   of the centre and takes steps of 0.05–0.2 mm, turning by up to ±0.8
///   radians, so that it stays there and the centre's cells reach the ink
///   cap;
/// - and when `i % 11 == 10` the walk is two points 0.1 mm apart, for the
///   drop print to drop;
/// - every fifth walk (`i % 5 == 4`) is drawn with pen 1, the others with
///   pen 0;
/// - every seventh (`i % 7 == 6`) is cut into three pieces that share their
///   ends, the middle one reversed, and the pieces come after all the other
///   walks, the last walk's first: order merges them back.
#[derive(Clone, Debug)]
pub struct Maker {
    rng: Mulberry32,
    i: u32,
    walks: u32,
    out: Paths,
    pieces: Vec<(Pen, Vec<Point>)>,
    points: Vec<Point>,
}

impl Maker {
    pub fn new(walks: u32) -> Self {
        Self { rng: Mulberry32::new(SEED), i: 0, walks, out: Paths::new(), pieces: Vec::new(), points: Vec::new() }
    }

    /// Walks made so far.
    pub fn made(&self) -> u32 {
        self.i
    }

    pub fn is_done(&self) -> bool {
        self.i == self.walks
    }

    /// Makes at most `n` more walks; returns how many.
    pub fn step(&mut self, n: u32) -> u32 {
        let k = n.min(self.walks - self.i);
        for _ in 0..k {
            self.walk();
        }
        k
    }

    fn walk(&mut self) {
        let i = self.i;
        self.i += 1;
        let r = &mut self.rng;
        let pen: Pen = if i % 5 == 4 { 1 } else { 0 };
        if i % 13 == 12 {
            let x = 8.0 + r.next_f64() * 404.0;
            let y = 8.0 + r.next_f64() * 281.0;
            self.out.push(pen, &[Point::from_mm(x, y)]);
            return;
        }
        let (cx, cy) = (210.0, 148.5);
        let dense = i % 10 == 7;
        let spread = if dense { 3.0 } else { 240.0 };
        let mut x = cx + (r.next_f64() * 2.0 - 1.0) * spread;
        let mut y = cy + (r.next_f64() * 2.0 - 1.0) * spread * 0.7;
        let mut angle = r.next_f64() * TAU;
        let tiny = i % 11 == 10;
        let n = if tiny { 2 } else { 20 + r.next_u32() % 180 };
        let step = match (tiny, dense) {
            (true, _) => 0.1,
            (false, true) => 0.05 + r.next_f64() * 0.15,
            (false, false) => 0.2 + r.next_f64() * 1.8,
        };
        let turn = if dense { 1.6 } else { 0.8 };
        let pts = &mut self.points;
        pts.clear();
        for _ in 0..n {
            pts.push(Point::from_mm(x, y));
            angle += (r.next_f64() - 0.5) * turn;
            x += step * libm::cos(angle);
            y += step * libm::sin(angle);
        }
        if i % 7 == 6 && pts.len() >= 4 {
            // Cut at a and b, 1 ≤ a < b ≤ len − 2: three pieces of two
            // points or more.
            let a = 1 + r.next_u32() as usize % (pts.len() - 3);
            let b = a + 1 + r.next_u32() as usize % (pts.len() - 2 - a);
            let mut middle = pts[a..=b].to_vec();
            middle.reverse();
            self.pieces.push((pen, pts[..=a].to_vec()));
            self.pieces.push((pen, middle));
            self.pieces.push((pen, pts[b..].to_vec()));
        } else {
            self.out.push(pen, pts);
        }
    }

    /// The picture, once every walk is made.
    pub fn finish(mut self) -> Paths {
        self.step(u32::MAX);
        for (pen, p) in self.pieces.iter().rev() {
            self.out.push(*pen, p);
        }
        self.out
    }
}

/// The test picture of `walks` walks.
pub fn test_picture(walks: u32) -> Paths {
    Maker::new(walks).finish()
}

/// The caption, set right-aligned in the profile's caption box with pen 0.
pub fn test_caption(profile: &Profile) -> Paths {
    caption::caption(CAPTION, profile.caption, CAPTION_HEIGHT_UM, Align::Right, 0)
}

/// Paths in the fingerprint: their counts and a hash of their `paths.bin`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PathsPrint {
    pub paths: u32,
    pub points: u32,
    pub fnv: u32,
}

impl PathsPrint {
    pub fn of(paths: &Paths) -> Self {
        Self { paths: paths.len() as u32, points: paths.point_count() as u32, fnv: fnv1a32(&paths.to_bin()) }
    }

    pub(crate) fn json(&self, s: &mut String) {
        let _ = write!(s, "{{\"paths\":{},\"points\":{},\"fnv\":\"{:08x}\"}}", self.paths, self.points, self.fnv);
    }
}

/// The ink of the composed picture's 5 mm cells, measured from its paths
/// ([`Ledger::measure`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LedgerPrint {
    /// The fullest cell, in units of which [`FULL`] is a full cell.
    pub max_fill: u64,
    /// Cells over the cap: 0, or the composer is wrong.
    pub cells_over: u32,
    /// Over every cell's ink, as eight bytes.
    pub fnv: u32,
    /// Whether the ledger the compose job handed back is this one: true, or
    /// the job's bookkeeping is wrong.
    pub agrees: bool,
}

impl LedgerPrint {
    /// The print of a measured ledger, against the one the compose job
    /// handed back.
    pub fn of(ledger: &Ledger, handed_back: &Ledger) -> Self {
        let mut h = Fnv1a32::new();
        for &v in ledger.fills() {
            h.write_u64(v);
        }
        LedgerPrint {
            max_fill: ledger.max_fill(),
            cells_over: ledger.cells_over() as u32,
            fnv: h.finish(),
            agrees: ledger == handed_back,
        }
    }

    /// The composed picture's ledger, measured, against the one the
    /// compose job handed back.
    pub fn of_composed(composed: &Paths, handed_back: &Ledger, profile: &Profile) -> Self {
        Self::of(&Ledger::measure(profile.grid(), &profile.caps(), composed), handed_back)
    }

    pub(crate) fn json(&self, s: &mut String) {
        let _ = write!(
            s,
            "{{\"max_fill\":{},\"full\":{FULL},\"cells_over\":{},\"fnv\":\"{:08x}\",\"agrees\":{}}}",
            self.max_fill, self.cells_over, self.fnv, self.agrees
        );
    }
}

/// The composed picture's plan.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlanPrint {
    pub segments: u32,
    pub pen_events: u32,
    /// Over every field of every segment, then every pen event: floats as
    /// their eight bytes, `down` as 0 or 1, a pen event's segment as four.
    pub fnv: u32,
    pub seconds: f64,
    pub draw_s: f64,
    pub travel_s: f64,
    pub pen_s: f64,
    pub draw_mm: f64,
    pub travel_mm: f64,
    pub lifts: u32,
    /// Whether [`plan::budget`], which keeps no segments, gives the same
    /// budget: true, or the two planners differ.
    pub budget_agrees: bool,
}

/// The composed picture's ink preview over the profile's area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InkPrint {
    pub px_per_mm: u32,
    pub width: u32,
    pub height: u32,
    /// Over each pen's density layer, pen by pen, each value as its four
    /// bytes.
    pub density: u32,
    /// Over the preview's RGBA bytes.
    pub rgba: u32,
}

/// The fingerprint's picture part.
#[derive(Clone, Debug, PartialEq)]
pub struct PicturePrint {
    pub walks: u32,
    pub input: PathsPrint,
    pub caption: PathsPrint,
    pub composed: PathsPrint,
    /// The composed picture less its paths under [`DROP_UM`].
    pub dropped: PathsPrint,
    pub ledger: LedgerPrint,
    pub plan: PlanPrint,
    pub ink: InkPrint,
}

impl PicturePrint {
    /// As JSON. Floats are strings of their shortest decimal form, which
    /// gives the float back exactly, so comparing the strings compares
    /// the bits.
    pub fn json(&self, s: &mut String) {
        let _ = write!(s, "{{\"walks\":{},\"seed\":{SEED},\"input\":", self.walks);
        self.input.json(s);
        let _ = write!(s, ",\"caption\":{{\"text\":\"{CAPTION}\",\"paths\":");
        let c = &self.caption;
        let _ = write!(s, "{},\"points\":{},\"fnv\":\"{:08x}\"}},\"composed\":", c.paths, c.points, c.fnv);
        self.composed.json(s);
        let _ = write!(s, ",\"dropped\":{{\"under_um\":{DROP_UM},\"paths\":");
        let d = &self.dropped;
        let _ = write!(s, "{},\"points\":{},\"fnv\":\"{:08x}\"}}", d.paths, d.points, d.fnv);
        s.push_str(",\"ledger\":");
        self.ledger.json(s);
        let p = &self.plan;
        let _ = write!(
            s,
            ",\"plan\":{{\"segments\":{},\"pen_events\":{},\"fnv\":\"{:08x}\",\"seconds\":\"{}\",\"draw_s\":\"{}\",\"travel_s\":\"{}\",\"pen_s\":\"{}\",\"draw_mm\":\"{}\",\"travel_mm\":\"{}\",\"lifts\":{},\"budget_agrees\":{}}}",
            p.segments,
            p.pen_events,
            p.fnv,
            p.seconds,
            p.draw_s,
            p.travel_s,
            p.pen_s,
            p.draw_mm,
            p.travel_mm,
            p.lifts,
            p.budget_agrees
        );
        let i = &self.ink;
        let _ = write!(
            s,
            ",\"ink\":{{\"px_per_mm\":{},\"width\":{},\"height\":{},\"density\":\"{:08x}\",\"rgba\":\"{:08x}\"}}}}",
            i.px_per_mm, i.width, i.height, i.density, i.rgba
        );
    }
}

/// The plan's print.
pub fn plan_print(paths: &Paths, profile: &Profile) -> PlanPrint {
    let plan = plan::plan(paths, &profile.motion, profile.start, Some(profile.park));
    let mut h = Fnv1a32::new();
    for s in &plan.segments {
        for v in [
            s.x0, s.y0, s.x1, s.y1, s.len, s.v0, s.v1, s.vp, s.acc, s.t_start, s.s_acc, s.s_cr, s.t_acc, s.t_cr,
            s.t_dec,
        ] {
            h.write_u64(canonical_bits(v));
        }
        h.write(&[s.down as u8]);
    }
    for e in &plan.pen {
        h.write_u64(canonical_bits(e.t));
        h.write(&[e.down as u8]);
        h.write_u32(e.segment);
    }
    let b = plan.budget;
    let alone = plan::budget(paths, &profile.motion, profile.start, Some(profile.park));
    PlanPrint {
        segments: plan.segments.len() as u32,
        pen_events: plan.pen.len() as u32,
        fnv: h.finish(),
        seconds: b.seconds,
        draw_s: b.draw_s,
        travel_s: b.travel_s,
        pen_s: b.pen_s,
        draw_mm: b.draw_mm,
        travel_mm: b.travel_mm,
        lifts: b.lifts,
        budget_agrees: alone == b,
    }
}

/// The ink preview's print, over the profile's area.
pub fn ink_print(paths: &Paths, profile: &Profile) -> InkPrint {
    let view = profile.area;
    let mut h = Fnv1a32::new();
    for (pen, p) in profile.pens.iter().enumerate() {
        let layer = ink::density(paths, pen as Pen, p.width_um, view, PX_PER_MM).expect("the golden preview fits");
        for v in layer {
            h.write_u32(v.to_bits());
        }
    }
    let preview = ink::preview(paths, profile, view, PX_PER_MM).expect("the golden preview fits");
    InkPrint {
        px_per_mm: PX_PER_MM,
        width: preview.width,
        height: preview.height,
        density: h.finish(),
        rgba: fnv1a32(&preview.rgba),
    }
}

/// The picture job's units for `walks`, estimated before the picture is
/// made: a unit a walk, about a hundred points and six order units a walk,
/// the plan and the preview.
pub fn estimate(walks: u32) -> u32 {
    walks.saturating_mul(107).saturating_add(2)
}

/// The compose job's parts: prepare, then the order job's five (merge,
/// greedy, the 2-opt's lists, the 2-opt, join). Its finished part is never
/// reported here: the picture job moves on first.
pub const COMPOSE_PARTS: u32 = 6;

/// Parts of the picture job, counted from its own start.
pub const PART_MAKE: u32 = 0;
pub const PART_COMPOSE: u32 = 1;
pub const PART_PLAN: u32 = PART_COMPOSE + COMPOSE_PARTS;
pub const PART_INK: u32 = PART_PLAN + 1;
pub const PART_DONE: u32 = PART_INK + 1;

/// The names of the picture job's parts.
pub fn part_name(part: u32) -> &'static str {
    match part {
        PART_MAKE => "picture: make",
        1 => "picture: clip, simplify, cap",
        2 => "picture: merge",
        3 => "picture: greedy order",
        4 => "picture: 2-opt lists",
        5 => "picture: 2-opt",
        6 => "picture: join",
        PART_PLAN => "picture: plan",
        PART_INK => "picture: ink",
        _ => "done",
    }
}

#[derive(Clone, Debug)]
enum Stage {
    Make(Maker),
    Compose {
        input: PathsPrint,
        caption: PathsPrint,
        job: Box<ComposeJob>,
    },
    Plan {
        input: PathsPrint,
        caption: PathsPrint,
        composed: Paths,
        dropped: PathsPrint,
        ledger: LedgerPrint,
    },
    Ink {
        input: PathsPrint,
        caption: PathsPrint,
        composed: Paths,
        dropped: PathsPrint,
        ledger: LedgerPrint,
        plan: PlanPrint,
    },
    Done(PicturePrint),
    Moving,
}

/// The picture part as a resumable job. Units: one walk made; the compose
/// job's units; one for the plan; one for the preview.
///
/// So the plan and the preview are a step each, whatever the step's size:
/// 0.7 s and 2.7 s on the Pi 1 for the golden picture, 10 and 19 ms on the
/// Mac. The progress bar waits on them, and a cancel waits until they end.
/// The step that ends the making also sets the caption, hashes the input
/// and builds the compose job.
#[derive(Clone, Debug)]
pub struct PictureJob {
    walks: u32,
    profile: Profile,
    stage: Stage,
    /// Units done in the stages left.
    done_before: u32,
}

impl PictureJob {
    pub fn new(walks: u32) -> Self {
        Self { walks, profile: profile(), stage: Stage::Make(Maker::new(walks)), done_before: 0 }
    }

    pub fn part(&self) -> u32 {
        match &self.stage {
            Stage::Make(_) => PART_MAKE,
            Stage::Compose { job, .. } => {
                let p = job.progress().part;
                debug_assert!(p < COMPOSE_PARTS || job.progress().finished);
                PART_COMPOSE + p.min(COMPOSE_PARTS - 1)
            }
            Stage::Plan { .. } => PART_PLAN,
            Stage::Ink { .. } => PART_INK,
            Stage::Done(_) => PART_DONE,
            Stage::Moving => unreachable!(),
        }
    }

    pub fn progress(&self) -> Progress {
        let (done, total) = match &self.stage {
            Stage::Make(m) => (m.made(), estimate(self.walks)),
            Stage::Compose { job, .. } => {
                let p = job.progress();
                (self.done_before + p.done, (self.done_before + p.total).saturating_add(2))
            }
            Stage::Plan { .. } => (self.done_before, self.done_before + 2),
            Stage::Ink { .. } => (self.done_before, self.done_before + 1),
            Stage::Done(_) => (self.done_before, self.done_before),
            Stage::Moving => unreachable!(),
        };
        Progress { done, total, finished: matches!(self.stage, Stage::Done(_)), part: self.part() }
    }

    /// Moves past every stage that has no work left.
    fn settle(&mut self) {
        loop {
            self.stage = match core::mem::replace(&mut self.stage, Stage::Moving) {
                Stage::Make(m) if m.is_done() => {
                    self.done_before = m.made();
                    let picture = m.finish();
                    let caption = test_caption(&self.profile);
                    let (input, caption_print) = (PathsPrint::of(&picture), PathsPrint::of(&caption));
                    let job = ComposeJob::new(picture, caption, &self.profile, options())
                        .expect("the test picture's pens are the profile's");
                    Stage::Compose { input, caption: caption_print, job: Box::new(job) }
                }
                Stage::Compose { input, caption, job } if job.progress().finished => {
                    self.done_before += job.progress().done;
                    let (composed, handed_back) = (*job).finish_with_ledger();
                    let mut measured = Ledger::measure(self.profile.grid(), &self.profile.caps(), &composed);
                    let ledger = LedgerPrint::of(&measured, &handed_back);
                    // From the measured ledger, so a job that undercounts
                    // shows as `agrees: false` rather than a panic here.
                    let dropped = PathsPrint::of(&order::drop_short(&composed, DROP_UM, &mut measured));
                    Stage::Plan { input, caption, composed, dropped, ledger }
                }
                busy => {
                    self.stage = busy;
                    return;
                }
            };
        }
    }

    pub fn step(&mut self, n: u32) -> Progress {
        if n > 0 {
            self.stage = match core::mem::replace(&mut self.stage, Stage::Moving) {
                Stage::Make(mut m) => {
                    m.step(n);
                    Stage::Make(m)
                }
                Stage::Compose { input, caption, mut job } => {
                    job.step(n);
                    Stage::Compose { input, caption, job }
                }
                Stage::Plan { input, caption, composed, dropped, ledger } => {
                    let plan = plan_print(&composed, &self.profile);
                    self.done_before += 1;
                    Stage::Ink { input, caption, composed, dropped, ledger, plan }
                }
                Stage::Ink { input, caption, composed, dropped, ledger, plan } => {
                    let ink = ink_print(&composed, &self.profile);
                    self.done_before += 1;
                    Stage::Done(PicturePrint {
                        walks: self.walks,
                        input,
                        caption,
                        composed: PathsPrint::of(&composed),
                        dropped,
                        ledger,
                        plan,
                        ink,
                    })
                }
                done => done,
            };
            self.settle();
        }
        self.progress()
    }

    pub fn finish(mut self) -> PicturePrint {
        while !self.progress().finished {
            self.step(u32::MAX);
        }
        let Stage::Done(print) = self.stage else { unreachable!() };
        print
    }
}

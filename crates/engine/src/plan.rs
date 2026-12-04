//! The motion planner and the budget (PLAN.md §3 "Motion planner", §9).
//!
//! Look-ahead with constant acceleration. Its seed is the runtime
//! benchmark's planner (`bench/runtime/rust/src/plan.rs`, specified in
//! `bench/runtime/README.md`, "The plan"), with a centripetal limit added.
//! Without that limit, a switch only the tests can reach, [`Planner`] is the
//! benchmark's twin for drawings with no corner within 0.081° of a reversal
//! (where the cosine c is over 0.999999): fed such a drawing, it gives the
//! same bits in every field of every segment. The benchmark's pinned
//! drawing, 200 × 300 points from seed 1, has no such corner. Its larger
//! drawings may: there the twin differs.
//!
//! For each path, in order:
//! - a pen-up travel from where the pen is to the path's first point, rest
//!   to rest at the travel limits (none if it is shorter than
//!   [`MIN_LENGTH`]);
//! - the pen goes down: an event at rest, `motion.pen_down` seconds;
//! - the path's segments at the drawing limits. Each corner gets the speed
//!   at which the pen could follow a circle at the drawing acceleration
//!   (`v² = a·r`), whichever circle is smaller: the one that cuts the corner
//!   by the junction deviation, and the one tangent to both segments at the
//!   middle of the shorter (the centripetal limit, taken over a baseline:
//!   see below). A backward and a forward pass then make every speed
//!   reachable from its neighbours', and the path starts and ends at rest;
//! - the pen lifts: `motion.pen_up` seconds at rest.
//!
//! After the last path, a travel to the park position, if there is one. A
//! one-point path is a pen down and up at that point.
//!
//! Each segment's speed is a trapezoid: it accelerates at `a` from `v0` to
//! the peak `vp`, cruises at `vp`, and brakes at `a` to `v1`. A short
//! segment has no cruise: a triangle.
//!
//! The planner works in millimetres and seconds (`f64`), as the benchmark
//! does; [`plan`] and [`budget`] convert paths from micrometres. It uses only
//! `+ − × ÷`, comparisons and `libm::sqrt` (correctly rounded), in the
//! benchmark's order, so every build gives the same bits.
//!
//! Four changes from the benchmark. Only the last changes its checksums:
//! - a segment shorter than [`MIN_LENGTH`] (for paths in µm, a repeated
//!   point) is skipped, and the corner is taken between the segments on
//!   either side of it. The benchmark kept it with no direction, which made
//!   each of its two corners a right angle: a reversal behind a repeated
//!   point went through at 4.9 mm/s instead of stopping;
//! - a reversal stops. The benchmark's `sin(θ/2) = √(½(1 − c))` loses its
//!   digits there. Rounding put the cosine c just over 1, and the benchmark
//!   took the square root of a negative number, which `f64::min` passed
//!   over: full speed through a reversal. Or it left c just under 1, and
//!   the reversal passed at a crawl of about 0.0003 mm/s. Near a reversal,
//!   `sin(θ/2)` here comes from the chord between the two directions. For
//!   an exact reversal that chord is rounding noise. Where the noise is
//!   small it counts as 0, and the pen stops at exactly 0; elsewhere the
//!   reversal passes at a speed of rounding noise (see `EXACT_REVERSAL`).
//!   The pinned drawing has no corner that sharp;
//! - the benchmark gave full speed to every corner within 0.16° of straight
//!   (`sin(θ/2) > 0.999999`). That is right only while the corner's bound
//!   there is above full speed, as it is for the profile's numbers. Here
//!   only a straight corner skips the bound, so it holds for any junction
//!   deviation;
//! - the centripetal limit, as in Klipper (`klippy/toolhead.py`). The
//!   junction deviation bounds the speed at a corner, but not along a curve
//!   drawn in short segments, whose corners each cut less than the
//!   deviation: the benchmark took a circle of 5 mm radius in 5° chords at
//!   full speed, 2.5 times the drawing acceleration sideways. With the
//!   limit, a curve's sideways acceleration stays within the drawing
//!   acceleration for the polygon as drawn, its angles taken over the
//!   baseline. A circle rounded to the micrometre may go about 10 % over
//!   against its ideal radius, since rounding moves its points. The limit
//!   makes the benchmark's drawing 17 % slower: 2,948 s against 2,516 s.
//!
//! The centripetal limit over a baseline. Rounded to the micrometre, a
//! straight line turns at each vertex by about 1.4 µm over the length of its
//! segments. Taken between a vertex's neighbours, the limit read that turn as
//! a curve: a line of 300 mm in steps of 0.1 mm took 7.9 s instead of
//! 6.25 s, and two vertices a few µm apart on a straight stroke cost a fifth
//! of a second. So the limit takes
//! its angle and its length from points at least [`CENTRIPETAL_BASELINE`]
//! from the vertex on each side. Where both neighbours are that far, these
//! are the vertex's own segments, as in Klipper. Where one is nearer, the
//! planner walks back along the path to the nearest point at least the
//! baseline away, and on likewise. It takes the limit's angle from the two
//! chords to those points, and its length as the shorter chord. If the two
//! points it reaches are nearer than the baseline to each other, the path
//! has turned back within the baseline (a stipple circle, a narrow U-turn),
//! and the vertex's own segments stand. Each walk
//! stops at the path's end, after four baselines of path, or after 1,024
//! points, and the point it reached counts, so a path can't make the walks
//! quadratic. A chord shorter than [`MIN_LENGTH`] stops the pen at that
//! vertex. The junction deviation's bound keeps the vertex's own segments,
//! so steps of a few µm, which rounding turns by many degrees, still slow
//! the pen: a straight line in steps of 5 µm takes up to 1.56 times as long
//! as one segment, and two vertices 1 µm apart up to 0.11 s.

use alloc::vec::Vec;

use crate::geom::{Point, UM_PER_MM};
use crate::paths::Paths;
use crate::profile::{Limits, Motion};

/// The shortest segment or travel, in mm: a picometre, the benchmark's
/// threshold. Anything shorter is skipped; for paths in µm, only repeated
/// points are.
pub const MIN_LENGTH: f64 = 1e-9;

/// The smallest junction deviation [`motion_is_valid`] accepts, in mm: a
/// nanometre. At 0, a point between collinear segments would stop the pen
/// or not by rounding chance. Its `sin(θ/2)` rounds to 1, or to the number
/// just under 1, and the corner's bound `a·δ·sin(θ/2) / (1 − sin(θ/2))` is
/// then full speed or 0. With δ at this floor, the bound just under 1 is
/// still about 9·10⁹·a mm²/s², far above any pen's speed squared.
pub const MIN_JUNCTION_DEVIATION: f64 = 1e-6;

/// The centripetal limit's baseline, in mm: it takes its angle from points
/// at least this far from the vertex on each side (the module's doc says
/// how). The reason is rounding. Points rounded to the micrometre make an
/// angle of about 1.4 µm / b over a baseline b, on a straight line too, and
/// at most twice that. The limit's bound for a small angle φ is about
/// `a·b / φ`: at 0.25 mm, 8,900 mm²/s² with the profile's motion, and 4,500
/// at twice the angle, both above its full speed's 2,500. A rounded
/// straight line is then drawn at full speed however finely it is sampled.
/// A motion much faster than the profile's would need a longer baseline,
/// at least `√(2.8 µm · v² / a)`.
///
/// So the limit holds for a curve whose features are larger than the
/// baseline (radii from about 0.5 mm). A wiggle tighter than that looks
/// straight over the baseline, and only the junction deviation bounds it,
/// as in the benchmark: a sine of 0.05 mm amplitude and 0.25 mm wavelength,
/// sampled every 0.01 mm, asks for about 100 times `a` sideways. The
/// composer's simplification to 0.1 mm (PLAN.md §3) is what keeps such
/// wiggles out of the planner.
pub const CENTRIPETAL_BASELINE: f64 = 0.25;

/// The baseline squared, a hair under: the walks compare squared distances
/// with it. A step of exactly 250 µm then counts as the baseline away
/// wherever it lies, though its mm values carry rounding (up to about 10⁻⁹
/// of it, even at 2³⁰ µm); a step of 249 µm has a square 0.8 % lower.
const NEAR_SQUARED: f64 = CENTRIPETAL_BASELINE * CENTRIPETAL_BASELINE * (1.0 - 4e-6);

/// How far a walk to a point the baseline away may go along the path: four
/// baselines of it.
const WALK_ARC: f64 = 4.0 * CENTRIPETAL_BASELINE;

/// How many points a walk may go past, at most: whichever bound comes
/// first stops it.
const WALK_POINTS: usize = 1_024;

/// Where `|u0 + u1|²`, the squared chord between a corner's two unit
/// directions, counts as 0: an exact reversal. The smallest real angle
/// between two vectors in µm on A3 is 3.8·10⁻¹² rad, a squared chord of
/// 1.4·10⁻²³, far above. For an exact reversal the chord is rounding noise,
/// and this catches it where the noise is small: where the segments are
/// long next to their points' coordinates, as in a reversal back to the
/// same point. Each point's mm value carries up to half an ulp of its
/// coordinate, so for short segments far from the origin the noise is
/// larger: a squared chord of up to 4.5·10⁻²² on A3 in steps of up to
/// 10 µm. Those reversals pass at a speed of rounding noise: about
/// 2·10⁻⁶ mm/s at most on A3, and up to about 10⁻⁴ mm/s near 2³⁰ µm. No
/// fixed threshold can do better in mm: a real corner on A3 can have a
/// squared chord under that noise.
const EXACT_REVERSAL: f64 = 1e-30;

/// One straight move with a trapezoidal speed profile: the benchmark's
/// segment, and whether the pen is down. Lengths in mm, speeds in mm/s,
/// times in seconds.
///
/// The phases hold to within rounding, as the benchmark computes them.
/// `t_acc`, `t_dec`, `s_acc` and the braking distance `len − s_acc − s_cr`
/// can be below 0, and `vp` below `v0` or `v1`, by a few ulps of the
/// speeds: about 10⁻¹⁵ with the profile's motion, more with faster motions.
/// They aren't clamped, since that would change the twin's bits. A consumer
/// compares them with a tolerance relative to the speeds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    /// At least [`MIN_LENGTH`].
    pub len: f64,
    /// The speed at the start and at the end.
    pub v0: f64,
    pub v1: f64,
    /// The peak speed: the cruise, if there is one.
    pub vp: f64,
    /// The acceleration, and the braking, in mm/s².
    pub acc: f64,
    /// When it starts, in seconds from the start of the plan.
    pub t_start: f64,
    /// The distance accelerating and the distance cruising. The rest,
    /// `len − s_acc − s_cr`, is braking.
    pub s_acc: f64,
    pub s_cr: f64,
    /// The time accelerating, cruising and braking.
    pub t_acc: f64,
    pub t_cr: f64,
    pub t_dec: f64,
    /// Drawing, or a pen-up travel.
    pub down: bool,
}

impl Segment {
    /// How long it takes: the sum the planner adds to its clock, in the
    /// same order, so `t_start + duration()` is the next one's `t_start`
    /// exactly.
    pub fn duration(&self) -> f64 {
        self.t_acc + self.t_cr + self.t_dec
    }
}

/// The pen going down or up, at rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PenEvent {
    /// When it starts. It takes `motion.pen_down` or `motion.pen_up`
    /// seconds.
    pub t: f64,
    pub down: bool,
    /// Where it falls among the segments: after `segments[segment − 1]`
    /// and before `segments[segment]`. Times alone leave that open when an
    /// event takes no time.
    pub segment: u32,
}

/// What a drawing costs (PLAN.md §3): the studio shows it, and the frame
/// plans its time with it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Budget {
    /// Everything: drawing, travel and pen events, in seconds. The
    /// planner's clock, so it equals `draw_s + travel_s + pen_s` only to
    /// within rounding.
    pub seconds: f64,
    /// Pen down, drawing.
    pub draw_s: f64,
    /// Pen up, travelling.
    pub travel_s: f64,
    /// Putting the pen down and lifting it.
    pub pen_s: f64,
    /// The line's length, in mm.
    pub draw_mm: f64,
    /// Pen-up travel, in mm.
    pub travel_mm: f64,
    /// Pen lifts: one per path.
    pub lifts: u32,
    /// Segments planned, drawing and travel.
    pub segments: u32,
}

impl Budget {
    pub fn minutes(&self) -> f64 {
        self.seconds / 60.0
    }
}

/// A drawing's motion: segments and pen events in time order, and the
/// budget.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// Drawing and travel, one after the other: each starts where and when
    /// the one before ended, but for the pen events between them.
    pub segments: Vec<Segment>,
    /// Down before each path's segments, up after them.
    pub pen: Vec<PenEvent>,
    pub budget: Budget,
}

/// The plan of `paths` (in drawing order, in µm) from `start`, ending with
/// a travel to `park` if it is given. Points become mm as `x / 1000`.
///
/// A step's length comes from its points' mm values, so it carries their
/// rounding: about 6·10⁻¹¹ of a 1 µm step on A3, and 2.3·10⁻⁷ of one at
/// 2³⁰ µm, the far end of the coordinates. Summed lengths, such as the
/// budget's `draw_mm`, carry it too.
///
/// `motion` should pass [`motion_is_valid`]: anything else gives
/// meaningless numbers, though never a panic.
pub fn plan(paths: &Paths, motion: &Motion, start: Point, park: Option<Point>) -> Plan {
    let (x, y) = mm(start);
    let mut p = Planner::new(motion, x, y);
    // At most one segment per point (a travel to a path's first point, then
    // one to each of the others), and the way to park.
    p.out.segments.reserve(paths.point_count() + 1);
    p.out.pen.reserve(2 * paths.len());
    run(p, paths, park)
}

/// [`plan`]'s budget, exactly, without keeping the segments. Its lengths
/// carry the rounding of the points' mm values, as [`plan`] says.
pub fn budget(paths: &Paths, motion: &Motion, start: Point, park: Option<Point>) -> Budget {
    let (x, y) = mm(start);
    run(Planner::budget_only(motion, x, y), paths, park).budget
}

fn run(mut p: Planner, paths: &Paths, park: Option<Point>) -> Plan {
    for path in paths.iter() {
        p.path(path.points.iter().map(|&q| mm(q)));
    }
    if let Some(q) = park {
        let (x, y) = mm(q);
        p.travel(x, y);
    }
    p.finish()
}

/// A point in mm, as the benchmark has them.
fn mm(p: Point) -> (f64, f64) {
    (p.x as f64 / UM_PER_MM as f64, p.y as f64 / UM_PER_MM as f64)
}

/// Whether the planner can work with `motion`: speeds and accelerations
/// positive and finite, the junction deviation finite and at least
/// [`MIN_JUNCTION_DEVIATION`], the pen's times finite and not negative. A
/// profile from outside the engine should be checked with this first.
pub fn motion_is_valid(motion: &Motion) -> bool {
    let limits = |l: Limits| l.v > 0.0 && l.v.is_finite() && l.a > 0.0 && l.a.is_finite();
    let not_negative = |v: f64| v >= 0.0 && v.is_finite();
    limits(motion.draw)
        && limits(motion.travel)
        && motion.junction_deviation >= MIN_JUNCTION_DEVIATION
        && motion.junction_deviation.is_finite()
        && not_negative(motion.pen_down)
        && not_negative(motion.pen_up)
}

/// The look-ahead planner over points in mm, with the benchmark's
/// arithmetic and the centripetal limit. [`plan`] and [`budget`] feed it
/// paths in µm; the twin test feeds it the benchmark's mock drawing. Points
/// must be finite.
#[derive(Clone, Debug)]
pub struct Planner {
    motion: Motion,
    /// Whether to keep the segments and pen events, or only the budget.
    keep: bool,
    /// Whether corners get the centripetal limit: always, but in the twin
    /// test.
    centripetal: bool,
    /// The clock, in seconds.
    t: f64,
    /// Where the pen is, in mm.
    x: f64,
    y: f64,
    out: Plan,
    // One path at a time, reused: its points without repeats; each
    // segment's length and direction; the squared speed at each point.
    xs: Vec<f64>,
    ys: Vec<f64>,
    l: Vec<f64>,
    ux: Vec<f64>,
    uy: Vec<f64>,
    v2: Vec<f64>,
}

impl Planner {
    /// A planner at (`x`, `y`) mm, at time 0, that keeps every segment and
    /// pen event.
    pub fn new(motion: &Motion, x: f64, y: f64) -> Self {
        Self::with(motion, x, y, true)
    }

    /// A planner that keeps only the budget: the same arithmetic, so the
    /// same budget.
    pub fn budget_only(motion: &Motion, x: f64, y: f64) -> Self {
        Self::with(motion, x, y, false)
    }

    /// The benchmark's twin: the same planner without the centripetal
    /// limit. For the twin test only.
    #[cfg(test)]
    pub(crate) fn without_centripetal_limit(mut self) -> Self {
        self.centripetal = false;
        self
    }

    fn with(motion: &Motion, x: f64, y: f64, keep: bool) -> Self {
        Planner {
            motion: *motion,
            keep,
            centripetal: true,
            t: 0.0,
            x,
            y,
            out: Plan::default(),
            xs: Vec::new(),
            ys: Vec::new(),
            l: Vec::new(),
            ux: Vec::new(),
            uy: Vec::new(),
            v2: Vec::new(),
        }
    }

    /// A pen-up travel to (`x`, `y`), rest to rest at the travel limits;
    /// none if it is shorter than [`MIN_LENGTH`].
    pub fn travel(&mut self, x: f64, y: f64) {
        let (dx, dy) = (x - self.x, y - self.y);
        let len = libm::sqrt(dx * dx + dy * dy);
        if len >= MIN_LENGTH {
            self.add(false, (self.x, self.y), (x, y), len, Speed::REST, Speed::REST);
        }
        self.x = x;
        self.y = y;
    }

    /// One path: a travel to its first point, the pen down, its segments,
    /// the pen up. A path with no points is ignored.
    pub fn path(&mut self, points: impl IntoIterator<Item = (f64, f64)>) {
        let mut points = points.into_iter();
        let Some((x, y)) = points.next() else {
            return;
        };
        self.travel(x, y);
        self.pen(true);

        // The points without repeats, and each segment's length and
        // direction.
        let Planner { xs, ys, l, ux, uy, v2, .. } = self;
        xs.clear();
        ys.clear();
        l.clear();
        ux.clear();
        uy.clear();
        // Room for the path at once, where its length is known: growing by
        // doubling took up to twice the memory for a long path.
        let (m, _) = points.size_hint();
        for b in [&mut *xs, &mut *ys] {
            b.reserve(m + 1);
        }
        for b in [&mut *l, &mut *ux, &mut *uy] {
            b.reserve(m);
        }
        xs.push(x);
        ys.push(y);
        let (mut px, mut py) = (x, y);
        for (x, y) in points {
            let (dx, dy) = (x - px, y - py);
            let li = libm::sqrt(dx * dx + dy * dy);
            if li >= MIN_LENGTH {
                xs.push(x);
                ys.push(y);
                l.push(li);
                ux.push(dx / li);
                uy.push(dy / li);
                (px, py) = (x, y);
            }
        }

        // The squared speed at each point: the corners' bounds, then the
        // backward and forward passes. Zero at both ends.
        let m = l.len();
        let Limits { v, a } = self.motion.draw;
        let vmax2 = v * v;
        let jd = self.motion.junction_deviation;
        v2.clear();
        v2.resize(m + 1, 0.0);
        for i in 1..m {
            let (u0, u1) = ((ux[i - 1], uy[i - 1]), (ux[i], uy[i]));
            v2[i] = junction(u0, u1, vmax2, a, jd);
            if self.centripetal {
                v2[i] = min(v2[i], over_baseline(xs, ys, l, (u0, u1), i, a));
            }
        }
        for i in (0..m).rev() {
            v2[i] = min(v2[i], v2[i + 1] + 2.0 * a * l[i]);
        }
        for i in 0..m {
            v2[i + 1] = min(v2[i + 1], v2[i] + 2.0 * a * l[i]);
        }

        // Each speed's square root once: a segment starts at the speed the
        // one before ended at.
        let mut v0 = Speed::from_square(self.v2[0]);
        for i in 0..m {
            let (from, to) = ((self.xs[i], self.ys[i]), (self.xs[i + 1], self.ys[i + 1]));
            let v1 = Speed::from_square(self.v2[i + 1]);
            self.add(true, from, to, self.l[i], v0, v1);
            v0 = v1;
        }
        self.pen(false);
        self.x = self.xs[m];
        self.y = self.ys[m];
        self.out.budget.lifts = self.out.budget.lifts.saturating_add(1);
    }

    /// The plan so far. Its budget's `seconds` is the clock.
    pub fn finish(mut self) -> Plan {
        self.out.budget.seconds = self.t;
        self.out
    }

    /// One segment from the speeds at its ends, at the drawing or the
    /// travel limits: the benchmark's `add`.
    fn add(&mut self, down: bool, from: (f64, f64), to: (f64, f64), len: f64, start: Speed, end: Speed) {
        let Limits { v, a } = if down { self.motion.draw } else { self.motion.travel };
        let (v0sq, v0, v1sq, v1) = (start.square, start.v, end.square, end.v);
        let vp2 = min(v * v, (2.0 * a * len + v0sq + v1sq) / 2.0);
        let vp = libm::sqrt(vp2);
        let s_acc = (vp2 - v0sq) / (2.0 * a);
        let s_dec = (vp2 - v1sq) / (2.0 * a);
        let rest = len - s_acc - s_dec;
        let s_cr = if rest > 0.0 { rest } else { 0.0 };
        let t_acc = (vp - v0) / a;
        let t_dec = (vp - v1) / a;
        let t_cr = if s_cr > 0.0 { s_cr / vp } else { 0.0 };
        let s = Segment {
            x0: from.0,
            y0: from.1,
            x1: to.0,
            y1: to.1,
            len,
            v0,
            v1,
            vp,
            acc: a,
            t_start: self.t,
            s_acc,
            s_cr,
            t_acc,
            t_cr,
            t_dec,
            down,
        };
        let dt = s.duration();
        self.t += dt;
        let b = &mut self.out.budget;
        if down {
            b.draw_s += dt;
            b.draw_mm += len;
        } else {
            b.travel_s += dt;
            b.travel_mm += len;
        }
        b.segments = b.segments.saturating_add(1);
        if self.keep {
            self.out.segments.push(s);
        }
    }

    fn pen(&mut self, down: bool) {
        let dt = if down { self.motion.pen_down } else { self.motion.pen_up };
        if self.keep {
            self.out.pen.push(PenEvent { t: self.t, down, segment: self.out.budget.segments });
        }
        self.t += dt;
        self.out.budget.pen_s += dt;
    }
}

/// A speed, in mm/s, and its square.
#[derive(Clone, Copy, Debug)]
struct Speed {
    square: f64,
    v: f64,
}

impl Speed {
    const REST: Speed = Speed { square: 0.0, v: 0.0 };

    fn from_square(square: f64) -> Speed {
        Speed { square, v: libm::sqrt(square) }
    }
}

// The corners. `u0` and `u1` are the unit directions of the segments into
// and out of the corner. θ is the angle at the corner between the way back
// along the incoming segment, −u0, and the way on along the outgoing one,
// u1: π straight on, 0 a reversal. Its half-angle's sine and cosine are
// half the chords between the two directions: `sin(θ/2) = ½|u0 + u1|` and
// `cos(θ/2) = ½|u1 − u0|`.

/// The junction deviation's bound on the squared speed through a corner,
/// the benchmark's, at most `vmax2`. A circle tangent to both segments that
/// passes `jd` from the corner has the radius
/// `jd·sin(θ/2) / (1 − sin(θ/2))`, and the pen follows it at `a` with
/// `v² = a·r`.
fn junction(u0: (f64, f64), u1: (f64, f64), vmax2: f64, a: f64, jd: f64) -> f64 {
    // cos θ, and sin²(θ/2) = ½(1 − cos θ) as the benchmark has it. Near a
    // reversal, 1 − cos θ has lost its digits to rounding, and the chord
    // takes over, never below 0. An exact reversal's chord is rounding
    // noise, and counts as 0.
    let c = -(u0.0 * u1.0 + u0.1 * u1.1);
    let h = if c > 0.999999 {
        let (x, y) = (u0.0 + u1.0, u0.1 + u1.1);
        let chord2 = x * x + y * y;
        if chord2 < EXACT_REVERSAL { 0.0 } else { 0.25 * chord2 }
    } else {
        0.5 * (1.0 - c)
    };
    let s = libm::sqrt(h);
    if s >= 1.0 { vmax2 } else { min(vmax2, (a * jd * s) / (1.0 - s)) }
}

/// The centripetal limit's bound on the squared speed through a corner
/// whose shorter segment is `l` mm long, as in Klipper (over the baseline,
/// the chords stand in for the segments): the circle tangent to both
/// segments at the middle of the shorter one has the radius
/// `r = ½·l·tan(θ/2)`, and the pen follows it at `a` with `v² = a·r`.
/// Klipper writes it `delta_v2 · 0.25 · sin_theta_d2 / cos_theta_d2`, with
/// `delta_v2 = 2·a·l`. Straight on there is no bound: infinity. An exact
/// reversal stops: 0.
fn centripetal(u0: (f64, f64), u1: (f64, f64), l: f64, a: f64) -> f64 {
    // tan²(θ/2) from the two chords, which keep their digits near a
    // reversal and near straight on, where ½(1 ∓ cos θ) don't. An exact
    // reversal's chord is rounding noise, and counts as 0.
    let (sx, sy) = (u0.0 + u1.0, u0.1 + u1.1);
    let (cx, cy) = (u1.0 - u0.0, u1.1 - u0.1);
    let sin2 = sx * sx + sy * sy;
    let cos2 = cx * cx + cy * cy;
    if sin2 < EXACT_REVERSAL {
        0.0
    } else if cos2 > 0.0 {
        let tan = libm::sqrt(sin2 / cos2);
        2.0 * a * l * (0.25 * tan)
    } else {
        f64::INFINITY
    }
}

/// The centripetal limit's bound at vertex `i` of a path, over the baseline
/// (see [`CENTRIPETAL_BASELINE`]). `xs` and `ys` are the path's points,
/// `l[s]` the length of the segment from point `s` to the next, and `u` the
/// unit directions into and out of the vertex.
fn over_baseline(xs: &[f64], ys: &[f64], l: &[f64], u: ((f64, f64), (f64, f64)), i: usize, a: f64) -> f64 {
    let (j, k) = (walk_back(xs, ys, l, i), walk_on(xs, ys, l, i));
    // Neither walk passed a point: the vertex's own segments, with the bits
    // they had before the baseline. Or the two points reached are nearer
    // than the baseline to each other: the path turns back on itself within
    // the baseline (a small loop, a narrow U-turn), the chords say nothing
    // about its curve, and the vertex's own segments stand too.
    if (j + 1 == i && k == i + 1) || near(xs, ys, j, k) {
        return centripetal(u.0, u.1, min(l[i - 1], l[i]), a);
    }
    let (bx, by) = (xs[i] - xs[j], ys[i] - ys[j]);
    let (ox, oy) = (xs[k] - xs[i], ys[k] - ys[i]);
    let d0 = libm::sqrt(bx * bx + by * by);
    let d1 = libm::sqrt(ox * ox + oy * oy);
    if d0 >= MIN_LENGTH && d1 >= MIN_LENGTH {
        centripetal((bx / d0, by / d0), (ox / d1, oy / d1), min(d0, d1), a)
    } else {
        0.0
    }
}

/// Where a walk back from vertex `i` stops: at the nearest point at least
/// the baseline away, or at the path's first point, after [`WALK_ARC`] of
/// path, or after [`WALK_POINTS`] points, whichever comes first.
fn walk_back(xs: &[f64], ys: &[f64], l: &[f64], i: usize) -> usize {
    let (mut j, mut arc, mut n) = (i - 1, l[i - 1], 1);
    while j > 0 && n < WALK_POINTS && arc < WALK_ARC && near(xs, ys, i, j) {
        j -= 1;
        arc += l[j];
        n += 1;
    }
    j
}

/// Where a walk on from vertex `i` stops, likewise, the path's last point
/// being its end.
fn walk_on(xs: &[f64], ys: &[f64], l: &[f64], i: usize) -> usize {
    let last = xs.len() - 1;
    let (mut k, mut arc, mut n) = (i + 1, l[i], 1);
    while k < last && n < WALK_POINTS && arc < WALK_ARC && near(xs, ys, i, k) {
        arc += l[k];
        k += 1;
        n += 1;
    }
    k
}

/// Whether point `j` is nearer than the baseline to point `i`, by a margin
/// over rounding: see [`NEAR_SQUARED`].
fn near(xs: &[f64], ys: &[f64], i: usize, j: usize) -> bool {
    let (dx, dy) = (xs[j] - xs[i], ys[j] - ys[i]);
    dx * dx + dy * dy < NEAR_SQUARED
}

/// The smaller of two numbers, as the benchmark's `a.min(b)` for the
/// non-negative numbers it sees. Written out: float `min` is the target's
/// choice on ±0 (`clippy.toml`).
fn min(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::to_coord;
    use crate::paths::Pen;
    use crate::profile::Profile;
    use crate::rand::Mulberry32;
    use alloc::vec;
    use core::f64::consts::{PI, TAU};

    fn motion() -> Motion {
        Profile::a3().motion
    }

    fn p(x: i32, y: i32) -> Point {
        Point::new(x, y)
    }

    fn paths(list: &[&[Point]]) -> Paths {
        let mut out = Paths::new();
        for pts in list {
            out.push(0, pts);
        }
        out
    }

    /// `a` is `b` to within `rel` of `b`, or 10⁻¹² absolute.
    #[track_caller]
    fn close(a: f64, b: f64, rel: f64) {
        assert!(libm::fabs(a - b) <= rel * libm::fabs(b) + 1e-12, "{a} against {b}");
    }

    // The benchmark's mock drawing, from `bench/runtime/rust/src/common.rs`,
    // with libm's square root and the clamps written out as comparisons:
    // the same bits.

    /// xorshift32.
    struct XorShift(u32);

    impl XorShift {
        fn new(seed: u32) -> Self {
            XorShift(if seed == 0 { 1 } else { seed })
        }

        fn next(&mut self) -> f64 {
            let mut x = self.0;
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            self.0 = x;
            x as f64 / 4294967296.0
        }
    }

    struct Drawing {
        xs: Vec<f64>,
        ys: Vec<f64>,
        paths: usize,
        points: usize,
    }

    const AREA_W: f64 = 420.0;
    const AREA_H: f64 = 297.0;

    /// Random smooth walks inside the A3 area, one per path.
    fn make_drawing(paths: usize, points: usize, seed: u32) -> Drawing {
        let (w, h) = (AREA_W, AREA_H);
        let clamp = |v: f64, lo: f64, hi: f64| {
            let v = if v < lo { lo } else { v };
            if v > hi { hi } else { v }
        };
        let mut r = XorShift::new(seed);
        let mut xs = vec![0.0; paths * points];
        let mut ys = vec![0.0; paths * points];
        for p in 0..paths {
            let mut x = 10.0 + r.next() * (w - 20.0);
            let mut y = 10.0 + r.next() * (h - 20.0);
            let mut dx = r.next() - 0.5;
            let mut dy = r.next() - 0.5;
            let mut n = libm::sqrt(dx * dx + dy * dy);
            if n < 1e-9 {
                dx = 1.0;
                dy = 0.0;
            } else {
                dx /= n;
                dy /= n;
            }
            let o = p * points;
            xs[o] = x;
            ys[o] = y;
            for i in 1..points {
                let k = (r.next() - 0.5) * 0.6;
                let ndx = dx - dy * k;
                let ndy = dy + dx * k;
                n = libm::sqrt(ndx * ndx + ndy * ndy);
                dx = ndx / n;
                dy = ndy / n;
                let step = 0.5 + r.next() * 1.5;
                x += dx * step;
                y += dy * step;
                if x < 5.0 || x > w - 5.0 {
                    dx = -dx;
                    x = clamp(x, 5.0, w - 5.0);
                }
                if y < 5.0 || y > h - 5.0 {
                    dy = -dy;
                    y = clamp(y, 5.0, h - 5.0);
                }
                xs[o + i] = x;
                ys[o + i] = y;
            }
        }
        Drawing { xs, ys, paths, points }
    }

    fn plan_drawing(d: &Drawing, mut p: Planner) -> Plan {
        for path in 0..d.paths {
            let o = path * d.points;
            p.path((o..o + d.points).map(|i| (d.xs[i], d.ys[i])));
        }
        p.finish()
    }

    /// 64-bit FNV-1a over every field of every segment and pen event, in
    /// order: each `f64` as its bits, `down` as a byte, `segment` as four
    /// bytes, little-endian.
    fn plan_hash(plan: &Plan) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut write = |bytes: &[u8]| {
            for &b in bytes {
                h ^= b as u64;
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        for s in &plan.segments {
            let fields = [
                s.x0, s.y0, s.x1, s.y1, s.len, s.v0, s.v1, s.vp, s.acc, s.t_start, s.s_acc, s.s_cr, s.t_acc, s.t_cr,
                s.t_dec,
            ];
            for f in fields {
                write(&f.to_bits().to_le_bytes());
            }
            write(&[s.down as u8]);
        }
        for e in &plan.pen {
            write(&e.t.to_bits().to_le_bytes());
            write(&[e.down as u8]);
            write(&e.segment.to_le_bytes());
        }
        h
    }

    #[test]
    fn the_benchmarks_plan_comes_out_bit_for_bit() {
        // PLAN.md §10: 200 paths × 300 points, seed 1, from (0, 0), no park,
        // 0.12 s to lower and to lift the pen. Without the centripetal
        // limit, which the benchmark doesn't have.
        let d = make_drawing(200, 300, 1);
        let plan = plan_drawing(&d, Planner::new(&motion(), 0.0, 0.0).without_centripetal_limit());
        let mut sum_vp = 0.0;
        for s in &plan.segments {
            sum_vp += s.vp;
        }
        assert_eq!((plan.segments.len(), plan.budget.segments, plan.budget.lifts), (60_000, 60_000, 200));
        assert_eq!(plan.budget.seconds.to_bits(), 2515.9219015445515f64.to_bits());
        assert_eq!(sum_vp.to_bits(), 2640290.0209188787f64.to_bits());
        // Every bit of the plan, not only two sums. This hash was checked
        // against a verbatim copy of the benchmark's planner
        // (`bench/runtime/rust/src/plan.rs`, with std's sqrt, min and max),
        // its segments hashed with the same fields and its pen events put
        // back where it lowers and lifts the pen.
        assert_eq!(plan_hash(&plan), 0x8c39_2dbc_ea85_f926);
        let budget = plan_drawing(&d, Planner::budget_only(&motion(), 0.0, 0.0).without_centripetal_limit()).budget;
        assert_eq!(budget, plan.budget);
        assert!((41.9..42.0).contains(&budget.minutes()));
    }

    #[test]
    fn the_benchmarks_drawing_in_micrometres_plans_alike() {
        // Rounded to the micrometre, the corners change a little and the
        // time with them (by 5 parts in a million); the invariants hold all
        // through. 75 m of line, 35 m of travel.
        let d = make_drawing(200, 300, 1);
        let mut ps = Paths::new();
        let mut pts = Vec::new();
        for path in 0..d.paths {
            let o = path * d.points;
            pts.clear();
            pts.extend((o..o + d.points).map(|i| Point::from_mm(d.xs[i], d.ys[i])));
            ps.push(0, &pts);
        }
        let plan = checked(&ps, &motion(), p(0, 0), None);
        let in_mm = plan_drawing(&d, Planner::budget_only(&motion(), 0.0, 0.0)).budget;
        close(plan.budget.seconds, in_mm.seconds, 2e-5);
        assert_eq!(plan.segments.len(), 60_000);
        assert!((74_000.0..75_000.0).contains(&plan.budget.draw_mm));
    }

    /// Walks a plan along the paths it was made from, checking every
    /// invariant on the way (PLAN.md §3).
    struct Walk<'a> {
        plan: &'a Plan,
        m: Motion,
        /// The next segment and the next pen event.
        k: usize,
        e: usize,
        /// The clock and the pen's position.
        t: f64,
        at: (f64, f64),
    }

    impl Walk<'_> {
        /// The next segment: it must go from `from` to `to` with the pen
        /// `down` or up, start when the last one ended, and be a valid
        /// trapezoid.
        #[track_caller]
        fn segment(&mut self, down: bool, from: (f64, f64), to: (f64, f64)) -> Segment {
            let s = self.plan.segments[self.k];
            assert_eq!((s.down, s.x0, s.y0, s.x1, s.y1), (down, from.0, from.1, to.0, to.1), "segment {}", self.k);
            assert_eq!(s.t_start, self.t, "segment {} starts when the one before ends", self.k);
            trapezoid(&s, if down { self.m.draw } else { self.m.travel });
            self.t = s.t_start + s.duration();
            self.k += 1;
            s
        }

        /// A travel, if `to` is anywhere else: rest to rest, and as long as
        /// the trapezoidal law says.
        #[track_caller]
        fn travel(&mut self, to: (f64, f64)) {
            if libm::hypot(to.0 - self.at.0, to.1 - self.at.1) >= MIN_LENGTH {
                let s = self.segment(false, self.at, to);
                assert_eq!((s.v0, s.v1), (0.0, 0.0));
                close(s.duration(), trapezoidal_law(s.len, self.m.travel), 1e-9);
            }
            self.at = to;
        }

        #[track_caller]
        fn pen(&mut self, down: bool) {
            let event = self.plan.pen[self.e];
            assert_eq!(event, PenEvent { t: self.t, down, segment: self.k as u32 }, "pen event {}", self.e);
            self.t += if down { self.m.pen_down } else { self.m.pen_up };
            self.e += 1;
        }

        /// One path's drawing segments, from `first`: at rest at both ends,
        /// continuous in speed, and within each corner's bounds.
        #[track_caller]
        fn corners(&self, first: usize) {
            let segs = &self.plan.segments[first..self.k];
            let (Some(a), Some(b)) = (segs.first(), segs.last()) else {
                return;
            };
            assert_eq!((a.v0, b.v1), (0.0, 0.0), "a path starts and ends at rest");
            for w in segs.windows(2) {
                assert_eq!(w[0].v1.to_bits(), w[1].v0.to_bits(), "continuous in speed");
                let bound = corner_bound(&w[0], &w[1], &self.m);
                let v = w[0].v1;
                assert!(v * v <= bound * (1.0 + 1e-9) + 1e-12, "{v} mm/s at a corner bound to {bound} mm²/s²");
            }
            sideways(segs, self.m.draw.a);
        }
    }

    /// One path's points, from its drawing segments.
    fn points_of(segs: &[Segment]) -> Vec<(f64, f64)> {
        let mut pts = vec![(segs[0].x0, segs[0].y0)];
        pts.extend(segs.iter().map(|s| (s.x1, s.y1)));
        pts
    }

    /// The two chords the centripetal limit takes at inner vertex `i` of a
    /// path: from the point a walk back reaches to the vertex, and from the
    /// vertex to the point a walk on reaches. The planner's rule, written
    /// again: a walk stops at the first point at least the baseline from the
    /// vertex, or at the path's end, or once it has covered four baselines
    /// of path, or 1,024 points from the vertex.
    fn chords(segs: &[Segment], pts: &[(f64, f64)], i: usize) -> ((f64, f64), (f64, f64)) {
        let reach = |back: bool| {
            let (mut at, mut arc) = (i, 0.0);
            loop {
                // One more point, and the segment to it.
                if back {
                    at -= 1;
                    arc += segs[at].len;
                } else {
                    arc += segs[at].len;
                    at += 1;
                }
                let (dx, dy) = (pts[at].0 - pts[i].0, pts[at].1 - pts[i].1);
                let far = dx * dx + dy * dy >= CENTRIPETAL_BASELINE * CENTRIPETAL_BASELINE * (1.0 - 4e-6);
                let end = if back { at == 0 } else { at == pts.len() - 1 };
                if far || end || arc >= 4.0 * CENTRIPETAL_BASELINE || i.abs_diff(at) >= 1_024 {
                    return pts[at];
                }
            }
        };
        let (b, o) = (reach(true), reach(false));
        let (dx, dy) = (o.0 - b.0, o.1 - b.1);
        if dx * dx + dy * dy < CENTRIPETAL_BASELINE * CENTRIPETAL_BASELINE * (1.0 - 4e-6) {
            // The path turns back within the baseline: the vertex's own
            // segments.
            let (b, o) = (pts[i - 1], pts[i + 1]);
            return ((pts[i].0 - b.0, pts[i].1 - b.1), (o.0 - pts[i].0, o.1 - pts[i].1));
        }
        ((pts[i].0 - b.0, pts[i].1 - b.1), (o.0 - pts[i].0, o.1 - pts[i].1))
    }

    /// `tan(θ/2)` for the corner between the vectors `b` (in) and `o`
    /// (out), from their cross and dot products: θ is between −b and o, so
    /// `cos θ = −dot/norms` and `sin θ = cross/norms`. Each form where it
    /// keeps its digits.
    fn half_tan(b: (f64, f64), o: (f64, f64)) -> f64 {
        let cross = libm::fabs(b.0 * o.1 - b.1 * o.0);
        let dot = b.0 * o.0 + b.1 * o.1;
        let norms = libm::hypot(b.0, b.1) * libm::hypot(o.0, o.1);
        if dot <= 0.0 { cross / (norms - dot) } else { (norms + dot) / cross }
    }

    /// The centripetal limit along one path's drawing segments: at each
    /// inner vertex, the pen passes no faster than it could follow, at `a`,
    /// the circle tangent to both [`chords`] at the middle of the shorter
    /// one. That circle's radius is `½·min(chord)·tan(θ/2)`, worked out here
    /// from the chords' ends rather than the planner's unit directions. A
    /// chord under [`MIN_LENGTH`] stops the pen. Near a reversal, where
    /// `tan(θ/2)` is about 0, it comes out here and in the planner a little
    /// apart, by up to about 10⁻¹⁵: the `+ 2e-15` covers that.
    #[track_caller]
    fn sideways(segs: &[Segment], a: f64) {
        let pts = points_of(segs);
        for i in 1..segs.len() {
            let (b, o) = chords(segs, &pts, i);
            let (lb, lo) = (libm::hypot(b.0, b.1), libm::hypot(o.0, o.1));
            let v = segs[i - 1].v1;
            if lb < MIN_LENGTH || lo < MIN_LENGTH {
                assert_eq!(v, 0.0, "a chord under MIN_LENGTH at vertex {i}");
                continue;
            }
            let r = 0.5 * min(lb, lo) * (half_tan(b, o) + 2e-15);
            assert!(v * v <= a * r * (1.0 + 1e-9), "{v} mm/s at vertex {i}, whose circle has a radius of {r} mm");
        }
    }

    /// Rest to rest over `d` mm: `T = V/A + D/V` with a cruise (D > V²/A),
    /// `T = 2√(D/A)` without.
    fn trapezoidal_law(d: f64, l: Limits) -> f64 {
        if d > l.v * l.v / l.a { l.v / l.a + d / l.v } else { 2.0 * libm::sqrt(d / l.a) }
    }

    /// A segment's trapezoid: speeds within the limit, phases at the
    /// acceleration, and together its length, within a relative 1e-9.
    #[track_caller]
    fn trapezoid(s: &Segment, lim: Limits) {
        let (l, a) = (s.len, lim.a);
        let tol = 1e-9 * l;
        assert_eq!(s.acc, a);
        assert!(l >= MIN_LENGTH);
        close(l, libm::hypot(s.x1 - s.x0, s.y1 - s.y0), 1e-12);
        // Never over the pen's speed; the peak is the top.
        assert!(s.vp <= lim.v, "{s:?}");
        assert!(s.v0 >= 0.0 && s.v1 >= 0.0, "{s:?}");
        assert!(s.v0 <= s.vp + 1e-9 * lim.v && s.v1 <= s.vp + 1e-9 * lim.v, "{s:?}");
        // The ends' speeds are within reach of each other at `a`.
        assert!(s.v1 * s.v1 <= (s.v0 * s.v0 + 2.0 * a * l) * (1.0 + 1e-9), "{s:?}");
        assert!(s.v0 * s.v0 <= (s.v1 * s.v1 + 2.0 * a * l) * (1.0 + 1e-9), "{s:?}");
        // Accelerating, cruising and braking, each at `a` or at rest, cover
        // the length.
        assert!(s.t_acc >= -1e-12 && s.t_cr >= 0.0 && s.t_dec >= -1e-12, "{s:?}");
        assert!(libm::fabs(s.vp - s.v0 - a * s.t_acc) <= 1e-9 * lim.v, "{s:?}");
        assert!(libm::fabs(s.vp - s.v1 - a * s.t_dec) <= 1e-9 * lim.v, "{s:?}");
        let d_acc = (s.v0 + s.vp) / 2.0 * s.t_acc;
        let d_cr = s.vp * s.t_cr;
        let d_dec = (s.vp + s.v1) / 2.0 * s.t_dec;
        assert!(libm::fabs(d_acc + d_cr + d_dec - l) <= tol, "{s:?}");
        assert!(libm::fabs(d_acc - s.s_acc) <= tol && libm::fabs(d_cr - s.s_cr) <= tol, "{s:?}");
        // A cruise only at full speed.
        if s.s_cr > tol {
            assert_eq!(s.vp, lim.v, "{s:?}");
        }
    }

    /// A corner's junction-deviation bound on v², worked out another way
    /// and loosened by the planner's own rounding. The turn between the two
    /// directions comes from atan2, accurate for small turns and near
    /// reversals, where a cosine isn't; then `sin(θ/2) = cos(turn/2)` and
    /// `1 − sin(θ/2) = 2·sin²(turn/4)`. The planner's `sin(θ/2)`, the
    /// benchmark's `√(½(1 − c))`, carries c's rounding, under 10⁻¹⁵, divided
    /// by about `4·sin(θ/2)`: about as much nearly straight on, where the
    /// bound divides by `1 − sin(θ/2)`, and more towards a reversal. Where
    /// `sin(θ/2)` is under 7·10⁻⁴ (c over 0.999999), the planner takes the
    /// chord instead, which doesn't magnify it.
    fn corner_bound(p: &Segment, n: &Segment, m: &Motion) -> f64 {
        let (a, v, jd) = (m.draw.a, m.draw.v, m.junction_deviation);
        let (ux, uy) = (p.x1 - p.x0, p.y1 - p.y0);
        let (nx, ny) = (n.x1 - n.x0, n.y1 - n.y0);
        let turn = libm::fabs(libm::atan2(ux * ny - uy * nx, ux * nx + uy * ny));
        let sin = libm::cos(turn / 2.0);
        let q = libm::sin(turn / 4.0);
        let err = 2e-15 / if sin > 7e-4 { sin } else { 7e-4 };
        let one_less = 2.0 * q * q - err;
        let cap = v * v;
        if one_less <= 0.0 {
            return cap;
        }
        let bound = a * jd * (sin + err) / one_less;
        if bound < cap { bound } else { cap }
    }

    /// Plans `paths` and walks the plan along them, checking every
    /// invariant; then the budget.
    #[track_caller]
    fn checked(paths: &Paths, m: &Motion, start: Point, park: Option<Point>) -> Plan {
        let plan = plan(paths, m, start, park);
        assert_eq!(budget(paths, m, start, park), plan.budget, "budget() is plan()'s budget");
        let mut w = Walk { plan: &plan, m: *m, k: 0, e: 0, t: 0.0, at: mm(start) };
        let mut pts: Vec<(f64, f64)> = Vec::new();
        for path in paths.iter() {
            pts.clear();
            for &q in path.points {
                if pts.last() != Some(&mm(q)) {
                    pts.push(mm(q));
                }
            }
            w.travel(pts[0]);
            w.pen(true);
            let first = w.k;
            // Every vertex, in order.
            for pair in pts.windows(2) {
                w.segment(true, pair[0], pair[1]);
            }
            w.corners(first);
            w.pen(false);
            w.at = pts[pts.len() - 1];
        }
        if let Some(q) = park {
            w.travel(mm(q));
        }
        assert_eq!((w.k, w.e), (plan.segments.len(), plan.pen.len()), "nothing else in the plan");
        assert!(plan.segments.len() <= paths.point_count() + 1, "within what plan() reserves");

        // The budget adds up.
        let b = plan.budget;
        assert_eq!(b.seconds, w.t);
        assert_eq!(b.lifts as usize, paths.len());
        assert_eq!(b.segments as usize, plan.segments.len());
        close(b.seconds, b.draw_s + b.travel_s + b.pen_s, 1e-9);
        close(b.pen_s, paths.len() as f64 * (m.pen_down + m.pen_up), 1e-9);
        close(b.draw_mm, paths.length() / 1_000.0, 1e-9);
        let sum = |down: bool, f: fn(&Segment) -> f64| -> f64 {
            plan.segments.iter().filter(|s| s.down == down).map(f).sum()
        };
        close(b.draw_s, sum(true, Segment::duration), 1e-9);
        close(b.travel_s, sum(false, Segment::duration), 1e-9);
        close(b.travel_mm, sum(false, |s| s.len), 1e-9);
        plan
    }

    /// Ways a path can be hard on a planner, in µm.
    fn adversarial() -> Paths {
        let mut out = Paths::new();
        let mut add = |pts: &[Point]| out.push(0, pts);
        // Hairpins and reversals in the middle of a line.
        add(&[p(0, 0), p(10_000, 0), p(0, 0)]);
        add(&[p(1_000, 2_000), p(4_000, 9_000), p(1_000, 2_000), p(4_000, 9_000)]);
        add(&[p(0, 0), p(100_000, 0), p(50_000, 0), p(150_000, 0)]);
        // Reversals along a line whose points differ: rounding leaves
        // their directions a hair off opposite, and they stop all the same.
        add(&[p(1_000, 1_000), p(13_635, 86_196), p(5_585, 31_916)]);
        add(&[p(1_000, 1_000), p(142_570, 36_490), p(7_897, 2_729), p(142_570, 36_490)]);
        // A hairpin behind a repeated point, and repeats everywhere.
        add(&[p(0, 0), p(10_000, 0), p(10_000, 0), p(0, 0)]);
        add(&[p(5, 5), p(5, 5), p(5, 5)]);
        add(&[p(0, 0), p(0, 0), p(7_000, 0), p(7_000, 0), p(7_000, 7_000), p(7_000, 7_000)]);
        // Nearly a reversal, and nearly straight.
        add(&[p(0, 0), p(100_000, 0), p(0, 17)]);
        add(&[p(0, 0), p(100_000, 0), p(200_000, 1)]);
        // Collinear runs, along an axis and on a slope.
        let line: Vec<Point> = (0..500).map(|i| p(i * 100, 50_000)).collect();
        add(&line);
        let slope: Vec<Point> = (0..500).map(|i| p(i * 300, i * 400)).collect();
        add(&slope);
        // Very short segments: a 1 µm staircase, and a 1 µm zigzag.
        let stairs: Vec<Point> = (0..400).map(|i| p(i / 2 + i % 2, i / 2)).collect();
        add(&stairs);
        let zigzag: Vec<Point> = (0..400).map(|i| p(i, i % 2)).collect();
        add(&zigzag);
        // Scribbles that never get the baseline away from where they are:
        // 5 turns round a circle of 0.2 mm across in 10 µm chords, and 300
        // times round a square of 3 µm. The walks stop after four baselines
        // of path.
        let scribble: Vec<Point> = (0..=315)
            .map(|i| {
                let t = TAU * i as f64 / 63.0;
                Point::from_mm(30.0 + 0.1 * libm::cos(t), 30.0 + 0.1 * libm::sin(t))
            })
            .collect();
        add(&scribble);
        let square: Vec<Point> =
            (0..=1_200).map(|i| p(40_000 + [0, 3, 3, 0][i % 4], 40_000 + [0, 0, 3, 3][i % 4])).collect();
        add(&square);
        // A long straight line, a closed square, dots.
        add(&[p(0, 0), p(420_000, 297_000)]);
        add(&[p(0, 0), p(20_000, 0), p(20_000, 20_000), p(0, 20_000), p(0, 0)]);
        add(&[p(200_000, 100_000)]);
        add(&[p(200_000, 100_000)]);
        add(&[p(1, 1)]);
        // Reversals at many angles: rounding puts some cosines over 1.
        let mut r = Mulberry32::new(5);
        for _ in 0..200 {
            let q = p((r.next_f64() * 300_000.0) as i32, (r.next_f64() * 300_000.0) as i32);
            add(&[p(150_000, 150_000), q, p(150_000, 150_000)]);
        }
        out
    }

    /// Random walks in µm: steps from 1 µm to 2 cm, gentle and sharp turns,
    /// reversals, repeats and dots, with two pens.
    fn random(seed: u32, n: usize) -> Paths {
        let mut r = Mulberry32::new(seed);
        let mut out = Paths::new();
        let mut pts = Vec::new();
        for _ in 0..n {
            pts.clear();
            let (mut x, mut y) = (r.next_f64() * 400_000.0, r.next_f64() * 280_000.0);
            pts.push(p(to_coord(x), to_coord(y)));
            let count = (r.next_f64() * 60.0) as usize;
            let scale = [1.0, 30.0, 1_000.0, 20_000.0][(r.next_f64() * 4.0) as usize];
            let mut angle = r.next_f64() * TAU;
            for _ in 0..count {
                match (r.next_f64() * 8.0) as u32 {
                    0 => {
                        pts.push(pts[pts.len() - 1]);
                        continue;
                    }
                    1 => angle += PI,
                    2 => angle += (r.next_f64() - 0.5) * 3.0,
                    _ => angle += (r.next_f64() - 0.5) * 0.2,
                }
                let step = scale * (0.1 + r.next_f64());
                x += step * libm::cos(angle);
                y += step * libm::sin(angle);
                pts.push(p(to_coord(x), to_coord(y)));
            }
            out.push((r.next_f64() * 2.0) as Pen, &pts);
        }
        out
    }

    /// The profile's motion, and others: slow and stiff with the smallest
    /// junction deviation allowed (all but a stop at every corner that
    /// isn't straight), a tiny one, and pen events that take no time.
    fn motions() -> [Motion; 4] {
        let m = motion();
        [
            m,
            Motion {
                draw: Limits { v: 30.0, a: 50.0 },
                travel: Limits { v: 150.0, a: 2_000.0 },
                junction_deviation: MIN_JUNCTION_DEVIATION,
                pen_down: 0.3,
                pen_up: 0.0,
            },
            Motion { draw: Limits { v: 30.0, a: 10.0 }, junction_deviation: 1e-5, ..m },
            Motion { junction_deviation: 2.0, pen_down: 0.0, pen_up: 0.0, ..m },
        ]
    }

    #[test]
    fn adversarial_paths_keep_every_invariant() {
        for m in motions() {
            assert!(motion_is_valid(&m));
            checked(&adversarial(), &m, p(0, 297_000), Some(p(0, 297_000)));
            checked(&adversarial(), &m, p(0, 0), None);
        }
    }

    #[test]
    fn random_paths_keep_every_invariant() {
        for seed in 1..=4 {
            let ps = random(seed, 150);
            for m in motions() {
                checked(&ps, &m, p(0, 297_000), Some(p(10_000, 10_000)));
            }
        }
    }

    #[test]
    fn travel_follows_the_trapezoidal_laws_golden_formulas() {
        // retraject's src/trajectory/trajectory.test.ts, "golden formulas
        // from 1997", with V = 3 mm/s and A = 7 mm/s², to 12 digits.
        let m = Motion { travel: Limits { v: 3.0, a: 7.0 }, ..motion() };
        let t = |d: i32| {
            let b = budget(&Paths::new(), &m, p(0, 0), Some(p(d, 0)));
            assert_eq!((b.travel_s, b.lifts, b.segments), (b.seconds, 0, 1));
            b.seconds
        };
        // The cruise regime, 42 > 3²/7: T = KV/KA + |D|/KV.
        assert!(libm::fabs(t(42_000) - (3.0 / 7.0 + 42.0 / 3.0)) < 0.5e-12);
        // A short move, 1 ≤ 3²/7: the triangle, T = 2√(D/KA).
        assert!(libm::fabs(t(1_000) - 2.0 * libm::sqrt(1.0 / 7.0)) < 0.5e-12);
        // Rest to rest on a slope at the profile's limits: 495 mm from
        // (3, 4) to (300, 400) mm.
        let plan = checked(&paths(&[&[p(3_000, 4_000)]]), &motion(), p(0, 0), Some(p(300_000, 400_000)));
        let s = plan.segments[1];
        assert_eq!((s.v0, s.v1, s.vp, s.len), (0.0, 0.0, 60.0, 495.0));
        close(s.duration(), 60.0 / 400.0 + 495.0 / 60.0, 1e-15);
    }

    #[test]
    fn short_strokes_never_reach_full_speed() {
        // PLAN.md §9: 12.5 mm of accelerating and braking come first.
        let m = motion();
        let line = |mm: i32| plan(&paths(&[&[p(0, 0), p(mm, 0)]]), &m, p(0, 0), None);
        let full = line(100_000);
        let s = full.segments[0];
        assert_eq!((s.v0, s.vp, s.v1, s.s_acc, s.s_cr), (0.0, 50.0, 0.0, 6.25, 87.5));
        assert_eq!(s.duration(), 2.25);
        assert_eq!(full.budget.seconds, 0.12 + 2.25 + 0.12);
        assert_eq!(
            full.pen,
            [PenEvent { t: 0.0, down: true, segment: 0 }, PenEvent { t: 0.12 + 2.25, down: false, segment: 1 }]
        );
        assert_eq!(line(12_500).segments[0].vp, 50.0);
        let short = line(12_499).segments[0];
        assert!(short.vp < 50.0 && short.s_cr < 1e-12);
        let s = line(10_000).segments[0];
        assert_eq!(s.vp, libm::sqrt(2_000.0));
        close(s.duration(), 2.0 * libm::sqrt(10.0 / 200.0), 1e-15);
    }

    #[test]
    fn a_right_angle_is_taken_at_the_junction_deviations_speed() {
        let right = checked(&paths(&[&[p(0, 0), p(100_000, 0), p(100_000, 100_000)]]), &motion(), p(0, 0), None);
        // sin(θ/2) = √½: v² = a·δ·s/(1 − s) = 200 · 0.05 · 2.414… mm²/s².
        let s = core::f64::consts::FRAC_1_SQRT_2;
        close(right.segments[0].v1, libm::sqrt(10.0 * s / (1.0 - s)), 1e-12);
        assert!((4.91..4.92).contains(&right.segments[0].v1));
        // A reversal stops; straight on doesn't slow down.
        let back = plan(&paths(&[&[p(0, 0), p(100_000, 0), p(0, 0)]]), &motion(), p(0, 0), None);
        assert_eq!(back.segments[0].v1, 0.0);
        let on = plan(&paths(&[&[p(0, 0), p(100_000, 0), p(200_000, 0)]]), &motion(), p(0, 0), None);
        assert_eq!(on.segments[0].v1, 50.0);
    }

    #[test]
    fn a_reversal_stops_whichever_way_rounding_takes_its_cosine() {
        // Where rounding put the cosine over 1, the benchmark took √ of a
        // negative number, and its `min` then chose full speed. Where it
        // left it just under 1, sin(θ/2) came out near 10⁻⁸ instead of 0: a
        // crawl. The junction deviation's bound alone, with the chord near a
        // reversal, stops the pen in both cases; so does the whole planner.
        let m = motion();
        let (mut over, mut under) = (0, 0);
        let mut r = Mulberry32::new(11);
        for _ in 0..2_000 {
            let q = p(1 + (r.next_f64() * 400_000.0) as i32, 1 + (r.next_f64() * 300_000.0) as i32);
            // The planner's directions and cosine for this reversal.
            let (dx, dy) = (q.x as f64 / 1000.0, q.y as f64 / 1000.0);
            let l = libm::sqrt(dx * dx + dy * dy);
            let (ux, uy) = (dx / l, dy / l);
            let c = -(ux * -ux + uy * -uy);
            if c >= 1.0 {
                over += 1;
            } else {
                under += 1;
            }
            assert_eq!(junction((ux, uy), (-ux, -uy), 2_500.0, m.draw.a, m.junction_deviation), 0.0, "{q:?}");
            let v = plan(&paths(&[&[p(0, 0), q, p(0, 0)]]), &m, p(0, 0), None).segments[0].v1;
            assert_eq!(v, 0.0, "{q:?}");
        }
        assert!(over > 100 && under > 100, "{over} reversals with a cosine of 1 or more, {under} under");
    }

    #[test]
    fn repeated_points_are_skipped_and_the_corner_kept() {
        let m = motion();
        let plain = plan(&paths(&[&[p(0, 0), p(10_000, 0), p(0, 0)], &[p(9, 9)]]), &m, p(0, 0), None);
        let repeats = plan(
            &paths(&[&[p(0, 0), p(0, 0), p(10_000, 0), p(10_000, 0), p(10_000, 0), p(0, 0)], &[p(9, 9), p(9, 9)]]),
            &m,
            p(0, 0),
            None,
        );
        assert_eq!(repeats, plain);
        // The hairpin behind the repeats stops.
        assert_eq!(plain.segments[0].v1, 0.0);
    }

    #[test]
    fn collinear_points_dont_slow_the_pen() {
        // Also with the smallest junction deviation allowed. At 0, the line
        // below in steps of (100, 100) µm stopped at 713 of its 999 inner
        // points, by how each one's cosine rounded.
        for jd in [motion().junction_deviation, MIN_JUNCTION_DEVIATION] {
            let m = Motion { junction_deviation: jd, ..motion() };
            let one = |pts: &[Point]| plan(&paths(&[pts]), &m, pts[0], None).budget;
            for (dx, dy) in [(100, 0), (30, 40), (70, 30), (100, 100), (123, 457)] {
                let line: Vec<Point> = (0..=1_000).map(|i| p(i * dx, 7 + i * dy)).collect();
                close(one(&line).draw_s, one(&[line[0], line[1_000]]).draw_s, 1e-12);
            }
        }
    }

    #[test]
    fn a_tiny_junction_deviation_bounds_nearly_straight_corners_too() {
        // Turns of 2.5 mrad with a·δ = 10⁻⁴ mm²/s²: sin(θ/2) is over the
        // benchmark's 0.999999, yet the corner's bound, about 128 mm²/s²,
        // is under full speed's 900.
        let m = Motion { draw: Limits { v: 30.0, a: 10.0 }, junction_deviation: 1e-5, ..motion() };
        let zigzag: Vec<Point> = (0..=20).map(|i| p(i * 20_000, 25 * (i % 2))).collect();
        let plan = checked(&paths(&[&zigzag]), &m, p(0, 0), None);
        for s in &plan.segments[..plan.segments.len() - 1] {
            assert!((11.0..11.5).contains(&s.v1), "{} mm/s", s.v1);
        }
    }

    #[test]
    fn a_shape_smaller_than_the_baseline_keeps_its_own_segments() {
        // Closed circles and squares under the baseline: the walks come
        // back round to where they started, so the vertex's own segments
        // give the limit, and no vertex stops.
        for r in [30, 60, 100, 124] {
            let pts: Vec<Point> = (0..=16)
                .map(|k| {
                    let t = core::f64::consts::TAU * k as f64 / 16.0;
                    p(100_000 + (r as f64 * libm::cos(t)) as i32, 100_000 + (r as f64 * libm::sin(t)) as i32)
                })
                .collect();
            let plan = checked(&paths(&[&pts]), &motion(), p(0, 0), None);
            let down: Vec<&Segment> = plan.segments.iter().filter(|s| s.down).collect();
            assert!(down[..down.len() - 1].iter().all(|s| s.v1 > 0.0), "a circle of {r} µm stops");
        }
        for side in [50, 120, 170] {
            let square = [p(0, 0), p(side, 0), p(side, side), p(0, side), p(0, 0)];
            let plan = checked(&paths(&[&square]), &motion(), p(0, 0), None);
            let down: Vec<&Segment> = plan.segments.iter().filter(|s| s.down).collect();
            assert!(down[..down.len() - 1].iter().all(|s| s.v1 > 0.0), "a square of {side} µm stops");
        }
    }

    #[test]
    fn a_step_of_exactly_the_baseline_is_the_baseline_away_wherever_it_lies() {
        // Steps of exactly 250 µm, at many places: every inner vertex's
        // neighbours count as the baseline away, so the walks pass no point.
        let mut r = XorShift::new(7);
        for (dx, dy) in [(250, 0), (0, 250), (150, 200), (70, 240), (-240, 70)] {
            for _ in 0..2_000 {
                let (x0, y0) = ((r.next() * 400_000.0) as i32, (r.next() * 280_000.0) as i32);
                let (xs, ys): (Vec<f64>, Vec<f64>) =
                    (0..4).map(|k| ((x0 + k * dx) as f64 / 1_000.0, (y0 + k * dy) as f64 / 1_000.0)).unzip();
                let l: Vec<f64> = (0..3).map(|k| libm::hypot(xs[k + 1] - xs[k], ys[k + 1] - ys[k])).collect();
                for i in 1..3 {
                    assert_eq!((walk_back(&xs, &ys, &l, i), walk_on(&xs, &ys, &l, i)), (i - 1, i + 1), "({x0}, {y0})");
                }
            }
        }
        // 249 µm is nearer.
        let (xs, ys) = (vec![0.0, 0.249, 0.498], vec![0.0, 0.0, 0.0]);
        assert_eq!(walk_on(&xs, &ys, &[0.249, 0.249], 0), 2);
    }

    #[test]
    fn a_dot_is_a_pen_down_and_up() {
        let m = motion();
        let plan = checked(&paths(&[&[p(3_000, 4_000)]]), &m, p(0, 0), None);
        assert_eq!(plan.segments.len(), 1);
        let t = plan.segments[0].duration();
        assert_eq!(
            plan.pen,
            [PenEvent { t, down: true, segment: 1 }, PenEvent { t: t + 0.12, down: false, segment: 1 }]
        );
        let b = plan.budget;
        assert_eq!((b.lifts, b.segments, b.draw_mm, b.draw_s, b.travel_mm), (1, 1, 0.0, 0.0, 5.0));
        assert_eq!(b.seconds, t + 0.12 + 0.12);
    }

    #[test]
    fn paths_follow_one_another_without_travel_where_they_meet() {
        let m = motion();
        let ps = paths(&[&[p(0, 0), p(10_000, 0)], &[p(10_000, 0), p(10_000, 10_000)], &[p(0, 0)]]);
        let plan = checked(&ps, &m, p(0, 0), Some(p(0, 0)));
        let kinds: Vec<bool> = plan.segments.iter().map(|s| s.down).collect();
        assert_eq!(kinds, [true, true, false]);
        let events: Vec<(bool, u32)> = plan.pen.iter().map(|e| (e.down, e.segment)).collect();
        assert_eq!(events, [(true, 0), (false, 1), (true, 1), (false, 2), (true, 3), (false, 3)]);
        // Times only grow.
        assert!(plan.pen.windows(2).all(|w| w[0].t < w[1].t));
    }

    #[test]
    fn nothing_to_draw_costs_nothing_or_the_way_to_park() {
        let m = motion();
        assert_eq!(budget(&Paths::new(), &m, p(0, 0), None), Budget::default());
        assert_eq!(plan(&Paths::new(), &m, p(0, 0), Some(p(0, 0))), Plan::default());
        let b = budget(&Paths::new(), &m, p(0, 0), Some(p(60_000, 0)));
        assert_eq!((b.travel_mm, b.segments, b.lifts), (60.0, 1, 0));
        close(b.seconds, 60.0 / 400.0 + 1.0, 1e-15);
        assert_eq!(b.minutes(), b.seconds / 60.0);
    }

    #[test]
    fn a_bad_motion_is_refused_and_never_panics() {
        let m = motion();
        let bad = [
            Motion { draw: Limits { v: 0.0, a: 200.0 }, ..m },
            Motion { travel: Limits { v: 60.0, a: -1.0 }, ..m },
            Motion { draw: Limits { v: f64::NAN, a: 200.0 }, ..m },
            Motion { travel: Limits { v: f64::INFINITY, a: 400.0 }, ..m },
            Motion { junction_deviation: -0.01, ..m },
            Motion { junction_deviation: 0.0, ..m },
            Motion { junction_deviation: MIN_JUNCTION_DEVIATION / 2.0, ..m },
            Motion { junction_deviation: f64::INFINITY, ..m },
            Motion { pen_down: f64::NAN, ..m },
            Motion { pen_up: -0.1, ..m },
        ];
        let ps = random(3, 20);
        for b in bad {
            assert!(!motion_is_valid(&b));
            let _ = plan(&ps, &b, p(0, 0), Some(p(0, 0)));
        }
        assert!(motion_is_valid(&m));
        assert!(motion_is_valid(&Motion { junction_deviation: MIN_JUNCTION_DEVIATION, ..m }));
    }

    #[test]
    fn a_corner_between_short_segments_is_taken_within_the_centripetal_limit() {
        // A right angle. The junction deviation's bound is
        // a·δ·sin(45°)/(1 − sin(45°)) = 24.14 mm²/s². The centripetal
        // limit's is a·½·l·tan(45°) for the shorter segment's length l: with
        // 0.2 mm, 200 · 0.1 = 20 mm²/s², the lower; with 1 mm, 100 mm²/s².
        let m = motion();
        let corner =
            |l: i32, l2: i32| checked(&paths(&[&[p(0, 0), p(l, 0), p(l, l2)]]), &m, p(0, 0), None).segments[0].v1;
        close(corner(200, 200) * corner(200, 200), 20.0, 1e-12);
        close(corner(200, 5_000) * corner(200, 5_000), 20.0, 1e-12);
        close(corner(5_000, 200) * corner(5_000, 200), 20.0, 1e-12);
        let s = core::f64::consts::FRAC_1_SQRT_2;
        close(corner(1_000, 1_000) * corner(1_000, 1_000), 10.0 * s / (1.0 - s), 1e-12);
        // Straight on, there is no bound.
        let on = plan(&paths(&[&[p(0, 0), p(200, 0), p(100_000, 0)]]), &m, p(0, 0), None);
        close(on.segments[0].v1 * on.segments[0].v1, 2.0 * 200.0 * 0.2, 1e-12);
    }

    #[test]
    fn a_finely_drawn_circle_is_taken_within_the_drawing_acceleration() {
        // Circles of radius r drawn in chords of angle α each. The circle
        // tangent to two chords at their middles is the polygon's inscribed
        // circle, of radius r·cos(α/2). Over the baseline, the limit takes
        // chords of k steps, the fewest that reach it, and their circle has
        // the radius r·cos(kα/2). So the pen goes round at
        // v² = a·r·cos(kα/2) (unless the junction deviation, between the
        // steps themselves, or full speed bounds it lower), and its sideways
        // acceleration v²/r stays under a. Without the limit, r = 5 mm in 5°
        // chords went at 50 mm/s, 2.5·a sideways, and r = 1 mm in 4° chords
        // at 50 mm/s too, 12.5·a.
        let m = motion();
        let (a, jd, vmax2) = (m.draw.a, m.junction_deviation, m.draw.v * m.draw.v);
        for (r_um, steps, k) in [
            (5_000.0, 360, 3),
            (5_000.0, 72, 1),
            (2_000.0, 120, 3),
            (1_000.0, 90, 4),
            (20_000.0, 720, 2),
            (5_000.0, 16, 1),
        ] {
            let r = r_um / 1_000.0;
            let alpha = TAU / steps as f64;
            // k steps reach the baseline, k − 1 don't.
            let chord = |k: usize| 2.0 * r * libm::sin(k as f64 * alpha / 2.0);
            assert!(chord(k) > CENTRIPETAL_BASELINE && (k == 1 || chord(k - 1) < CENTRIPETAL_BASELINE));
            let s = libm::cos(alpha / 2.0);
            let expected = min(min(a * r * libm::cos(k as f64 * alpha / 2.0), a * jd * s / (1.0 - s)), vmax2);
            // In mm, on the circle: three turns, so the middle one is at
            // its steady speed.
            let at = |i: usize| {
                let t = alpha * i as f64;
                (100.0 + r * libm::cos(t), 100.0 + r * libm::sin(t))
            };
            let mut planner = Planner::new(&m, at(0).0, at(0).1);
            planner.path((0..=3 * steps).map(at));
            let plan = planner.finish();
            let mid = plan.segments[plan.segments.len() / 2];
            close(mid.v1 * mid.v1, expected, 1e-9);
            assert!(mid.v1 * mid.v1 / r < a);
            // In µm, through every invariant. Rounded to the micrometre, the
            // chords turn by uneven angles, and the speed varies around the
            // circle with them: for r = 1 mm in 4° chords, 13.96 to
            // 14.14 mm/s in the middle turn against 14.07 mm/s in mm.
            let pts: Vec<Point> = (0..=3 * steps).map(|i| Point::from_mm(at(i).0, at(i).1)).collect();
            checked(&paths(&[&pts]), &m, pts[0], None);
        }
    }

    #[test]
    fn the_mock_drawings_corners_keep_their_sideways_acceleration_within_a() {
        // The sideways acceleration at each vertex of the benchmark's
        // drawing, measured as v²·turn over the mean of the two chords'
        // lengths, the chords the centripetal limit takes. Without the
        // limit, 30,451 of its 59,600 vertices asked for more than a, the
        // most 788 mm/s². With it, the circle tangent at the middle of the
        // shorter chord bounds it: none does.
        let d = make_drawing(200, 300, 1);
        let m = motion();
        let plan = plan_drawing(&d, Planner::new(&m, 0.0, 0.0));
        let mut vertices = 0;
        // Each path's segments lie between its pen going down and up.
        for ends in plan.pen.chunks(2) {
            let segs = &plan.segments[ends[0].segment as usize..ends[1].segment as usize];
            sideways(segs, m.draw.a);
            let pts = points_of(segs);
            for i in 1..segs.len() {
                vertices += 1;
                let ((bx, by), (ox, oy)) = chords(segs, &pts, i);
                let turn = libm::fabs(libm::atan2(bx * oy - by * ox, bx * ox + by * oy));
                let v = segs[i - 1].v1;
                let acc = v * v * turn / ((libm::hypot(bx, by) + libm::hypot(ox, oy)) / 2.0);
                assert!(acc <= m.draw.a * (1.0 + 1e-9), "{acc} mm/s² sideways");
            }
        }
        assert_eq!(vertices, 200 * 298);
        // It takes 17 % longer than the benchmark's 2515.92 s.
        assert!((2947.0..2948.0).contains(&plan.budget.seconds), "{} s", plan.budget.seconds);
    }

    /// A straight line of `len` mm from (`x`, `y`) mm at `angle`, in steps
    /// of `step` mm, rounded to the micrometre.
    fn sampled_line(x: f64, y: f64, angle: f64, len: f64, step: f64) -> Vec<Point> {
        let (dx, dy) = (libm::cos(angle), libm::sin(angle));
        let n = (len / step + 0.5) as usize;
        (0..=n).map(|i| Point::from_mm(x + i as f64 * step * dx, y + i as f64 * step * dy)).collect()
    }

    /// The time one path in µm takes to draw, and the time it takes without
    /// the centripetal limit.
    fn draw_times(m: &Motion, pts: &[Point]) -> (f64, f64) {
        let with = budget(&paths(&[pts]), m, pts[0], None).draw_s;
        let (x, y) = mm(pts[0]);
        let mut without = Planner::budget_only(m, x, y).without_centripetal_limit();
        without.path(pts.iter().map(|&q| mm(q)));
        (with, without.finish().budget.draw_s)
    }

    /// A 300 mm line in `directions` random directions, in steps of 1 mm
    /// down to 5 µm, rounded to the micrometre. Its vertices turn by about
    /// 1.4 µm over the step. Without the baseline, the centripetal limit read
    /// that as a curve: in steps of 0.1 mm the line took up to 1.28 times as
    /// long as one segment, in steps of 0.01 mm 11 times. Over the baseline
    /// the limit adds nothing at any step, and down to 0.01 mm the line
    /// takes within 0.5 % of one segment's time. In steps of 5 µm the
    /// rounded steps turn by up to about 16°. The junction deviation, which keeps
    /// each vertex's own segments, slows the pen there: up to 1.56 times as
    /// long, with the limit or without.
    fn a_finely_sampled_line_takes_as_long_as_one_segment(directions: usize) {
        let m = motion();
        let mut r = Mulberry32::new(123);
        for _ in 0..directions {
            let angle = r.next_f64() * TAU;
            for step in [1.0, 0.5, 0.2, 0.1, 0.05, 0.02, 0.01, 0.005] {
                let pts = sampled_line(60.0, 60.0, angle, 300.0, step);
                let one = budget(&paths(&[&[pts[0], pts[pts.len() - 1]]]), &m, pts[0], None).draw_s;
                let (with, without) = draw_times(&m, &pts);
                assert!(with <= without * 1.005, "{with} s against {without} s without the limit, steps of {step} mm");
                if step >= 0.01 {
                    assert!(with <= one * 1.005, "{with} s against {one} s, steps of {step} mm at {angle} rad");
                }
            }
        }
    }

    #[test]
    fn a_finely_sampled_straight_line_takes_as_long_as_one_segment() {
        a_finely_sampled_line_takes_as_long_as_one_segment(4);
    }

    #[test]
    #[ignore = "takes about 4 s in a debug build; the default run has 4 of the 40 directions"]
    fn a_finely_sampled_straight_line_takes_as_long_as_one_segment_in_40_directions() {
        a_finely_sampled_line_takes_as_long_as_one_segment(40);
    }

    #[test]
    fn two_vertices_micrometres_apart_cost_next_to_nothing() {
        // A stage that splits a segment at a cell's border rounds the new
        // point to the micrometre, and leaves two vertices a few µm apart
        // on a straight stroke. Without the baseline, the centripetal limit
        // slowed the pen there to a few mm/s: 0.15 to 0.24 s each, as much
        // as a pen lift. Over the baseline it adds nothing. The junction
        // deviation, which keeps each vertex's own segments, sees the
        // rounded steps turn by tens of degrees: it costs up to 0.11 s at 1 µm and
        // 0.021 s at 2 µm, with the limit or without, and under 5 ms from
        // 3 µm on.
        let m = motion();
        let mut r = Mulberry32::new(321);
        for _ in 0..200 {
            let (dx, dy) = {
                let angle = r.next_f64() * TAU;
                (libm::cos(angle), libm::sin(angle))
            };
            let at = |s: f64| Point::from_mm(210.0 + s * dx, 150.0 + s * dy);
            let one = budget(&paths(&[&[at(-50.0), at(50.0)]]), &m, at(-50.0), None).draw_s;
            for gap in 1..=10 {
                let pts = [at(-50.0), at(0.0), at(gap as f64 / 1_000.0), at(50.0)];
                let (with, without) = draw_times(&m, &pts);
                assert!(with - without < 0.005, "+{} s for the limit, {gap} µm apart", with - without);
                if gap >= 3 {
                    assert!(with - one < 0.005, "+{} s, {gap} µm apart", with - one);
                }
            }
        }
    }

    #[test]
    fn rounded_circles_stay_near_the_drawing_acceleration() {
        // Circles of r = 0.3 to 40 mm in chords of 0.01 to 0.44 mm, rounded
        // to the micrometre. The limit holds the polygon as drawn to a, over
        // the baseline; rounding moves its points off the circle, so against
        // the ideal radius v²/r may go a little over a, never 10 %: here at
        // most 1.054·a, for r = 5 mm in chords of 0.3 mm.
        let m = motion();
        let a = m.draw.a;
        let mut worst = 0.0;
        for r in [0.3, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 40.0] {
            for chord in [0.01, 0.02, 0.05, 0.1, 0.2, 0.3, 0.44] {
                let steps = (TAU * r / chord + 0.5) as usize;
                let at = |i: usize| {
                    let t = TAU * i as f64 / steps as f64;
                    Point::from_mm(100.0 + r * libm::cos(t), 100.0 + r * libm::sin(t))
                };
                // Three turns: the middle one, at every vertex.
                let pts: Vec<Point> = (0..=3 * steps).map(at).collect();
                let plan = plan(&paths(&[&pts]), &m, pts[0], None);
                assert_eq!(plan.segments.len(), 3 * steps);
                for s in &plan.segments[steps..2 * steps] {
                    let sideways = s.v1 * s.v1 / r;
                    assert!(sideways < 1.1 * a, "{sideways} mm/s² for r = {r} mm in chords of {chord} mm");
                    worst = if sideways > worst { sideways } else { worst };
                }
            }
        }
        assert!(worst > a, "rounding takes some over a: {worst} mm/s²");
    }

    #[test]
    fn an_exact_reversal_stops_at_exactly_0_where_its_rounding_is_small() {
        // a, a + k·d, a + j·d with 0 < j < k, in µm: the pen turns back
        // along the same line, between other points. Its two directions are
        // a hair off opposite, by the rounding of the divisions and of the
        // points' mm values. Where |u0 + u1|² is under EXACT_REVERSAL, both
        // bounds are 0 and the pen stops at exactly 0. That is most of the
        // long segments near the origin, few of the short ones far from it:
        // those pass at a speed of rounding noise.
        let a_ = motion().draw.a;
        let mut r = Mulberry32::new(77);
        let mut ps = Paths::new();
        let mut snapped = Vec::new();
        let (mut long, mut short, mut noisy) = (0, 0, 0);
        let dir = |from: Point, to: Point| {
            let ((x0, y0), (x1, y1)) = (mm(from), mm(to));
            let (dx, dy) = (x1 - x0, y1 - y0);
            let l = libm::sqrt(dx * dx + dy * dy);
            (dx / l, dy / l)
        };
        for i in 0..4_000 {
            // k steps of up to about 2 mm from within 100 mm of the origin,
            // or of up to about 14 µm anywhere on A3.
            let near_origin = i % 2 == 0;
            let (a, d, k) = if near_origin {
                let scale = if i % 4 == 0 { 400.0 } else { 2_000.0 };
                let a = p((r.next_f64() * 100_000.0) as i32, (r.next_f64() * 100_000.0) as i32);
                let d = (1 + (r.next_f64() * scale) as i32, (r.next_f64() * scale) as i32 - (scale as i32) / 2);
                (a, d, 2 + (r.next_f64() * 500.0) as i32)
            } else {
                let a = p((r.next_f64() * 400_000.0) as i32, (r.next_f64() * 280_000.0) as i32);
                let d = (1 + (r.next_f64() * 10.0) as i32, (r.next_f64() * 21.0) as i32 - 10);
                (a, d, 2 + (r.next_f64() * 100.0) as i32)
            };
            let j = 1 + (r.next_f64() * (k - 1) as f64) as i32;
            let (b, c) = (p(a.x + k * d.0, a.y + k * d.1), p(a.x + j * d.0, a.y + j * d.1));
            // The planner's directions at b, and each bound alone.
            let (u0, u1) = (dir(a, b), dir(b, c));
            let (sx, sy) = (u0.0 + u1.0, u0.1 + u1.1);
            let under = sx * sx + sy * sy < EXACT_REVERSAL;
            if under {
                *(if near_origin { &mut long } else { &mut short }) += 1;
                noisy += (sx != 0.0 || sy != 0.0) as u32;
                assert_eq!(junction(u0, u1, 2_500.0, a_, 2.0), 0.0, "{a:?} {b:?} {c:?}");
                assert_eq!(centripetal(u0, u1, 1.0, a_), 0.0, "{a:?} {b:?} {c:?}");
            }
            snapped.push(under);
            ps.push(0, &[a, b, c]);
        }
        assert!(
            long > 1_800 && short > 200,
            "{long} of 2,000 long and {short} of 2,000 short ones under the threshold"
        );
        assert!(noisy > 1_000, "{noisy} a hair off opposite, yet under the threshold");
        // The whole planner, through every invariant, with every motion.
        let mut fastest = 0.0;
        for m in motions() {
            let plan = checked(&ps, &m, p(0, 0), None);
            for (ends, &under) in plan.pen.chunks(2).zip(&snapped) {
                let v = plan.segments[ends[0].segment as usize].v1;
                if under {
                    assert_eq!(v, 0.0);
                }
                fastest = if v > fastest { v } else { fastest };
            }
        }
        assert!(fastest < 2e-6, "the fastest reversal passes at {fastest} mm/s");
        // The adversarial set's two reversals between other points stop.
        let two = paths(&[
            &[p(1_000, 1_000), p(13_635, 86_196), p(5_585, 31_916)],
            &[p(1_000, 1_000), p(142_570, 36_490), p(7_897, 2_729), p(142_570, 36_490)],
        ]);
        for m in motions() {
            let plan = checked(&two, &m, p(0, 0), None);
            let speeds: Vec<f64> = plan.segments.iter().map(|s| s.v1).collect();
            // A travel, then each path's drawing segments.
            assert_eq!(speeds[1], 0.0);
            assert_eq!((speeds[4], speeds[5]), (0.0, 0.0));
        }
    }

    #[test]
    fn a_budget_only_planner_keeps_nothing() {
        // That is what lets `budget` run on a drawing whose plan wouldn't
        // fit in memory.
        let d = make_drawing(20, 50, 1);
        let plan = plan_drawing(&d, Planner::budget_only(&motion(), 0.0, 0.0));
        assert!(plan.segments.is_empty() && plan.pen.is_empty());
        assert_eq!((plan.segments.capacity(), plan.pen.capacity()), (0, 0));
        assert_eq!(plan.budget, plan_drawing(&d, Planner::new(&motion(), 0.0, 0.0)).budget);
    }

    #[test]
    fn the_walks_stop_after_1024_points() {
        // Fed in mm, steps can be far under a micrometre, and four
        // baselines of path can hold many thousands of points. Two turns
        // round a circle of 0.1 mm across in steps of 0.1 µm: no point is
        // the baseline away, and the walks stop after 1,024 points, as the
        // invariant walker's rule says. The points they reach are then
        // nearer than the baseline to each other (the path turns back within
        // it), so the vertex's own segments give the limit: the polygon's
        // circle, v² = ½·a·step·tan(θ/2), with θ = π − one step's turn.
        let m = motion();
        let steps = 3_142;
        let at = |i: usize| {
            let t = TAU * i as f64 / steps as f64;
            (50.0 + 0.05 * libm::cos(t), 50.0 + 0.05 * libm::sin(t))
        };
        let (xs, ys): (Vec<f64>, Vec<f64>) = (0..=2 * steps).map(at).unzip();
        let l: Vec<f64> = (0..2 * steps).map(|k| libm::hypot(xs[k + 1] - xs[k], ys[k + 1] - ys[k])).collect();
        assert_eq!((walk_back(&xs, &ys, &l, steps), walk_on(&xs, &ys, &l, steps)), (steps - 1_024, steps + 1_024));
        let mut planner = Planner::new(&m, at(0).0, at(0).1);
        planner.path((0..=2 * steps).map(at));
        let plan = planner.finish();
        assert_eq!(plan.segments.len(), 2 * steps);
        sideways(&plan.segments, m.draw.a);
        let turn = TAU / steps as f64;
        let step = 2.0 * 0.05 * libm::sin(turn / 2.0);
        let mid = plan.segments[steps].v1;
        close(mid * mid, 0.5 * m.draw.a * step * libm::tan((PI - turn) / 2.0), 1e-6);
    }

    #[test]
    fn steps_under_the_threshold_add_up() {
        // Fed in mm, a point under MIN_LENGTH from the last one kept is
        // skipped, and the next is measured from the last one kept, not from
        // the skipped one: the steps add up, and the path ends where its
        // points end. (20,000 steps: each vertex's centripetal walks go
        // 1,024 points each way on this path.)
        let mut planner = Planner::new(&motion(), 0.0, 0.0);
        let (step, n) = (0.4e-9, 20_000);
        planner.path((0..=n).map(|i| (i as f64 * step, 0.0)));
        let plan = planner.finish();
        let end = plan.segments.last().expect("some segments").x1;
        assert!(libm::fabs(end - n as f64 * step) < 2.0 * MIN_LENGTH, "ends at {end} mm");
        close(plan.budget.draw_mm, n as f64 * step, 1e-4);
    }
}

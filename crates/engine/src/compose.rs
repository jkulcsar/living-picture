//! The composer (PLAN.md §3): it fits a picture's lines to the paper. Three
//! stages, each run on one path at a time, so a job can go path by path:
//!
//! 1. **Clip** to a rectangle, usually the profile's picture. A line that
//!    leaves it ends at the border and starts again where it comes back.
//! 2. **Simplify**: Douglas–Peucker drops the points that bend the line by
//!    less than a tolerance, 0.1 mm by default, as the prototype does. It
//!    works through a long path in windows ([`SIMPLIFY_WINDOW`]), so its
//!    time grows with the path's length, not with its square.
//! 3. **Cap** the ink ([`Ledger`]): a piece of line that would overfill its
//!    5 mm cell is left out, and the pen lifts over it. A run of line next
//!    to such a gap that is shorter than a minimum, 2 mm by default, goes
//!    too, and its ink is given back: a pen lift for a short tick isn't
//!    worth it.
//!
//! [`Prepare`] runs the three on one path after another and reuses its
//! buffers; [`compose`] runs it on a whole picture, and [`clip`],
//! [`simplify`] and [`cap`] run one stage on one. Joining ends is the order
//! stage's work.
//!
//! A path whose points are all the same point is a dot: it has no length
//! and no ink. Every stage keeps a dot, as a one-point path, except that
//! clipping drops a dot outside the rectangle.
//!
//! Points are within ±[`MAX_COORD`], as [`Paths`] holds them. The stages
//! decide in integers where they can (inside or outside, which side of a
//! segment), compute in `f64` with `+ − × ÷` only, and round new points
//! with [`to_coord`], so every build gives the same bits.

use alloc::vec::Vec;

use crate::geom::{MAX_COORD, Point, Rect, to_coord};
use crate::ledger::Ledger;
use crate::paths::{Paths, Pen};

/// The composer's settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComposeOptions {
    /// The simplification's tolerance in µm: how far a dropped point may be
    /// from the simplified line. 0 skips simplification.
    pub simplify_um: u32,
    /// The shortest run of line the ink cap leaves where it cuts a line, in
    /// µm: a shorter run next to a piece the cap refused is left out too,
    /// and its ink given back ([`cap_path`]). A path the cap doesn't cut
    /// stays, however short. 0 keeps every run.
    pub min_run_um: u32,
}

impl ComposeOptions {
    /// A tolerance of 0.1 mm, the prototype's: a third of a fineliner's
    /// line. Runs the cap cuts are 2 mm at least: each costs a pen lift
    /// (0.24 s in S1's profile, and the travel).
    pub const DEFAULT: ComposeOptions = ComposeOptions { simplify_um: 100, min_run_um: 2_000 };
}

impl Default for ComposeOptions {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Clip, simplify and cap, one path at a time, with the buffers reused from
/// path to path.
#[derive(Clone, Debug)]
pub struct Prepare {
    rect: Rect,
    options: ComposeOptions,
    clipper: Clipper,
    simplifier: Simplifier,
    capper: Capper,
    /// A clipped part, simplified.
    simple: Vec<Point>,
}

impl Prepare {
    /// For lines clipped to `rect`, usually the profile's `picture`.
    pub fn new(rect: Rect, options: ComposeOptions) -> Self {
        Prepare {
            rect,
            options,
            clipper: Clipper::default(),
            simplifier: Simplifier::default(),
            capper: Capper::default(),
            simple: Vec::new(),
        }
    }

    /// Clips one path, simplifies each part and caps it, and adds what is
    /// left to `out`. The ledger counts the ink added.
    ///
    /// Panics if `pen` has no cap in the ledger ([`Ledger::has_pen`]),
    /// whatever the path, even a dot or a path wholly outside the
    /// rectangle: the caller checks pens first.
    pub fn path(&mut self, pen: Pen, points: &[Point], ledger: &mut Ledger, out: &mut Paths) {
        check_pen(pen, ledger);
        let Prepare { rect, options, clipper, simplifier, capper, simple } = self;
        clipper.run(points, *rect, |part| {
            let part = if options.simplify_um == 0 {
                part
            } else {
                simple.clear();
                simplifier.run(part, options.simplify_um, simple);
                simple.as_slice()
            };
            capper.run(pen, part, options.min_run_um, ledger, out);
        });
    }
}

/// The composer on a whole picture: [`Prepare`] on each path, in order.
///
/// Panics if a path's pen has no cap in the ledger.
pub fn compose(paths: &Paths, rect: Rect, options: ComposeOptions, ledger: &mut Ledger) -> Paths {
    let mut prepare = Prepare::new(rect, options);
    let mut out = Paths::with_capacity(paths.len(), paths.point_count());
    for p in paths.iter() {
        prepare.path(p.pen, p.points, ledger, &mut out);
    }
    out
}

// ---------------------------------------------------------------------------
// Clipping

/// Clips one path to `rect`, a closed rectangle, and adds the parts inside
/// it to `out`, in order.
///
/// Where the path leaves the rectangle, its part ends on the border, and a
/// new part starts where it comes back in; a segment with both ends
/// outside still gives the part of it inside. A point on the border is the
/// exact crossing (Liang–Barsky, in `f64` from the integer ends) rounded to
/// the micrometre and held inside the rectangle, so it is within a
/// micrometre of the original segment. A part needs two distinct points, so
/// a line that only touches the rectangle is dropped; a dot is kept if it
/// is inside. No part repeats a point consecutively.
pub fn clip_path(pen: Pen, points: &[Point], rect: Rect, out: &mut Paths) {
    Clipper::default().run(points, rect, |part| out.push(pen, part));
}

/// [`clip_path`] on every path, in order.
pub fn clip(paths: &Paths, rect: Rect) -> Paths {
    let mut clipper = Clipper::default();
    let mut out = Paths::new();
    for p in paths.iter() {
        clipper.run(p.points, rect, |part| out.push(p.pen, part));
    }
    out
}

/// Clipping's buffer.
#[derive(Clone, Debug, Default)]
struct Clipper {
    /// The part being built.
    part: Vec<Point>,
}

impl Clipper {
    /// Calls `emit` with each part of `points` inside `rect`, in order.
    fn run(&mut self, points: &[Point], rect: Rect, mut emit: impl FnMut(&[Point])) {
        let part = &mut self.part;
        part.clear();
        let Some(&first) = points.first() else { return };
        if is_dot(points) {
            if rect.contains(first) {
                emit(&points[..1]);
            }
            return;
        }
        if rect.contains(first) {
            part.push(first);
        }
        for w in points.windows(2) {
            let (a, b) = (w[0], w[1]);
            let (a_in, b_in) = (rect.contains(a), rect.contains(b));
            if a_in && b_in {
                // The rectangle is convex: the whole segment is inside.
                push_new(part, b);
                continue;
            }
            // With an end inside, the segment always meets the rectangle,
            // so `None` means both ends are outside, and the part is empty.
            let Some((t0, t1)) = liang_barsky(a, b, rect) else {
                flush(part, &mut emit);
                continue;
            };
            if !a_in {
                push_new(part, point_at(a, b, t0, rect));
            }
            push_new(part, if b_in { b } else { point_at(a, b, t1, rect) });
            if !b_in {
                flush(part, &mut emit);
            }
        }
        flush(part, &mut emit);
    }
}

/// Liang–Barsky: the parameters `t0 ≤ t1` within [0, 1] between which the
/// segment from `a` to `b` is inside `rect`, or `None` if it misses it.
///
/// Every difference of integer coordinates is exact in an `f64`, so the
/// signs are exact: an end inside gives exactly `t0 = 0` or `t1 = 1`.
fn liang_barsky(a: Point, b: Point, rect: Rect) -> Option<(f64, f64)> {
    let (ax, ay) = (a.x as f64, a.y as f64);
    let (dx, dy) = (b.x as f64 - ax, b.y as f64 - ay);
    let (mut t0, mut t1) = (0.0, 1.0);
    // The point at t is inside a border's half-plane when p·t ≤ q.
    let borders =
        [(-dx, ax - rect.x0 as f64), (dx, rect.x1 as f64 - ax), (-dy, ay - rect.y0 as f64), (dy, rect.y1 as f64 - ay)];
    for (p, q) in borders {
        if p == 0.0 {
            // Parallel to the border: wholly outside it, or never across.
            if q < 0.0 {
                return None;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                // Coming in across the border.
                if t > t0 {
                    t0 = t;
                }
            } else if t < t1 {
                // Going out across it.
                t1 = t;
            }
        }
    }
    if t0 > t1 { None } else { Some((t0, t1)) }
}

/// The point at `t` along the segment from `a` to `b`, rounded to the
/// micrometre and held inside `rect`. Rounding alone already keeps it
/// inside, since the exact point is and the borders are whole micrometres;
/// holding it there makes sure.
fn point_at(a: Point, b: Point, t: f64, rect: Rect) -> Point {
    let (ax, ay) = (a.x as f64, a.y as f64);
    let x = ax + t * (b.x as f64 - ax);
    let y = ay + t * (b.y as f64 - ay);
    rect.clamp(Point::new(to_coord(x), to_coord(y)))
}

/// Hands over a part of two points or more, and starts a new one.
fn flush(part: &mut Vec<Point>, emit: &mut impl FnMut(&[Point])) {
    if part.len() >= 2 {
        emit(part);
    }
    part.clear();
}

/// Adds `p` unless it repeats the last point.
fn push_new(points: &mut Vec<Point>, p: Point) {
    if points.last() != Some(&p) {
        points.push(p);
    }
}

/// Whether every point is the first: a dot, however many times it is
/// written. `points` isn't empty.
fn is_dot(points: &[Point]) -> bool {
    points.iter().all(|&p| p == points[0])
}

// ---------------------------------------------------------------------------
// Simplification

/// How many points Douglas–Peucker looks at together, at most. A longer
/// path is simplified in windows that share their ends, which always stay:
/// points 0 to 1,023, then 1,023 to 2,046, and so on. Within a window the
/// work can grow with the square of its length (when every split takes
/// one point off), so over a whole path it grows only with the path's
/// length; the price is a kept point every 1,023 points at least, unless
/// the path collapses to a dot ([`simplify_points`]).
pub const SIMPLIFY_WINDOW: usize = 1024;

/// Appends the simplified `points` to `out`.
///
/// Consecutive duplicates go first, then Douglas–Peucker: a point stays when
/// its squared distance to the segment between the points kept around it
/// (the segment, not its line) is over `tolerance_um²`; among points equally
/// far, the first is tried. It runs on one window of [`SIMPLIFY_WINDOW`]
/// points after another, counted once the duplicates are gone.
///
/// The path's ends always stay, and so do each window's (but for the dot
/// below), but no point is kept twice in a row: a window that starts and ends at one point, with
/// everything between within the tolerance of it, leaves that point once.
///
/// A closed path (first = last) all within the tolerance of its first point
/// collapses to that point, a dot, however long it is. This is checked
/// first, over the whole path, not window by window. Any other closed path
/// stays closed, with at least one other point. A tolerance of 0 removes
/// only duplicates and points exactly on the segment between their
/// neighbours.
///
/// The points must be within ±[`MAX_COORD`], as [`Paths`] holds them: the
/// distances are exact only there. A debug build checks it; a release
/// build would give a wrong result without a sign.
pub fn simplify_points(points: &[Point], tolerance_um: u32, out: &mut Vec<Point>) {
    Simplifier::default().run(points, tolerance_um, out);
}

/// [`simplify_points`] on every path, in order.
pub fn simplify(paths: &Paths, tolerance_um: u32) -> Paths {
    let mut simplifier = Simplifier::default();
    let mut out = Paths::with_capacity(paths.len(), paths.point_count());
    let mut points = Vec::new();
    for p in paths.iter() {
        points.clear();
        simplifier.run(p.points, tolerance_um, &mut points);
        out.push(p.pen, &points);
    }
    out
}

/// Simplification's buffers.
#[derive(Clone, Debug, Default)]
struct Simplifier {
    /// Whether each point stays.
    keep: Vec<bool>,
    /// Douglas–Peucker's spans still to look at, as (first, last) indices.
    stack: Vec<(usize, usize)>,
    /// What the work was, for the tests that bound it.
    #[cfg(test)]
    work: Work,
}

/// How much work simplification did, counted in tests only.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Default)]
struct Work {
    /// Distances computed.
    distances: u64,
    /// The most spans on the stack at once.
    deepest: usize,
}

impl Simplifier {
    /// [`simplify_points`].
    fn run(&mut self, points: &[Point], tolerance_um: u32, out: &mut Vec<Point>) {
        debug_assert!(points.iter().all(|p| p.in_range()), "a point beyond ±{MAX_COORD} µm");
        let start = out.len();
        for &p in points {
            if out.len() == start || out[out.len() - 1] != p {
                out.push(p);
            }
        }
        let n = out.len() - start;
        if n < 3 {
            return;
        }
        // A closed path all within the tolerance of its first point is a dot,
        // however many windows it spans. Up to one window, Douglas–Peucker
        // finds the same, with the same arithmetic: its segment from the
        // first point to the last is that one point.
        let a = out[start];
        let tolerance = tolerance_um as f64;
        let tolerance2 = tolerance * tolerance;
        if out[out.len() - 1] == a && out[start..].iter().all(|&q| q.dist2(a) as f64 <= tolerance2) {
            out.truncate(start + 1);
            return;
        }
        self.mark(&out[start..], tolerance_um);
        // Two points kept in a row are the same point only at the ends of a
        // window that lost everything between them: a loop within the
        // tolerance of where it started. One of them goes. A path can't be
        // left with one point here: that is the dot above.
        let mut kept = start;
        for i in 0..n {
            let q = out[start + i];
            if self.keep[i] && (kept == start || out[kept - 1] != q) {
                out[kept] = q;
                kept += 1;
            }
        }
        out.truncate(kept);
    }

    /// Douglas–Peucker over `points` (at least two, without consecutive
    /// duplicates), one window of [`SIMPLIFY_WINDOW`] points after
    /// another: sets `keep[i]` for each point that stays.
    fn mark(&mut self, points: &[Point], tolerance_um: u32) {
        let n = points.len();
        let tolerance = tolerance_um as f64;
        let tolerance2 = tolerance * tolerance;
        self.keep.clear();
        self.keep.resize(n, false);
        let mut first = 0;
        while first < n - 1 {
            let last = (first + SIMPLIFY_WINDOW - 1).min(n - 1);
            self.keep[first] = true;
            self.keep[last] = true;
            self.mark_window(points, first, last, tolerance2);
            first = last;
        }
    }

    /// Douglas–Peucker between `points[first]` and `points[last]`, which
    /// stay. The spans to look at are kept on an explicit stack, never by
    /// recursion: a window that splits unevenly would go deep enough to
    /// overflow WebAssembly's stack. The spans are disjoint, so the order
    /// they are taken in doesn't change the result.
    fn mark_window(&mut self, points: &[Point], first: usize, last: usize, tolerance2: f64) {
        self.stack.clear();
        self.stack.push((first, last));
        while let Some((first, last)) = self.stack.pop() {
            #[cfg(test)]
            {
                self.work.distances += (last - first - 1) as u64;
                self.work.deepest = self.work.deepest.max(self.stack.len() + 1);
            }
            let (a, b) = (points[first], points[last]);
            // The point furthest from the segment; the first of equals.
            let mut far = (first, -1.0);
            for (i, &p) in points[first + 1..last].iter().enumerate() {
                let d = dist2_to_segment(p, a, b);
                if d > far.1 {
                    far = (first + 1 + i, d);
                }
            }
            if far.1 > tolerance2 {
                self.keep[far.0] = true;
                self.stack.push((first, far.0));
                self.stack.push((far.0, last));
            }
        }
    }
}

/// The squared distance in µm² from `p` to the segment from `a` to `b`.
///
/// Which part of the segment is nearest (`a`, `b`, or a point between) is
/// decided exactly, in integers, and so is whether `p` is on the segment's
/// line: only the distance from the line divides, and it is exactly 0 for a
/// point on it.
fn dist2_to_segment(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b.x as i64 - a.x as i64, b.y as i64 - a.y as i64);
    let (px, py) = (p.x as i64 - a.x as i64, p.y as i64 - a.y as i64);
    // Differences are within ±2³¹, so each product fits an i64. The dot
    // product's sum may not, at the far corners of the range, so it is
    // summed in i128. The cross product is twice the area of a triangle
    // inside a square of side 2³¹, at most 2⁶², so it fits an i64.
    let dot = (px * dx) as i128 + (py * dy) as i128;
    let len2 = a.dist2(b);
    if dot <= 0 {
        // Nearest to `a`; this includes a segment of no length.
        p.dist2(a) as f64
    } else if dot >= len2 as i128 {
        p.dist2(b) as f64
    } else {
        let cross = (px * dy - py * dx) as f64;
        cross * cross / len2 as f64
    }
}

// ---------------------------------------------------------------------------
// The ink cap

/// Caps one path's ink and adds what is left to `out`.
///
/// Each segment is split where it crosses a cell border
/// ([`Grid::crossings`](crate::ledger::Grid::crossings)), and each piece
/// is admitted with [`Ledger::try_add`]. A piece that doesn't fit ends the
/// run of line before it: the pen lifts over the piece and comes down at
/// its far end, where a new run starts. A run that the cap cuts so (a
/// refused piece before or after it) and that is shorter than `min_run_um`
/// (the sum of its pieces' [`Point::dist`]) is left out too: its ink is
/// given back at once ([`Ledger::remove`]), so later pieces may use the
/// room, though the refused piece isn't tried again. A path the cap doesn't
/// cut stays whole, however short. A stretch left with one point is
/// dropped; a dot passes as a one-point path (no length, no ink).
///
/// A closed path (first point = last) is capped like any other: its start
/// counts as an end. Where the cap cuts it, its first and last runs are
/// judged apart, though they meet at the start and order may join them
/// into one line. So what the cap leaves of a small ring can depend on
/// where the path starts. Two runs under the minimum, one on each side of
/// the start, both go; started elsewhere, the same line is one run as long
/// as both, and may stay.
///
/// What comes out is the admitted pieces that are kept, joined where they
/// meet, so [`Ledger::measure`] of everything added equals what the ledger
/// gained, exactly, and no cell that held at most
/// [`FULL`](crate::ledger::FULL) goes over it. The only new points are where
/// the line crosses a cell border.
///
/// Panics if `pen` has no cap in the ledger ([`Ledger::has_pen`]), for a
/// dot too.
pub fn cap_path(pen: Pen, points: &[Point], min_run_um: u32, ledger: &mut Ledger, out: &mut Paths) {
    Capper::default().run(pen, points, min_run_um, ledger, out);
}

/// [`cap_path`] on every path, in order.
///
/// Panics if a path's pen has no cap in the ledger.
pub fn cap(paths: &Paths, min_run_um: u32, ledger: &mut Ledger) -> Paths {
    let mut capper = Capper::default();
    let mut out = Paths::with_capacity(paths.len(), paths.point_count());
    for p in paths.iter() {
        capper.run(p.pen, p.points, min_run_um, ledger, &mut out);
    }
    out
}

/// Panics if `pen` has no cap in the ledger.
fn check_pen(pen: Pen, ledger: &Ledger) {
    assert!(ledger.has_pen(pen), "pen {pen} has no cap in the ledger");
}

/// The ink cap's buffers.
#[derive(Clone, Debug, Default)]
struct Capper {
    /// The pen-down run being built.
    line: Vec<Point>,
    /// Where one segment crosses cell borders, then its far end.
    cuts: Vec<Point>,
}

impl Capper {
    /// [`cap_path`].
    fn run(&mut self, pen: Pen, points: &[Point], min_run_um: u32, ledger: &mut Ledger, out: &mut Paths) {
        check_pen(pen, ledger);
        let Some(&first) = points.first() else { return };
        if is_dot(points) {
            out.push(pen, &points[..1]);
            return;
        }
        let min_run = min_run_um as f64;
        let (line, cuts) = (&mut self.line, &mut self.cuts);
        line.clear();
        line.push(first);
        // The run's length, and whether a refused piece came before it.
        let mut length = 0.0;
        let mut cut = false;
        for w in points.windows(2) {
            let (a, b) = (w[0], w[1]);
            if a == b {
                continue;
            }
            cuts.clear();
            ledger.grid().crossings(a, b, cuts);
            cuts.push(b);
            let mut from = a;
            for &to in cuts.iter() {
                if ledger.try_add(pen, from, to) {
                    length += from.dist(to);
                } else {
                    // The pen lifts over this piece, and the run before it
                    // ends, cut.
                    end_run(pen, line, length < min_run, ledger, out);
                    line.clear();
                    length = 0.0;
                    cut = true;
                }
                line.push(to);
                from = to;
            }
        }
        end_run(pen, line, cut && length < min_run, ledger, out);
    }
}

/// Ends a run of admitted pieces: adds it to `out`, or, if `give_back`,
/// leaves it out and gives each piece's ink back. A run of one point has
/// neither line nor ink.
fn end_run(pen: Pen, line: &[Point], give_back: bool, ledger: &mut Ledger, out: &mut Paths) {
    if line.len() < 2 {
        return;
    }
    if give_back {
        for w in line.windows(2) {
            ledger.remove(pen, w[0], w[1]);
        }
    } else {
        out.push(pen, line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::{FULL, Grid};
    use crate::rand::Mulberry32;
    use alloc::vec;

    fn p(x: i32, y: i32) -> Point {
        Point::new(x, y)
    }

    /// Each path's points.
    fn parts(paths: &Paths) -> Vec<Vec<Point>> {
        paths.iter().map(|q| q.points.to_vec()).collect()
    }

    fn min(a: f64, b: f64) -> f64 {
        if b < a { b } else { a }
    }

    /// The distance from (x, y) to a segment, in plain `f64`, as a check
    /// independent of the module's.
    fn dist_to_segment(x: f64, y: f64, a: Point, b: Point) -> f64 {
        let (ax, ay) = (a.x as f64, a.y as f64);
        let (dx, dy) = (b.x as f64 - ax, b.y as f64 - ay);
        let len2 = dx * dx + dy * dy;
        // f64::clamp is plain comparisons (not min and max), so allowed.
        let t = if len2 == 0.0 { 0.0 } else { ((x - ax) * dx + (y - ay) * dy) / len2 }.clamp(0.0, 1.0);
        let (ex, ey) = (ax + t * dx - x, ay + t * dy - y);
        libm::sqrt(ex * ex + ey * ey)
    }

    /// The distance from (x, y) to a polyline (or to its one point).
    fn dist_to_line(x: f64, y: f64, line: &[Point]) -> f64 {
        if line.len() == 1 {
            return dist_to_segment(x, y, line[0], line[0]);
        }
        line.windows(2).fold(f64::INFINITY, |m, w| min(m, dist_to_segment(x, y, w[0], w[1])))
    }

    /// A polyline's length in µm.
    fn length(line: &[Point]) -> f64 {
        line.windows(2).map(|w| w[0].dist(w[1])).sum()
    }

    /// Paths of one pen.
    fn paths_of(pen: Pen, lines: &[Vec<Point>]) -> Paths {
        let mut out = Paths::new();
        for line in lines {
            out.push(pen, line);
        }
        out
    }

    /// An integer from `lo` to `hi`, both included, any width.
    fn uniform(r: &mut Mulberry32, lo: i32, hi: i32) -> i32 {
        let span = (hi as i64 - lo as i64 + 1) as u64;
        (lo as i64 + (((r.next_u32() as u64) << 32 | r.next_u32() as u64) % span) as i64) as i32
    }

    fn random_point(r: &mut Mulberry32, x0: i32, y0: i32, w: i32, h: i32) -> Point {
        p(x0 + (r.next_f64() * w as f64) as i32, y0 + (r.next_f64() * h as f64) as i32)
    }

    /// A smooth random walk, a point every 0.2–1 mm.
    fn walk(r: &mut Mulberry32, n: usize) -> Vec<Point> {
        let (mut x, mut y) = (200_000.0, 150_000.0);
        let mut angle = r.next_f64() * core::f64::consts::TAU;
        (0..n)
            .map(|_| {
                angle += (r.next_f64() - 0.5) * 0.6;
                let step = 200.0 + r.next_f64() * 800.0;
                x += step * libm::cos(angle);
                y += step * libm::sin(angle);
                p(to_coord(x), to_coord(y))
            })
            .collect()
    }

    // --- Clipping

    const R: Rect = Rect::new(0, 0, 10_000, 10_000);

    fn clipped(points: &[Point], rect: Rect) -> Vec<Vec<Point>> {
        let mut out = Paths::new();
        clip_path(3, points, rect, &mut out);
        assert!(out.iter().all(|q| q.pen == 3));
        parts(&out)
    }

    #[test]
    fn a_path_inside_is_unchanged() {
        let path = [p(0, 0), p(5_000, 1), p(10_000, 10_000), p(3, 9_999), p(5_000, 1)];
        assert_eq!(clipped(&path, R), [path.to_vec()]);
    }

    #[test]
    fn a_path_that_leaves_and_comes_back_gives_two_parts_ending_on_the_border() {
        let path = [p(5_000, 5_000), p(15_000, 5_000), p(5_000, 6_000)];
        assert_eq!(
            clipped(&path, R),
            [vec![p(5_000, 5_000), p(10_000, 5_000)], vec![p(10_000, 5_500), p(5_000, 6_000)]]
        );
        // Out across one side, along outside it, and in across another; the
        // crossings at y = 3,666.7 and x = 1,666.7 round to the micrometre.
        let path = [p(2_000, 3_000), p(-1_000, 4_000), p(-1_000, 12_000), p(3_000, 9_000)];
        assert_eq!(clipped(&path, R), [vec![p(2_000, 3_000), p(0, 3_667)], vec![p(1_667, 10_000), p(3_000, 9_000)]]);
    }

    #[test]
    fn a_path_along_the_border_is_inside() {
        let path = [p(0, 0), p(0, 10_000), p(10_000, 10_000), p(10_000, 0)];
        assert_eq!(clipped(&path, R), [path.to_vec()]);
        // A micrometre outside it, it is gone.
        assert!(clipped(&[p(-1, 0), p(-1, 10_000)], R).is_empty());
    }

    #[test]
    fn a_path_all_outside_is_dropped() {
        let around = [p(-100, -100), p(10_100, -100), p(10_100, 10_100), p(-100, 10_100), p(-100, -100)];
        assert!(clipped(&around, R).is_empty());
        assert!(clipped(&[p(-5_000, 20_000), p(30_000, 20_000)], R).is_empty());
    }

    #[test]
    fn a_segment_cutting_a_corner_keeps_its_inside_part() {
        assert_eq!(clipped(&[p(-1_000, 3_000), p(3_000, -1_000)], R), [vec![p(0, 2_000), p(2_000, 0)]]);
        // Across the whole rectangle, corner to corner and beyond.
        assert_eq!(clipped(&[p(-5_000, -5_000), p(15_000, 15_000)], R), [vec![p(0, 0), p(10_000, 10_000)]]);
        // Only touching a corner leaves one point: nothing.
        assert!(clipped(&[p(-1_000, 1_000), p(1_000, -1_000)], R).is_empty());
    }

    #[test]
    fn border_points_round_half_up_and_stay_inside() {
        // Across x = 10,000 at y = 9,999.5, which rounds to the corner.
        assert_eq!(clipped(&[p(5_000, 9_999), p(15_000, 10_000)], R), [vec![p(5_000, 9_999), p(10_000, 10_000)]]);
        // In at (9,999.5, 0) and out at (10,000, 0.33): one point, so nothing.
        assert!(clipped(&[p(9_998, -1), p(10_001, 1)], R).is_empty());
        // The guard: a point computed past the border is held at it.
        assert_eq!(point_at(p(0, 0), p(20_000, 30_000), 0.6, R), p(10_000, 10_000));
    }

    #[test]
    fn a_dot_inside_stays_and_a_dot_outside_goes() {
        assert_eq!(clipped(&[p(10_000, 0)], R), [vec![p(10_000, 0)]]);
        assert!(clipped(&[p(10_001, 0)], R).is_empty());
        // A dot written twice is still a dot.
        assert_eq!(clipped(&[p(5, 5), p(5, 5)], R), [vec![p(5, 5)]]);
        assert!(clipped(&[], R).is_empty());
    }

    #[test]
    fn clipped_parts_never_repeat_a_point() {
        let path = [p(1, 1), p(1, 1), p(2, 2), p(2, 2), p(20_000, 2), p(3, 3), p(3, 3)];
        assert_eq!(clipped(&path, R), [vec![p(1, 1), p(2, 2), p(10_000, 2)], vec![p(10_000, 3), p(3, 3)]]);
        // Out through a border point and straight back in through it.
        let path = [p(5_000, 5_000), p(10_000, 5_000), p(12_000, 5_000), p(10_000, 5_000), p(6_000, 6_000)];
        assert_eq!(
            clipped(&path, R),
            [vec![p(5_000, 5_000), p(10_000, 5_000)], vec![p(10_000, 5_000), p(6_000, 6_000)]]
        );
    }

    #[test]
    fn an_empty_rectangle_keeps_nothing() {
        assert!(clipped(&[p(0, 0), p(5, 5)], Rect::new(1, 1, 0, 0)).is_empty());
    }

    #[test]
    fn clipped_points_are_inside_and_on_the_original_segments() {
        let rect = Rect::new(1_000, 2_000, 61_000, 42_000);
        let on_border = |q: Point| q.x == rect.x0 || q.x == rect.x1 || q.y == rect.y0 || q.y == rect.y1;
        let mut r = Mulberry32::new(5);
        let mut kept = 0;
        for _ in 0..400 {
            let n = 2 + (r.next_u32() % 8) as usize;
            let path: Vec<Point> = (0..n).map(|_| random_point(&mut r, -20_000, -20_000, 100_000, 80_000)).collect();
            let out = clipped(&path, rect);
            for part in &out {
                assert!(part.len() >= 2);
                for w in part.windows(2) {
                    assert_ne!(w[0], w[1]);
                    // Both ends within a micrometre of one input segment.
                    let near = |q: Point, s: &[Point]| dist_to_segment(q.x as f64, q.y as f64, s[0], s[1]) <= 1.0;
                    assert!(path.windows(2).any(|s| near(w[0], s) && near(w[1], s)), "{w:?} of {path:?}");
                }
                for &q in part {
                    assert!(rect.contains(q), "{q:?}");
                    assert!(path.contains(&q) || on_border(q), "{q:?} is new but not on the border");
                }
                kept += part.len();
            }
            // No line inside is lost: every point of the input 2 µm or more
            // inside the rectangle is within a micrometre of the output.
            for s in path.windows(2) {
                for k in 0..=50 {
                    let t = k as f64 / 50.0;
                    let x = s[0].x as f64 + t * (s[1].x - s[0].x) as f64;
                    let y = s[0].y as f64 + t * (s[1].y - s[0].y) as f64;
                    let inner = Rect::new(rect.x0 + 2, rect.y0 + 2, rect.x1 - 2, rect.y1 - 2);
                    let inside =
                        x >= inner.x0 as f64 && x <= inner.x1 as f64 && y >= inner.y0 as f64 && y <= inner.y1 as f64;
                    if inside {
                        let d = out.iter().fold(f64::INFINITY, |m, part| min(m, dist_to_line(x, y, part)));
                        assert!(d <= 1.0, "({x}, {y}) of {path:?} lost: {d} µm from {out:?}");
                    }
                }
            }
        }
        assert!(kept > 1_000, "{kept}");
    }

    // --- Simplification

    fn simplified(points: &[Point], tolerance_um: u32) -> Vec<Point> {
        let mut out = vec![p(-7, -7)];
        simplify_points(points, tolerance_um, &mut out);
        // It appends.
        assert_eq!(out[0], p(-7, -7));
        out.split_off(1)
    }

    /// Douglas–Peucker's choice over points without consecutive duplicates.
    fn kept(points: &[Point], tolerance_um: u32) -> Vec<bool> {
        let mut s = Simplifier::default();
        s.mark(points, tolerance_um);
        s.keep
    }

    /// Calls `check(q, a, b)` for every dropped point `q`, with the points
    /// kept around it.
    fn each_dropped(points: &[Point], keep: &[bool], mut check: impl FnMut(Point, Point, Point)) {
        assert!(keep[0] && keep[points.len() - 1]);
        let mut before = 0;
        for i in 1..points.len() {
            if keep[i] {
                for &q in &points[before + 1..i] {
                    check(q, points[before], points[i]);
                }
                before = i;
            }
        }
    }

    /// Every dropped point is within `limit` µm of the segment between the
    /// points kept around it.
    fn assert_dropped_within(points: &[Point], keep: &[bool], limit: f64) {
        each_dropped(points, keep, |q, a, b| {
            let d = dist_to_segment(q.x as f64, q.y as f64, a, b);
            assert!(d <= limit, "{q:?}: {d} µm from {a:?}–{b:?}");
        });
    }

    /// Every dropped point is exactly on the segment between the points
    /// kept around it: in integers, on its line and between its ends.
    fn assert_dropped_on_the_segment(points: &[Point], keep: &[bool]) {
        each_dropped(points, keep, |q, a, b| {
            let (dx, dy) = (b.x as i128 - a.x as i128, b.y as i128 - a.y as i128);
            let (qx, qy) = (q.x as i128 - a.x as i128, q.y as i128 - a.y as i128);
            let dot = qx * dx + qy * dy;
            assert_eq!(qx * dy - qy * dx, 0, "{q:?} off {a:?}–{b:?}");
            assert!(dot >= 0 && dot <= dx * dx + dy * dy, "{q:?} beyond {a:?}–{b:?}");
        });
    }

    #[test]
    fn collinear_points_go() {
        let path = [p(0, 0), p(1_000, 1_000), p(2_000, 2_000), p(5_000, 5_000), p(5_000, 7_000), p(5_000, 9_000)];
        assert_eq!(simplified(&path, 100), [p(0, 0), p(5_000, 5_000), p(5_000, 9_000)]);
        // Two points, or one, stay as they are.
        assert_eq!(simplified(&path[..2], 100_000), path[..2]);
        assert_eq!(simplified(&path[..1], 100), path[..1]);
        assert!(simplified(&[], 100).is_empty());
    }

    #[test]
    fn a_point_further_than_the_tolerance_stays() {
        let path = [p(0, 0), p(5_000, 100), p(10_000, 0)];
        assert_eq!(simplified(&path, 100), [p(0, 0), p(10_000, 0)]);
        assert_eq!(simplified(&path, 99), path);
        // The distance is to the segment, not its line: a hairpin's turn
        // stays, though it is on the line through the ends.
        let hairpin = [p(0, 0), p(10_000, 0), p(5_000, 0)];
        assert_eq!(simplified(&hairpin, 4_999), hairpin);
        assert_eq!(simplified(&hairpin, 5_000), [p(0, 0), p(5_000, 0)]);
    }

    #[test]
    fn of_points_equally_far_the_first_is_tried() {
        // Both inner points are 5 mm from the chord; whichever stays, the
        // other is 3.2 mm from the new segment.
        let path = [p(0, 0), p(2_000, 5_000), p(8_000, 5_000), p(10_000, 0)];
        assert_eq!(simplified(&path, 4_000), [p(0, 0), p(2_000, 5_000), p(10_000, 0)]);
    }

    #[test]
    fn the_tolerance_is_respected() {
        let mut r = Mulberry32::new(11);
        for tolerance in [1, 50, 100, 400, 2_000] {
            for _ in 0..20 {
                let path = walk(&mut r, 300);
                let keep = kept(&path, tolerance);
                assert_dropped_within(&path, &keep, tolerance as f64 + 1.0);
                let out = simplified(&path, tolerance);
                let expected: Vec<Point> = path.iter().zip(&keep).filter(|(_, k)| **k).map(|(q, _)| *q).collect();
                assert_eq!(out, expected);
                assert_eq!((out[0], out[out.len() - 1]), (path[0], path[path.len() - 1]));
            }
        }
    }

    #[test]
    fn closed_loops_stay_closed_or_become_a_dot() {
        let square = [
            p(0, 0),
            p(5_000, 0),
            p(10_000, 0),
            p(10_000, 5_000),
            p(10_000, 10_000),
            p(5_000, 10_000),
            p(0, 10_000),
            p(0, 5_000),
            p(0, 0),
        ];
        assert_eq!(simplified(&square, 100), [p(0, 0), p(10_000, 0), p(10_000, 10_000), p(0, 10_000), p(0, 0)]);
        let tiny = [p(0, 0), p(50, 0), p(50, 50), p(0, 50), p(0, 0)];
        assert_eq!(simplified(&tiny, 100), [p(0, 0)]);
        assert_eq!(simplified(&tiny, 70), [p(0, 0), p(50, 50), p(0, 0)]);
        assert_eq!(simplified(&[p(3, 3), p(3, 3), p(3, 3)], 0), [p(3, 3)]);
    }

    #[test]
    fn a_tolerance_of_0_removes_only_duplicates_and_points_on_the_line() {
        let path = [
            p(0, 0),
            p(0, 0),
            p(1_000, 1_000),
            p(2_000, 2_000),
            p(3_000, 3_001),
            p(4_000, 4_000),
            p(4_000, 4_000),
            p(6_000, 0),
            p(5_000, 0),
        ];
        assert_eq!(
            simplified(&path, 0),
            [p(0, 0), p(2_000, 2_000), p(3_000, 3_001), p(4_000, 4_000), p(6_000, 0), p(5_000, 0)]
        );
        // On random paths of whole millimetres, many points are exactly on a
        // line; those, and only those, go.
        let mut r = Mulberry32::new(4);
        for _ in 0..200 {
            let mut path = vec![p(0, 0)];
            for _ in 0..40 {
                let last = path[path.len() - 1];
                let step = |r: &mut Mulberry32| (r.next_u32() % 3) as i32 - 1;
                path.push(p(last.x + 1_000 * step(&mut r), last.y + 1_000 * step(&mut r)));
            }
            path.dedup();
            if path.len() < 3 {
                continue;
            }
            assert_dropped_on_the_segment(&path, &kept(&path, 0));
        }
    }

    #[test]
    fn a_100_000_point_path_simplifies_in_one_go() {
        let mut r = Mulberry32::new(2);
        let path = walk(&mut r, 100_000);
        let keep = kept(&path, 100);
        assert_dropped_within(&path, &keep, 101.0);
        let out = simplified(&path, 100);
        assert!(out.len() > 1_000 && out.len() < 100_000, "{}", out.len());
    }

    /// A square spiral inwards from a side of 280 mm, its sides shrinking
    /// by `pitch` µm every second corner; with `midpoints`, a point
    /// exactly halfway along each side, written twice. Each of
    /// Douglas–Peucker's splits takes one corner off the outside.
    fn square_spiral(pitch: i32, midpoints: bool) -> Vec<Point> {
        let mut path = vec![p(0, 0)];
        let (mut x, mut y, mut len) = (0, 0, 280_000);
        let dirs = [(1, 0), (0, 1), (-1, 0), (0, -1)];
        let mut k = 0;
        while len > 0 {
            let (dx, dy) = dirs[k % 4];
            if midpoints {
                path.push(p(x + dx * len / 2, y + dy * len / 2));
                path.push(p(x + dx * len / 2, y + dy * len / 2));
            }
            x += dx * len;
            y += dy * len;
            path.push(p(x, y));
            if k % 2 == 1 {
                len -= pitch;
            }
            k += 1;
        }
        path
    }

    #[test]
    fn a_spiral_that_splits_unevenly_keeps_its_corners_and_its_window_ends() {
        let path = square_spiral(500, true);
        let mut deduped = path.clone();
        deduped.dedup();
        let n = deduped.len();
        assert!(n > 2 * SIMPLIFY_WINDOW, "{n}");
        let mut s = Simplifier::default();
        let mut out = Vec::new();
        s.run(&path, 10, &mut out);
        // The corners are at even indices, the midpoints at odd ones. Every
        // corner stays, and of the midpoints only those that end a window.
        let expected: Vec<Point> = (0..n)
            .filter(|&i| i % 2 == 0 || i % (SIMPLIFY_WINDOW - 1) == 0 || i == n - 1)
            .map(|i| deduped[i])
            .collect();
        assert_eq!(out, expected);
        assert_dropped_on_the_segment(&deduped, &kept(&deduped, 10));
        // The spans to look at pile up hundreds deep, as calls would in a
        // recursive version, but never past a window.
        assert!(s.work.deepest > 200 && s.work.deepest < SIMPLIFY_WINDOW, "{:?}", s.work);
    }

    #[test]
    fn long_paths_are_simplified_in_windows_whose_ends_stay() {
        // 3,000 points on a line: only the ends of the windows stay.
        let line: Vec<Point> = (0..3_000).map(|i| p(i * 10, i * 3)).collect();
        assert_eq!(simplified(&line, 100), [line[0], line[1_023], line[2_046], line[2_999]]);
        // Counted once the duplicates are gone.
        let doubled: Vec<Point> = line.iter().flat_map(|&q| [q, q]).collect();
        assert_eq!(simplified(&doubled, 100), [line[0], line[1_023], line[2_046], line[2_999]]);
        // A window's ends are found as the path's ends are: up to its size
        // there is one window.
        assert_eq!(simplified(&line[..SIMPLIFY_WINDOW], 100), [line[0], line[SIMPLIFY_WINDOW - 1]]);
        assert_eq!(
            simplified(&line[..SIMPLIFY_WINDOW + 1], 100),
            [line[0], line[SIMPLIFY_WINDOW - 1], line[SIMPLIFY_WINDOW]]
        );
    }

    #[test]
    fn a_long_loop_within_the_tolerance_becomes_a_dot() {
        // Round a triangle 1,023 times: every window starts and ends at the
        // first point.
        let triangle = [p(500, 500), p(510, 500), p(510, 510)];
        let path: Vec<Point> = (0..3 * 1_023 + 1).map(|i| triangle[i % 3]).collect();
        assert_eq!(simplified(&path, 100), [p(500, 500)]);
        // Round a square: the window ends are other corners, but all of it
        // is within 0.1 mm of the first point, so it is a dot too.
        let square = [p(500, 500), p(510, 500), p(510, 510), p(500, 510)];
        let path: Vec<Point> = (0..4 * 1_000 + 1).map(|i| square[i % 4]).collect();
        assert_eq!(simplified(&path, 100), [square[0]]);
        // At 10 µm the far corner is beyond the tolerance (14 µm): no dot.
        // The window ends are other corners, and stay; the loop stays closed.
        let out = simplified(&path, 10);
        assert_eq!(out, [square[0], square[3], square[2], square[1], square[0]]);
        // Back and forth along 10 µm, over two windows: a dot at exactly
        // the tolerance, a closed line a micrometre under it.
        let path: Vec<Point> = (0..1_501).map(|i| p(10 * (i % 2), 0)).collect();
        assert_eq!(simplified(&path, 10), [p(0, 0)]);
        assert_eq!(simplified(&path, 9), [p(0, 0), p(10, 0), p(0, 0)]);
        // An open path within the tolerance of its first point is no dot: it
        // keeps its ends.
        let open: Vec<Point> = path[..1_500].to_vec();
        assert_eq!(simplified(&open, 100), [p(0, 0), p(10, 0)]);
        assert_eq!(simplified(&[p(0, 0), p(50, 0), p(50, 50)], 100), [p(0, 0), p(50, 50)]);
    }

    #[test]
    fn a_closed_path_that_collapses_is_a_dot_at_any_length() {
        // A circle of 40 µm radius, round and round: all of it within
        // 0.1 mm of its first point. One fits a window, the other doesn't.
        let ring = |n: usize| -> Vec<Point> {
            let mut points: Vec<Point> = (0..n - 1)
                .map(|i| {
                    let t = i as f64 * 0.37;
                    p(20_000 + to_coord(40.0 * libm::cos(t)), 20_000 + to_coord(40.0 * libm::sin(t)))
                })
                .collect();
            points.dedup();
            points.push(points[0]);
            points
        };
        let short = ring(900);
        let long = ring(1_500);
        assert!(short.len() <= SIMPLIFY_WINDOW && long.len() > SIMPLIFY_WINDOW);
        assert_eq!(simplified(&short, 100), [short[0]]);
        assert_eq!(simplified(&long, 100), [long[0]]);
        // At 50 µm neither collapses: the ring is 80 µm across.
        assert!(simplified(&short, 50).len() > 2);
        assert!(simplified(&long, 50).len() > 2);
        // Through the composer both are dots: one point, no ink.
        let rect = Rect::new(0, 0, 50_000, 50_000);
        let mut l = ledger();
        let out = compose(&paths_of(0, &[short, long]), rect, ComposeOptions::DEFAULT, &mut l);
        assert_eq!(out.len(), 2);
        assert_eq!(out.point_count(), 2);
        assert_eq!(l, ledger());
    }

    #[test]
    fn up_to_a_window_the_dot_is_what_douglas_peucker_finds() {
        // Small closed paths round their first point, within a radius and
        // often with a point at exactly that radius, at tolerances just
        // under, at and over it. The check for a dot never changes what
        // Douglas–Peucker alone gives.
        let mut r = Mulberry32::new(17);
        let (mut dots, mut at_the_tolerance) = (0, 0);
        for _ in 0..400 {
            let a = p(1_000, 1_000);
            let radius = uniform(&mut r, 2, 8);
            let n = 3 + (r.next_u32() % 150) as usize;
            let mut path = vec![a];
            while path.len() < n - 1 {
                let (dx, dy) = (uniform(&mut r, -radius, radius), uniform(&mut r, -radius, radius));
                if dx * dx + dy * dy <= radius * radius {
                    path.push(p(a.x + dx, a.y + dy));
                }
            }
            path.push(a);
            path.dedup();
            if path.len() < 3 {
                continue;
            }
            let tolerance = (radius + uniform(&mut r, -1, 1)) as u32;
            let mut alone: Vec<Point> =
                path.iter().zip(kept(&path, tolerance)).filter(|(_, k)| *k).map(|(q, _)| *q).collect();
            alone.dedup();
            let out = simplified(&path, tolerance);
            assert_eq!(out, alone, "{path:?} at {tolerance}");
            dots += (out.len() == 1) as usize;
            let farthest = path.iter().map(|q| q.dist2(a)).fold(0, |m, d| if d > m { d } else { m });
            at_the_tolerance += (farthest == tolerance as u64 * tolerance as u64) as usize;
        }
        assert!(dots > 150 && dots < 350, "{dots}");
        assert!(at_the_tolerance > 50, "{at_the_tolerance}");
    }

    #[test]
    fn a_loop_in_a_later_window_leaves_its_point_once() {
        // A line of one window from A to B, then a tiny loop of exactly one
        // window from B back to B, then on to C. The loop's window starts
        // and ends at B, and B is kept once.
        let mut path: Vec<Point> = (0..1_024).map(|i| p(i * 10, 0)).collect();
        let b = path[1_023];
        let ring = [p(b.x + 10, 0), p(b.x + 10, 10), b];
        path.extend((0..1_023).map(|i| ring[i % 3]));
        assert_eq!(path[2_046], b);
        path.push(p(b.x, 50_000));
        assert_eq!(simplified(&path, 100), [p(0, 0), b, p(b.x, 50_000)]);
    }

    #[test]
    fn the_work_grows_with_the_length_not_its_square() {
        // The review's worst case: a square spiral of 56,001 corners, where
        // each split takes one corner off. Without windows it took n²/2
        // distances, 1.57 billion; twice the corners took four times the
        // work.
        let work = |pitch: i32| {
            let path = square_spiral(pitch, false);
            let mut s = Simplifier::default();
            let mut out = Vec::new();
            s.run(&path, 100, &mut out);
            // Only the corners in the last fraction of a millimetre go.
            assert!(out.len() > path.len() - 100 && out.len() < path.len(), "{}", out.len());
            assert_eq!((out[0], out[out.len() - 1]), (path[0], path[path.len() - 1]));
            (path.len() as u64, s.work)
        };
        let (n, long) = work(10);
        assert_eq!(n, 56_001);
        // At most (w − 1)(w − 2)/2 distances in a window of w points, so
        // under n·w/2 in all. This spiral needs half of that: within a
        // window it is still quadratic.
        let window = SIMPLIFY_WINDOW as u64;
        assert!(long.distances < n * window / 2, "{long:?}");
        assert!(long.distances > n * window / 5, "{long:?}");
        // Half the corners, half the work.
        let (half_n, short) = work(20);
        assert_eq!(half_n, 28_001);
        assert!(long.distances < short.distances * 21 / 10, "{long:?} against {short:?}");
    }

    #[test]
    fn distances_agree_with_exact_arithmetic_over_the_whole_range() {
        // `dist2_to_segment(q, a, b) > tol²`, decided exactly.
        fn exactly_over(q: Point, a: Point, b: Point, tol: u32) -> bool {
            let (dx, dy) = (b.x as i128 - a.x as i128, b.y as i128 - a.y as i128);
            let (qx, qy) = (q.x as i128 - a.x as i128, q.y as i128 - a.y as i128);
            let dot = qx * dx + qy * dy;
            let len2 = dx * dx + dy * dy;
            let tol2 = tol as i128 * tol as i128;
            if dot <= 0 {
                qx * qx + qy * qy > tol2
            } else if dot >= len2 {
                (q.dist2(b) as i128) > tol2
            } else {
                let cross = qx * dy - qy * dx;
                cross * cross > tol2 * len2
            }
        }
        let mut r = Mulberry32::new(31);
        let m = MAX_COORD;
        let mut disagreements = 0;
        for i in 0..300_000u32 {
            let c = |r: &mut Mulberry32| match i % 3 {
                0 => uniform(r, -m, m),
                // The corners of the range.
                1 => [-m, m][(r.next_u32() % 2) as usize],
                _ => uniform(r, -3_000, 3_000),
            };
            let (a, b, q) = (p(c(&mut r), c(&mut r)), p(c(&mut r), c(&mut r)), p(c(&mut r), c(&mut r)));
            let tol = match i % 4 {
                0 => 0,
                1 => 100,
                2 => uniform(&mut r, 0, 5_000) as u32,
                _ => 1 << 20,
            };
            let d = dist2_to_segment(q, a, b);
            assert!(d >= 0.0 && d.is_finite());
            let tol2 = tol as f64 * tol as f64;
            if (d > tol2) != exactly_over(q, a, b, tol) {
                disagreements += 1;
            }
        }
        assert_eq!(disagreements, 0);
    }

    #[test]
    fn simplify_points_appends_after_an_equal_point() {
        let mut out = vec![p(0, 0)];
        simplify_points(&[p(0, 0), p(500, 1), p(1_000, 0)], 100, &mut out);
        assert_eq!(out, [p(0, 0), p(0, 0), p(1_000, 0)]);
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "a point beyond")]
    fn a_debug_build_refuses_to_simplify_points_out_of_range() {
        let mut out = Vec::new();
        simplify_points(&[p(0, 0), p(MAX_COORD + 1, 0), p(0, 5)], 100, &mut out);
    }

    #[test]
    fn simplify_runs_on_every_path() {
        let mut paths = Paths::new();
        paths.push(0, &[p(0, 0), p(1_000, 10), p(2_000, 0)]);
        paths.push(1, &[p(5, 5), p(5, 5)]);
        paths.push(2, &[p(0, 0), p(1_000, 0), p(1_000, 0), p(1_000, 1_000)]);
        let out = simplify(&paths, 100);
        assert_eq!(
            parts(&out),
            [vec![p(0, 0), p(2_000, 0)], vec![p(5, 5)], vec![p(0, 0), p(1_000, 0), p(1_000, 1_000)]]
        );
        assert_eq!(out.iter().map(|q| q.pen).collect::<Vec<_>>(), [0, 1, 2]);
    }

    // --- The ink cap

    /// 10 × 10 cells of 5 mm; pen 0 a fineliner (45 mm a cell), pen 1 a
    /// ballpoint (300 mm), pen 2 a broad pen (20 mm).
    const CAPS: [u32; 3] = [45_000, 300_000, 20_000];

    fn grid() -> Grid {
        Grid::covering(Rect::mm(0, 0, 50, 50), 5_000)
    }

    fn ledger() -> Ledger {
        Ledger::new(grid(), &CAPS)
    }

    fn capped(pen: Pen, points: &[Point], min_run_um: u32, ledger: &mut Ledger) -> Vec<Vec<Point>> {
        let mut out = Paths::new();
        cap_path(pen, points, min_run_um, ledger, &mut out);
        assert!(out.iter().all(|q| q.pen == pen));
        parts(&out)
    }

    /// Whether `q` is on a cell border.
    fn on_a_border(q: Point) -> bool {
        q.x % 5_000 == 0 || q.y % 5_000 == 0
    }

    /// Both ends of every segment are in the cell of its midpoint, or on
    /// its border, to within a micrometre. The cells at the grid's edges
    /// reach on outwards.
    fn assert_within_cells(line: &[Point]) {
        let g = grid();
        let span = |k: i32| {
            let lo = if k == 0 { i32::MIN } else { k * 5_000 - 1 };
            let hi = if k == 9 { i32::MAX } else { (k + 1) * 5_000 + 1 };
            lo..=hi
        };
        for w in line.windows(2) {
            let cell = g.cell_of_segment(w[0], w[1]);
            let (col, row) = ((cell % 10) as i32, (cell / 10) as i32);
            for q in w {
                assert!(span(col).contains(&q.x), "{w:?} in column {col}");
                assert!(span(row).contains(&q.y), "{w:?} in row {row}");
            }
        }
    }

    #[test]
    fn with_room_everything_is_kept_and_only_border_points_are_added() {
        let mut l = ledger();
        let path = [p(1_000, 2_000), p(49_000, 47_000), p(30_000, 1_000), p(30_000, 1_000), p(31_000, 1_000)];
        let out = capped(1, &path, 0, &mut l);
        assert_eq!(out.len(), 1);
        let line = &out[0];
        // Take the border points away and the path is left, less its
        // repeated point.
        let mut rest: Vec<Point> = line.iter().copied().filter(|&q| !on_a_border(q) || path.contains(&q)).collect();
        rest.dedup();
        let mut expected = path.to_vec();
        expected.dedup();
        assert_eq!(rest, expected);
        // The first diagonal crosses 9 + 9 borders, the second 3 + 9, the
        // last segment none (it starts on one).
        assert_eq!(line.len() - expected.len(), 18 + 12);
        assert_within_cells(line);
        assert_eq!(Ledger::measure(grid(), &CAPS, &paths_of(1, &out)), l);
    }

    #[test]
    fn a_horizontal_line_is_split_at_borders_without_growing() {
        let mut l = ledger();
        let out = capped(0, &[p(1_000, 2_500), p(23_000, 2_500)], 0, &mut l);
        let xs = [1_000, 5_000, 10_000, 15_000, 20_000, 23_000];
        assert_eq!(out, [xs.iter().map(|&x| p(x, 2_500)).collect::<Vec<_>>()]);
        assert_eq!(length(&out[0]), 22_000.0);
    }

    #[test]
    fn a_dense_hatch_in_one_cell_is_cut_at_full() {
        // 4 mm strokes 0.1 mm apart, joined end to end: 196 mm of line in
        // one cell, which holds 45 mm of the fineliner.
        let mut hatch = Vec::new();
        for i in 0..49 {
            let y = 100 + 100 * i;
            let (x0, x1) = if i % 2 == 0 { (500, 4_500) } else { (4_500, 500) };
            hatch.push(p(x0, y));
            hatch.push(p(x1, y));
        }
        let mut l = ledger();
        let out = capped(0, &hatch, 0, &mut l);
        let fill = l.fills()[0];
        assert!(fill <= FULL);
        // Another stroke wouldn't fit.
        assert!(FULL - fill < l.cost(0, p(500, 0), p(4_500, 0)), "{fill}");
        // The hatch is kept from its start: 10 strokes and their links. The
        // 11th stroke would overfill the cell by 11 units of 2²⁰; from there
        // on, every stroke is left out and every 0.1 mm link between two
        // strokes still fits, alone.
        assert_eq!(out[0][..3], [p(500, 100), p(4_500, 100), p(4_500, 200)]);
        assert_eq!(out[0].len(), 21);
        assert_eq!(out.len(), 1 + 38);
        assert!(out[1..].iter().all(|link| link.len() == 2 && link[0].dist(link[1]) == 100.0));
        let drawn: f64 = out.iter().map(|line| length(line)).sum();
        assert_eq!(drawn, 10.0 * 4_000.0 + 48.0 * 100.0);
        assert_eq!(Ledger::measure(grid(), &CAPS, &paths_of(0, &out)), l);
    }

    #[test]
    fn a_refused_piece_lifts_the_pen_and_the_line_goes_on_at_its_far_end() {
        let mut l = ledger();
        // Fill the cell (1, 0), from x = 5 mm to 10 mm, with pen 2.
        for i in 0..4 {
            assert!(l.try_add(2, p(5_000, 100 + i * 1_000), p(10_000, 100 + i * 1_000)));
        }
        let out = capped(2, &[p(1_000, 2_500), p(14_000, 2_500), p(14_000, 4_000)], 0, &mut l);
        assert_eq!(
            out,
            [vec![p(1_000, 2_500), p(5_000, 2_500)], vec![p(10_000, 2_500), p(14_000, 2_500), p(14_000, 4_000)]]
        );
        // A refused piece at the very end leaves no one-point path.
        let out = capped(2, &[p(1_000, 3_000), p(9_000, 3_000)], 0, &mut l);
        assert_eq!(out, [vec![p(1_000, 3_000), p(5_000, 3_000)]]);
        let out = capped(2, &[p(6_000, 3_000), p(9_000, 3_000)], 0, &mut l);
        assert!(out.is_empty());
    }

    #[test]
    fn dots_pass_unchanged() {
        let mut l = ledger();
        assert_eq!(capped(0, &[p(2_000, 2_000)], 0, &mut l), [vec![p(2_000, 2_000)]]);
        assert_eq!(capped(1, &[p(7, 7), p(7, 7)], 2_000, &mut l), [vec![p(7, 7)]]);
        assert_eq!(l, ledger());
        assert!(capped(0, &[], 0, &mut l).is_empty());
    }

    #[test]
    #[should_panic(expected = "pen 3 has no cap in the ledger")]
    fn capping_a_dot_of_a_pen_without_a_cap_panics() {
        capped(3, &[p(1, 1)], 0, &mut ledger());
    }

    #[test]
    #[should_panic(expected = "pen 3 has no cap in the ledger")]
    fn capping_no_points_of_a_pen_without_a_cap_panics() {
        cap_path(3, &[], 0, &mut ledger(), &mut Paths::new());
    }

    #[test]
    #[should_panic(expected = "pen 9 has no cap in the ledger")]
    fn preparing_a_path_of_a_pen_without_a_cap_panics_even_outside() {
        // A dot outside the rectangle, which clipping would drop.
        Prepare::new(R, ComposeOptions::DEFAULT).path(9, &[p(-5, -5)], &mut ledger(), &mut Paths::new());
    }

    #[test]
    fn the_measured_ledger_of_the_output_is_what_the_ledger_gained() {
        let mut paths_out = Vec::new();
        for min_run in [0, 2_000, 6_000] {
            let mut r = Mulberry32::new(8);
            let mut l = ledger();
            // Some ink there already, not from the paths capped.
            for _ in 0..40 {
                let (a, b) = (random_point(&mut r, 0, 0, 50_000, 50_000), random_point(&mut r, 0, 0, 50_000, 50_000));
                l.add(1, a, b);
            }
            let before = l.clone();
            let mut paths = Paths::new();
            for i in 0..300 {
                let n = 2 + (r.next_u32() % 5) as usize;
                let path: Vec<Point> = (0..n).map(|_| random_point(&mut r, -2_000, -2_000, 54_000, 54_000)).collect();
                paths.push((i % 3) as Pen, &path);
            }
            let out = cap(&paths, min_run, &mut l);
            let measured = Ledger::measure(grid(), &CAPS, &out);
            for c in 0..grid().len() {
                assert_eq!(measured.fills()[c], l.fills()[c] - before.fills()[c], "cell {c} at {min_run}");
            }
            paths_out.push(out.len());
        }
        // The cap cut many paths, and the minimum was in force: fewer runs
        // come out.
        assert!(paths_out[0] > 300 && paths_out[0] > paths_out[1] && paths_out[1] > paths_out[2], "{paths_out:?}");
    }

    #[test]
    fn short_runs_the_cap_cuts_are_left_out_and_their_ink_given_back() {
        // The hatch of a_dense_hatch_in_one_cell_is_cut_at_full: with a
        // minimum of 2 mm, the 38 links of 0.1 mm go.
        let mut hatch = Vec::new();
        for i in 0..49 {
            let y = 100 + 100 * i;
            let (x0, x1) = if i % 2 == 0 { (500, 4_500) } else { (4_500, 500) };
            hatch.push(p(x0, y));
            hatch.push(p(x1, y));
        }
        let mut l = ledger();
        let out = capped(0, &hatch, 2_000, &mut l);
        assert_eq!(out, [hatch[..21].to_vec()]);
        assert_eq!(Ledger::measure(grid(), &CAPS, &paths_of(0, &out)), l);
        // A run of exactly the minimum stays; one a micrometre shorter goes.
        let mut l = ledger();
        for i in 0..4 {
            assert!(l.try_add(2, p(5_000, 100 + i * 1_000), p(10_000, 100 + i * 1_000)));
        }
        let full = l.clone();
        let out = capped(2, &[p(3_000, 2_500), p(9_000, 2_500), p(9_000, 4_500)], 2_000, &mut l);
        assert_eq!(out, [vec![p(3_000, 2_500), p(5_000, 2_500)]]);
        let mut l = full.clone();
        let out = capped(2, &[p(3_001, 2_500), p(9_000, 2_500), p(9_000, 4_500)], 2_000, &mut l);
        assert!(out.is_empty());
        assert_eq!(l, full);
        // The same after the refused piece, at the path's end.
        let out = capped(2, &[p(9_000, 2_500), p(11_999, 2_500)], 2_000, &mut l);
        assert!(out.is_empty());
        assert_eq!(l, full);
        let out = capped(2, &[p(9_000, 2_500), p(12_000, 2_500)], 2_000, &mut l);
        assert_eq!(out, [vec![p(10_000, 2_500), p(12_000, 2_500)]]);
    }

    #[test]
    fn the_run_is_measured_by_the_sum_of_its_pieces_distances() {
        // Two pieces of 999.8 µm before a full cell: 1,999.6 µm together,
        // under the minimum, though each rounds to 1,000 µm.
        let mut l = ledger();
        for i in 0..4 {
            assert!(l.try_add(2, p(5_000, 100 + i * 1_000), p(10_000, 100 + i * 1_000)));
        }
        let full = l.clone();
        let path = [p(3_002, 2_500), p(4_001, 2_540), p(5_000, 2_500), p(9_000, 2_500)];
        assert_eq!(path[0].dist_um(path[1]) + path[1].dist_um(path[2]), 2_000);
        assert!(path[0].dist(path[1]) + path[1].dist(path[2]) < 2_000.0);
        assert!(capped(2, &path, 2_000, &mut l).is_empty());
        assert_eq!(l, full);
    }

    #[test]
    fn a_path_the_cap_does_not_cut_stays_whole_however_short() {
        let mut l = ledger();
        // 0.3 mm, and 0.6 mm across a border: each fits whole.
        let mut out = capped(0, &[p(1_000, 1_000), p(1_300, 1_000)], 2_000, &mut l);
        assert_eq!(out, [vec![p(1_000, 1_000), p(1_300, 1_000)]]);
        out.extend(capped(0, &[p(4_800, 1_000), p(5_400, 1_000)], 2_000, &mut l));
        assert_eq!(out[1], [p(4_800, 1_000), p(5_000, 1_000), p(5_400, 1_000)]);
        assert_eq!(Ledger::measure(grid(), &CAPS, &paths_of(0, &out)), l);
    }

    #[test]
    fn a_run_given_back_lets_a_later_piece_in_the_same_cell_fit() {
        let mut l = ledger();
        // The cell (1, 0) full of pen 2, and the cell (0, 0) holding 17 mm
        // of its 20 mm: room for 3 mm more.
        for i in 0..4 {
            assert!(l.try_add(2, p(5_000, 100 + i * 1_000), p(10_000, 100 + i * 1_000)));
        }
        for i in 0..4 {
            assert!(l.try_add(2, p(100, 100 + i * 200), p(4_100, 100 + i * 200)));
        }
        assert!(l.try_add(2, p(100, 4_000), p(1_100, 4_000)));
        let before = l.clone();
        // In the cell (0, 0) for 1.5 mm, through the full cell (1, 0), and
        // back into the cell (0, 0) for 2.5 mm.
        let path = [p(3_500, 2_500), p(6_000, 2_500), p(6_000, 3_500), p(2_500, 3_500)];
        // Without the minimum, the first 1.5 mm leaves no room for the 2.5.
        let mut kept = before.clone();
        assert_eq!(capped(2, &path, 0, &mut kept), [vec![p(3_500, 2_500), p(5_000, 2_500)]]);
        // With it, the 1.5 mm run is given back, and the 2.5 mm fit.
        let out = capped(2, &path, 2_000, &mut l);
        assert_eq!(out, [vec![p(5_000, 3_500), p(2_500, 3_500)]]);
        let mut expected = before.clone();
        assert!(expected.try_add(2, p(5_000, 3_500), p(2_500, 3_500)));
        assert_eq!(l, expected);
    }

    #[test]
    fn no_run_the_cap_cuts_is_shorter_than_the_minimum() {
        let mut r = Mulberry32::new(34);
        let mut cut = 0;
        for min_run in [2_000, 5_000] {
            let mut l = ledger();
            let mut drawn = Paths::new();
            for i in 0..400 {
                let n = 2 + (r.next_u32() % 6) as usize;
                let path: Vec<Point> = (0..n).map(|_| random_point(&mut r, -3_000, -3_000, 56_000, 56_000)).collect();
                let pen = (i % 3) as Pen;
                // The path split at the borders, as it is with room to spare.
                let whole = capped(pen, &path, 0, &mut Ledger::new(grid(), &[u32::MAX; 3]));
                let before = l.clone();
                let out = capped(pen, &path, min_run, &mut l);
                // Exactly the ink of what came out.
                let gained = Ledger::measure(grid(), &CAPS, &paths_of(pen, &out));
                for c in 0..grid().len() {
                    assert_eq!(gained.fills()[c], l.fills()[c] - before.fills()[c], "cell {c}");
                }
                for line in &out {
                    // A run of the whole, in order.
                    assert!(whole[0].windows(line.len()).any(|w| w == line.as_slice()), "{line:?} of {whole:?}");
                }
                if out != whole {
                    cut += 1;
                    for line in &out {
                        assert!(length(line) >= min_run as f64, "{line:?} of {path:?}");
                    }
                }
                for line in &out {
                    drawn.push(pen, line);
                }
            }
            assert_eq!(l.cells_over(), 0);
            assert_eq!(Ledger::measure(grid(), &CAPS, &drawn), l);
        }
        assert!(cut > 300, "{cut}");
    }

    #[test]
    fn no_cell_goes_over_full_with_several_pens() {
        let mut r = Mulberry32::new(21);
        for round in 0..6 {
            let mut l = ledger();
            let mut total_in = 0.0;
            let mut total_out = 0.0;
            let mut points_out = 0;
            for i in 0..250 {
                let n = 2 + (r.next_u32() % 6) as usize;
                let path: Vec<Point> = (0..n).map(|_| random_point(&mut r, -3_000, -3_000, 56_000, 56_000)).collect();
                let pen = ((i + round) % 3) as Pen;
                let out = capped(pen, &path, 0, &mut l);
                for line in &out {
                    assert!(line.len() >= 2);
                    assert_within_cells(line);
                    for w in line.windows(2) {
                        assert_ne!(w[0], w[1]);
                        let near = |q: Point, s: &[Point]| dist_to_segment(q.x as f64, q.y as f64, s[0], s[1]) <= 1.0;
                        assert!(path.windows(2).any(|s| near(w[0], s) && near(w[1], s)), "{w:?} of {path:?}");
                    }
                    for &q in line {
                        assert!(path.contains(&q) || on_a_border(q), "{q:?} is new but not on a border");
                    }
                    total_out += length(line);
                    points_out += line.len();
                }
                total_in += length(&path);
            }
            assert_eq!(l.cells_over(), 0);
            assert!(l.max_fill() <= FULL);
            // The cap binds: most of the line is left out.
            assert!(total_out < total_in / 2.0, "{total_out} of {total_in}");
            // Total length never grows, but for border points rounded to the
            // micrometre: each moves the line by under 0.71 µm.
            assert!(total_out <= total_in + 1.5 * points_out as f64);
        }
    }

    #[test]
    fn total_length_never_grows_by_more_than_rounding() {
        let mut r = Mulberry32::new(13);
        let mut l = Ledger::new(grid(), &[u32::MAX, u32::MAX, u32::MAX]);
        let mut growth: f64 = 0.0;
        for _ in 0..500 {
            let path: Vec<Point> = (0..4).map(|_| random_point(&mut r, 0, 0, 50_000, 50_000)).collect();
            let out = capped(0, &path, 0, &mut l);
            assert_eq!(out.len(), 1);
            let added = out[0].len() - path.len();
            let d = length(&out[0]) - length(&path);
            assert!(d <= 1.5 * added as f64, "{d} µm over {added} border points");
            growth = if d > growth { d } else { growth };
        }
        // In practice, a fraction of a micrometre in a path.
        assert!(growth < 0.5, "{growth}");
    }

    // --- The three together

    fn random_picture(seed: u32) -> Paths {
        let mut r = Mulberry32::new(seed);
        let mut paths = Paths::new();
        for i in 0..150 {
            let path: Vec<Point> = match i % 5 {
                // A dot, sometimes outside.
                0 => vec![random_point(&mut r, -5_000, -5_000, 60_000, 60_000)],
                // A smooth walk, partly outside.
                1 | 2 => walk(&mut r, 200).iter().map(|q| p(q.x - 175_000, q.y - 125_000)).collect(),
                // Long straight lines.
                _ => (0..4).map(|_| random_point(&mut r, -10_000, -10_000, 70_000, 70_000)).collect(),
            };
            paths.push((i % 2) as Pen, &path);
        }
        paths
    }

    #[test]
    fn prepare_is_clip_then_simplify_then_cap() {
        let rect = Rect::new(2_000, 3_000, 47_000, 46_000);
        for seed in 0..4 {
            let paths = random_picture(seed);
            let (mut a, mut b) = (ledger(), ledger());
            let composed = compose(&paths, rect, ComposeOptions::DEFAULT, &mut a);
            let staged = cap(&simplify(&clip(&paths, rect), 100), 2_000, &mut b);
            assert_eq!(composed, staged);
            assert_eq!(a, b);
            assert!(composed.points().iter().all(|&q| rect.contains(q)));
            assert_eq!(Ledger::measure(grid(), &CAPS, &composed), a);
            assert!(a.max_fill() <= FULL);
            // One Prepare for all paths, or a new one for each: the same.
            let mut c = ledger();
            let mut one_by_one = Paths::new();
            for q in paths.iter() {
                Prepare::new(rect, ComposeOptions::DEFAULT).path(q.pen, q.points, &mut c, &mut one_by_one);
            }
            assert_eq!(one_by_one, composed);
        }
    }

    #[test]
    fn compose_passes_its_options_on() {
        let rect = Rect::new(2_000, 3_000, 47_000, 46_000);
        let paths = random_picture(5);
        let options = ComposeOptions { simplify_um: 400, min_run_um: 5_000 };
        let (mut a, mut b) = (ledger(), ledger());
        let composed = compose(&paths, rect, options, &mut a);
        let staged = cap(&simplify(&clip(&paths, rect), 400), 5_000, &mut b);
        assert_eq!(composed, staged);
        assert_eq!(a, b);
        // Each option makes a difference here.
        let finer = compose(&paths, rect, ComposeOptions { simplify_um: 100, ..options }, &mut ledger());
        assert!(composed.point_count() < finer.point_count());
        let every_run = compose(&paths, rect, ComposeOptions { min_run_um: 0, ..options }, &mut ledger());
        assert!(composed.len() < every_run.len());
    }

    #[test]
    fn a_tolerance_of_0_skips_simplification() {
        let path = [p(1_000, 1_000), p(2_000, 1_000), p(3_000, 1_000), p(3_000, 1_000), p(3_000, 1_010)];
        let options = ComposeOptions { simplify_um: 0, ..ComposeOptions::DEFAULT };
        let mut l = ledger();
        let mut out = Paths::new();
        Prepare::new(R, options).path(1, &path, &mut l, &mut out);
        // Clipping took out the repeated point; nothing else changed.
        assert_eq!(parts(&out), [vec![p(1_000, 1_000), p(2_000, 1_000), p(3_000, 1_000), p(3_000, 1_010)]]);
        let mut out = Paths::new();
        Prepare::new(R, ComposeOptions::default()).path(1, &path, &mut l, &mut out);
        assert_eq!(parts(&out), [vec![p(1_000, 1_000), p(3_000, 1_010)]]);
        assert_eq!(ComposeOptions::default(), ComposeOptions::DEFAULT);
    }
}

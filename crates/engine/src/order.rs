//! Path order (PLAN.md §3, "Order"; docs/research/raster-to-line.md §5.4):
//! the order the pen draws a picture's paths in, chosen to keep its pen-up
//! travel short.
//!
//! The stage has five steps:
//!
//! 1. [`merge`] makes paths whose ends touch one path, so the pen doesn't
//!    lift between them;
//! 2. [`drop_short`] drops paths still shorter than a bound. It is off by
//!    default: in a picture a dot or a short stroke is meant (a dot grid, a
//!    caption's full stops). The research's rule, "drop dots shorter than 0.5 mm
//!    in light areas", is for photo drawings, where each speck costs a pen
//!    lift;
//! 3. [`greedy`] goes from the pen's position to the nearest end of a path
//!    not yet drawn, again and again, drawing a path backwards when its last
//!    point is the nearer end (the research measured 94–99.5 % less pen-up
//!    travel than the paths' own order);
//! 4. [`TwoOpt`] reverses runs of that order where the pen then travels less
//!    (the research measured a further 17–23 %);
//! 5. [`join`] keeps the pen down across short gaps between consecutive
//!    paths of one pen.
//!
//! [`OrderJob`] runs them all as one resumable job, one pen after another.
//! The short links that merging and joining draw pen down go through the
//! ink cap's ledger, so they never fill a cell past
//! [`FULL`](crate::ledger::FULL).
//!
//! A dot is a path of no length: one point, or one point repeated. Dots are
//! meant (a dot grid, stippling), so the stage never draws a link to or from
//! one. A dot only merges or joins with an end at exactly its point, and
//! then disappears into that end, if that end is still free when the merge
//! gets there (another path's end at the same point may take it first, and
//! then the dot stays, drawn on the line). A caption's full stops and the
//! dots of its i and j are small closed loops, not dots: what keeps them
//! unlinked is the gaps around them, more than `join_um` at the caption's
//! smallest size.
//!
//! Every choice between ends compares exact squared distances, with ties
//! broken by path index; the 2-opt's gains are sums of [`Point::dist`],
//! which gives the same bits on every target. Ends are found through a
//! uniform grid, not by comparing every pair.

use alloc::collections::{BTreeMap, VecDeque};
use alloc::vec;
use alloc::vec::Vec;
use core::mem;

use crate::geom::{MAX_COORD, Point};
use crate::job::{Job, Progress};
use crate::ledger::Ledger;
use crate::paths::{Path, Paths, Pen};

/// The order stage's settings. Lengths in micrometres.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrderOptions {
    /// Ends of one pen this close are made one path, the gap drawn as a
    /// link. A dot merges only with an end at exactly its point, never
    /// across a gap.
    pub merge_um: u32,
    /// Paths shorter than this after merging are dropped, whatever they
    /// are: strokes of text and dots too. A dot has length 0, so any bound
    /// above 0 drops dots; 0 drops nothing. Above 0, the job's ledger must
    /// hold the input's ink (see [`OrderJob::new`]).
    pub min_length_um: u32,
    /// Consecutive paths of one pen with a gap this short stay pen down
    /// across it, the gap drawn as a link. A dot is never linked: it joins
    /// only a path that starts or ends at exactly its point.
    pub join_um: u32,
    /// How many of the nearest ends of other paths the 2-opt considers for
    /// each end, at most [`MAX_NEIGHBOURS`]; 0 turns the 2-opt off.
    pub neighbours: u32,
}

impl OrderOptions {
    /// Ends within 0.05 mm merged, as the research recommends; nothing
    /// dropped; gaps up to 0.3 mm joined, as in the prototype; 16
    /// neighbours. Dots stay dots: neither merging nor joining draws a link
    /// to or from one, so a row of dots 0.25 mm apart stays a row of dots.
    pub const DEFAULT: OrderOptions = OrderOptions { merge_um: 50, min_length_um: 0, join_um: 300, neighbours: 16 };
}

impl Default for OrderOptions {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// The most neighbours per end the 2-opt keeps: each costs four bytes per
/// end, and on 3,000–5,000 random strokes 32 already found all but a few of
/// the moves a full 2-opt finds.
pub const MAX_NEIGHBOURS: u32 = 32;

/// The most paths one move of the 2-opt reverses.
///
/// A reversal takes time in proportion to its length, and on random strokes
/// the moves grow longer as the count grows: without a bound, a move
/// reversed 3,600 paths on average at 50,000 paths and 31,000 at 200,000,
/// and the 2-opt's time grew about as n^2.6 (3 s for 200,000 strokes on
/// the Mac, so minutes on the Pi 1). Pictures of up to 50,000 paths can't
/// reach the bound. In larger ones a long move is left out, and the later
/// passes find shorter ones instead: the whole order job on 200,000
/// strokes takes about 1.6 s on the Mac.
pub const MAX_SPAN: u32 = 50_000;

/// A point held within ±[`MAX_COORD`], where squared distances are exact.
/// Paths are always within it; a start or end point given by a caller may
/// not be.
fn held(p: Point) -> Point {
    Point::new(p.x.clamp(-MAX_COORD, MAX_COORD), p.y.clamp(-MAX_COORD, MAX_COORD))
}

/// Whether a path's points aren't all the same point: whether it isn't a
/// dot.
fn has_length(points: &[Point]) -> bool {
    points.iter().any(|&q| q != points[0])
}

/// Each path's first and last points, in order: the end `2·i + e` is path
/// i's first point for e = 0 and its last for e = 1.
fn ends_of<'a>(paths: impl Iterator<Item = Path<'a>>) -> Vec<Point> {
    paths.flat_map(|p| [p.first(), p.last()]).collect()
}

// ---------------------------------------------------------------------------
// Merge
// ---------------------------------------------------------------------------

/// Makes paths whose ends touch one path, so the pen draws them without
/// lifting: ends of the same pen within `merge_um` of each other.
///
/// Chains are built in a fixed order. The first path not yet used starts a
/// chain. The chain grows at its tail by the nearest unused end within
/// reach (ties: the lowest path index, then a path's first point before its
/// last), drawing that path backwards if its last point is the one that
/// touches; when nothing more is in reach there, it grows at its head the
/// same way. It stops when nothing is in reach, or when it closes on
/// itself: when its other end is in reach and nearer than every unused end
/// it could take (an end just as near extends it instead).
///
/// A dot (a path of no length) is never linked across a gap: a chain takes
/// a dot only at exactly its end's point, and a chain that is still a dot
/// takes only ends at exactly its point. Such a dot disappears into the
/// end. A dot never closes on itself.
///
/// Where two ends coincide, the point isn't repeated. Where they don't, the
/// short link between them is drawn pen down and counted in `ledger`, which
/// should hold the measured ink of `paths`; if the link doesn't fit its
/// cell (or the pen has no cap), that end of the chain grows no further. So
/// afterwards `ledger` holds exactly the measured ink of the output.
///
/// The merged paths come in the order of their chains' first paths.
pub fn merge(paths: &Paths, merge_um: u32, ledger: &mut Ledger) -> Paths {
    let mut m = Merger::new(paths, merge_um);
    while !m.is_finished() {
        m.take(paths, ledger);
    }
    m.out
}

/// [`merge`] in steps of one path taken into a chain.
#[derive(Clone, Debug)]
struct Merger {
    /// The ends of the paths not yet used.
    grid: EndGrid,
    reach2: u64,
    /// Per path, whether it has length: whether it isn't a dot.
    long: Vec<bool>,
    used: Vec<bool>,
    /// How many paths are used.
    taken: usize,
    /// No path before this one is unused.
    next: usize,
    chain: Option<Chain>,
    out: Paths,
    line: Vec<Point>,
    found: Vec<(u64, u32)>,
}

/// A chain being built.
#[derive(Clone, Debug)]
struct Chain {
    pen: Pen,
    /// The paths put before the first, nearest to it first.
    head: Vec<Visit>,
    /// The first path, then those put after it.
    tail: Vec<Visit>,
    head_at: Point,
    tail_at: Point,
    /// Whether the tail is still growing; the head's turn comes after.
    at_tail: bool,
    /// Whether the chain has any length. A chain without is a dot: it
    /// takes only ends at its point, and can't close on itself.
    has_length: bool,
}

/// What a chain's growing end can do next.
enum Grow {
    /// Take the end `id` (of path `id / 2`), `d2` away.
    Take { d2: u64, id: u32 },
    /// Nothing is in reach.
    Stop,
    /// The chain has closed on itself.
    Closed,
}

impl Merger {
    fn new(paths: &Paths, merge_um: u32) -> Self {
        // Cells at least as wide as the reach keep a search to a few cells.
        let grid = EndGrid::new(ends_of(paths.iter()), merge_um);
        Merger {
            grid,
            reach2: merge_um as u64 * merge_um as u64,
            long: paths.iter().map(|p| has_length(p.points)).collect(),
            used: vec![false; paths.len()],
            taken: 0,
            next: 0,
            chain: None,
            out: Paths::new(),
            line: Vec::new(),
            found: Vec::with_capacity(1),
        }
    }

    fn is_finished(&self) -> bool {
        self.taken == self.used.len() && self.chain.is_none()
    }

    fn use_path(&mut self, i: usize) {
        self.used[i] = true;
        self.taken += 1;
        self.grid.remove(2 * i as u32);
        self.grid.remove(2 * i as u32 + 1);
    }

    /// Takes one path into a chain: it starts a chain or extends the one
    /// being built, finishing chains that can't grow on the way.
    fn take(&mut self, paths: &Paths, ledger: &mut Ledger) {
        loop {
            let Some(mut chain) = self.chain.take() else {
                while self.used[self.next] {
                    self.next += 1;
                }
                let i = self.next;
                let p = paths.path(i);
                self.chain = Some(Chain {
                    pen: p.pen,
                    head: Vec::new(),
                    tail: vec![Visit { path: i as u32, reversed: false }],
                    head_at: p.first(),
                    tail_at: p.last(),
                    at_tail: true,
                    has_length: self.long[i],
                });
                self.use_path(i);
                break;
            };
            let (at, other) =
                if chain.at_tail { (chain.tail_at, chain.head_at) } else { (chain.head_at, chain.tail_at) };
            match self.grow(&chain, at, other, paths) {
                Grow::Take { d2, id } => {
                    let to = self.grid.point(id);
                    if d2 == 0 || (ledger.has_pen(chain.pen) && ledger.try_add(chain.pen, at, to)) {
                        let i = (id / 2) as usize;
                        let p = paths.path(i);
                        let touches_last = id % 2 == 1;
                        if chain.at_tail {
                            // Drawn from the end that touches.
                            chain.tail.push(Visit { path: i as u32, reversed: touches_last });
                            chain.tail_at = if touches_last { p.first() } else { p.last() };
                        } else {
                            // Drawn towards the end that touches.
                            chain.head.push(Visit { path: i as u32, reversed: !touches_last });
                            chain.head_at = if touches_last { p.first() } else { p.last() };
                        }
                        // A link (d2 > 0) joins two paths with length.
                        chain.has_length |= self.long[i];
                        self.chain = Some(chain);
                        self.use_path(i);
                        break;
                    }
                    // The link doesn't fit: this end grows no further.
                    if chain.at_tail {
                        chain.at_tail = false;
                        self.chain = Some(chain);
                    } else {
                        self.emit(&chain, paths);
                    }
                }
                Grow::Stop if chain.at_tail => {
                    chain.at_tail = false;
                    self.chain = Some(chain);
                }
                Grow::Stop | Grow::Closed => self.emit(&chain, paths),
            }
        }
        // With every path used, nothing is left to grow by.
        if self.taken == self.used.len()
            && let Some(chain) = self.chain.take()
        {
            self.emit(&chain, paths);
        }
    }

    fn grow(&mut self, chain: &Chain, at: Point, other: Point, paths: &Paths) -> Grow {
        let pen = chain.pen;
        // No link to or from a dot: a dot is taken only at `at` itself, and
        // a chain that is a dot takes only what is there.
        let reach2 = if chain.has_length { self.reach2 } else { 0 };
        let (grid, long) = (&self.grid, &self.long);
        let takes = |id: u32| {
            let i = (id / 2) as usize;
            paths.path(i).pen == pen && (long[i] || grid.point(id) == at)
        };
        grid.search(at, 1, reach2, takes, &mut self.found);
        let best = self.found.first().copied();
        if chain.has_length {
            let d = at.dist2(other);
            if d <= self.reach2 && best.is_none_or(|(d2, _)| d < d2) {
                return Grow::Closed;
            }
        }
        match best {
            Some((d2, id)) => Grow::Take { d2, id },
            None => Grow::Stop,
        }
    }

    /// Adds the chain's path to the output.
    fn emit(&mut self, chain: &Chain, paths: &Paths) {
        self.line.clear();
        for v in chain.head.iter().rev().chain(chain.tail.iter()) {
            let p = paths.path(v.path as usize);
            // Where the ends coincide, the point isn't repeated.
            let first = if v.reversed { p.last() } else { p.first() };
            let skip = usize::from(self.line.last() == Some(&first));
            if v.reversed {
                self.line.extend(p.points.iter().rev().skip(skip));
            } else {
                self.line.extend_from_slice(&p.points[skip..]);
            }
        }
        self.out.push(chain.pen, &self.line);
    }
}

// ---------------------------------------------------------------------------
// Drop
// ---------------------------------------------------------------------------

/// The paths at least `min_length_um` long, in their order. A dot (one
/// point, or one point repeated) has length 0; a bound of 0 drops nothing.
///
/// This is for photo drawings, where a speck costs a pen lift for nearly
/// no ink (docs/research/raster-to-line.md drops dots shorter than 0.5 mm
/// in light areas). Elsewhere a dot or a short stroke is meant.
///
/// Each dropped path's ink is given back to `ledger`, so it stays the
/// measured ink of what is kept. So with a bound above 0, `ledger` must
/// hold the ink of `paths`, as [`Ledger::measure`] gives it, or this may
/// panic: [`Ledger::remove`] panics if a dropped segment's cell holds less
/// than the segment costs. A path whose pen has no cap was never counted,
/// and is dropped without touching the ledger.
pub fn drop_short(paths: &Paths, min_length_um: u32, ledger: &mut Ledger) -> Paths {
    if min_length_um == 0 {
        return paths.clone();
    }
    let min = min_length_um as f64;
    let mut out = Paths::new();
    for p in paths.iter() {
        if p.length() >= min {
            out.push(p.pen, p.points);
        } else if ledger.has_pen(p.pen) {
            for w in p.points.windows(2) {
                ledger.remove(p.pen, w[0], w[1]);
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Tours and the greedy order
// ---------------------------------------------------------------------------

/// One step of a drawing order: a path, and whether the pen draws it
/// backwards, from its last point to its first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Visit {
    pub path: u32,
    pub reversed: bool,
}

/// A drawing order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tour {
    pub visits: Vec<Visit>,
}

impl Tour {
    pub fn len(&self) -> usize {
        self.visits.len()
    }

    pub fn is_empty(&self) -> bool {
        self.visits.is_empty()
    }

    /// The paths in this order, each backwards where the tour says. Panics
    /// if a visit names a path `paths` doesn't have.
    pub fn apply(&self, paths: &Paths) -> Paths {
        let mut out = Paths::with_capacity(self.len(), paths.point_count());
        let mut line = Vec::new();
        for v in &self.visits {
            let p = paths.path(v.path as usize);
            if v.reversed {
                line.clear();
                line.extend(p.points.iter().rev());
                out.push(p.pen, &line);
            } else {
                out.push(p.pen, p.points);
            }
        }
        out
    }

    /// The pen-up travel of drawing `paths` in this order, as [`travel`]
    /// counts it. Panics if a visit names a path `paths` doesn't have.
    pub fn travel(&self, paths: &Paths, from: Point, to: Option<Point>) -> f64 {
        let mut at = held(from);
        let mut sum = 0.0;
        for v in &self.visits {
            let p = paths.path(v.path as usize);
            let (entry, exit) = if v.reversed { (p.last(), p.first()) } else { (p.first(), p.last()) };
            sum += at.dist(entry);
            at = exit;
        }
        if let Some(to) = to {
            sum += at.dist(held(to));
        }
        sum
    }
}

/// The nearest-neighbour order from `from`: again and again, the path not
/// yet visited whose nearer end is nearest to where the pen is, drawn from
/// that end. Distances are compared exactly; ties go to the lowest path
/// index, then to drawing the path forwards. Pens are not looked at.
pub fn greedy(paths: &Paths, from: Point) -> Tour {
    let mut g = Greedy::new(ends_of(paths.iter()), from);
    while !g.is_finished() {
        g.place();
    }
    Tour { visits: g.visits }
}

/// [`greedy`] in steps of one path placed. Items are numbered as their
/// ends are given: item i's ends are `2·i` and `2·i + 1`.
#[derive(Clone, Debug)]
struct Greedy {
    /// The ends of the items not yet placed.
    grid: EndGrid,
    from: Point,
    at: Point,
    visits: Vec<Visit>,
    found: Vec<(u64, u32)>,
}

impl Greedy {
    fn new(ends: Vec<Point>, from: Point) -> Self {
        let from = held(from);
        Greedy { grid: EndGrid::new(ends, 1), from, at: from, visits: Vec::new(), found: Vec::with_capacity(1) }
    }

    fn len(&self) -> usize {
        self.grid.len() / 2
    }

    fn is_finished(&self) -> bool {
        self.visits.len() == self.len()
    }

    fn place(&mut self) {
        self.grid.search(self.at, 1, u64::MAX, |_| true, &mut self.found);
        let (_, id) = self.found[0];
        let item = id / 2;
        let reversed = id % 2 == 1;
        self.grid.remove(2 * item);
        self.grid.remove(2 * item + 1);
        // Out at the other end.
        self.at = self.grid.point(id ^ 1);
        self.visits.push(Visit { path: item, reversed });
    }
}

// ---------------------------------------------------------------------------
// 2-opt
// ---------------------------------------------------------------------------

/// The 2-opt with neighbour lists and don't-look bits (Johnson & McGeoch
/// 1997), improving a drawing order, as a resumable job.
///
/// The order is positions 0 to n + 1: 0 is the fixed start (`from`), 1 to n
/// the paths, and n + 1 the fixed end (`to`), or an open end when there is
/// none, to which every edge costs 0. The path at position k is entered at
/// S_k and left at E_k (its first and last points, or the other way round).
/// A move cuts the edges (a, a + 1) and (b, b + 1), 0 ≤ a < b ≤ n, and
/// reverses the paths a + 1 to b, their order and each one's direction. It
/// gains d(E_a, S_a+1) + d(E_b, S_b+1) − d(E_a, E_b) − d(S_a+1, S_b+1).
///
/// Moves are looked for from one path at a time, taken from a work queue
/// that starts with every path in order. From the path's exit, the
/// candidates are the nearby ends that are another path's exit (the new
/// edge E_a–E_b); from its entry, nearby ends that are another path's entry
/// (the new edge S_a+1–S_b+1). "Nearby" is a neighbour list: each end's
/// nearest ends of other paths, by squared distance, then path, then end.
/// A list is read only while its candidate edge is shorter than the edge
/// it would replace. A move that gains has a new edge shorter than a
/// removed edge at the same end, so it is found when that end's path is
/// next taken from the queue, if the end's list reaches far enough and the
/// move reverses at most [`MAX_SPAN`] paths. (`from` and `to` have no
/// lists, so a move whose only such end is one of them isn't found.)
///
/// The first move that gains more than 1 µm is made (smaller gains would
/// be float noise), and the paths at positions a, a + 1, b and b + 1 go
/// back into the queue. A reversal also changes the moves between an edge
/// inside it and one outside, at paths that don't go back into the queue.
/// So the work runs in passes: when the queue runs dry after a pass that
/// made at least one move per 1,000 paths, it is filled again with every
/// path, in the order as it stands. The 2-opt stops after a pass with fewer
/// moves. Below 1,000 paths that is a pass with no move, and then no move
/// that can be found as above is left. In larger orders a few may be left,
/// each worth little: on 200,000 random strokes the 2-opt stops after 12
/// passes instead of 24, with 23.54 % less travel than greedy instead of
/// 23.78 %. It also stops after 50·n + 1,000 paths taken from the queue,
/// so no input runs forever. That bound limits pops, not time: a pop reads
/// up to two lists and makes at most one move, which reverses up to
/// [`MAX_SPAN`] paths.
///
/// Units of work: one path's two neighbour lists (part 0), then one path
/// taken from the queue (part 1). How many the queue takes isn't known in
/// advance: [`Progress::total`] is the units done plus those left, counting
/// [`POPS_PER_PATH`] a path for the queue, or √n / 25 a path from about
/// 31,000 paths on, within the pop bound (and never fewer than the queue
/// holds). It is an estimate, can move both ways, and is exact once the
/// job is finished. It is meant to be a little high, so that the total
/// falls as the work goes on rather than grows.
#[derive(Clone, Debug)]
pub struct TwoOpt {
    /// Per item, its first and last points: ends `2·i` and `2·i + 1`.
    ends: Vec<Point>,
    /// Per item, the path it is.
    paths: Vec<u32>,
    /// The item at position p is `order[p − 1]`.
    order: Vec<u32>,
    /// Per item, its position.
    pos: Vec<u32>,
    /// Per item, whether it is drawn backwards.
    rev: Vec<bool>,
    from: Point,
    to: Option<Point>,
    /// Neighbours per end.
    k: usize,
    /// The ends, while the neighbour lists are made.
    grid: Option<EndGrid>,
    /// `k` slots per end.
    near: Vec<u32>,
    near_len: Vec<u8>,
    /// Items whose lists are made.
    listed: u32,
    queue: VecDeque<u32>,
    queued: Vec<bool>,
    /// The moves made since the queue was last filled with every path.
    moves: u32,
    pops: u32,
    max_pops: u32,
    /// The most items a move reverses.
    max_span: usize,
    found: Vec<(u64, u32)>,
}

/// The 2-opt's estimate of queue pops per path, for [`Progress::total`],
/// up to about 31,000 paths; from there it counts √n / 25 a path.
///
/// With 16 neighbours, random short strokes took 4 to 7 pops a path from
/// 3,000 to 50,000 paths (3 at 1,000), 9 at 100,000, 13 to 15 at 195,000,
/// 15 to 19 at 290,000, 20 to 22 at 470,000 and 26 to 31 at 880,000: from
/// 50,000 on, √n / 36 to √n / 28. A regular halftone takes 2. The estimate
/// is meant to be a little high for random strokes, the slowest kind.
///
/// So for other kinds it is high, and more so the larger the picture: from
/// the count alone it can't be close for both. At 50,000 paths a job
/// did 0.47 to 0.93 of its first total, over fifteen kinds of picture; at
/// 200,000 a halftone did 0.23, dot screens 0.28 to 0.44, stipple 0.43;
/// at 500,000 down to 0.15. A bar fed by `done / total` then stops short
/// and jumps to the end, but rarely steps back.
pub const POPS_PER_PATH: u32 = 7;

/// Units for greedy and the 2-opt over `n` paths, estimated: a unit a path
/// for greedy, and with neighbours, one a path for the 2-opt's lists and
/// the queue's pops.
fn estimate(options: OrderOptions, n: u32) -> u32 {
    let k = (options.neighbours.min(MAX_NEIGHBOURS) as u64).min(2 * (n as u64).saturating_sub(1));
    let pops = pops_estimate(n as usize) as u64;
    let opt = if k == 0 { 0 } else { n as u64 + pops };
    (n as u64 + opt).min(u32::MAX as u64) as u32
}

/// A move must gain more than this, in µm.
const MIN_GAIN: f64 = 1.0;

/// The most paths the 2-opt takes from its queue when ordering `n`, so that
/// no input runs forever.
fn pop_bound(n: usize) -> u32 {
    (50 * n as u64 + 1_000).min(u32::MAX as u64) as u32
}

/// The 2-opt's estimate of the paths its queue takes when ordering `n`:
/// [`POPS_PER_PATH`] a path, or √n / 25 a path where that is more (from
/// about 31,000 paths), within the pop bound.
fn pops_estimate(n: usize) -> u32 {
    let n = n as u64;
    let pops = (POPS_PER_PATH as u64 * n).max(n * n.isqrt() / 25);
    pops.min(pop_bound(n as usize) as u64) as u32
}

/// Whether a pass over `n` paths (at least one) that made `moves` moves is
/// followed by another: it needs at least one move per 1,000 paths, so
/// below 1,000 paths any move will do.
fn another_pass(moves: u32, n: u32) -> bool {
    moves as u64 * 1_000 >= n as u64
}

impl TwoOpt {
    /// Improves `tour` of `paths`, from `from` to `to` (open when `None`),
    /// with `neighbours` per end (at most [`MAX_NEIGHBOURS`]; 0 leaves the
    /// tour as it is). A tour that visits a path twice treats the visits as
    /// two paths. Panics if a visit names a path `paths` doesn't have.
    pub fn new(paths: &Paths, tour: Tour, from: Point, to: Option<Point>, neighbours: u32) -> Self {
        // Items are numbered by path, so ties between ends go to the lowest
        // path index.
        let mut by_path: Vec<u32> = (0..tour.len() as u32).collect();
        by_path.sort_by_key(|&k| (tour.visits[k as usize].path, k));
        let mut ends = Vec::with_capacity(2 * tour.len());
        let mut item_paths = Vec::with_capacity(tour.len());
        let mut item_of = vec![0u32; tour.len()];
        for (item, &k) in by_path.iter().enumerate() {
            let p = paths.path(tour.visits[k as usize].path as usize);
            ends.extend([p.first(), p.last()]);
            item_paths.push(tour.visits[k as usize].path);
            item_of[k as usize] = item as u32;
        }
        let start: Vec<Visit> =
            tour.visits.iter().enumerate().map(|(k, v)| Visit { path: item_of[k], reversed: v.reversed }).collect();
        TwoOpt::with_items(ends, item_paths, &start, from, to, neighbours)
    }

    /// The 2-opt over items numbered as `ends` gives them (item i's ends are
    /// `2·i` and `2·i + 1`), each item i being path `paths[i]`; `start`
    /// visits every item once, in the order to improve.
    fn with_items(
        ends: Vec<Point>,
        paths: Vec<u32>,
        start: &[Visit],
        from: Point,
        to: Option<Point>,
        neighbours: u32,
    ) -> Self {
        let n = paths.len();
        debug_assert_eq!(ends.len(), 2 * n);
        debug_assert_eq!(start.len(), n);
        let k = (neighbours.min(MAX_NEIGHBOURS) as usize).min(2 * n.saturating_sub(1));
        let order: Vec<u32> = start.iter().map(|v| v.path).collect();
        let mut pos = vec![0u32; n];
        let mut rev = vec![false; n];
        for (i, v) in start.iter().enumerate() {
            pos[v.path as usize] = i as u32 + 1;
            rev[v.path as usize] = v.reversed;
        }
        let (grid, queue, queued) = if k == 0 {
            (None, VecDeque::new(), vec![false; n])
        } else {
            (Some(EndGrid::new(ends.clone(), 1)), order.iter().copied().collect(), vec![true; n])
        };
        TwoOpt {
            ends,
            paths,
            order,
            pos,
            rev,
            from: held(from),
            to: to.map(held),
            k,
            grid,
            near: vec![0; 2 * n * k],
            near_len: vec![0; 2 * n],
            listed: 0,
            queue,
            queued,
            moves: 0,
            pops: 0,
            max_pops: pop_bound(n),
            max_span: MAX_SPAN as usize,
            found: Vec::with_capacity(k),
        }
    }

    /// The same 2-opt with other bounds on a move's span and on the pops,
    /// so tests can reach them.
    #[cfg(test)]
    fn with_bounds(mut self, max_span: usize, max_pops: u32) -> Self {
        self.max_span = max_span;
        self.max_pops = max_pops;
        self
    }

    fn items(&self) -> u32 {
        self.paths.len() as u32
    }

    fn is_finished(&self) -> bool {
        self.k == 0 || (self.listed == self.items() && (self.queue.is_empty() || self.pops >= self.max_pops))
    }

    /// Neighbour lists are part 0, the queue part 1; 2 when finished.
    fn part(&self) -> u32 {
        if self.is_finished() {
            2
        } else if self.listed < self.items() {
            0
        } else {
            1
        }
    }

    /// The units left: exact for the lists, estimated for the queue.
    fn remaining(&self) -> u32 {
        if self.is_finished() {
            return 0;
        }
        let estimate = pops_estimate(self.items() as usize).min(self.max_pops);
        let pops = estimate.saturating_sub(self.pops).max(self.queue.len() as u32).min(self.max_pops - self.pops);
        (self.items() - self.listed).saturating_add(pops)
    }

    pub fn progress(&self) -> Progress {
        let done = self.listed.saturating_add(self.pops);
        Progress { done, total: done.saturating_add(self.remaining()), finished: self.is_finished(), part: self.part() }
    }

    /// One unit: an item's neighbour lists, or an item from the queue.
    fn unit(&mut self) {
        if self.is_finished() {
            return;
        }
        if self.listed < self.items() {
            self.list();
        } else {
            self.pop();
        }
    }

    /// Makes the neighbour lists of the next item's two ends.
    fn list(&mut self) {
        let item = self.listed;
        let grid = self.grid.as_ref().expect("the grid stays until every list is made");
        for id in [2 * item, 2 * item + 1] {
            grid.search(self.ends[id as usize], self.k, u64::MAX, |c| c / 2 != item, &mut self.found);
            let slots = &mut self.near[id as usize * self.k..][..self.found.len()];
            for (slot, &(_, c)) in slots.iter_mut().zip(&self.found) {
                *slot = c;
            }
            self.near_len[id as usize] = self.found.len() as u8;
        }
        self.listed += 1;
        if self.listed == self.items() {
            self.grid = None;
        }
    }

    fn neighbours(&self, id: u32) -> &[u32] {
        &self.near[id as usize * self.k..][..self.near_len[id as usize] as usize]
    }

    fn pop(&mut self) {
        let Some(item) = self.queue.pop_front() else { return };
        self.queued[item as usize] = false;
        self.pops += 1;
        if let Some((a, b)) = self.find(item) {
            self.reverse(a, b);
            self.moves += 1;
            let n = self.items() as usize;
            for p in [a, a + 1, b, b + 1] {
                if (1..=n).contains(&p) {
                    let it = self.order[p - 1];
                    if !self.queued[it as usize] {
                        self.queued[it as usize] = true;
                        self.queue.push_back(it);
                    }
                }
            }
            debug_assert!(self.queued[item as usize], "the item that moved is queued again");
        }
        // A pass that made enough moves is followed by another over every
        // path.
        if self.queue.is_empty() && another_pass(self.moves, self.items()) {
            self.moves = 0;
            self.queue.extend(self.order.iter().copied());
            self.queued.fill(true);
        }
    }

    /// The end where an item is entered.
    fn entry_end(&self, item: u32) -> u32 {
        2 * item + self.rev[item as usize] as u32
    }

    /// The end where an item is left.
    fn exit_end(&self, item: u32) -> u32 {
        2 * item + !self.rev[item as usize] as u32
    }

    /// E_p: where the pen leaves position p (0 to n).
    fn exit_at(&self, p: usize) -> Point {
        if p == 0 { self.from } else { self.ends[self.exit_end(self.order[p - 1]) as usize] }
    }

    /// S_p: where the pen enters position p (1 to n + 1); `None` for an
    /// open end.
    fn entry_at(&self, p: usize) -> Option<Point> {
        if p > self.order.len() { self.to } else { Some(self.ends[self.entry_end(self.order[p - 1]) as usize]) }
    }

    /// An edge's length; an edge to the open end costs nothing.
    fn edge(a: Point, b: Option<Point>) -> f64 {
        match b {
            Some(b) => a.dist(b),
            None => 0.0,
        }
    }

    /// What reversing positions a + 1 to b would save.
    fn gain(&self, a: usize, b: usize) -> f64 {
        let ea = self.exit_at(a);
        let eb = self.exit_at(b);
        let sa = self.entry_at(a + 1);
        let sb = self.entry_at(b + 1);
        let sa_point = sa.expect("a + 1 ≤ b ≤ n is a path");
        Self::edge(ea, sa) + Self::edge(eb, sb) - ea.dist(eb) - Self::edge(sa_point, sb)
    }

    /// The first move from `item` that gains more than [`MIN_GAIN`] and
    /// reverses at most `max_span` items, as (a, b): exit to exit first,
    /// then entry to entry. Either way it reverses |p − q| items.
    fn find(&self, item: u32) -> Option<(usize, usize)> {
        let p = self.pos[item as usize] as usize;
        let exit = self.exit_end(item);
        let at = self.ends[exit as usize];
        let replaced = Self::edge(at, self.entry_at(p + 1));
        for &c in self.neighbours(exit) {
            if at.dist(self.ends[c as usize]) >= replaced {
                break;
            }
            if self.exit_end(c / 2) == c {
                let q = self.pos[(c / 2) as usize] as usize;
                let (a, b) = (p.min(q), p.max(q));
                if b - a <= self.max_span && self.gain(a, b) > MIN_GAIN {
                    return Some((a, b));
                }
            }
        }
        let entry = self.entry_end(item);
        let at = self.ends[entry as usize];
        let replaced = self.exit_at(p - 1).dist(at);
        for &c in self.neighbours(entry) {
            if at.dist(self.ends[c as usize]) >= replaced {
                break;
            }
            if self.entry_end(c / 2) == c {
                let q = self.pos[(c / 2) as usize] as usize;
                let (a, b) = (p.min(q) - 1, p.max(q) - 1);
                if b - a <= self.max_span && self.gain(a, b) > MIN_GAIN {
                    return Some((a, b));
                }
            }
        }
        None
    }

    /// Reverses positions a + 1 to b: their order and each one's direction.
    fn reverse(&mut self, a: usize, b: usize) {
        self.order[a..b].reverse();
        for i in a..b {
            let it = self.order[i] as usize;
            self.pos[it] = i as u32 + 1;
            self.rev[it] = !self.rev[it];
        }
    }

    /// The order as it stands, in the caller's path numbers.
    fn visits(&self) -> impl Iterator<Item = Visit> + '_ {
        self.order.iter().map(|&it| Visit { path: self.paths[it as usize], reversed: self.rev[it as usize] })
    }
}

impl Job for TwoOpt {
    type Output = Tour;

    /// Ends early where the queue's part begins.
    fn step(&mut self, n: u32) -> Progress {
        let part = self.part();
        let mut left = n;
        while left > 0 && self.part() == part && !self.is_finished() {
            self.unit();
            left -= 1;
        }
        self.progress()
    }

    fn finish(mut self) -> Tour {
        while !self.is_finished() {
            self.unit();
        }
        Tour { visits: self.visits().collect() }
    }
}

// ---------------------------------------------------------------------------
// Join and travel
// ---------------------------------------------------------------------------

/// Keeps the pen down between consecutive paths of the same pen whose gap
/// (from one's last point to the next one's first) is at most `join_um`:
/// they become one path. A gap of 0 adds no point; any other gap is drawn
/// as a link, which must fit `ledger` (as in [`merge`]), or the paths stay
/// apart.
///
/// A dot (a path of no length) is never linked, before or after. It joins
/// only across a gap of 0, and then disappears into the end it touches;
/// so does a run of joined paths that is still a dot.
pub fn join(paths: &Paths, join_um: u32, ledger: &mut Ledger) -> Paths {
    let mut j = Joiner::new(join_um);
    for p in paths.iter() {
        j.push(p.pen, p.points, false, ledger);
    }
    j.finish()
}

/// [`join`] one path at a time.
#[derive(Clone, Debug)]
struct Joiner {
    reach2: u64,
    out: Paths,
    pen: Pen,
    line: Vec<Point>,
    /// Whether `line` has length: whether it isn't a dot.
    long: bool,
}

impl Joiner {
    fn new(join_um: u32) -> Self {
        Joiner { reach2: join_um as u64 * join_um as u64, out: Paths::new(), pen: 0, line: Vec::new(), long: false }
    }

    /// Adds a path, backwards if `reversed`.
    fn push(&mut self, pen: Pen, points: &[Point], reversed: bool, ledger: &mut Ledger) {
        let first = if reversed { points[points.len() - 1] } else { points[0] };
        let long = has_length(points);
        let gap = match self.line.last() {
            Some(&last) if pen == self.pen => Some((last, last.dist2(first))),
            _ => None,
        };
        let joined = match gap {
            Some((_, 0)) => true,
            // A link, never to or from a dot.
            Some((last, d2)) => {
                d2 <= self.reach2 && self.long && long && ledger.has_pen(pen) && ledger.try_add(pen, last, first)
            }
            None => false,
        };
        if joined {
            self.long |= long;
        } else {
            self.flush();
            self.pen = pen;
            self.long = long;
        }
        let skip = usize::from(matches!(gap, Some((_, 0))));
        if reversed {
            self.line.extend(points.iter().rev().skip(skip));
        } else {
            self.line.extend_from_slice(&points[skip..]);
        }
    }

    fn flush(&mut self) {
        if !self.line.is_empty() {
            self.out.push(self.pen, &self.line);
            self.line.clear();
        }
    }

    fn finish(mut self) -> Paths {
        self.flush();
        self.out
    }
}

/// The pen-up travel, in µm, of drawing `paths` in their order: from `from`
/// to the first path, between paths, and from the last to `to` if given.
/// For tests and reports.
pub fn travel(paths: &Paths, from: Point, to: Option<Point>) -> f64 {
    let mut at = held(from);
    let mut sum = 0.0;
    for p in paths.iter() {
        sum += at.dist(p.first());
        at = p.last();
    }
    if let Some(to) = to {
        sum += at.dist(held(to));
    }
    sum
}

// ---------------------------------------------------------------------------
// The whole stage
// ---------------------------------------------------------------------------

/// The order stage as one resumable job: [`merge`], then [`drop_short`],
/// then for each pen in ascending order (its paths keeping their relative
/// order) [`greedy`] and the [`TwoOpt`], then [`join`]. Each pen starts
/// where the one before ended, the first at `from`; the last pen's order
/// ends at `to`, the others' are open. The output is the picture in
/// drawing order.
///
/// The job owns the ledger it is given, which must hold the ink of its
/// input, as [`Ledger::measure`] gives it (it may hold more); with a
/// minimum length above 0 it may panic otherwise (see [`OrderJob::new`]).
/// Links drawn pen down are counted in it, and dropped paths' ink is given
/// back (see [`drop_short`]). So when the job is finished the ledger holds
/// what it held at the start, plus the links, less the dropped paths: from
/// a measured ledger, exactly the measured ink of the output.
/// [`OrderJob::finish_with_ledger`] hands it over.
///
/// Its parts are the kinds of work, so a part comes round again for each
/// pen: 0 merge (one path taken into a chain), 1 greedy (one path placed),
/// 2 the 2-opt's neighbour lists (one path's), 3 the 2-opt's queue (one
/// path taken from it), 4 join (one path), 5 done. [`Progress::total`] is
/// the units done plus an estimate of those left: until merging ends, every
/// path is assumed kept; the 2-opt's queue is estimated as in [`TwoOpt`].
/// So `total` can move both ways, and is exact once the job is finished.
#[derive(Clone, Debug)]
pub struct OrderJob {
    options: OrderOptions,
    from: Point,
    to: Option<Point>,
    ledger: Ledger,
    /// The input, until merging ends.
    input: Paths,
    /// After merging and dropping: the paths to order.
    kept: Paths,
    /// Per pen, ascending: its paths in `kept`, in order.
    groups: Vec<Vec<u32>>,
    /// The drawing order so far, of `kept`.
    visits: Vec<Visit>,
    stage: Stage,
    done: u32,
}

#[derive(Clone, Debug)]
enum Stage {
    Merge(Merger),
    Greedy { group: usize, greedy: Greedy },
    TwoOpt { group: usize, opt: TwoOpt },
    Join { next: usize, joiner: Joiner },
    Done(Paths),
}

impl OrderJob {
    /// The job over `paths`, from `from` to `to` (open when `None`).
    ///
    /// `ledger` must hold the ink of `paths`, as [`Ledger::measure`] gives
    /// it (it may hold more). With `options.min_length_um` above 0, a ledger
    /// that doesn't can make the job panic (in WebAssembly, trap): a dropped
    /// path's ink is given back, as in [`drop_short`], and a cell can't give
    /// back more than it holds. With a minimum of 0 nothing is given back.
    pub fn new(paths: Paths, ledger: Ledger, from: Point, to: Option<Point>, options: OrderOptions) -> Self {
        let mut job = OrderJob {
            options,
            from: held(from),
            to: to.map(held),
            ledger,
            stage: Stage::Merge(Merger::new(&paths, options.merge_um)),
            input: paths,
            kept: Paths::new(),
            groups: Vec::new(),
            visits: Vec::new(),
            done: 0,
        };
        job.settle();
        job
    }

    /// Runs whatever work is left, and returns the picture in drawing order
    /// with the ledger: what [`Job::finish`] returns, and the ink.
    pub fn finish_with_ledger(mut self) -> (Paths, Ledger) {
        while !matches!(self.stage, Stage::Done(_)) {
            self.unit();
        }
        match self.stage {
            Stage::Done(paths) => (paths, self.ledger),
            _ => unreachable!(),
        }
    }

    pub fn progress(&self) -> Progress {
        Progress {
            done: self.done,
            total: self.done.saturating_add(self.remaining()),
            finished: matches!(self.stage, Stage::Done(_)),
            part: self.part(),
        }
    }

    fn part(&self) -> u32 {
        match &self.stage {
            Stage::Merge(_) => 0,
            Stage::Greedy { .. } => 1,
            Stage::TwoOpt { opt, .. } => 2 + opt.part(),
            Stage::Join { .. } => 4,
            Stage::Done(_) => 5,
        }
    }

    /// Units for greedy and the 2-opt over `n` paths, estimated.
    fn estimate(&self, n: u32) -> u32 {
        estimate(self.options, n)
    }

    /// The job's total over `paths` paths before its first step: what
    /// [`OrderJob::progress`] reports once it is made, from the count
    /// alone. A job that prepares the paths first can estimate the order's
    /// units with it.
    pub fn first_total(paths: u32, options: OrderOptions) -> u32 {
        // Merging, then greedy and the 2-opt, then joining.
        paths.saturating_add(estimate(options, paths)).saturating_add(paths)
    }

    /// The units left: exact where known, estimated where not.
    fn remaining(&self) -> u32 {
        let later = |group: usize| -> u32 {
            let groups = self.groups[group + 1..].iter().map(|g| self.estimate(g.len() as u32));
            groups.fold(self.kept.len() as u32, u32::saturating_add)
        };
        match &self.stage {
            Stage::Merge(m) => {
                let n = self.input.len() as u32;
                let left = n - m.taken as u32;
                left.saturating_add(self.estimate(n)).saturating_add(n)
            }
            Stage::Greedy { group, greedy } => {
                let n = greedy.len() as u32;
                let opt = self.estimate(n) - n;
                (n - greedy.visits.len() as u32).saturating_add(opt).saturating_add(later(*group))
            }
            Stage::TwoOpt { group, opt } => opt.remaining().saturating_add(later(*group)),
            Stage::Join { next, .. } => (self.visits.len() - next) as u32,
            Stage::Done(_) => 0,
        }
    }

    /// Whether the stage has no work left and another follows.
    fn stage_finished(&self) -> bool {
        match &self.stage {
            Stage::Merge(m) => m.is_finished(),
            Stage::Greedy { greedy, .. } => greedy.is_finished(),
            Stage::TwoOpt { opt, .. } => opt.is_finished(),
            Stage::Join { next, .. } => *next == self.visits.len(),
            Stage::Done(_) => false,
        }
    }

    /// Moves past every stage that has no work left.
    fn settle(&mut self) {
        while self.stage_finished() {
            self.stage = match mem::replace(&mut self.stage, Stage::Done(Paths::new())) {
                Stage::Merge(m) => {
                    self.input = Paths::new();
                    self.kept = match self.options.min_length_um {
                        0 => m.out,
                        min => drop_short(&m.out, min, &mut self.ledger),
                    };
                    let mut by_pen: BTreeMap<Pen, Vec<u32>> = BTreeMap::new();
                    for (i, p) in self.kept.iter().enumerate() {
                        by_pen.entry(p.pen).or_default().push(i as u32);
                    }
                    self.groups = by_pen.into_values().collect();
                    self.visits = Vec::with_capacity(self.kept.len());
                    self.start_group(0)
                }
                Stage::Greedy { group, greedy } => {
                    let to = if group + 1 == self.groups.len() { self.to } else { None };
                    let paths = self.groups[group].clone();
                    let ends = greedy.grid.into_points();
                    let opt = TwoOpt::with_items(ends, paths, &greedy.visits, greedy.from, to, self.options.neighbours);
                    Stage::TwoOpt { group, opt }
                }
                Stage::TwoOpt { group, opt } => {
                    self.visits.extend(opt.visits());
                    self.start_group(group + 1)
                }
                Stage::Join { joiner, .. } => Stage::Done(joiner.finish()),
                Stage::Done(_) => unreachable!("nothing follows the end"),
            };
        }
    }

    /// Greedy for a pen, from where the last one ended; join after the last.
    fn start_group(&self, group: usize) -> Stage {
        let Some(paths) = self.groups.get(group) else {
            return Stage::Join { next: 0, joiner: Joiner::new(self.options.join_um) };
        };
        let from = match self.visits.last() {
            Some(v) => {
                let p = self.kept.path(v.path as usize);
                if v.reversed { p.first() } else { p.last() }
            }
            None => self.from,
        };
        let ends = ends_of(paths.iter().map(|&i| self.kept.path(i as usize)));
        Stage::Greedy { group, greedy: Greedy::new(ends, from) }
    }

    /// One unit of the current stage.
    fn unit(&mut self) {
        match &mut self.stage {
            Stage::Merge(m) => m.take(&self.input, &mut self.ledger),
            Stage::Greedy { greedy, .. } => greedy.place(),
            Stage::TwoOpt { opt, .. } => opt.unit(),
            Stage::Join { next, joiner } => {
                let v = self.visits[*next];
                let p = self.kept.path(v.path as usize);
                joiner.push(p.pen, p.points, v.reversed, &mut self.ledger);
                *next += 1;
            }
            Stage::Done(_) => return,
        }
        self.done = self.done.saturating_add(1);
        self.settle();
    }
}

impl Job for OrderJob {
    type Output = Paths;

    /// Ends early where a new part begins.
    fn step(&mut self, n: u32) -> Progress {
        let part = self.part();
        let mut left = n;
        while left > 0 && self.part() == part && !matches!(self.stage, Stage::Done(_)) {
            self.unit();
            left -= 1;
        }
        self.progress()
    }

    fn finish(self) -> Paths {
        self.finish_with_ledger().0
    }
}

// ---------------------------------------------------------------------------
// The grid of ends
// ---------------------------------------------------------------------------

/// Points (path ends) in a uniform grid of square cells, for nearest-point
/// searches. A point's id is its index in the list it was made from.
///
/// The cells are stored flat, cell by cell. Removing a point swaps it out of
/// its cell's live range, so searches meet only live points; each row and
/// column counts its live points, so a search skips empty ones at once.
#[derive(Clone, Debug)]
struct EndGrid {
    points: Vec<Point>,
    x0: i64,
    y0: i64,
    cell: i64,
    cols: i64,
    rows: i64,
    /// Where each cell's ids begin in `ids`; one more entry at the end.
    start: Vec<u32>,
    /// Per cell, how many of its ids (the first ones) are live.
    live: Vec<u32>,
    ids: Vec<u32>,
    /// Per id, its index in `ids`.
    slot: Vec<u32>,
    row_live: Vec<u32>,
    col_live: Vec<u32>,
}

impl EndGrid {
    /// A grid over the points' bounds, with cells at least `min_cell` µm
    /// wide. The cell's size is a fixed formula of the bounds and the
    /// count: about two points to a cell where they are spread evenly, and
    /// no more cells along the longer side than there are points.
    fn new(points: Vec<Point>, min_cell: u32) -> Self {
        let first = points.first().copied().unwrap_or_default();
        let (mut x0, mut y0, mut x1, mut y1) = (first.x, first.y, first.x, first.y);
        for p in &points {
            x0 = x0.min(p.x);
            y0 = y0.min(p.y);
            x1 = x1.max(p.x);
            y1 = y1.max(p.y);
        }
        let w = (x1 as i64 - x0 as i64) as u64;
        let h = (y1 as i64 - y0 as i64) as u64;
        let count = (points.len() as u64).max(1);
        // At most 2·(2³¹ + 1)², within a u64.
        let even = (2 * (w + 1) * (h + 1) / count).isqrt();
        let long = (w.max(h) + 1).div_ceil(count);
        let cell = even.max(long).max(min_cell as u64).max(1);
        let (cols, rows) = (w / cell + 1, h / cell + 1);
        let cells = (cols * rows) as usize;
        let mut grid = EndGrid {
            points,
            x0: x0 as i64,
            y0: y0 as i64,
            cell: cell as i64,
            cols: cols as i64,
            rows: rows as i64,
            start: vec![0; cells + 1],
            live: vec![0; cells],
            ids: Vec::new(),
            slot: Vec::new(),
            row_live: vec![0; rows as usize],
            col_live: vec![0; cols as usize],
        };
        // A counting sort by cell: ids ascend within each cell.
        for i in 0..grid.points.len() {
            let (cx, cy) = grid.cell_xy(grid.points[i]);
            let c = grid.index(cx, cy);
            grid.live[c] += 1;
            grid.row_live[cy as usize] += 1;
            grid.col_live[cx as usize] += 1;
        }
        let mut at = 0u32;
        for c in 0..cells {
            grid.start[c] = at;
            at += grid.live[c];
        }
        grid.start[cells] = at;
        let mut fill = grid.start.clone();
        grid.ids = vec![0; grid.points.len()];
        grid.slot = vec![0; grid.points.len()];
        for i in 0..grid.points.len() {
            let (cx, cy) = grid.cell_xy(grid.points[i]);
            let c = grid.index(cx, cy);
            grid.ids[fill[c] as usize] = i as u32;
            grid.slot[i] = fill[c];
            fill[c] += 1;
        }
        grid
    }

    fn len(&self) -> usize {
        self.points.len()
    }

    fn point(&self, id: u32) -> Point {
        self.points[id as usize]
    }

    fn into_points(self) -> Vec<Point> {
        self.points
    }

    /// The cell holding `p`, as (column, row); outside the grid for a point
    /// outside its bounds.
    fn cell_xy(&self, p: Point) -> (i64, i64) {
        ((p.x as i64 - self.x0).div_euclid(self.cell), (p.y as i64 - self.y0).div_euclid(self.cell))
    }

    fn index(&self, cx: i64, cy: i64) -> usize {
        (cy * self.cols + cx) as usize
    }

    /// Takes a live point out of the searches.
    fn remove(&mut self, id: u32) {
        let (cx, cy) = self.cell_xy(self.points[id as usize]);
        let c = self.index(cx, cy);
        let i = self.slot[id as usize] as usize;
        let last = (self.start[c] + self.live[c] - 1) as usize;
        debug_assert!(i >= self.start[c] as usize && i <= last, "point {id} isn't live");
        let other = self.ids[last];
        self.ids.swap(i, last);
        self.slot[other as usize] = i as u32;
        self.slot[id as usize] = last as u32;
        self.live[c] -= 1;
        self.row_live[cy as usize] -= 1;
        self.col_live[cx as usize] -= 1;
    }

    /// The `k` nearest live points to `p` within squared distance `limit`
    /// that `accept` takes, into `out` nearest first: ordered by (squared
    /// distance, id), so ties go to the lowest id.
    ///
    /// The search goes out in square rings of cells around `p`'s cell and
    /// stops when a ring can't hold anything nearer than what it has.
    fn search(&self, p: Point, k: usize, limit: u64, mut accept: impl FnMut(u32) -> bool, out: &mut Vec<(u64, u32)>) {
        out.clear();
        if k == 0 || self.points.is_empty() {
            return;
        }
        let q = Query { p, k, limit };
        let (cx, cy) = self.cell_xy(p);
        let c = self.cell;
        let (ox, oy) = (p.x as i64 - self.x0 - cx * c, p.y as i64 - self.y0 - cy * c);
        // A point outside p's own cell is at least this far: to the
        // nearest side of the cell, and one past it on the far sides.
        let margin = (ox + 1).min(c - ox).min(oy + 1).min(c - oy);
        // Rings before `first` miss the grid; rings after `last` too.
        let first = 0i64.max(-cx).max(cx - (self.cols - 1)).max(-cy).max(cy - (self.rows - 1));
        let last = cx.max(self.cols - 1 - cx).max(cy).max(self.rows - 1 - cy);
        for r in first..=last {
            if r == 0 {
                if (0..self.cols).contains(&cx) && (0..self.rows).contains(&cy) {
                    self.scan(cx, cy, q, &mut accept, out);
                }
                continue;
            }
            let lower = ((r - 1) * c + margin) as u64;
            if lower.saturating_mul(lower) > q.bound(out) {
                break;
            }
            let (xa, xb) = ((cx - r).max(0), (cx + r).min(self.cols - 1));
            for y in [cy - r, cy + r] {
                if (0..self.rows).contains(&y) && self.row_live[y as usize] > 0 {
                    for x in xa..=xb {
                        self.scan(x, y, q, &mut accept, out);
                    }
                }
            }
            let (ya, yb) = ((cy - r + 1).max(0), (cy + r - 1).min(self.rows - 1));
            for x in [cx - r, cx + r] {
                if (0..self.cols).contains(&x) && self.col_live[x as usize] > 0 {
                    for y in ya..=yb {
                        self.scan(x, y, q, &mut accept, out);
                    }
                }
            }
        }
    }

    /// Offers the live points of cell (x, y), which is in the grid.
    fn scan(&self, x: i64, y: i64, q: Query, accept: &mut impl FnMut(u32) -> bool, out: &mut Vec<(u64, u32)>) {
        let c = self.index(x, y);
        let live = self.live[c] as usize;
        if live == 0 {
            return;
        }
        // The squared distance from p to the cell's nearest point.
        let gap = |v: i32, lo: i64| -> u64 {
            let (v, hi) = (v as i64, lo + self.cell - 1);
            let d = if v < lo {
                lo - v
            } else if v > hi {
                v - hi
            } else {
                0
            };
            (d as u64).saturating_mul(d as u64)
        };
        let near = gap(q.p.x, self.x0 + x * self.cell).saturating_add(gap(q.p.y, self.y0 + y * self.cell));
        if near > q.bound(out) {
            return;
        }
        let start = self.start[c] as usize;
        for &id in &self.ids[start..start + live] {
            let d2 = q.p.dist2(self.points[id as usize]);
            if d2 > q.limit || (out.len() == q.k && (d2, id) >= out[q.k - 1]) || !accept(id) {
                continue;
            }
            let at = out.partition_point(|&e| e < (d2, id));
            out.insert(at, (d2, id));
            out.truncate(q.k);
        }
    }
}

/// A search of [`EndGrid`].
#[derive(Clone, Copy)]
struct Query {
    p: Point,
    k: usize,
    limit: u64,
}

impl Query {
    /// The squared distance beyond which nothing can enter `out`.
    fn bound(self, out: &[(u64, u32)]) -> u64 {
        if out.len() == self.k { out[self.k - 1].0 } else { self.limit }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::FULL;
    use crate::profile::Profile;
    use crate::rand::Mulberry32;

    fn p(x: i32, y: i32) -> Point {
        Point::new(x, y)
    }

    fn paths(list: &[(Pen, &[(i32, i32)])]) -> Paths {
        let mut out = Paths::new();
        for (pen, pts) in list {
            let pts: Vec<Point> = pts.iter().map(|&(x, y)| p(x, y)).collect();
            out.push(*pen, &pts);
        }
        out
    }

    fn lines(paths: &Paths) -> Vec<(Pen, Vec<(i32, i32)>)> {
        paths.iter().map(|q| (q.pen, q.points.iter().map(|r| (r.x, r.y)).collect())).collect()
    }

    fn measured(paths: &Paths) -> Ledger {
        let profile = Profile::a3();
        Ledger::measure(profile.grid(), &profile.caps(), paths)
    }

    /// A ledger with room for anything: caps of 4,295 m a cell.
    fn roomy(paths: &Paths) -> Ledger {
        Ledger::measure(Profile::a3().grid(), &[u32::MAX, u32::MAX], paths)
    }

    /// Fills the first cell with pen 0 (45 mm a cell) until between `room`
    /// and `room` + 25 units are left, with one segment centred in it.
    fn fill_to(l: &mut Ledger, room: u64) {
        let need = FULL - l.fills()[0] - room;
        let len = (need * 45_000 / FULL) as i32;
        let a = p(2_500 - len / 2, 2_500);
        l.add(0, a, p(a.x + len, a.y));
        let left = FULL - l.fills()[0];
        assert!((room..=room + 25).contains(&left), "{left} left");
    }

    /// Short random strokes in the A3 picture area, some pen 1, a few dots.
    fn strokes(seed: u32, n: usize, pens: u8) -> Paths {
        let mut r = Mulberry32::new(seed);
        let area = Profile::a3().picture;
        let mut out = Paths::new();
        for i in 0..n {
            let x = area.x0 as f64 + r.next_f64() * area.width() as f64;
            let y = area.y0 as f64 + r.next_f64() * area.height() as f64;
            let pen = (r.next_u32() % pens as u32) as Pen;
            if i % 50 == 7 {
                out.push(pen, &[Point::from_mm(x / 1e3, y / 1e3)]);
                continue;
            }
            let angle = r.next_f64() * core::f64::consts::TAU;
            let len = 500.0 + r.next_f64() * 2_500.0;
            let steps = 1 + (r.next_u32() % 4) as usize;
            let mut pts = vec![Point::from_mm(x / 1e3, y / 1e3)];
            for s in 1..=steps {
                let t = len * s as f64 / steps as f64;
                let bend = (r.next_f64() - 0.5) * 200.0;
                pts.push(Point::from_mm(
                    (x + t * libm::cos(angle) - bend * libm::sin(angle)) / 1e3,
                    (y + t * libm::sin(angle) + bend * libm::cos(angle)) / 1e3,
                ));
            }
            out.push(pen, &pts);
        }
        out
    }

    /// Every segment, per pen, without direction, counted.
    fn segments(paths: &Paths) -> BTreeMap<(Pen, Point, Point), usize> {
        let mut m = BTreeMap::new();
        for q in paths.iter() {
            for w in q.points.windows(2) {
                let key = if w[0] <= w[1] { (q.pen, w[0], w[1]) } else { (q.pen, w[1], w[0]) };
                *m.entry(key).or_insert(0) += 1;
            }
        }
        m
    }

    /// What `b` has beyond `a`'s segments; panics if `a` has one `b` lacks.
    fn extra(a: &Paths, b: &Paths) -> Vec<(Pen, Point, Point)> {
        let (sa, mut sb) = (segments(a), segments(b));
        for (key, n) in sa {
            let m = sb.get_mut(&key).unwrap_or_else(|| panic!("segment {key:?} lost"));
            assert!(*m >= n, "segment {key:?} lost");
            *m -= n;
        }
        sb.into_iter().flat_map(|(key, n)| core::iter::repeat_n(key, n)).collect()
    }

    // The grid of ends.

    fn brute(
        points: &[Point],
        live: &[bool],
        q: Point,
        k: usize,
        limit: u64,
        accept: impl Fn(u32) -> bool,
    ) -> Vec<(u64, u32)> {
        let mut all: Vec<(u64, u32)> = (0..points.len() as u32)
            .filter(|&i| live[i as usize] && accept(i))
            .map(|i| (q.dist2(points[i as usize]), i))
            .filter(|&(d, _)| d <= limit)
            .collect();
        all.sort();
        all.truncate(k);
        all
    }

    #[test]
    fn grid_searches_match_a_scan_of_every_point() {
        let mut r = Mulberry32::new(5);
        let mut out = Vec::new();
        for round in 0..40 {
            // A coarse lattice gives many ties; some rounds clustered.
            let n = 1 + (r.next_u32() % 300) as usize;
            let spread = [20, 1_000, 400_000][round % 3];
            let points: Vec<Point> = (0..n)
                .map(|_| {
                    let x = (r.next_u32() % spread) as i32 / 10 * 10 - 5_000;
                    let y = (r.next_u32() % (spread / 2 + 1)) as i32 / 10 * 10;
                    p(x, y)
                })
                .collect();
            let min_cell = [1, 50, 5_000, u32::MAX][round % 4];
            let mut grid = EndGrid::new(points.clone(), min_cell);
            let mut live = vec![true; n];
            for _ in 0..60 {
                if r.next_u32().is_multiple_of(3) {
                    let i = r.next_u32() as usize % n;
                    if live[i] {
                        grid.remove(i as u32);
                        live[i] = false;
                    }
                }
                // Queries inside, near, and far outside the bounds.
                let q = match r.next_u32() % 4 {
                    0 => points[r.next_u32() as usize % n],
                    1 => p((r.next_u32() % 3_000) as i32 - 6_000, (r.next_u32() % 3_000) as i32 - 1_000),
                    2 => p(-MAX_COORD, MAX_COORD),
                    _ => p((r.next_u32() % spread) as i32 - 5_000, (r.next_u32() % spread) as i32),
                };
                let k = 1 + (r.next_u32() % 12) as usize;
                let limit = [u64::MAX, 0, 2_500, 1_000_000][(r.next_u32() % 4) as usize];
                let odd = r.next_u32().is_multiple_of(2);
                let accept = |i: u32| !odd || i % 2 == 1;
                grid.search(q, k, limit, accept, &mut out);
                assert_eq!(out, brute(&points, &live, q, k, limit, accept), "round {round}, query {q:?}, k {k}");
            }
        }
    }

    #[test]
    fn grids_stay_small_for_any_spread() {
        // A line of points far apart, and points all in one place.
        let line: Vec<Point> = (0..1_000).map(|i| p(i * 2_000_000 - MAX_COORD, 0)).collect();
        let g = EndGrid::new(line, 1);
        assert!(g.live.len() <= 3 * 1_000 + 1, "{} cells", g.live.len());
        let same = EndGrid::new(vec![p(7, 7); 100], 1);
        assert_eq!(same.live.len(), 1);
        let empty = EndGrid::new(Vec::new(), 0);
        let mut out = vec![(0, 0)];
        empty.search(p(0, 0), 3, u64::MAX, |_| true, &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn the_default_options() {
        let want = OrderOptions { merge_um: 50, min_length_um: 0, join_um: 300, neighbours: 16 };
        assert_eq!(OrderOptions::DEFAULT, want);
        assert_eq!(OrderOptions::default(), want);
    }

    // Merge.

    #[test]
    fn touching_ends_merge_without_repeating_the_point() {
        let input = paths(&[(0, &[(0, 0), (1_000, 0)]), (0, &[(1_000, 0), (2_000, 0)])]);
        let mut l = measured(&input);
        let out = merge(&input, 50, &mut l);
        assert_eq!(lines(&out), [(0, vec![(0, 0), (1_000, 0), (2_000, 0)])]);
        assert_eq!(l, measured(&out));
    }

    #[test]
    fn near_ends_merge_with_a_link_that_counts_as_ink() {
        let input = paths(&[(0, &[(0, 0), (1_000, 0)]), (0, &[(1_030, 40), (2_000, 0)])]);
        let before = measured(&input);
        let mut l = before.clone();
        let out = merge(&input, 50, &mut l);
        assert_eq!(lines(&out), [(0, vec![(0, 0), (1_000, 0), (1_030, 40), (2_000, 0)])]);
        assert_eq!(l, measured(&out));
        assert!(l.fills()[0] > before.fills()[0]);
        // Just out of reach: 51 µm.
        let apart = paths(&[(0, &[(0, 0), (1_000, 0)]), (0, &[(1_051, 0), (2_000, 0)])]);
        assert_eq!(merge(&apart, 50, &mut measured(&apart)), apart);
    }

    #[test]
    fn a_path_whose_last_point_touches_is_drawn_backwards() {
        // At the tail…
        let input = paths(&[(0, &[(0, 0), (1_000, 0)]), (0, &[(2_000, 500), (1_000, 0)])]);
        let out = merge(&input, 50, &mut measured(&input));
        assert_eq!(lines(&out), [(0, vec![(0, 0), (1_000, 0), (2_000, 500)])]);
        // …and at the head, where a path touching with its first point is
        // reversed, and one touching with its last isn't.
        let input = paths(&[(0, &[(1_000, 0), (2_000, 0)]), (0, &[(1_000, 0), (0, 0)]), (0, &[(-900, 0), (0, 0)])]);
        let out = merge(&input, 50, &mut measured(&input));
        assert_eq!(lines(&out), [(0, vec![(-900, 0), (0, 0), (1_000, 0), (2_000, 0)])]);
    }

    #[test]
    fn different_pens_do_not_merge() {
        let input = paths(&[(0, &[(0, 0), (1_000, 0)]), (1, &[(1_000, 0), (2_000, 0)])]);
        assert_eq!(merge(&input, 50, &mut measured(&input)), input);
    }

    #[test]
    fn the_nearest_end_wins_and_ties_go_to_the_lowest_index_then_the_first_point() {
        // From the tail at (1000, 0): path 2's first point and path 1's last
        // are both 30 µm away; path 1 wins, drawn backwards. Path 3's end is
        // nearer still, at 20 µm, but has another pen.
        let input = paths(&[
            (0, &[(0, 0), (1_000, 0)]),
            (0, &[(1_000, 5_000), (1_030, 0)]),
            (0, &[(1_000, 30), (1_000, -5_000)]),
            (1, &[(1_020, 0), (1_020, 9_000)]),
        ]);
        let out = merge(&input, 50, &mut measured(&input));
        assert_eq!(out.len(), 3);
        assert_eq!(lines(&out)[0], (0, vec![(0, 0), (1_000, 0), (1_030, 0), (1_000, 5_000)]));
        // A path whose two ends are equally near is drawn forwards.
        let input = paths(&[(0, &[(0, 0), (1_000, 0)]), (0, &[(1_000, 30), (1_000, -30)])]);
        let out = merge(&input, 50, &mut measured(&input));
        assert_eq!(lines(&out), [(0, vec![(0, 0), (1_000, 0), (1_000, 30), (1_000, -30)])]);
    }

    #[test]
    fn a_closed_loop_closes_and_stops() {
        // A square in four sides, out of order, one backwards; a fifth path
        // starts 30 µm from the corner where the loop closes.
        let input = paths(&[
            (0, &[(0, 0), (4_000, 0)]),
            (0, &[(4_000, 4_000), (0, 4_000)]),
            (0, &[(4_000, 4_000), (4_000, 0)]),
            (0, &[(0, 4_000), (0, 0)]),
            (0, &[(30, 0), (2_000, 2_000)]),
        ]);
        let out = merge(&input, 50, &mut measured(&input));
        assert_eq!(
            lines(&out),
            [(0, vec![(0, 0), (4_000, 0), (4_000, 4_000), (0, 4_000), (0, 0)]), (0, vec![(30, 0), (2_000, 2_000)]),]
        );
        // A path that starts exactly where the loop closes extends it.
        let input = paths(&[(0, &[(0, 0), (4_000, 0), (4_000, 4_000), (0, 0)]), (0, &[(0, 0), (0, 3_000)])]);
        let out = merge(&input, 50, &mut measured(&input));
        assert_eq!(lines(&out), [(0, vec![(0, 0), (4_000, 0), (4_000, 4_000), (0, 0), (0, 3_000)])]);
    }

    #[test]
    fn a_dot_merges_only_into_an_end_at_its_point() {
        let merged = |input: &Paths| {
            let mut l = measured(input);
            let out = merge(input, 50, &mut l);
            assert_eq!(l, measured(&out));
            lines(&out)
        };
        // Exactly on a line's end, before or after the line in the input:
        // the dot disappears into the end.
        let line = (0, &[(1_000, 0), (5_000, 0)][..]);
        assert_eq!(merged(&paths(&[line, (0, &[(5_000, 0)])])), [(0, vec![(1_000, 0), (5_000, 0)])]);
        assert_eq!(merged(&paths(&[(0, &[(5_000, 0)]), line])), [(0, vec![(5_000, 0), (1_000, 0)])]);
        // 30 µm from it, either way round, it stays a dot.
        for input in [paths(&[line, (0, &[(5_030, 0)])]), paths(&[(0, &[(5_030, 0)]), line])] {
            assert_eq!(merge(&input, 50, &mut measured(&input)), input);
        }
        // A path of one point repeated is a dot too.
        let input = paths(&[line, (0, &[(5_030, 0), (5_030, 0)])]);
        assert_eq!(merge(&input, 50, &mut measured(&input)), input);
        // Two dots at one point are one dot; 30 µm apart they are two.
        assert_eq!(merged(&paths(&[(0, &[(7, 7)]), (0, &[(7, 7)])])), [(0, vec![(7, 7)])]);
        let two = paths(&[(0, &[(7, 7)]), (0, &[(37, 7)])]);
        assert_eq!(merge(&two, 50, &mut measured(&two)), two);
        // A dot nearer than another line's end doesn't stop the lines
        // merging.
        let input = paths(&[line, (0, &[(5_010, 0)]), (0, &[(5_040, 0), (9_000, 0)])]);
        assert_eq!(merged(&input), [(0, vec![(1_000, 0), (5_000, 0), (5_040, 0), (9_000, 0)]), (0, vec![(5_010, 0)])]);
        // A dot that took a line has length: it links on, 30 µm to the next.
        let input = paths(&[(0, &[(5_000, 0)]), line, (0, &[(970, 0), (0, 0)])]);
        assert_eq!(merged(&input), [(0, vec![(5_000, 0), (1_000, 0), (970, 0), (0, 0)])]);
    }

    #[test]
    fn a_link_that_does_not_fit_the_ledger_is_not_drawn() {
        // A 30 µm link costs 700 units of pen 0; its cell has 600 left.
        let input = paths(&[(0, &[(100, 100), (1_000, 100)]), (0, &[(1_030, 100), (2_000, 100)])]);
        let mut l = measured(&input);
        fill_to(&mut l, 600);
        let before = l.clone();
        assert_eq!(merge(&input, 50, &mut l), input);
        assert_eq!(l, before);
        // With 700 left, it fits.
        let mut l = measured(&input);
        fill_to(&mut l, 700);
        assert_eq!(merge(&input, 50, &mut l).len(), 1);
        assert!(FULL - l.fills()[0] <= 25);
        // Coincident ends need no link, so they merge in a full cell.
        let input = paths(&[(0, &[(100, 100), (1_000, 100)]), (0, &[(1_000, 100), (2_000, 100)])]);
        let mut l = measured(&input);
        fill_to(&mut l, 0);
        assert_eq!(merge(&input, 50, &mut l).len(), 1);
        // A pen without a cap gets no links.
        let input = paths(&[(7, &[(0, 0), (1_000, 0)]), (7, &[(1_010, 0), (2_000, 0)])]);
        assert_eq!(merge(&input, 50, &mut measured(&Paths::new())), input);
    }

    #[test]
    fn a_refused_link_at_the_tail_still_lets_the_head_grow() {
        // Path 0 runs from the second cell into the first, which is full:
        // the 30 µm link at its tail, to path 1, doesn't fit. At its head,
        // in the second cell, path 2 joins with a 30 µm link that fits.
        let input = paths(&[
            (0, &[(6_000, 100), (1_000, 100)]),
            (0, &[(970, 100), (0, 100)]),
            (0, &[(9_000, 100), (6_030, 100)]),
        ]);
        let mut l = measured(&input);
        fill_to(&mut l, 600);
        let before = l.clone();
        let out = merge(&input, 50, &mut l);
        assert_eq!(
            lines(&out),
            [(0, vec![(9_000, 100), (6_030, 100), (6_000, 100), (1_000, 100)]), (0, vec![(970, 100), (0, 100)])]
        );
        assert_eq!(l.fills()[0], before.fills()[0]);
        assert_eq!(l.fills()[1], before.fills()[1] + l.cost(0, p(6_000, 100), p(6_030, 100)));
        // The same with path 2 touching exactly: it joins without a link,
        // in the full cell.
        let input = paths(&[
            (0, &[(2_000, 100), (1_000, 100)]),
            (0, &[(970, 100), (0, 100)]),
            (0, &[(3_000, 100), (2_000, 100)]),
        ]);
        let mut l = measured(&input);
        fill_to(&mut l, 600);
        let before = l.clone();
        let out = merge(&input, 50, &mut l);
        assert_eq!(lines(&out), [(0, vec![(3_000, 100), (2_000, 100), (1_000, 100)]), (0, vec![(970, 100), (0, 100)])]);
        assert_eq!(l, before);
    }

    #[test]
    fn merging_random_strokes_keeps_every_segment_and_measures_exactly() {
        // Strokes snapped to a 0.1 mm lattice, so many ends touch or nearly.
        let mut r = Mulberry32::new(11);
        let mut input = Paths::new();
        for _ in 0..1_500 {
            let mut q = || p((r.next_u32() % 400) as i32 * 100 + 10, (r.next_u32() % 300) as i32 * 100 + 10);
            let (a, b) = (q(), q());
            let wiggle = Point::new(a.x + (b.x - a.x) / 3, a.y + 40);
            input.push((a.x / 100 % 2) as Pen, &[a, wiggle, b]);
        }
        for reach in [0, 50, 150] {
            let mut l = roomy(&input);
            let out = merge(&input, reach, &mut l);
            assert!(out.len() < input.len());
            assert_eq!(l, roomy(&out), "reach {reach}");
            assert_eq!(out.point_count() + (input.len() - out.len()), input.point_count() + links(&input, &out));
            for (_, a, b) in extra(&input, &out) {
                assert!(a.dist2(b) <= reach as u64 * reach as u64 && a != b);
            }
            // With room for every link, no chain ends within reach of a later
            // chain's end of its pen, unless it closed on itself.
            let ends: Vec<(Pen, Point, Point)> = out.iter().map(|q| (q.pen, q.first(), q.last())).collect();
            let r2 = reach as u64 * reach as u64;
            for (i, &(pen, f, l)) in ends.iter().enumerate() {
                if f.dist2(l) <= r2 {
                    continue;
                }
                for &(pen2, f2, l2) in &ends[i + 1..] {
                    if pen == pen2 {
                        for (a, b) in [(f, f2), (f, l2), (l, f2), (l, l2)] {
                            assert!(a.dist2(b) > r2, "chains end {a:?} and {b:?} within {reach} µm");
                        }
                    }
                }
            }
        }
    }

    /// How many links merging added: segments in `out` that aren't in `a`.
    fn links(a: &Paths, out: &Paths) -> usize {
        extra(a, out).len()
    }

    // Drop.

    #[test]
    fn short_paths_and_dots_are_dropped_and_their_ink_given_back() {
        let input = paths(&[
            (0, &[(0, 0), (499, 0)]),
            (0, &[(0, 0), (300, 0), (300, 200)]),
            (1, &[(5, 5)]),
            (0, &[(0, 0), (0, 500)]),
            (1, &[(6_000, 0), (6_100, 0), (6_100, 100)]),
        ]);
        let mut l = measured(&input);
        let out = drop_short(&input, 500, &mut l);
        assert_eq!(lines(&out), [(0, vec![(0, 0), (300, 0), (300, 200)]), (0, vec![(0, 0), (0, 500)])]);
        assert_eq!(l, measured(&out));
        // A pen without a cap was never counted.
        let uncapped = paths(&[(7, &[(0, 0), (10, 0)]), (0, &[(0, 0), (900, 0)])]);
        let mut l = measured(&paths(&[(0, &[(0, 0), (900, 0)])]));
        let before = l.clone();
        assert_eq!(drop_short(&uncapped, 500, &mut l).len(), 1);
        assert_eq!(l, before);
    }

    #[test]
    fn a_bound_of_one_drops_dots_and_nothing_else() {
        // A path of 1 µm is kept; a dot, and a path of one point repeated,
        // are dropped.
        let input =
            paths(&[(0, &[(0, 0), (1, 0)]), (1, &[(5, 5)]), (0, &[(3, 3), (3, 3)]), (0, &[(10_000, 0), (12_000, 0)])]);
        let want = [(0, vec![(0, 0), (1, 0)]), (0, vec![(10_000, 0), (12_000, 0)])];
        let mut l = measured(&input);
        let out = drop_short(&input, 1, &mut l);
        assert_eq!(lines(&out), want);
        assert_eq!(l, measured(&out));
        // The job too.
        let options = OrderOptions { min_length_um: 1, ..OrderOptions::DEFAULT };
        let (out, ledger) = OrderJob::new(input.clone(), measured(&input), p(0, 0), None, options).finish_with_ledger();
        assert_eq!(lines(&out), want);
        assert_eq!(ledger, measured(&out));
    }

    #[test]
    fn a_bound_of_zero_drops_nothing() {
        let input = paths(&[(0, &[(0, 0), (1, 0)]), (1, &[(5, 5)]), (0, &[(3, 3), (3, 3)])]);
        let mut l = measured(&input);
        let before = l.clone();
        assert_eq!(drop_short(&input, 0, &mut l), input);
        assert_eq!(l, before);
        // The job's default keeps the dot and the path of no length.
        let out = order(&input, p(0, 0), None, OrderOptions::DEFAULT);
        assert!(out.iter().any(|q| q.points == [p(5, 5)]));
        assert!(out.points().contains(&p(3, 3)));
    }

    // Greedy.

    #[test]
    fn greedy_visits_points_on_a_line_in_order() {
        let mut r = Mulberry32::new(2);
        let mut xs: Vec<i32> = (0..200).map(|i| i * 1_000 + 500).collect();
        // A Fisher–Yates shuffle.
        for i in (1..xs.len()).rev() {
            xs.swap(i, r.next_u32() as usize % (i + 1));
        }
        let mut input = Paths::new();
        for &x in &xs {
            input.push(0, &[p(x, 0)]);
        }
        let tour = greedy(&input, p(0, 0));
        let visited: Vec<i32> = tour.visits.iter().map(|v| input.path(v.path as usize).first().x).collect();
        assert_eq!(visited, (0..200).map(|i| i * 1_000 + 500).collect::<Vec<_>>());
        assert!(tour.visits.iter().all(|v| !v.reversed));
    }

    #[test]
    fn greedy_reverses_a_path_whose_far_end_is_nearer() {
        let input = paths(&[(0, &[(10_000, 0), (1_000, 0)]), (0, &[(20_000, 0), (30_000, 0)])]);
        let tour = greedy(&input, p(0, 0));
        assert_eq!(tour.visits, [Visit { path: 0, reversed: true }, Visit { path: 1, reversed: false }]);
        assert_eq!(tour.travel(&input, p(0, 0), None), 1_000.0 + 10_000.0);
        assert_eq!(lines(&tour.apply(&input))[0], (0, vec![(1_000, 0), (10_000, 0)]));
        // A one-point path, and a path whose ends are equally near, go
        // forwards.
        let input = paths(&[(0, &[(0, 5)]), (0, &[(3, 5), (-3, 5)])]);
        let tour = greedy(&input, p(0, 0));
        assert_eq!(tour.visits, [Visit { path: 0, reversed: false }, Visit { path: 1, reversed: false }]);
    }

    /// The greedy order by a scan of every end.
    fn greedy_by_scan(paths: &Paths, from: Point) -> Vec<Visit> {
        let mut left: Vec<bool> = vec![true; paths.len()];
        let mut at = from;
        let mut out = Vec::new();
        for _ in 0..paths.len() {
            let mut best: Option<(u64, u32)> = None;
            for (i, q) in paths.iter().enumerate() {
                for (e, end) in [q.first(), q.last()].into_iter().enumerate() {
                    let key = (at.dist2(end), 2 * i as u32 + e as u32);
                    if left[i] && best.is_none_or(|b| key < b) {
                        best = Some(key);
                    }
                }
            }
            let (_, id) = best.unwrap();
            let i = (id / 2) as usize;
            left[i] = false;
            out.push(Visit { path: i as u32, reversed: id % 2 == 1 });
            at = if id % 2 == 1 { paths.path(i).first() } else { paths.path(i).last() };
        }
        out
    }

    #[test]
    fn greedy_matches_a_scan_of_every_end() {
        let mut r = Mulberry32::new(8);
        for round in 0..30 {
            let n = 1 + (r.next_u32() % 150) as usize;
            let spread = [30, 3_000, 300_000][round % 3];
            let mut input = Paths::new();
            for _ in 0..n {
                let dot = r.next_u32().is_multiple_of(3);
                let mut q = || p((r.next_u32() % spread) as i32 / 10 * 10, (r.next_u32() % spread) as i32 / 10 * 10);
                if dot {
                    input.push(0, &[q()]);
                } else {
                    input.push(1, &[q(), q()]);
                }
            }
            let from = [p(0, 0), p(-MAX_COORD, MAX_COORD), p(spread as i32 / 2, 10)][round % 3];
            assert_eq!(greedy(&input, from).visits, greedy_by_scan(&input, from), "round {round}");
        }
        assert!(greedy(&Paths::new(), p(0, 0)).is_empty());
    }

    // 2-opt.

    fn two_opt(paths: &Paths, tour: Tour, from: Point, to: Option<Point>, k: u32) -> Tour {
        TwoOpt::new(paths, tour, from, to, k).finish()
    }

    #[test]
    fn two_opt_removes_a_crossing() {
        // Four dots at the corners of a square, visited so the path crosses
        // itself: (0,0) → (10,10) → (10,0) → (0,10), in mm.
        let input = paths(&[(0, &[(0, 0)]), (0, &[(10_000, 10_000)]), (0, &[(10_000, 0)]), (0, &[(0, 10_000)])]);
        let tour = Tour { visits: (0..4).map(|path| Visit { path, reversed: false }).collect() };
        let from = p(0, 0);
        let crossed = tour.travel(&input, from, None);
        let better = two_opt(&input, tour, from, None, 8);
        let order: Vec<u32> = better.visits.iter().map(|v| v.path).collect();
        assert_eq!(order, [0, 2, 1, 3]);
        assert_eq!(better.travel(&input, from, None), 30_000.0);
        assert!(crossed > 34_000.0);
    }

    #[test]
    fn two_opt_reverses_paths_with_their_direction() {
        // Two strokes drawn left to right, one above the other, entered at
        // the far end: the 2-opt draws the second backwards.
        let input = paths(&[(0, &[(0, 0), (10_000, 0)]), (0, &[(0, 1_000), (10_000, 1_000)])]);
        let tour = Tour { visits: vec![Visit { path: 0, reversed: false }, Visit { path: 1, reversed: false }] };
        let better = two_opt(&input, tour, p(0, 0), None, 8);
        assert_eq!(better.visits, [Visit { path: 0, reversed: false }, Visit { path: 1, reversed: true }]);
        // With the end fixed at the start, that is still the best order.
        assert_eq!(two_opt(&input, better.clone(), p(0, 0), Some(p(0, 0)), 8), better);
    }

    #[test]
    fn two_opt_never_increases_travel() {
        let mut r = Mulberry32::new(21);
        for round in 0..24 {
            let input = strokes(100 + round, 20 + (r.next_u32() % 200) as usize, 1);
            let from = p((r.next_u32() % 400_000) as i32, (r.next_u32() % 290_000) as i32);
            let to = if round % 2 == 0 { None } else { Some(p(0, 297_000)) };
            // From the input's own order and from the greedy order.
            let tours = [
                Tour { visits: (0..input.len() as u32).map(|path| Visit { path, reversed: path % 3 == 0 }).collect() },
                greedy(&input, from),
            ];
            for tour in tours {
                let before = tour.travel(&input, from, to);
                let k = [1, 3, 8, 64][round as usize % 4];
                let after = two_opt(&input, tour.clone(), from, to, k);
                let mut seen: Vec<u32> = after.visits.iter().map(|v| v.path).collect();
                seen.sort();
                assert_eq!(seen, (0..input.len() as u32).collect::<Vec<_>>());
                assert!(after.travel(&input, from, to) <= before, "round {round}");
            }
        }
    }

    #[test]
    fn no_neighbours_leaves_the_tour_as_it_is() {
        let input = strokes(3, 50, 1);
        let tour = Tour { visits: (0..50).rev().map(|path| Visit { path, reversed: false }).collect() };
        let job = TwoOpt::new(&input, tour.clone(), p(0, 0), None, 0);
        assert_eq!(job.progress(), Progress { done: 0, total: 0, finished: true, part: 2 });
        assert_eq!(job.finish(), tour);
        assert!(two_opt(&input, Tour::default(), p(0, 0), None, 8).is_empty());
    }

    #[test]
    fn greedy_and_two_opt_cut_travel() {
        // 3,000 random strokes of 0.5–3 mm on A3. The research measured
        // 94–99.5 % less pen-up travel for the greedy order than the strokes'
        // own, and 17–23 % less again for the 2-opt. Here: 97.3 % and 17.3 %
        // with 16 neighbours per end (8 give 13.7 %, 32 give 17.9 %).
        let input = strokes(2026, 3_000, 1);
        let from = Profile::a3().start;
        let own = travel(&input, from, None);
        let tour = greedy(&input, from);
        let near = tour.travel(&input, from, None);
        let job = TwoOpt::new(&input, tour, from, None, OrderOptions::DEFAULT.neighbours);
        let estimate = job.progress().total;
        let mut job2 = job.clone();
        let better = job.finish();
        let after = better.travel(&input, from, None);
        let cut = 1.0 - near / own;
        let more = 1.0 - after / near;
        assert!(cut >= 0.90, "greedy: {:.1} % less", cut * 100.0);
        assert!(more >= 0.15, "2-opt: {:.1} % less", more * 100.0);
        // The estimate of the work is right within a factor of two (the
        // work is 0.99 of it here). It is high, so the total never grows.
        assert_eq!(estimate, 3_000 + 7 * 3_000);
        let mut p = job2.step(0);
        while !p.finished {
            let next = job2.step(1_000);
            assert!(next.total <= p.total, "{p:?} → {next:?}");
            p = next;
        }
        let ratio = p.done as f64 / estimate as f64;
        assert!((0.5..2.0).contains(&ratio), "{} units, {estimate} estimated", p.done);
    }

    #[test]
    fn the_queue_is_estimated_from_the_count() {
        // POPS_PER_PATH a path up to 30,975 paths, then √n / 25 a path, up
        // to the pop bound.
        assert_eq!(pops_estimate(0), 0);
        assert_eq!(pops_estimate(1), 7);
        assert_eq!(pops_estimate(3_000), 21_000);
        assert_eq!(pops_estimate(30_975), 7 * 30_975);
        assert_eq!(pops_estimate(30_976), 30_976 * 176 / 25);
        assert_eq!(pops_estimate(200_000), 200_000 * 447 / 25);
        assert_eq!(pops_estimate(1_562_500), 1_562_500 * 1_250 / 25);
        assert_eq!(pops_estimate(2_000_000), pop_bound(2_000_000));
        // The job counts its input as kept until merging ends: merge,
        // greedy, the lists, the queue and join.
        let input = strokes(2026, 3_000, 1);
        let job = OrderJob::new(input.clone(), measured(&input), p(0, 0), None, OrderOptions::DEFAULT);
        assert_eq!(job.progress().total, 4 * 3_000 + 21_000);
        // From 31,000 paths on, both count √n / 25 a path.
        let mut dots = Paths::new();
        for i in 0..40_000 {
            dots.push(0, &[p(i % 400 * 1_000, i / 400 * 1_000)]);
        }
        let job = OrderJob::new(dots.clone(), measured(&dots), p(0, 0), None, OrderOptions::DEFAULT);
        assert_eq!(job.progress().total, 4 * 40_000 + 40_000 * 200 / 25);
        let tour = Tour { visits: (0..40_000).map(|path| Visit { path, reversed: false }).collect() };
        let job = TwoOpt::new(&dots, tour, p(0, 0), None, 16);
        assert_eq!(job.progress().total, 40_000 + 40_000 * 200 / 25);
    }

    #[test]
    fn a_pass_with_fewer_than_one_move_per_1000_paths_is_the_last() {
        // Below 1,000 paths a pass with any move is followed by another;
        // from 1,000 on, one move per 1,000 paths is needed.
        assert!(!another_pass(0, 1) && another_pass(1, 1) && another_pass(1, 999) && another_pass(1, 1_000));
        assert!(!another_pass(1, 1_001) && another_pass(2, 2_000) && !another_pass(2, 2_001));
        assert!(!another_pass(4_294_967, u32::MAX) && another_pass(4_294_968, u32::MAX));
        // 1,200 strokes: the second pass makes one move, so it is the last.
        let input = strokes(17, 1_200, 1);
        let from = Profile::a3().start;
        let mut job = TwoOpt::new(&input, greedy(&input, from), from, None, 16);
        while !job.is_finished() {
            job.unit();
        }
        assert_eq!((job.moves, job.pops, job.queue.len()), (1, 3_504, 0));
        assert!(job.pops < job.max_pops);
    }

    #[test]
    fn two_opt_honours_the_fixed_end() {
        // Two strokes, one above the other. Greedy from (0, 0) draws the
        // first forwards and the second backwards, ending at the left. With
        // the end fixed far to the right, drawing the second forwards too
        // saves 3.8 mm; with an open end the greedy order stays.
        let input = paths(&[(0, &[(10_000, 0), (20_000, 0)]), (0, &[(10_000, 5_000), (20_000, 5_000)])]);
        let from = p(0, 0);
        let tour = greedy(&input, from);
        assert_eq!(tour.visits, [Visit { path: 0, reversed: false }, Visit { path: 1, reversed: true }]);
        assert_eq!(two_opt(&input, tour.clone(), from, None, 8), tour);
        let to = Some(p(300_000, 0));
        let fixed = two_opt(&input, tour.clone(), from, to, 8);
        assert_eq!(fixed.visits, [Visit { path: 0, reversed: false }, Visit { path: 1, reversed: false }]);
        assert!(fixed.travel(&input, from, to) < tour.travel(&input, from, to) - 3_000.0);
        // Over random strokes, the fixed end is worth something.
        let (mut with, mut without) = (0.0, 0.0);
        for seed in 0..20 {
            let input = strokes(500 + seed, 300, 1);
            let to = Some(p(8_000, 8_000));
            let tour = greedy(&input, from);
            with += two_opt(&input, tour.clone(), from, to, 8).travel(&input, from, to);
            without += two_opt(&input, tour, from, None, 8).travel(&input, from, to);
        }
        assert!(with < without, "{with} with the end fixed, {without} with it open");
    }

    #[test]
    fn the_pop_bound_stops_the_two_opt() {
        // From the strokes' own order there is work for hundreds of pops; a
        // bound of 25 stops the queue after 25, with work left.
        let input = strokes(4, 200, 1);
        let from = p(0, 0);
        let tour = Tour { visits: (0..200).map(|path| Visit { path, reversed: false }).collect() };
        let free = TwoOpt::new(&input, tour.clone(), from, None, 8);
        assert_eq!((free.max_pops, free.max_span), (11_000, 50_000));
        let mut bounded = free.clone().with_bounds(MAX_SPAN as usize, 25);
        assert_eq!(bounded.step(u32::MAX).done, 200);
        assert_eq!(bounded.step(u32::MAX), Progress { done: 225, total: 225, finished: true, part: 2 });
        assert!(!bounded.queue.is_empty());
        let unbounded = run(&free, &[u32::MAX]);
        assert!(unbounded.progress().done > 200 + 25 * 10);
        // What it did is still a drawing order, and no worse.
        let (some, all) = (bounded.finish(), unbounded.finish());
        let mut seen: Vec<u32> = some.visits.iter().map(|v| v.path).collect();
        seen.sort();
        assert_eq!(seen, (0..200).collect::<Vec<_>>());
        let before = tour.travel(&input, from, None);
        assert!(some.travel(&input, from, None) < before);
        assert!(all.travel(&input, from, None) < some.travel(&input, from, None));
    }

    #[test]
    fn no_move_reverses_more_paths_than_the_span_bound() {
        let input = strokes(6, 150, 1);
        let from = p(0, 0);
        let tour = Tour { visits: (0..150).map(|path| Visit { path, reversed: path % 2 == 0 }).collect() };
        let order_of = |t: &Tour| t.visits.iter().map(|v| v.path).collect::<Vec<_>>();
        let bounded =
            |span| TwoOpt::new(&input, tour.clone(), from, None, 8).with_bounds(span, pop_bound(150)).finish();
        // A span of 0 allows no move; a span of 1 only turns single paths
        // round, so the paths stay in their order.
        assert_eq!(bounded(0), tour);
        let turned = bounded(1);
        assert_eq!(order_of(&turned), order_of(&tour));
        assert!(turned.travel(&input, from, None) < tour.travel(&input, from, None));
        // A wider span does better.
        let wide = bounded(MAX_SPAN as usize);
        assert!(wide.travel(&input, from, None) < turned.travel(&input, from, None));
        // A move of exactly the bound is made, found from an exit (the
        // second stroke turned round) or from an entry (the stroke turned
        // round before a dot).
        let one = |input: &Paths, from: Point, span: usize| {
            let tour = Tour { visits: vec![Visit { path: 0, reversed: false }, Visit { path: 1, reversed: false }] };
            TwoOpt::new(input, tour, from, None, 8).with_bounds(span, 100).finish().visits
        };
        let two = paths(&[(0, &[(0, 0), (10_000, 0)]), (0, &[(0, 1_000), (10_000, 1_000)])]);
        assert_eq!(one(&two, p(0, 0), 1), [Visit { path: 0, reversed: false }, Visit { path: 1, reversed: true }]);
        assert_eq!(one(&two, p(0, 0), 0), [Visit { path: 0, reversed: false }, Visit { path: 1, reversed: false }]);
        let dot = paths(&[(0, &[(0, 0), (10_000, 0)]), (0, &[(0, 1_000)])]);
        assert_eq!(
            one(&dot, p(10_000, -500), 1),
            [Visit { path: 0, reversed: true }, Visit { path: 1, reversed: false }]
        );
        assert_eq!(
            one(&dot, p(10_000, -500), 0),
            [Visit { path: 0, reversed: false }, Visit { path: 1, reversed: false }]
        );
    }

    #[test]
    fn the_queue_holds_each_path_at_most_once() {
        // Through every pass, a path is in the queue at most once, and
        // exactly when it is marked as queued.
        let input = strokes(12, 300, 1);
        let from = p(0, 0);
        let mut job = TwoOpt::new(&input, greedy(&input, from), from, None, 16);
        let mut fills = 0;
        while !job.step(1).finished {
            let mut seen = vec![false; 300];
            for &it in &job.queue {
                assert!(!seen[it as usize] && job.queued[it as usize]);
                seen[it as usize] = true;
            }
            assert_eq!(seen, job.queued);
            fills += usize::from(job.queue.len() == 300 && job.pops > 0);
        }
        assert!(fills >= 1, "no pass after the first");
    }

    #[test]
    fn a_small_order_through_two_refills() {
        // 12 strokes in the greedy order. Two passes follow the first, each
        // with the queue filled in the order as it stands. Filled in path
        // order, or in the order reversed, the 2-opt would end with 1,050.6
        // mm of travel; with no pass after the first, 1,069.6 mm. Here it
        // ends with 1,008.0 mm.
        let input = strokes(47, 12, 1);
        let from = p(0, 0);
        let mut job = TwoOpt::new(&input, greedy(&input, from), from, None, 16);
        let mut refills = 0;
        while !job.is_finished() {
            let moves = job.moves;
            job.unit();
            refills += usize::from(moves > 0 && job.moves == 0);
        }
        assert_eq!(refills, 2);
        let done = job.finish();
        let visits: Vec<(u32, bool)> = done.visits.iter().map(|v| (v.path, v.reversed)).collect();
        assert_eq!(
            visits,
            [
                (8, true),
                (4, false),
                (10, false),
                (11, false),
                (7, false),
                (5, true),
                (3, false),
                (9, false),
                (2, false),
                (6, false),
                (0, false),
                (1, false)
            ]
        );
        assert_eq!(libm::round(done.travel(&input, from, None) / 100.0), 10_080.0);
    }

    #[test]
    fn the_two_opt_leaves_no_move_it_can_find() {
        // On small orders, with lists that hold every other end: when the
        // 2-opt stops, no move gains more than 1 µm whose new edge is shorter
        // than the edge it replaces at a path's end. Without the passes over
        // every path, 25 of these 400 orders kept one.
        let mut r = Mulberry32::new(2027);
        for round in 0..400 {
            let n = 2 + (r.next_u32() % 12) as usize;
            let mut input = Paths::new();
            for _ in 0..n {
                let dot = r.next_u32().is_multiple_of(4);
                let mut q = || p((r.next_u32() % 60) as i32 * 500, (r.next_u32() % 60) as i32 * 500);
                if dot {
                    input.push(0, &[q()]);
                } else {
                    input.push(0, &[q(), q()]);
                }
            }
            let from = p((r.next_u32() % 30_000) as i32, (r.next_u32() % 30_000) as i32);
            let to = if round % 2 == 0 { None } else { Some(p((r.next_u32() % 30_000) as i32, 0)) };
            let start = if round % 3 == 0 {
                greedy(&input, from)
            } else {
                Tour { visits: (0..n as u32).map(|path| Visit { path, reversed: path % 2 == 1 }).collect() }
            };
            let done = two_opt(&input, start, from, to, 32);
            let len = done.travel(&input, from, to);
            let entry = |v: Visit| {
                let q = input.path(v.path as usize);
                if v.reversed { q.last() } else { q.first() }
            };
            let exit = |v: Visit| {
                let q = input.path(v.path as usize);
                if v.reversed { q.first() } else { q.last() }
            };
            // Positions 1 to n are visits 0 to n − 1.
            for a in 0..n {
                for b in a + 1..=n {
                    let mut moved = done.clone();
                    moved.visits[a..b].reverse();
                    for v in &mut moved.visits[a..b] {
                        v.reversed = !v.reversed;
                    }
                    if len - moved.travel(&input, from, to) <= MIN_GAIN + 1e-6 {
                        continue;
                    }
                    let ea = if a == 0 { from } else { exit(done.visits[a - 1]) };
                    let sa = entry(done.visits[a]);
                    let eb = exit(done.visits[b - 1]);
                    let sb = if b == n { to } else { Some(entry(done.visits[b])) };
                    let (old_a, old_b) = (ea.dist(sa), sb.map_or(0.0, |s| eb.dist(s)));
                    // From a path's exit, the new edge E_a–E_b; from its
                    // entry, S_a+1–S_b+1.
                    let by_exit = a >= 1 && (ea.dist(eb) < old_a || ea.dist(eb) < old_b);
                    let by_entry = b < n && sb.is_some_and(|s| sa.dist(s) < old_a || sa.dist(s) < old_b);
                    assert!(!by_exit && !by_entry, "round {round}: reversing {a}..{b} still gains");
                }
            }
            // So running it again changes nothing.
            assert_eq!(two_opt(&input, done.clone(), from, to, 32), done, "round {round}");
        }
    }

    /// Runs a job in steps of the given sizes, in turn, checking progress.
    fn run<J: Job + Clone>(job: &J, sizes: &[u32]) -> J {
        let mut job = job.clone();
        let mut last = job.step(0);
        let mut i = 0;
        while !last.finished {
            let n = sizes[i % sizes.len()];
            i += 1;
            let p = job.step(n);
            assert!(p.done > last.done && p.done - last.done <= n, "step {n}: {last:?} → {p:?}");
            assert!(p.total >= p.done);
            last = p;
        }
        assert_eq!(last.done, last.total);
        assert_eq!(job.step(5), last);
        job
    }

    #[test]
    fn two_opt_does_not_depend_on_the_step_size() {
        let input = strokes(77, 400, 1);
        let from = p(0, 297_000);
        let tour = greedy(&input, from);
        let job = TwoOpt::new(&input, tour, from, Some(from), 8);
        let once = job.clone().finish();
        for sizes in [&[1][..], &[7], &[1_000], &[u32::MAX], &[1, 7, 1_000, 3, u32::MAX, 2]] {
            assert_eq!(run(&job, sizes).finish(), once, "steps {sizes:?}");
        }
        // A step ends where the queue's part begins.
        let mut job = job;
        assert_eq!(job.step(0).part, 0);
        let p = job.step(u32::MAX);
        assert_eq!((p.done, p.part), (400, 1));
    }

    // Join and travel.

    #[test]
    fn short_gaps_between_paths_of_one_pen_are_joined() {
        let input = paths(&[
            (0, &[(0, 0), (1_000, 0)]),
            (0, &[(1_000, 0), (2_000, 0)]),   // gap 0: no point added
            (0, &[(2_200, 0), (3_000, 0)]),   // gap 200: a link
            (0, &[(3_301, 0), (4_000, 0)]),   // gap 301: apart
            (1, &[(4_000, 0), (5_000, 0)]),   // another pen
            (1, &[(5_000, 300), (6_000, 0)]), // gap 300: a link
        ]);
        let before = measured(&input);
        let mut l = before.clone();
        let out = join(&input, 300, &mut l);
        assert_eq!(
            lines(&out),
            [
                (0, vec![(0, 0), (1_000, 0), (2_000, 0), (2_200, 0), (3_000, 0)]),
                (0, vec![(3_301, 0), (4_000, 0)]),
                (1, vec![(4_000, 0), (5_000, 0), (5_000, 300), (6_000, 0)]),
            ]
        );
        assert_eq!(l, measured(&out));
        assert_eq!(travel(&out, p(0, 0), None), 301.0);
        assert_eq!(travel(&input, p(0, 0), Some(p(0, 0))), 200.0 + 301.0 + 300.0 + 6_000.0);
    }

    #[test]
    fn a_dot_is_never_joined_across_a_gap() {
        let joined = |input: &Paths| {
            let mut l = measured(input);
            let out = join(input, 300, &mut l);
            assert_eq!(l, measured(&out));
            lines(&out)
        };
        // 0.2 mm after a line, or before one, or 0.3 mm from another dot:
        // apart. So is a path of one point repeated.
        for list in [
            &[(0, &[(0, 0), (1_000, 0)][..]), (0, &[(1_200, 0)])][..],
            &[(0, &[(1_200, 0)]), (0, &[(1_400, 0), (3_000, 0)])],
            &[(0, &[(0, 0)]), (0, &[(300, 0)])],
            &[(0, &[(0, 0), (1_000, 0)]), (0, &[(1_200, 0), (1_200, 0)])],
        ] {
            let input = paths(list);
            assert_eq!(joined(&input), lines(&input));
        }
        // At a line's last point, or at the next one's first, the dot
        // disappears into the line.
        let input = paths(&[(0, &[(0, 0), (1_000, 0)]), (0, &[(1_000, 0)]), (0, &[(1_200, 0), (2_000, 0)])]);
        assert_eq!(joined(&input), [(0, vec![(0, 0), (1_000, 0), (1_200, 0), (2_000, 0)])]);
        let input = paths(&[(0, &[(500, 0)]), (0, &[(500, 0)]), (0, &[(500, 0), (2_000, 0)])]);
        assert_eq!(joined(&input), [(0, vec![(500, 0), (2_000, 0)])]);
        // Two dots at one point are still a dot: the line 0.2 mm on stays
        // apart.
        let input = paths(&[(0, &[(500, 0)]), (0, &[(500, 0)]), (0, &[(700, 0), (2_000, 0)])]);
        assert_eq!(joined(&input), [(0, vec![(500, 0)]), (0, vec![(700, 0), (2_000, 0)])]);
        // A dot that joined a line has length: the line 0.2 mm on joins.
        let input = paths(&[(0, &[(500, 0)]), (0, &[(500, 0), (2_000, 0)]), (0, &[(2_200, 0), (3_000, 0)])]);
        assert_eq!(joined(&input), [(0, vec![(500, 0), (2_000, 0), (2_200, 0), (3_000, 0)])]);
        // After a line, a new run of a dot is a dot again.
        let input = paths(&[(0, &[(0, 0), (100, 0)]), (1, &[(500, 0)]), (1, &[(700, 0), (2_000, 0)])]);
        assert_eq!(joined(&input), lines(&input));
    }

    #[test]
    fn a_join_that_does_not_fit_the_ledger_stays_apart() {
        // A 200 µm link costs 4,661 units of pen 0.
        let input = paths(&[(0, &[(100, 100), (1_000, 100)]), (0, &[(1_200, 100), (2_000, 100)])]);
        let mut l = measured(&input);
        fill_to(&mut l, 4_600);
        let before = l.clone();
        assert_eq!(join(&input, 300, &mut l), input);
        assert_eq!(l, before);
        let mut l = measured(&input);
        fill_to(&mut l, 4_661);
        assert_eq!(join(&input, 300, &mut l).len(), 1);
    }

    // The whole stage.

    fn order(input: &Paths, from: Point, to: Option<Point>, options: OrderOptions) -> Paths {
        OrderJob::new(input.clone(), measured(input), from, to, options).finish()
    }

    /// Strokes with touching and near ends, two pens, dots, capped.
    fn picture(seed: u32, n: usize) -> Paths {
        let mut r = Mulberry32::new(seed);
        let raw = strokes(seed, n, 2);
        let mut out = Paths::new();
        let mut last: Option<(Pen, Point)> = None;
        for q in raw.iter() {
            // Every fourth stroke continues the one before: touching, 30 µm
            // off (to merge) or 200 µm off (to join).
            if let Some((pen, at)) = last
                && r.next_u32().is_multiple_of(4)
            {
                let off = [0, 30, 200][(r.next_u32() % 3) as usize];
                let start = p(at.x + off, at.y);
                let mut pts = vec![start];
                pts.extend(q.points.iter().map(|s| p(s.x - q.first().x + start.x, s.y - q.first().y + start.y)));
                pts.dedup();
                out.push(pen, &pts);
            } else {
                out.push(q.pen, q.points);
            }
            let l = out.path(out.len() - 1);
            last = Some((l.pen, l.last()));
        }
        out
    }

    #[test]
    fn the_order_job_keeps_every_segment_it_does_not_drop() {
        let input = picture(31, 1_200);
        let options = OrderOptions { min_length_um: 500, ..OrderOptions::DEFAULT };
        let from = Profile::a3().start;
        let mut l = measured(&input);
        assert_eq!(l.cells_over(), 0);
        let kept = drop_short(&merge(&input, options.merge_um, &mut l), options.min_length_um, &mut l);
        let out = order(&input, from, Some(from), options);
        // Every kept segment is drawn; what's added is joins, each short.
        let joins = extra(&kept, &out);
        assert!(!joins.is_empty());
        for (_, a, b) in joins {
            assert!(a.dist2(b) <= 300 * 300 && a != b, "a link of {} µm", a.dist(b));
        }
        // Pens in ascending order, and the ink under the cap.
        let pens: Vec<Pen> = out.iter().map(|q| q.pen).collect();
        assert!(pens.windows(2).all(|w| w[0] <= w[1]));
        assert!(pens.contains(&0) && pens.contains(&1));
        assert_eq!(measured(&out).cells_over(), 0);
        assert!(measured(&out).max_fill() <= FULL);
        // Far less travel than the input's order.
        assert!(travel(&out, from, Some(from)) < 0.1 * travel(&input, from, Some(from)));
        assert!(out.len() < kept.len());
    }

    #[test]
    fn every_input_segment_survives_unless_its_path_was_dropped() {
        // With nothing dropped, every input segment is in the output.
        let input = picture(32, 600);
        let options = OrderOptions { min_length_um: 0, ..OrderOptions::DEFAULT };
        let out = order(&input, p(0, 0), None, options);
        for (_, a, b) in extra(&input, &out) {
            assert!(a.dist2(b) <= 300 * 300 && a != b);
        }
        // Every input point is drawn.
        let drawn: std::collections::BTreeSet<Point> = out.points().iter().copied().collect();
        assert!(input.points().iter().all(|q| drawn.contains(q)));
    }

    #[test]
    fn links_never_overfill_a_cell() {
        // Ten 2.5 mm strokes in the first cell, 20 µm apart and offset in
        // turn by 40 µm, so each end is 40–45 µm from two others: links of
        // 933–1,049 units each. The cell is filled until one fits, not two.
        let mut input = Paths::new();
        for i in 0..10 {
            let (x, y) = (1_000 + (i % 2) * 40, 1_000 + i * 20);
            input.push(0, &[p(x, y), p(x + 2_500, y)]);
        }
        let mut l = measured(&input);
        let before = l.fills()[0];
        fill_to(&mut l, 1_100);
        let filler = l.fills()[0] - before;
        let out = OrderJob::new(input.clone(), l, p(0, 0), None, OrderOptions::DEFAULT).finish();
        assert_eq!(out.len(), 9, "one link fits");
        let drawn = measured(&out).fills()[0];
        assert!(drawn + filler <= FULL && drawn + filler > FULL - 1_100);
        // With room, the strokes become one zigzag.
        let out = OrderJob::new(input.clone(), measured(&input), p(0, 0), None, OrderOptions::DEFAULT).finish();
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn the_order_job_does_not_depend_on_the_step_size() {
        let input = picture(41, 500);
        let from = p(0, 297_000);
        let job = OrderJob::new(input.clone(), measured(&input), from, Some(from), OrderOptions::DEFAULT);
        let once = job.clone().finish();
        for sizes in [&[1][..], &[7], &[1_000], &[u32::MAX], &[1, 7, 1_000, 3, u32::MAX, 2]] {
            assert_eq!(run(&job, sizes).finish(), once, "steps {sizes:?}");
        }
        // The parts in order, each pen's coming round again.
        let mut job = job;
        let mut parts = vec![job.step(0).part];
        while !job.progress().finished {
            let p = job.step(u32::MAX);
            parts.push(p.part);
        }
        assert_eq!(parts, [0, 1, 2, 3, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn options_turn_steps_off() {
        let input = picture(51, 300);
        let from = p(0, 0);
        let none = OrderOptions { merge_um: 0, min_length_um: 0, join_um: 0, neighbours: 0 };
        let out = order(&input, from, None, none);
        // Only exact touches merge or join; nothing is dropped; the order is
        // greedy's, per pen.
        assert_eq!(segments(&out), segments(&input));
        let greedy_only = order(&input, from, None, OrderOptions { neighbours: 0, ..OrderOptions::DEFAULT });
        let full = order(&input, from, None, OrderOptions::DEFAULT);
        assert!(travel(&full, from, None) < travel(&greedy_only, from, None));
        assert!(order(&Paths::new(), from, None, OrderOptions::DEFAULT).is_empty());
    }

    /// A stroke of `len` µm from (x, y) at `angle`, in `steps` segments.
    fn stroke(out: &mut Paths, pen: Pen, x: f64, y: f64, angle: f64, len: f64, steps: usize) {
        let mut pts = vec![Point::from_mm(x / 1e3, y / 1e3)];
        for s in 1..=steps {
            let t = len * s as f64 / steps as f64;
            pts.push(Point::from_mm((x + t * libm::cos(angle)) / 1e3, (y + t * libm::sin(angle)) / 1e3));
        }
        out.push(pen, &pts);
    }

    /// Only the paths of one pen.
    fn of_pen(paths: &Paths, pen: Pen) -> Paths {
        let mut out = Paths::new();
        for q in paths.iter().filter(|q| q.pen == pen) {
            out.push(q.pen, q.points);
        }
        out
    }

    #[test]
    fn pens_are_ordered_one_after_the_other() {
        // With room in the ledger for every link, the job on several pens is
        // the job on each pen alone, one after the other: each from where
        // the one before ended, only the last one ending at `to`.
        let mut r = Mulberry32::new(5);
        let mut differ = 0;
        for round in 0..40 {
            let n = 30 + (r.next_u32() % 200) as usize;
            let mut input = Paths::new();
            for _ in 0..n {
                let x = 8_000.0 + r.next_f64() * 400_000.0;
                let y = 8_000.0 + r.next_f64() * 280_000.0;
                let pen = (r.next_u32() % 3) as Pen;
                stroke(
                    &mut input,
                    pen,
                    x,
                    y,
                    r.next_f64() * core::f64::consts::TAU,
                    600.0 + r.next_f64() * 20_000.0,
                    2,
                );
            }
            let from = p(0, 297_000);
            let to = if round % 2 == 0 { Some(p(420_000, 0)) } else { None };
            let roomy = |paths: &Paths| Ledger::measure(Profile::a3().grid(), &[u32::MAX; 3], paths);
            let whole = OrderJob::new(input.clone(), roomy(&input), from, to, OrderOptions::DEFAULT).finish();
            let mut apart = Paths::new();
            let mut at = from;
            for pen in 0..3 {
                let part = of_pen(&input, pen);
                let end = if pen == 2 { to } else { None };
                let out = OrderJob::new(part.clone(), roomy(&part), at, end, OrderOptions::DEFAULT).finish();
                if let Some(last) = out.iter().last() {
                    at = last.last();
                }
                // Whether this pen's order would differ from the job's own
                // start, or with the end fixed: else the test proves little.
                let other = OrderJob::new(part.clone(), roomy(&part), from, to, OrderOptions::DEFAULT).finish();
                differ += usize::from(other != out);
                apart.extend(&out);
            }
            assert_eq!(whole, apart, "round {round}");
        }
        assert!(differ > 40, "the start and end points make no difference: {differ}");
    }

    #[test]
    fn dots_stay_dots() {
        let ordered = |input: &Paths| {
            let (out, ledger) = OrderJob::new(input.clone(), measured(input), p(0, 0), None, OrderOptions::DEFAULT)
                .finish_with_ledger();
            assert_eq!(ledger, measured(&out));
            out
        };
        // Two dots 0.3 mm apart stay two dots.
        let two = paths(&[(0, &[(10_000, 10_000)]), (0, &[(10_300, 10_000)])]);
        assert_eq!(ordered(&two), two);
        // A row of 40 dots at 0.25 mm pitch stays 40 dots.
        let mut row = Paths::new();
        for i in 0..40 {
            row.push(0, &[p(10_000 + i * 250, 20_000)]);
        }
        let out = ordered(&row);
        assert_eq!((out.len(), out.length()), (40, 0.0));
        assert_eq!(out, row);
        // A dot exactly on a line's end merges into it.
        let on = paths(&[(0, &[(30_000, 0), (40_000, 0)]), (0, &[(40_000, 0)])]);
        assert_eq!(lines(&ordered(&on)), [(0, vec![(30_000, 0), (40_000, 0)])]);
        // A dot 30 µm from a line's end stays a dot.
        let near = paths(&[(0, &[(30_000, 0), (40_000, 0)]), (0, &[(40_030, 0)])]);
        assert_eq!(lines(&ordered(&near)), [(0, vec![(30_000, 0), (40_000, 0)]), (0, vec![(40_030, 0)])]);
        // Random dots on A3: all still dots, and no line drawn.
        let mut r = Mulberry32::new(3);
        let mut dots = Paths::new();
        for _ in 0..2_000 {
            dots.push(0, &[p(8_000 + (r.next_u32() % 404_000) as i32, 8_000 + (r.next_u32() % 281_000) as i32)]);
        }
        let out = ordered(&dots);
        assert_eq!((out.len(), out.length()), (2_000, 0.0));
    }

    #[test]
    fn the_job_drops_short_paths_when_asked() {
        let mut input = strokes(9, 400, 1);
        let mut r = Mulberry32::new(10);
        for _ in 0..50 {
            let (x, y) = (10_000 + (r.next_u32() % 400_000) as i32, 10_000 + (r.next_u32() % 270_000) as i32);
            input.push(0, &[p(x, y)]);
            input.push(0, &[p(x + 2_000, y), p(x + 2_100, y + 100)]);
        }
        let options = OrderOptions { min_length_um: 500, ..OrderOptions::DEFAULT };
        let out = order(&input, p(0, 0), None, options);
        assert!(out.iter().all(|q| q.length() >= 500.0));
        // By default they are kept.
        let kept = order(&input, p(0, 0), None, OrderOptions::DEFAULT);
        assert!(kept.iter().any(|q| q.length() < 500.0));
        assert!(kept.iter().any(|q| q.points.len() == 1));
    }

    #[test]
    fn the_ledger_after_the_job_is_the_measured_ink_of_its_output() {
        // Touching and near ends (merged), short strokes and dots (dropped)
        // and gaps of 0.2 mm (joined), on two pens.
        let mut input = picture(61, 800);
        let mut r = Mulberry32::new(62);
        for _ in 0..40 {
            let (x, y) = (10_000 + (r.next_u32() % 400_000) as i32, 10_000 + (r.next_u32() % 270_000) as i32);
            input.push((r.next_u32() % 2) as Pen, &[p(x, y), p(x + 200, y + 100)]);
        }
        let options = OrderOptions { min_length_um: 500, ..OrderOptions::DEFAULT };
        let from = Profile::a3().start;
        // Each step has work to do.
        let mut l = measured(&input);
        let merged = merge(&input, options.merge_um, &mut l);
        let kept = drop_short(&merged, options.min_length_um, &mut l);
        assert!(merged.len() < input.len() && kept.len() < merged.len());
        let job = OrderJob::new(input.clone(), measured(&input), from, Some(from), options);
        let (out, ledger) = job.clone().finish_with_ledger();
        assert!(!extra(&kept, &out).is_empty(), "nothing joined");
        assert_eq!(ledger, measured(&out));
        assert_eq!(run(&job, &[1, 7, 1_000]).finish_with_ledger(), (out.clone(), ledger));
        // A ledger that holds more keeps it.
        let other = (p(1_000, 1_000), p(3_000, 1_000));
        let mut start = measured(&input);
        start.add(1, other.0, other.1);
        let (out, ledger) = OrderJob::new(input.clone(), start, from, Some(from), options).finish_with_ledger();
        let mut want = measured(&out);
        want.add(1, other.0, other.1);
        assert_eq!(ledger, want);
    }

    #[test]
    fn the_first_total_is_the_new_job_s() {
        // What a new job reports before its first step, from the count alone,
        // at any options.
        let options = [
            OrderOptions::DEFAULT,
            OrderOptions { neighbours: 0, ..OrderOptions::DEFAULT },
            OrderOptions { neighbours: 1, min_length_um: 500, ..OrderOptions::DEFAULT },
        ];
        for n in [0, 1, 2, 3, 50, 2_000] {
            let input = strokes(n as u32 + 11, n, 2);
            for o in options {
                let job = OrderJob::new(input.clone(), measured(&input), p(0, 0), None, o);
                if !job.progress().finished {
                    assert_eq!(job.progress().total, OrderJob::first_total(n as u32, o), "{n} paths, {o:?}");
                }
            }
        }
        assert_eq!(OrderJob::first_total(u32::MAX, OrderOptions::DEFAULT), u32::MAX);
    }

    #[test]
    fn start_and_end_points_out_of_range_are_held() {
        let input = paths(&[(0, &[(0, 0), (1_000, 0)])]);
        let far = p(i32::MIN, i32::MAX);
        let out = order(&input, far, Some(far), OrderOptions::DEFAULT);
        assert_eq!(out, input);
        assert!(travel(&out, far, Some(far)).is_finite());
    }
}

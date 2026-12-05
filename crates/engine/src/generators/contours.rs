//! Contour lines: a field's values on a grid, marching squares at each
//! level, and the cells' segments stitched into polylines. Chladni figures
//! use it, and the cylinder and the vortex street will.
//!
//! An exact port of the generator prototype's `contours(f, levels, step,
//! box)` (retraject, `prototypes/generators/gen.js`), so that from the same
//! field it gives the prototype's polylines in the prototype's order, point
//! for point. Every float expression keeps JavaScript's order of evaluation
//! (left to right, no fused operations), so where the field's own maths
//! agrees with V8's, the bits do too:
//!
//! - **The grid.** `nx = max(2, round((x1 − x0) / step))` with
//!   JavaScript's `Math.round` ([`js_round`]), likewise `ny`;
//!   `dx = (x1 − x0) / nx`; the value at `(i, j)` is
//!   `f(x0 + i·dx, y0 + j·dy)`, for `i` in `0..=nx` and `j` in `0..=ny`.
//! - **Marching squares**, level by level in the given order, cell by cell
//!   in grid order (rows `j` outer, columns `i` inner). A corner counts as
//!   above the level when its value is greater (`v > L`). A cell with a
//!   corner that isn't finite is skipped. The two saddles (cases 5 and 10)
//!   are split by the mean of the four corners, `(a + b + c + d) / 4`. A
//!   segment joins two of the cell's edges, numbered as the prototype
//!   numbers them: the horizontal edge from `(i, j)` is `j·nx + i`, the
//!   vertical one `nx·(ny + 1) + j·(nx + 1) + i`.
//! - **Stitching**, per level: from each segment not yet used, in the order
//!   they were made, walk forward from its second edge, then backward from
//!   its first, each time taking the first unused segment of the edge's
//!   list (the segments that touch the edge, in the order they were made).
//!   The polyline is the backward walk reversed, then the forward walk. A
//!   closed contour comes back to its first edge, so its first point is its
//!   last.
//! - **Points.** An edge from `(ia, ja)` to `(ib, jb)` with values `va` and
//!   `vb` crosses level `L` at `t = (L − va) / (vb − va)`, the point
//!   `(x0 + (ia + t·(ib − ia))·dx, y0 + (ja + t·(jb − ja))·dy)`.
//!
//! The prototype keeps each edge's segments in a `Map` of lists. A crossed
//! edge belongs to at most two cells and each cell puts it in at most one
//! segment (a saddle's two segments use all four edges), so here each edge
//! has two slots, filled in the order the segments are made: the same
//! lists, without a hash map. (A walk always reaches an edge through one of
//! its segments, already used, so "the first unused" is the other one, and
//! the lists' order never decides anything; the slots keep it anyway.)
//!
//! The work is resumable ([`Tracer`], [`ContourJob`]): part 0 computes the
//! values, a unit a row of the grid (`nx + 1` values); part 1 traces, a
//! unit a row of cells at one level (`nx` cells), and the unit that ends a
//! level also stitches it. On the kit's A3 picture at Chladni's 1.5 mm
//! step a row is 270 values or 269 cells.

use alloc::vec::Vec;

use crate::geom::{Point, Rect, UM_PER_MM};
use crate::job::{Job, Progress};
use crate::paths::{Paths, Pen};

/// A scalar field over the drawing, in millimetres, y downward.
pub trait Field {
    fn value(&self, x: f64, y: f64) -> f64;
}

/// A rectangle in millimetres: the prototype's `box`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxMm {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl BoxMm {
    /// A rectangle in micrometres as millimetres, each corner divided by
    /// 1,000 (correctly rounded, so the same on every target).
    pub fn of(r: Rect) -> BoxMm {
        let mm = |v: i32| v as f64 / UM_PER_MM as f64;
        BoxMm { x0: mm(r.x0), y0: mm(r.y0), x1: mm(r.x1), y1: mm(r.y1) }
    }
}

/// JavaScript's `Math.round`: the nearest integer, halves upward. That is
/// `floor(v + 0.5)` but where `v + 0.5` rounds up to the next integer
/// (0.49999999999999994, and odd integers from 2⁵² on). `v − floor(v)` is
/// exact.
pub fn js_round(v: f64) -> f64 {
    let r = libm::floor(v);
    if v - r >= 0.5 { r + 1.0 } else { r }
}

/// The most cells a grid has on a side: 2,048. A tracer keeps about 24
/// bytes a cell (a value, and two segment slots for each of its two
/// edges), so 100 MB at most. Chladni's grids have 800 at the most.
pub const MAX_CELLS: u32 = 2_048;

/// The grid a box is sampled on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub x0: f64,
    pub y0: f64,
    /// Cells across and down: the grid has `nx + 1` by `ny + 1` values.
    pub nx: u32,
    pub ny: u32,
    pub dx: f64,
    pub dy: f64,
}

impl Grid {
    /// The prototype's grid over `b` at about `step` mm: `None` when a side
    /// would have more than [`MAX_CELLS`] cells, or its count isn't a
    /// number (a box or step that isn't finite).
    pub fn new(b: BoxMm, step: f64) -> Option<Grid> {
        let cells = |w: f64| -> Option<u32> {
            // Math.max(2, r), and NaN refused.
            match js_round(w / step) {
                r if r.is_nan() || r > MAX_CELLS as f64 => None,
                r if r < 2.0 => Some(2),
                r => Some(r as u32),
            }
        };
        let (nx, ny) = (cells(b.x1 - b.x0)?, cells(b.y1 - b.y0)?);
        let (dx, dy) = ((b.x1 - b.x0) / nx as f64, (b.y1 - b.y0) / ny as f64);
        Some(Grid { x0: b.x0, y0: b.y0, nx, ny, dx, dy })
    }

    /// A tracer's units over this grid at `levels` levels: a row of
    /// values each, then a row of cells at each level.
    pub fn units(&self, levels: usize) -> u32 {
        (self.ny + 1).saturating_add((levels.min(u32::MAX as usize) as u32).saturating_mul(self.ny))
    }

    /// Values in a row: `nx + 1`.
    fn row(&self) -> usize {
        self.nx as usize + 1
    }

    /// The first vertical edge's number: the horizontal ones come first.
    fn vertical(&self) -> u32 {
        self.nx * (self.ny + 1)
    }
}

/// No segment, in an edge's slot.
const NONE: u32 = u32::MAX;

/// The contour lines of a field, worked out in steps: the values, then
/// level by level. [`Tracer::step`] hands each polyline, in millimetres, to
/// its `emit`, in the prototype's order.
#[derive(Clone, Debug)]
pub struct Tracer<F> {
    field: F,
    grid: Grid,
    levels: Vec<f64>,
    /// Row by row; complete once it holds `(nx + 1)·(ny + 1)`.
    values: Vec<f64>,
    /// The level being traced, and its next row of cells.
    level: usize,
    row: u32,
    /// The level's segments so far: the two edges each joins.
    seg_a: Vec<u32>,
    seg_b: Vec<u32>,
    /// Per edge, the first two segments that touch it, in the order they
    /// were made; [`NONE`] where there are fewer.
    slots: Vec<[u32; 2]>,
    used: Vec<bool>,
    /// Scratch: a polyline's edges forward and backward, and its points.
    fwd: Vec<u32>,
    back: Vec<u32>,
    points: Vec<(f64, f64)>,
}

/// The tracer's parts, as [`Tracer::progress`] numbers them.
pub const PART_VALUES: u32 = 0;
pub const PART_TRACE: u32 = 1;
pub const PART_DONE: u32 = 2;

impl<F: Field> Tracer<F> {
    pub fn new(field: F, grid: Grid, levels: Vec<f64>) -> Self {
        let (row, rows) = (grid.row(), grid.ny as usize + 1);
        let edges = grid.vertical() as usize + rows * row - row;
        Tracer {
            field,
            grid,
            levels,
            values: Vec::with_capacity(row * rows),
            level: 0,
            row: 0,
            seg_a: Vec::new(),
            seg_b: Vec::new(),
            slots: alloc::vec![[NONE; 2]; edges],
            used: Vec::new(),
            fwd: Vec::new(),
            back: Vec::new(),
            points: Vec::new(),
        }
    }

    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    fn values_done(&self) -> bool {
        self.values.len() == self.grid.row() * (self.grid.ny as usize + 1)
    }

    pub fn is_done(&self) -> bool {
        self.values_done() && self.level == self.levels.len()
    }

    /// Units: a row of values each, then a row of cells at each level.
    pub fn total(&self) -> u32 {
        self.grid.units(self.levels.len())
    }

    pub fn done(&self) -> u32 {
        let rows = (self.values.len() / self.grid.row()) as u32;
        self.grid.units(self.level) - self.grid.ny - 1 + rows + self.row
    }

    pub fn part(&self) -> u32 {
        if !self.values_done() {
            PART_VALUES
        } else if self.level < self.levels.len() {
            PART_TRACE
        } else {
            PART_DONE
        }
    }

    pub fn progress(&self) -> Progress {
        Progress { done: self.done(), total: self.total(), finished: self.is_done(), part: self.part() }
    }

    /// Runs at most `n` units, handing each finished polyline to `emit`;
    /// ends early where a part begins.
    pub fn step(&mut self, n: u32, emit: &mut impl FnMut(&[(f64, f64)])) -> Progress {
        let part = self.part();
        for _ in 0..n {
            if self.part() != part || self.is_done() {
                break;
            }
            if self.values_done() {
                self.trace_row(emit);
            } else {
                self.value_row();
            }
        }
        self.progress()
    }

    /// The next row of values.
    fn value_row(&mut self) {
        let g = self.grid;
        let j = (self.values.len() / g.row()) as f64;
        for i in 0..=g.nx {
            let v = self.field.value(g.x0 + i as f64 * g.dx, g.y0 + j * g.dy);
            self.values.push(v);
        }
    }

    /// Marching squares over the level's next row of cells; the level's
    /// last row also stitches it.
    fn trace_row(&mut self, emit: &mut impl FnMut(&[(f64, f64)])) {
        let g = self.grid;
        let level = self.levels[self.level];
        let (nx, row, vertical) = (g.nx as usize, g.row(), g.vertical() as usize);
        let j = self.row as usize;
        let v = &self.values;
        for i in 0..nx {
            let (a, b) = (v[j * row + i], v[j * row + i + 1]);
            let (c, d) = (v[(j + 1) * row + i + 1], v[(j + 1) * row + i]);
            if !(a.is_finite() && b.is_finite() && c.is_finite() && d.is_finite()) {
                continue;
            }
            let case =
                (a > level) as u8 | ((b > level) as u8) << 1 | ((c > level) as u8) << 2 | ((d > level) as u8) << 3;
            if case == 0 || case == 15 {
                continue;
            }
            let bottom = (j * nx + i) as u32;
            let top = ((j + 1) * nx + i) as u32;
            let left = (vertical + j * row + i) as u32;
            let right = left + 1;
            let pairs: [(u32, u32); 2] = match case {
                1 | 14 => [(left, bottom), (NONE, NONE)],
                2 | 13 => [(bottom, right), (NONE, NONE)],
                3 | 12 => [(left, right), (NONE, NONE)],
                4 | 11 => [(right, top), (NONE, NONE)],
                6 | 9 => [(bottom, top), (NONE, NONE)],
                7 | 8 => [(left, top), (NONE, NONE)],
                5 if (a + b + c + d) / 4.0 > level => [(bottom, right), (left, top)],
                5 => [(left, bottom), (right, top)],
                10 if (a + b + c + d) / 4.0 > level => [(left, bottom), (right, top)],
                10 => [(bottom, right), (left, top)],
                _ => unreachable!(),
            };
            for (e1, e2) in pairs {
                if e1 != NONE {
                    self.seg_a.push(e1);
                    self.seg_b.push(e2);
                }
            }
        }
        self.row += 1;
        if self.row == g.ny {
            self.stitch(level, emit);
            self.level += 1;
            self.row = 0;
        }
    }

    /// The edge's segment that is first in its list and not yet used.
    fn next_from(&self, edge: u32) -> u32 {
        for s in self.slots[edge as usize] {
            if s != NONE && !self.used[s as usize] {
                return s;
            }
        }
        NONE
    }

    /// Walks from `edge` through unused segments, pushing each edge reached
    /// onto `fwd` (`forward`) or `back`.
    fn walk(&mut self, mut edge: u32, forward: bool) {
        loop {
            let s = self.next_from(edge);
            if s == NONE {
                return;
            }
            self.used[s as usize] = true;
            let (a, b) = (self.seg_a[s as usize], self.seg_b[s as usize]);
            edge = if a == edge { b } else { a };
            if forward { self.fwd.push(edge) } else { self.back.push(edge) }
        }
    }

    fn stitch(&mut self, level: f64, emit: &mut impl FnMut(&[(f64, f64)])) {
        let count = self.seg_a.len();
        for s in 0..count {
            for e in [self.seg_a[s], self.seg_b[s]] {
                let slot = &mut self.slots[e as usize];
                // Never a third: see the module's doc.
                debug_assert!(slot[1] == NONE, "edge {e} in a third segment");
                if slot[0] == NONE { slot[0] = s as u32 } else { slot[1] = s as u32 }
            }
        }
        self.used.clear();
        self.used.resize(count, false);
        for s0 in 0..count {
            if self.used[s0] {
                continue;
            }
            self.used[s0] = true;
            self.fwd.clear();
            self.back.clear();
            self.fwd.extend([self.seg_a[s0], self.seg_b[s0]]);
            self.walk(self.seg_b[s0], true);
            self.walk(self.seg_a[s0], false);
            let mut points = core::mem::take(&mut self.points);
            points.clear();
            for &e in self.back.iter().rev().chain(&self.fwd) {
                points.push(self.point(e, level));
            }
            emit(&points);
            self.points = points;
        }
        for s in 0..count {
            self.slots[self.seg_a[s] as usize] = [NONE; 2];
            self.slots[self.seg_b[s] as usize] = [NONE; 2];
        }
        self.seg_a.clear();
        self.seg_b.clear();
    }

    /// Where `edge` crosses `level`.
    fn point(&self, edge: u32, level: f64) -> (f64, f64) {
        let g = &self.grid;
        let (nx, row) = (g.nx, g.row() as u32);
        let (ia, ja, ib, jb) = if edge < g.vertical() {
            let ja = edge / nx;
            let ia = edge - ja * nx;
            (ia, ja, ia + 1, ja)
        } else {
            let k = edge - g.vertical();
            let ja = k / row;
            let ia = k - ja * row;
            (ia, ja, ia, ja + 1)
        };
        let va = self.values[(ja * row + ia) as usize];
        let vb = self.values[(jb * row + ib) as usize];
        let t = (level - va) / (vb - va);
        let x = g.x0 + (ia as f64 + t * (ib - ia) as f64) * g.dx;
        let y = g.y0 + (ja as f64 + t * (jb - ja) as f64) * g.dy;
        (x, y)
    }
}

/// The prototype's `contours(f, levels, step, box)` in one go: each level's
/// polylines, in millimetres, level after level. `None` where
/// [`Grid::new`] refuses the box.
pub fn contours<F: Field>(field: F, levels: &[f64], step: f64, b: BoxMm) -> Option<Vec<Vec<(f64, f64)>>> {
    let mut t = Tracer::new(field, Grid::new(b, step)?, levels.to_vec());
    let mut out = Vec::new();
    while !t.is_done() {
        t.step(u32::MAX, &mut |p: &[(f64, f64)]| out.push(p.to_vec()));
    }
    Some(out)
}

/// Contour lines as a resumable job ([`Tracer`]'s units and parts) whose
/// result is paths in micrometres, each point rounded once from its
/// millimetres ([`Point::from_mm`]), all with one pen.
#[derive(Clone, Debug)]
pub struct ContourJob<F> {
    tracer: Tracer<F>,
    pen: Pen,
    out: Paths,
    scratch: Vec<Point>,
}

impl<F: Field> ContourJob<F> {
    pub fn new(field: F, grid: Grid, levels: Vec<f64>, pen: Pen) -> Self {
        ContourJob { tracer: Tracer::new(field, grid, levels), pen, out: Paths::new(), scratch: Vec::new() }
    }

    pub fn progress(&self) -> Progress {
        self.tracer.progress()
    }

    /// The paths made so far.
    pub fn paths(&self) -> &Paths {
        &self.out
    }
}

impl<F: Field> Job for ContourJob<F> {
    type Output = Paths;

    fn step(&mut self, n: u32) -> Progress {
        let (out, scratch, pen) = (&mut self.out, &mut self.scratch, self.pen);
        self.tracer.step(n, &mut |p: &[(f64, f64)]| {
            scratch.clear();
            scratch.extend(p.iter().map(|&(x, y)| Point::from_mm(x, y)));
            out.push(pen, scratch);
        })
    }

    fn finish(mut self) -> Paths {
        while !self.tracer.is_done() {
            self.step(u32::MAX);
        }
        self.out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec;

    /// The distance from a point: circles.
    struct Cone(f64, f64);

    impl Field for Cone {
        fn value(&self, x: f64, y: f64) -> f64 {
            libm::sqrt((x - self.0) * (x - self.0) + (y - self.1) * (y - self.1))
        }
    }

    /// `a·x + b·y`: straight lines.
    struct Plane(f64, f64);

    impl Field for Plane {
        fn value(&self, x: f64, y: f64) -> f64 {
            self.0 * x + self.1 * y
        }
    }

    /// Values by grid point, for a box from (0, 0) with a step of 1.
    struct Table(Vec<Vec<f64>>);

    impl Field for Table {
        fn value(&self, x: f64, y: f64) -> f64 {
            self.0[y as usize][x as usize]
        }
    }

    fn mm(x0: f64, y0: f64, x1: f64, y1: f64) -> BoxMm {
        BoxMm { x0, y0, x1, y1 }
    }

    #[test]
    fn rounding_is_javascript_s() {
        // Math.round in Node: halves go up, also below zero.
        for (v, r) in [(2.5, 3.0), (-2.5, -2.0), (2.4999, 2.0), (296.0, 296.0), (209.333, 209.0), (0.5, 1.0)] {
            assert_eq!(js_round(v), r, "{v}");
        }
        // Where floor(v + 0.5) is off: v + 0.5 rounds up.
        assert_eq!(js_round(0.499_999_999_999_999_94), 0.0);
        assert_eq!(libm::floor(0.499_999_999_999_999_94 + 0.5), 1.0);
        assert_eq!(js_round(4_503_599_627_370_497.0), 4_503_599_627_370_497.0);
        assert!(js_round(f64::NAN).is_nan());
    }

    #[test]
    fn the_grid_is_the_prototype_s() {
        // The prototype's inner box at its 1.5 mm: 444 / 1.5 = 296 cells
        // across, 314 / 1.5 = 209.3 down.
        let g = Grid::new(mm(8.0, 8.0, 452.0, 322.0), 1.5).unwrap();
        assert_eq!((g.nx, g.ny), (296, 209));
        assert_eq!((g.dx, g.dy), (444.0 / 296.0, 314.0 / 209.0));
        // Rounded as Math.round does, not floored: 10 / 4 = 2.5 and
        // 11 / 4 = 2.75 are 3 cells each (the prototype's grid in Node has
        // 4 points across and 4 down).
        let g = Grid::new(mm(0.0, 0.0, 10.0, 11.0), 4.0).unwrap();
        assert_eq!((g.nx, g.ny, g.dx, g.dy), (3, 3, 10.0 / 3.0, 11.0 / 3.0));
        // At least 2 cells a side, however small the box.
        let g = Grid::new(mm(0.0, 0.0, 1.0, 0.001), 1.5).unwrap();
        assert_eq!((g.nx, g.ny, g.dx), (2, 2, 0.5));
        // 2,048 cells a side at most; a box that isn't finite has none.
        assert!(Grid::new(mm(0.0, 0.0, 2_048.0, 1.0), 1.0).is_some());
        assert!(Grid::new(mm(0.0, 0.0, 1.0, 2_048.4), 1.0).is_some());
        assert!(Grid::new(mm(0.0, 0.0, 2_049.0, 1.0), 1.0).is_none());
        assert!(Grid::new(mm(0.0, 0.0, f64::INFINITY, 1.0), 1.0).is_none());
        assert!(Grid::new(mm(0.0, 0.0, 1.0, 1.0), 0.0).is_none());
        assert!(Grid::new(mm(0.0, 0.0, 1.0, f64::NAN), 1.0).is_none());
    }

    #[test]
    fn a_cone_gives_closed_circles() {
        let (cx, cy) = (50.3, 40.7);
        let b = mm(0.0, 0.0, 100.0, 80.0);
        let step = 2.0;
        let levels = [5.0, 12.5, 30.0];
        let lines = contours(Cone(cx, cy), &levels, step, b).unwrap();
        assert_eq!(lines.len(), 3);
        for (line, r) in lines.iter().zip(levels) {
            // Closed: the walk comes back to its first edge.
            assert_eq!(line.first(), line.last(), "level {r}");
            assert!(line.len() > 8, "level {r}: {} points", line.len());
            // On the circle, to within linear interpolation's error over a
            // cell's edge, h²/(8r).
            for &(x, y) in line {
                let d = libm::sqrt((x - cx) * (x - cx) + (y - cy) * (y - cy));
                assert!((d - r).abs() <= step * step / (8.0 * r) + 1e-9, "level {r}: ({x}, {y}) at {d}");
            }
            // Once round: the angle turns by 2π, either way.
            let angle = |(x, y): (f64, f64)| libm::atan2(y - cy, x - cx);
            let turn: f64 = line
                .windows(2)
                .map(|w| {
                    let d = angle(w[1]) - angle(w[0]);
                    if d > core::f64::consts::PI {
                        d - core::f64::consts::TAU
                    } else if d < -core::f64::consts::PI {
                        d + core::f64::consts::TAU
                    } else {
                        d
                    }
                })
                .sum();
            assert!((turn.abs() - core::f64::consts::TAU).abs() < 1e-9, "level {r}: turns {turn}");
        }
        // A circle the box cuts at the top and the bottom: two open arcs,
        // each from the box's edge to its edge.
        let arcs = contours(Cone(cx, cy), &[45.0], step, b).unwrap();
        assert_eq!(arcs.len(), 2);
        for arc in &arcs {
            assert_ne!(arc.first(), arc.last());
            for end in [arc[0], arc[arc.len() - 1]] {
                assert!(end.1 == 0.0 || end.1 == 80.0, "{end:?}");
            }
        }
    }

    #[test]
    fn a_plane_gives_straight_lines_level_by_level() {
        // f = x on a grid of whole millimetres: each level crosses every
        // row at its own x, exactly, bottom row first.
        let lines = contours(Plane(1.0, 0.0), &[7.5, 2.25], 1.0, mm(0.0, 0.0, 30.0, 20.0)).unwrap();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], (0..=20).map(|j| (7.5, j as f64)).collect::<Vec<_>>());
        assert_eq!(lines[1], (0..=20).map(|j| (2.25, j as f64)).collect::<Vec<_>>());
        // A tilted plane: one straight line per level, in the levels' order.
        let levels = [7.3, 12.9, 20.1];
        let lines = contours(Plane(1.0, 0.5), &levels, 1.0, mm(0.0, 0.0, 30.0, 20.0)).unwrap();
        assert_eq!(lines.len(), 3);
        for (line, level) in lines.iter().zip(levels) {
            assert!(line.len() > 10);
            for &(x, y) in line {
                assert!((x + 0.5 * y - level).abs() < 1e-12, "level {level}: ({x}, {y})");
            }
        }
    }

    /// A saddle in the cell at (0, 0): corners a = (0, 0) and c = (1, 1)
    /// at 1, b = (1, 0) and d = (0, 1) at −1. (1, 1) is a peak.
    fn saddle() -> Table {
        Table(vec![vec![1.0, -1.0, -1.0], vec![-1.0, 1.0, -1.0], vec![-1.0, -1.0, -1.0]])
    }

    fn negated(t: Table) -> Table {
        Table(t.0.into_iter().map(|row| row.into_iter().map(|v| -v).collect()).collect())
    }

    #[test]
    fn saddles_split_by_the_mean_of_the_corners() {
        // Each of the four arms: case 5 or 10, with the mean of the corners
        // (0 in both tables) above the level or not. Every expected value is
        // the prototype's `contours` in Node.
        let b = mm(0.0, 0.0, 2.0, 2.0);
        // Case 5, the mean above the level (−0.5): the high corners join
        // through the saddle, one open line round both.
        let joined = [(0.75, 0.0), (1.0, 0.25), (1.75, 1.0), (1.0, 1.75), (0.25, 1.0), (0.0, 0.75)];
        assert_eq!(contours(saddle(), &[-0.5], 1.0, b).unwrap(), [joined.to_vec()]);
        // Case 5, the level at the mean (0), so the mean is not above it:
        // a's corner is cut off, and the peak at (1, 1) gets a closed loop
        // of its own.
        let apart = [vec![(0.0, 0.5), (0.5, 0.0)], vec![(1.0, 0.5), (0.5, 1.0), (1.0, 1.5), (1.5, 1.0), (1.0, 0.5)]];
        assert_eq!(contours(saddle(), &[0.0], 1.0, b).unwrap(), apart);
        // Case 10 (the same saddle upside down), the mean above the level
        // (−0.5): the high corners b and d join through the saddle, so the
        // low ones stay apart: a's corner is cut off, and the pit at (1, 1)
        // gets a closed loop of its own.
        let apart =
            [vec![(0.0, 0.25), (0.25, 0.0)], vec![(1.0, 0.75), (0.75, 1.0), (1.0, 1.25), (1.25, 1.0), (1.0, 0.75)]];
        assert_eq!(contours(negated(saddle()), &[-0.5], 1.0, b).unwrap(), apart);
        // Case 10, the mean not above the level (0.5): the low corners join
        // through the saddle, the same line as case 5's above.
        assert_eq!(contours(negated(saddle()), &[0.5], 1.0, b).unwrap(), [joined.to_vec()]);
        // And at the mean, case 10 joins what case 5 kept apart: the centre
        // counts as below in both.
        let at_mean = contours(negated(saddle()), &[0.0], 1.0, b).unwrap();
        assert_eq!(at_mean, [vec![(0.5, 0.0), (1.0, 0.5), (1.5, 1.0), (1.0, 1.5), (0.5, 1.0), (0.0, 0.5)]]);
    }

    #[test]
    fn a_corner_at_the_level_counts_as_below() {
        // v > L is above, v = L below. A pit at the level: the four cells
        // round it each cut off its corner, at the corner itself, so one
        // closed loop of five points on it. A peak at the level is below
        // like its neighbours: no line. (The prototype's in Node.)
        let b = mm(0.0, 0.0, 2.0, 2.0);
        let pit = Table(vec![vec![1.0, 1.0, 1.0], vec![1.0, 0.0, 1.0], vec![1.0, 1.0, 1.0]]);
        assert_eq!(contours(pit, &[0.0], 1.0, b).unwrap(), [vec![(1.0, 1.0); 5]]);
        let peak = Table(vec![vec![-1.0, -1.0, -1.0], vec![-1.0, 0.0, -1.0], vec![-1.0, -1.0, -1.0]]);
        assert_eq!(contours(peak, &[0.0], 1.0, b).unwrap(), Vec::<Vec<(f64, f64)>>::new());
    }

    #[test]
    fn each_case_s_segment_runs_the_prototype_s_way() {
        // The first segment made starts the first polyline, which runs from
        // its first edge to its second: so a case met in the grid's first
        // cell shows which way round its segment goes. f = x + y at 0.5 cuts
        // that cell's corner a (case 1).
        assert_eq!(
            contours(Plane(1.0, 1.0), &[0.5], 1.0, mm(0.0, 0.0, 2.0, 2.0)).unwrap(),
            [vec![(0.0, 0.5), (0.5, 0.0)]]
        );
        // Every case but the saddles in the first cell of a 2 × 2 grid: 1
        // at the corners above (bit 0 a = (0, 0), 1 b = (1, 0), 2 c = (1, 1),
        // 3 d = (0, 1)), −1 elsewhere, traced at 0. The prototype's in Node.
        type Lines = &'static [&'static [(f64, f64)]];
        let cases: [(u8, Lines); 12] = [
            (1, &[&[(0.0, 0.5), (0.5, 0.0)]]),
            (2, &[&[(0.5, 0.0), (1.0, 0.5), (1.5, 0.0)]]),
            (3, &[&[(0.0, 0.5), (1.0, 0.5), (1.5, 0.0)]]),
            (4, &[&[(1.0, 0.5), (0.5, 1.0), (1.0, 1.5), (1.5, 1.0), (1.0, 0.5)]]),
            (6, &[&[(0.5, 0.0), (0.5, 1.0), (1.0, 1.5), (1.5, 1.0), (1.5, 0.0)]]),
            (7, &[&[(0.0, 0.5), (0.5, 1.0), (1.0, 1.5), (1.5, 1.0), (1.5, 0.0)]]),
            (8, &[&[(0.0, 0.5), (0.5, 1.0), (0.0, 1.5)]]),
            (9, &[&[(0.5, 0.0), (0.5, 1.0), (0.0, 1.5)]]),
            (11, &[&[(1.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 1.5)]]),
            (12, &[&[(0.0, 0.5), (1.0, 0.5), (1.5, 1.0), (1.0, 1.5), (0.0, 1.5)]]),
            (13, &[&[(0.5, 0.0), (1.0, 0.5), (1.5, 1.0), (1.0, 1.5), (0.0, 1.5)]]),
            (14, &[&[(0.0, 0.5), (0.5, 0.0)], &[(1.5, 0.0), (1.5, 1.0), (1.0, 1.5), (0.0, 1.5)]]),
        ];
        for (case, want) in cases {
            let mut t = vec![vec![-1.0; 3]; 3];
            for (bit, (x, y)) in [(0, 0), (1, 0), (1, 1), (0, 1)].into_iter().enumerate() {
                if case >> bit & 1 == 1 {
                    t[y][x] = 1.0;
                }
            }
            let got = contours(Table(t), &[0.0], 1.0, mm(0.0, 0.0, 2.0, 2.0)).unwrap();
            assert_eq!(got, want, "case {case}");
        }
    }

    #[test]
    fn cells_with_a_corner_that_is_not_finite_are_skipped() {
        // f = x, but NaN at (5, 5) and infinity at (7, 2): the cells around
        // each have no segment, so the lines through them break there.
        struct Holes;
        impl Field for Holes {
            fn value(&self, x: f64, y: f64) -> f64 {
                match (x, y) {
                    (5.0, 5.0) => f64::NAN,
                    (7.0, 2.0) => f64::INFINITY,
                    _ => x,
                }
            }
        }
        let column = |x: f64, rows: core::ops::RangeInclusive<i32>| rows.map(|j| (x, j as f64)).collect::<Vec<_>>();
        let lines = contours(Holes, &[2.5, 4.5, 6.5], 1.0, mm(0.0, 0.0, 10.0, 10.0)).unwrap();
        assert_eq!(
            lines,
            [column(2.5, 0..=10), column(4.5, 0..=4), column(4.5, 6..=10), column(6.5, 0..=1), column(6.5, 3..=10)]
        );
    }

    #[test]
    fn the_job_is_the_contours_rounded_to_the_micrometre() {
        let b = mm(3.0, 4.5, 103.0, 84.5);
        let levels = [5.0, 12.5, 30.0, 45.0];
        let lines = contours(Cone(50.3, 40.7), &levels, 2.0, b).unwrap();
        let mut job = ContourJob::new(Cone(50.3, 40.7), Grid::new(b, 2.0).unwrap(), levels.to_vec(), 3);
        let p = job.step(0);
        // 41 rows of values, then 40 rows of cells at each of 4 levels.
        assert_eq!(p, Progress { done: 0, total: 41 + 4 * 40, finished: false, part: PART_VALUES });
        let paths = job.finish();
        assert_eq!(paths.len(), lines.len());
        for (path, line) in paths.iter().zip(&lines) {
            assert_eq!(path.pen, 3);
            let want: Vec<Point> = line.iter().map(|&(x, y)| Point::from_mm(x, y)).collect();
            assert_eq!(path.points, want.as_slice());
        }
    }

    #[test]
    fn a_step_ends_where_a_part_begins() {
        let b = mm(0.0, 0.0, 30.0, 20.0);
        let mut job = ContourJob::new(Plane(1.0, 0.5), Grid::new(b, 1.0).unwrap(), vec![7.3, 12.9], 0);
        // 21 rows of values, then 2 × 20 rows of cells.
        let p = job.step(1_000);
        assert_eq!((p.done, p.part, p.finished), (21, PART_TRACE, false));
        assert!(job.paths().is_empty());
        // A level's paths come with its last row.
        assert_eq!(job.step(19).done, 40);
        assert!(job.paths().is_empty());
        assert_eq!(job.step(1).done, 41);
        assert_eq!(job.paths().len(), 1);
        let p = job.step(1_000);
        assert_eq!(p, Progress { done: 61, total: 61, finished: true, part: PART_DONE });
        assert_eq!(job.step(5), p);
        assert_eq!(job.finish().len(), 2);
    }
}

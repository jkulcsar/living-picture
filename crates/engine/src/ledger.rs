//! The ink cap's ledger (PLAN.md §3): how much line each 5 mm cell of the
//! paper holds, across all pens.
//!
//! Each pen has a cap, the most line of that pen one cell may hold (about
//! 45 mm for a 0.3 mm fineliner). Pens share the cells: a millimetre of a
//! pen fills `1/cap` of a cell, whatever else is in it. The ledger counts in
//! integer units, [`FULL`] to a full cell, so a check on a finished picture
//! adds up exactly what the composer counted, in any order.
//!
//! A segment counts wholly in the cell of its midpoint. The composer splits
//! lines where they cross a cell border ([`Grid::crossings`]), so a
//! segment's midpoint cell is where its ink is, to within a micrometre.

use alloc::vec;
use alloc::vec::Vec;

use crate::geom::{Point, Rect, to_coord};
use crate::paths::{Paths, Pen};

/// A full cell, in the ledger's units.
pub const FULL: u64 = 1 << 20;

/// The cells: squares of `cell` µm from `origin`, `cols` × `rows` of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    pub origin: Point,
    pub cell: i32,
    pub cols: u32,
    pub rows: u32,
}

impl Grid {
    /// Cells of `cell` µm from `area`'s top left corner, enough to cover it.
    /// Panics if `cell` isn't positive or `area` is empty.
    pub fn covering(area: Rect, cell: i32) -> Grid {
        assert!(cell > 0, "a cell of {cell} µm");
        assert!(!area.is_empty(), "an empty area");
        let n = |len: i32| (len as u32).div_ceil(cell as u32).max(1);
        Grid { origin: Point::new(area.x0, area.y0), cell, cols: n(area.width()), rows: n(area.height()) }
    }

    pub const fn len(&self) -> usize {
        self.cols as usize * self.rows as usize
    }

    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The cell holding `p`; points outside the grid count in the nearest
    /// cell at its edge.
    pub fn cell_of(&self, p: Point) -> usize {
        let col = (p.x as i64 - self.origin.x as i64).div_euclid(self.cell as i64).clamp(0, self.cols as i64 - 1);
        let row = (p.y as i64 - self.origin.y as i64).div_euclid(self.cell as i64).clamp(0, self.rows as i64 - 1);
        row as usize * self.cols as usize + col as usize
    }

    /// The cell of a segment: the cell of its midpoint, rounded down.
    pub fn cell_of_segment(&self, a: Point, b: Point) -> usize {
        let mid = |u: i32, v: i32| (u as i64 + v as i64).div_euclid(2) as i32;
        self.cell_of(Point::new(mid(a.x, b.x), mid(a.y, b.y)))
    }

    /// The points where the segment from `a` to `b` crosses a cell border,
    /// in order from `a`, without `a` and `b` themselves, and each once.
    /// A point on a vertical border has that border's x exactly, and its y
    /// rounded to the micrometre (and the other way round); where the
    /// segment passes a corner, the point is the corner.
    pub fn crossings(&self, a: Point, b: Point, out: &mut Vec<Point>) {
        let xs = Borders::new(a.x, b.x, self.origin.x, self.cell);
        let ys = Borders::new(a.y, b.y, self.origin.y, self.cell);
        let (dx, dy) = ((b.x as i64 - a.x as i64) as f64, (b.y as i64 - a.y as i64) as f64);
        let at = |t: f64| (to_coord(a.x as f64 + t * dx), to_coord(a.y as f64 + t * dy));
        let start = out.len();
        let mut push = |p: Point| {
            let last = if out.len() > start { out[out.len() - 1] } else { a };
            if p != last && p != b {
                out.push(p);
            }
        };
        let (mut xs, mut ys) = (xs.peekable(), ys.peekable());
        loop {
            let tx = xs.peek().map(|&x| (x as i64 - a.x as i64) as f64 / dx);
            let ty = ys.peek().map(|&y| (y as i64 - a.y as i64) as f64 / dy);
            match (tx, ty) {
                (None, None) => break,
                (Some(tx), Some(ty)) if tx == ty => {
                    push(Point::new(xs.next().unwrap(), ys.next().unwrap()));
                }
                (Some(tx), ty) if ty.is_none_or(|ty| tx < ty) => {
                    let x = xs.next().unwrap();
                    push(Point::new(x, at(tx).1));
                }
                (_, Some(ty)) => {
                    let y = ys.next().unwrap();
                    push(Point::new(at(ty).0, y));
                }
                (Some(_), None) => unreachable!(),
            }
        }
    }
}

/// The borders `origin + k·cell` strictly between `from` and `to`, in order
/// from `from`.
struct Borders {
    next: i64,
    end: i64,
    step: i64,
}

impl Borders {
    fn new(from: i32, to: i32, origin: i32, cell: i32) -> Self {
        let (from, to, origin, cell) = (from as i64, to as i64, origin as i64, cell as i64);
        if to > from {
            // The first border above `from`.
            let k = (from - origin).div_euclid(cell) + 1;
            Borders { next: origin + k * cell, end: to, step: cell }
        } else {
            // The first border below `from`.
            let k = (from - origin + cell - 1).div_euclid(cell) - 1;
            Borders { next: origin + k * cell, end: to, step: -cell }
        }
    }
}

impl Iterator for Borders {
    type Item = i32;

    fn next(&mut self) -> Option<i32> {
        let inside = if self.step > 0 { self.next < self.end } else { self.next > self.end };
        if !inside {
            return None;
        }
        let v = self.next;
        self.next += self.step;
        Some(v as i32)
    }
}

/// Ink per cell, in units of [`FULL`] to a cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ledger {
    grid: Grid,
    /// Per pen: the most line one cell holds, in µm.
    caps: Vec<u32>,
    ink: Vec<u64>,
}

impl Ledger {
    /// An empty ledger. `caps[pen]` is the pen's cap in µm per cell; panics
    /// if one is 0.
    pub fn new(grid: Grid, caps: &[u32]) -> Self {
        assert!(caps.iter().all(|&c| c > 0), "a pen with a cap of 0");
        Ledger { grid, caps: caps.to_vec(), ink: vec![0; grid.len()] }
    }

    /// The ledger of a finished picture.
    pub fn measure(grid: Grid, caps: &[u32], paths: &Paths) -> Self {
        let mut l = Ledger::new(grid, caps);
        l.add_paths(paths);
        l
    }

    pub const fn grid(&self) -> &Grid {
        &self.grid
    }

    /// Whether the ledger knows this pen's cap.
    pub fn has_pen(&self, pen: Pen) -> bool {
        (pen as usize) < self.caps.len()
    }

    /// What a segment of `pen` costs: its length rounded to the micrometre,
    /// as a share of the pen's cap, rounded up. Panics for a pen with no
    /// cap.
    pub fn cost(&self, pen: Pen, a: Point, b: Point) -> u64 {
        let cap = self.caps[pen as usize] as u64;
        (a.dist_um(b) as u64 * FULL).div_ceil(cap)
    }

    /// Whether the segment fits its cell.
    pub fn fits(&self, pen: Pen, a: Point, b: Point) -> bool {
        self.ink[self.grid.cell_of_segment(a, b)] + self.cost(pen, a, b) <= FULL
    }

    /// Counts the segment, full or not.
    pub fn add(&mut self, pen: Pen, a: Point, b: Point) {
        let cost = self.cost(pen, a, b);
        self.ink[self.grid.cell_of_segment(a, b)] += cost;
    }

    /// Counts the segment if it fits; whether it did.
    pub fn try_add(&mut self, pen: Pen, a: Point, b: Point) -> bool {
        let cell = self.grid.cell_of_segment(a, b);
        let cost = self.cost(pen, a, b);
        let fits = self.ink[cell] + cost <= FULL;
        if fits {
            self.ink[cell] += cost;
        }
        fits
    }

    /// Gives a counted segment's ink back. Panics if the segment's cell
    /// holds less than it costs: it was never counted.
    pub fn remove(&mut self, pen: Pen, a: Point, b: Point) {
        let cell = self.grid.cell_of_segment(a, b);
        let cost = self.cost(pen, a, b);
        self.ink[cell] = self.ink[cell].checked_sub(cost).expect("giving back ink that was never counted");
    }

    /// Each pen's cap, in µm per cell.
    pub fn caps(&self) -> &[u32] {
        &self.caps
    }

    /// Counts every segment of every path.
    pub fn add_paths(&mut self, paths: &Paths) {
        for p in paths.iter() {
            for w in p.points.windows(2) {
                self.add(p.pen, w[0], w[1]);
            }
        }
    }

    /// Each cell's ink, row by row.
    pub fn fills(&self) -> &[u64] {
        &self.ink
    }

    pub fn max_fill(&self) -> u64 {
        self.ink.iter().copied().max().unwrap_or(0)
    }

    /// How many cells hold more than [`FULL`].
    pub fn cells_over(&self) -> usize {
        self.ink.iter().filter(|&&v| v > FULL).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> Grid {
        Grid::covering(Rect::mm(0, 0, 420, 297), 5_000)
    }

    #[test]
    fn the_grid_covers_the_area() {
        let g = grid();
        assert_eq!((g.cols, g.rows), (84, 60));
        assert_eq!(g.cell_of(Point::new(0, 0)), 0);
        assert_eq!(g.cell_of(Point::new(4_999, 4_999)), 0);
        assert_eq!(g.cell_of(Point::new(5_000, 0)), 1);
        assert_eq!(g.cell_of(Point::new(420_000, 297_000)), g.len() - 1);
        assert_eq!(g.cell_of(Point::new(-1, -1)), 0);
        // 297 mm isn't a whole number of cells: the last row is partial.
        assert_eq!(Grid::covering(Rect::mm(0, 0, 10, 1), 5_000).len(), 2);
        assert_eq!(g.cell_of_segment(Point::new(4_000, 0), Point::new(6_001, 0)), 1);
        assert_eq!(g.cell_of_segment(Point::new(-3, 0), Point::new(0, 0)), 0);
    }

    fn crossings(a: Point, b: Point) -> Vec<Point> {
        let mut out = Vec::new();
        grid().crossings(a, b, &mut out);
        out
    }

    #[test]
    fn segments_are_split_at_every_border_they_cross() {
        let p = Point::new;
        assert_eq!(crossings(p(1_000, 1_000), p(4_000, 2_000)), []);
        assert_eq!(crossings(p(1_000, 1_000), p(11_000, 1_000)), [p(5_000, 1_000), p(10_000, 1_000)]);
        // Backwards, and starting or ending on a border.
        assert_eq!(crossings(p(11_000, 1_000), p(1_000, 1_000)), [p(10_000, 1_000), p(5_000, 1_000)]);
        assert_eq!(crossings(p(5_000, 1_000), p(10_000, 1_000)), []);
        // Diagonal through a corner: the corner once.
        assert_eq!(crossings(p(4_000, 4_000), p(6_000, 6_000)), [p(5_000, 5_000)]);
        // A slope: y rounded on the vertical border.
        assert_eq!(crossings(p(0, 0), p(15_000, 1)), [p(5_000, 0), p(10_000, 1)]);
        // Negative coordinates, beyond the grid's origin.
        assert_eq!(crossings(p(-6_000, 1), p(-1_000, 1)), [p(-5_000, 1)]);
    }

    #[test]
    fn split_segments_land_in_the_cells_they_cross() {
        // Every piece's midpoint is in the cell of both its ends' insides.
        let g = grid();
        let mut r = crate::rand::Mulberry32::new(3);
        let mut out = Vec::new();
        for _ in 0..2_000 {
            let mut q = || Point::new((r.next_f64() * 60_000.0) as i32, (r.next_f64() * 60_000.0) as i32);
            let (a, b) = (q(), q());
            out.clear();
            out.push(a);
            g.crossings(a, b, &mut out);
            out.push(b);
            for w in out.windows(2) {
                assert_ne!(w[0], w[1]);
                // The piece's two ends share a cell, or sit on its border.
                let lo = Point::new(w[0].x.min(w[1].x), w[0].y.min(w[1].y));
                let hi = Point::new(w[0].x.max(w[1].x), w[0].y.max(w[1].y));
                assert!(hi.x - lo.x <= 5_000 && hi.y - lo.y <= 5_000);
                let cell = g.cell_of_segment(w[0], w[1]);
                let (col, row) = ((cell % 84) as i32, (cell / 84) as i32);
                assert!(lo.x >= col * 5_000 - 1 && hi.x <= (col + 1) * 5_000 + 1, "{w:?} in column {col}");
                assert!(lo.y >= row * 5_000 - 1 && hi.y <= (row + 1) * 5_000 + 1, "{w:?} in row {row}");
            }
        }
    }

    #[test]
    fn pens_share_a_cell_in_proportion_to_their_caps() {
        // Pen 0: 45 mm a cell; pen 1: 300 mm.
        let mut l = Ledger::new(grid(), &[45_000, 300_000]);
        let p = Point::new;
        assert_eq!(l.cost(0, p(0, 0), p(45_000, 0)), FULL);
        assert_eq!(l.cost(1, p(0, 0), p(300_000, 0)), FULL);
        // A tenth of a cell is 4.5 mm of the fineliner (104,858 units, rounded
        // up). Nine tenths of it:
        for i in 0..9 {
            assert!(l.try_add(0, p(100 + i * 100, 100), p(100 + i * 100, 4_600)));
        }
        // The rest takes 4.4 mm of the fineliner, not 4.5 mm…
        assert!(!l.fits(0, p(2_000, 100), p(2_000, 4_600)));
        assert!(l.fits(0, p(2_000, 100), p(2_000, 4_500)));
        // …or six times as much of the ballpoint: 29.4 mm, not 34.3 mm.
        for i in 0..6 {
            assert!(l.try_add(1, p(3_000 + i * 100, 50), p(3_000 + i * 100, 4_950)));
        }
        assert!(!l.try_add(1, p(4_000, 50), p(4_000, 4_950)));
        assert_eq!(l.fills()[0], 9 * 104_858 + 6 * 17_127);
        assert_eq!((l.max_fill(), l.cells_over()), (9 * 104_858 + 6 * 17_127, 0));
        assert!(l.has_pen(1) && !l.has_pen(2));
        // Counted in any order, the sums are the same.
        let mut paths = Paths::new();
        paths.push(0, &[p(1, 1), p(4_000, 3_000), p(4_900, 100)]);
        paths.push(1, &[p(4_900, 100), p(100, 4_900)]);
        let mut reversed = Paths::new();
        for q in paths.iter().rev() {
            reversed.push(q.pen, q.points);
        }
        let caps = [45_000, 300_000];
        assert_eq!(Ledger::measure(grid(), &caps, &paths), Ledger::measure(grid(), &caps, &reversed));
        assert_eq!(Ledger::measure(grid(), &caps, &paths).cells_over(), 0);
    }

    #[test]
    fn ink_given_back_leaves_the_ledger_as_it_was() {
        let p = Point::new;
        let mut l = Ledger::new(grid(), &[45_000, 300_000]);
        l.add(0, p(0, 0), p(3_000, 4_000));
        let before = l.clone();
        assert!(l.try_add(1, p(100, 100), p(4_000, 100)));
        l.remove(1, p(100, 100), p(4_000, 100));
        assert_eq!(l, before);
        assert_eq!(l.caps(), [45_000, 300_000]);
    }

    #[test]
    #[should_panic(expected = "never counted")]
    fn only_counted_ink_can_be_given_back() {
        Ledger::new(grid(), &[45_000]).remove(0, Point::new(0, 0), Point::new(1_000, 0));
    }
}

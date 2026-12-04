//! Points and rectangles in integer micrometres (PLAN.md §3). Stored paths
//! are integers, so every build reads and writes the same bits; where a
//! stage computes in floats (a distance, an intersection), it uses only
//! `+ − × ÷` and `libm::sqrt`, which are correctly rounded everywhere, and
//! rounds back with [`to_coord`].

/// Micrometres in a millimetre.
pub const UM_PER_MM: i32 = 1000;

/// The largest coordinate, either sign: 2³⁰ µm, about a kilometre. Squared
/// distances then fit a `u64` exactly.
pub const MAX_COORD: i32 = 1 << 30;

/// A point in micrometres. y grows downward, as in SVG: (0, 0) is the
/// drawing area's top left corner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    /// From millimetres, rounded half up to the micrometre.
    pub fn from_mm(x: f64, y: f64) -> Self {
        Self { x: to_coord(x * UM_PER_MM as f64), y: to_coord(y * UM_PER_MM as f64) }
    }

    /// Whether both coordinates are within ±[`MAX_COORD`].
    pub const fn in_range(self) -> bool {
        self.x.unsigned_abs() <= MAX_COORD as u32 && self.y.unsigned_abs() <= MAX_COORD as u32
    }

    /// The squared distance, exact for points in range.
    pub const fn dist2(self, o: Point) -> u64 {
        let dx = (o.x as i64 - self.x as i64).unsigned_abs();
        let dy = (o.y as i64 - self.y as i64).unsigned_abs();
        dx * dx + dy * dy
    }

    /// The distance in micrometres: the square root of the exact square,
    /// correctly rounded, so the same bits on every target.
    pub fn dist(self, o: Point) -> f64 {
        libm::sqrt(self.dist2(o) as f64)
    }

    /// The distance rounded half up to a whole micrometre.
    pub fn dist_um(self, o: Point) -> u32 {
        let d = round_half_up(self.dist(o));
        if d >= u32::MAX as f64 { u32::MAX } else { d as u32 }
    }
}

/// A closed rectangle: `x0 ≤ x ≤ x1`, `y0 ≤ y ≤ y1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Rect {
    pub const fn new(x0: i32, y0: i32, x1: i32, y1: i32) -> Self {
        Self { x0, y0, x1, y1 }
    }

    /// From a corner and a size, in whole millimetres.
    pub const fn mm(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x0: x * UM_PER_MM, y0: y * UM_PER_MM, x1: (x + w) * UM_PER_MM, y1: (y + h) * UM_PER_MM }
    }

    pub const fn width(self) -> i32 {
        self.x1 - self.x0
    }

    pub const fn height(self) -> i32 {
        self.y1 - self.y0
    }

    /// Whether it has no points: a corner past the other.
    pub const fn is_empty(self) -> bool {
        self.x1 < self.x0 || self.y1 < self.y0
    }

    pub const fn contains(self, p: Point) -> bool {
        p.x >= self.x0 && p.x <= self.x1 && p.y >= self.y0 && p.y <= self.y1
    }

    /// Smaller by `d` on every side.
    pub const fn inset(self, d: i32) -> Self {
        Self { x0: self.x0 + d, y0: self.y0 + d, x1: self.x1 - d, y1: self.y1 - d }
    }

    /// The point of the rectangle nearest to `p`.
    pub fn clamp(self, p: Point) -> Point {
        Point { x: p.x.clamp(self.x0, self.x1), y: p.y.clamp(self.y0, self.y1) }
    }
}

/// `floor(v + 0.5)`, as the runtime benchmark rounds.
pub fn round_half_up(v: f64) -> f64 {
    libm::floor(v + 0.5)
}

/// A coordinate from a float: rounded half up and held within
/// ±[`MAX_COORD`]. NaN gives 0.
pub fn to_coord(v: f64) -> i32 {
    let r = round_half_up(v);
    if r.is_nan() {
        0
    } else if r > MAX_COORD as f64 {
        MAX_COORD
    } else if r < -(MAX_COORD as f64) {
        -MAX_COORD
    } else {
        r as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_are_exact_at_the_extremes() {
        let a = Point::new(-MAX_COORD, -MAX_COORD);
        let b = Point::new(MAX_COORD, MAX_COORD);
        assert_eq!(a.dist2(b), 2 * (1u64 << 62));
        assert_eq!(Point::new(0, 0).dist(Point::new(3_000, 4_000)), 5_000.0);
        assert_eq!(Point::new(0, 0).dist_um(Point::new(1, 1)), 1);
        assert_eq!(Point::new(0, 0).dist_um(Point::new(1, 2)), 2);
    }

    #[test]
    fn rounding_is_half_up_and_held_in_range() {
        assert_eq!(to_coord(1.5), 2);
        assert_eq!(to_coord(-1.5), -1);
        assert_eq!(to_coord(-1.6), -2);
        assert_eq!(to_coord(f64::NAN), 0);
        assert_eq!(to_coord(1e300), MAX_COORD);
        assert_eq!(to_coord(f64::NEG_INFINITY), -MAX_COORD);
        assert_eq!(Point::from_mm(1.0005, -0.0004), Point::new(1_001, 0));
        assert!(Point::new(MAX_COORD, -MAX_COORD).in_range());
        assert!(!Point::new(MAX_COORD + 1, 0).in_range());
        assert!(!Point::new(0, i32::MIN).in_range());
    }

    #[test]
    fn rectangles() {
        let r = Rect::mm(0, 0, 420, 297);
        assert_eq!((r.width(), r.height()), (420_000, 297_000));
        assert!(r.contains(Point::new(420_000, 297_000)));
        assert!(!r.contains(Point::new(420_001, 0)));
        assert_eq!(r.inset(8_000), Rect::new(8_000, 8_000, 412_000, 289_000));
        assert_eq!(r.clamp(Point::new(-5, 300_000)), Point::new(0, 297_000));
        assert!(Rect::new(1, 0, 0, 0).is_empty());
    }
}

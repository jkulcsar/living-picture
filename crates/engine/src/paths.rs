//! Paths (PLAN.md §3): polylines in integer micrometres, each drawn with
//! one pen, in drawing order. A picture's frozen form, and `paths.bin`'s.
//!
//! # `paths.bin`, format version 1
//!
//! | Bytes | What |
//! |---|---|
//! | 4 | the magic number `LPPA` |
//! | 2 | the format version, 1 (u16) |
//! | 2 | flags, 0 (u16) |
//! | varint | the number of paths |
//! | varint | the number of points in all |
//! | per path | its pen (varint, 0–255), its number of points (varint, at least 1), then each point as two zigzag varints, x then y, each the difference from the point before (the file's first point from (0, 0)) |
//! | 4 | FNV-1a (32-bit) over every byte before it |
//!
//! Numbers are little-endian; a varint is LEB128, at most 5 bytes, never
//! with a needless last byte of 0, so a picture has exactly one encoding.
//! Coordinates stay within ±[`MAX_COORD`]. The checksum and the declared
//! counts make a cut-off or damaged file fail as a whole.

use alloc::vec::Vec;
use core::fmt;

use crate::geom::{MAX_COORD, Point, Rect};
use crate::hash::fnv1a32;

/// A pen: an index into the frame profile's pens.
pub type Pen = u8;

/// One path, borrowed from [`Paths`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Path<'a> {
    pub pen: Pen,
    /// At least one.
    pub points: &'a [Point],
}

impl Path<'_> {
    pub fn first(&self) -> Point {
        self.points[0]
    }

    pub fn last(&self) -> Point {
        self.points[self.points.len() - 1]
    }

    /// The line's length in micrometres.
    pub fn length(&self) -> f64 {
        self.points.windows(2).map(|w| w[0].dist(w[1])).sum()
    }
}

/// Polylines, each with a pen, in drawing order. Stored flat: one array of
/// points and where each path ends.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Paths {
    points: Vec<Point>,
    /// Where each path's points end in `points`, exclusive.
    ends: Vec<u32>,
    pens: Vec<Pen>,
}

impl Paths {
    pub const fn new() -> Self {
        Self { points: Vec::new(), ends: Vec::new(), pens: Vec::new() }
    }

    pub fn with_capacity(paths: usize, points: usize) -> Self {
        Self { points: Vec::with_capacity(points), ends: Vec::with_capacity(paths), pens: Vec::with_capacity(paths) }
    }

    /// The number of paths.
    pub fn len(&self) -> usize {
        self.ends.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }

    pub fn point_count(&self) -> usize {
        self.points.len()
    }

    /// Every path's points, one after the other.
    pub fn points(&self) -> &[Point] {
        &self.points
    }

    /// Adds a path at the end.
    ///
    /// Panics if `points` is empty or a point is beyond ±[`MAX_COORD`]:
    /// stages make paths within range (`geom::to_coord`), and
    /// [`Paths::from_bin`] refuses files that aren't.
    pub fn push(&mut self, pen: Pen, points: &[Point]) {
        assert!(!points.is_empty(), "a path needs at least one point");
        assert!(points.iter().all(|p| p.in_range()), "a point beyond ±{MAX_COORD} µm");
        self.points.extend_from_slice(points);
        self.ends.push(u32::try_from(self.points.len()).expect("over 4 billion points"));
        self.pens.push(pen);
    }

    /// Adds every path of `other`, in its order.
    pub fn extend(&mut self, other: &Paths) {
        for p in other.iter() {
            self.push(p.pen, p.points);
        }
    }

    pub fn path(&self, i: usize) -> Path<'_> {
        let start = if i == 0 { 0 } else { self.ends[i - 1] as usize };
        Path { pen: self.pens[i], points: &self.points[start..self.ends[i] as usize] }
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = Path<'_>> + DoubleEndedIterator + '_ {
        (0..self.len()).map(|i| self.path(i))
    }

    /// The line's length in micrometres, all paths together, in drawing
    /// order.
    pub fn length(&self) -> f64 {
        self.iter().map(|p| p.length()).sum()
    }

    /// The smallest rectangle holding every point; `None` when there are
    /// none.
    pub fn bounds(&self) -> Option<Rect> {
        let first = *self.points.first()?;
        Some(self.points.iter().fold(Rect::new(first.x, first.y, first.x, first.y), |r, p| {
            Rect::new(r.x0.min(p.x), r.y0.min(p.y), r.x1.max(p.x), r.y1.max(p.y))
        }))
    }

    /// `paths.bin` (the module's documentation).
    pub fn to_bin(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(16 + self.len() * 2 + self.points.len() * 3);
        out.extend_from_slice(&MAGIC);
        out.extend_from_slice(&VERSION.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        put_varint(&mut out, self.len() as u64);
        put_varint(&mut out, self.points.len() as u64);
        let mut prev = Point::new(0, 0);
        for p in self.iter() {
            put_varint(&mut out, p.pen as u64);
            put_varint(&mut out, p.points.len() as u64);
            for &q in p.points {
                put_varint(&mut out, zigzag(q.x as i64 - prev.x as i64));
                put_varint(&mut out, zigzag(q.y as i64 - prev.y as i64));
                prev = q;
            }
        }
        let sum = fnv1a32(&out);
        out.extend_from_slice(&sum.to_le_bytes());
        out
    }

    /// Reads `paths.bin`, refusing anything that isn't exactly one valid
    /// encoding within `limits`.
    pub fn from_bin(bytes: &[u8], limits: Limits) -> Result<Paths, FormatError> {
        if bytes.len() < HEADER + 2 + 4 {
            return Err(FormatError::Short);
        }
        let (body, sum) = bytes.split_at(bytes.len() - 4);
        if body[0..4] != MAGIC {
            return Err(FormatError::Magic);
        }
        let stored = u32::from_le_bytes([sum[0], sum[1], sum[2], sum[3]]);
        let computed = fnv1a32(body);
        if stored != computed {
            return Err(FormatError::Checksum { stored, computed });
        }
        let version = u16::from_le_bytes([body[4], body[5]]);
        if version != VERSION {
            return Err(FormatError::Version(version));
        }
        let flags = u16::from_le_bytes([body[6], body[7]]);
        if flags != 0 {
            return Err(FormatError::Flags(flags));
        }
        let mut r = Reader { bytes: body, at: HEADER };
        let paths = r.varint()?;
        let points = r.varint()?;
        if paths > limits.paths as u64 {
            return Err(FormatError::Limit { what: "paths", count: paths, max: limits.paths });
        }
        if points > limits.points as u64 {
            return Err(FormatError::Limit { what: "points", count: points, max: limits.points });
        }
        // Every path takes at least 4 bytes and every point 2, so the
        // counts can't ask for more memory than the file justifies.
        let room = (body.len() - r.at) as u64;
        if paths * 2 + points * 2 > room {
            return Err(FormatError::Short);
        }
        let mut out = Paths::with_capacity(paths as usize, points as usize);
        let mut prev = Point::new(0, 0);
        let mut left = points;
        for path in 0..paths as u32 {
            let pen = r.varint()?;
            let pen = Pen::try_from(pen).map_err(|_| FormatError::Pen { path, pen })?;
            let n = r.varint()?;
            if n == 0 {
                return Err(FormatError::EmptyPath { path });
            }
            if n > left {
                return Err(FormatError::Count);
            }
            left -= n;
            for _ in 0..n {
                let x = prev.x as i64 + unzigzag(r.varint()?);
                let y = prev.y as i64 + unzigzag(r.varint()?);
                let limit = MAX_COORD as i64;
                if x.abs() > limit || y.abs() > limit {
                    return Err(FormatError::Coordinate { path });
                }
                prev = Point::new(x as i32, y as i32);
                out.points.push(prev);
            }
            out.ends.push(out.points.len() as u32);
            out.pens.push(pen);
        }
        if left != 0 {
            return Err(FormatError::Count);
        }
        if r.at != body.len() {
            return Err(FormatError::Trailing { extra: body.len() - r.at });
        }
        Ok(out)
    }
}

/// The most a `paths.bin` may hold. The frame service sets its own
/// (PLAN.md §5); [`Limits::DEFAULT`] keeps a decoded picture under about
/// 100 MB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub paths: u32,
    pub points: u32,
}

impl Limits {
    pub const DEFAULT: Limits = Limits { paths: 1_000_000, points: 10_000_000 };
}

/// Why a `paths.bin` was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatError {
    /// It ends before the format says it should.
    Short,
    Magic,
    Version(u16),
    Flags(u16),
    /// The checksum doesn't match: damaged, or cut off.
    Checksum {
        stored: u32,
        computed: u32,
    },
    /// A varint at this offset is longer than 5 bytes, too large or ends
    /// with a needless 0.
    Varint {
        at: usize,
    },
    Limit {
        what: &'static str,
        count: u64,
        max: u32,
    },
    EmptyPath {
        path: u32,
    },
    Pen {
        path: u32,
        pen: u64,
    },
    Coordinate {
        path: u32,
    },
    /// The paths' points don't add up to the declared number.
    Count,
    Trailing {
        extra: usize,
    },
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            FormatError::Short => write!(f, "paths.bin: cut off"),
            FormatError::Magic => write!(f, "not a paths.bin"),
            FormatError::Version(v) => write!(f, "paths.bin: format version {v}; this engine reads {VERSION}"),
            FormatError::Flags(v) => write!(f, "paths.bin: unknown flags {v:#06x}"),
            FormatError::Checksum { stored, computed } => {
                write!(f, "paths.bin: checksum {stored:08x}, contents give {computed:08x} (damaged or cut off)")
            }
            FormatError::Varint { at } => write!(f, "paths.bin: bad number at byte {at}"),
            FormatError::Limit { what, count, max } => write!(f, "paths.bin: {count} {what}, at most {max} taken"),
            FormatError::EmptyPath { path } => write!(f, "paths.bin: path {path} has no points"),
            FormatError::Pen { path, pen } => write!(f, "paths.bin: path {path} has pen {pen}"),
            FormatError::Coordinate { path } => write!(f, "paths.bin: path {path} goes beyond ±{MAX_COORD} µm"),
            FormatError::Count => write!(f, "paths.bin: the paths' points don't add up to the count"),
            FormatError::Trailing { extra } => write!(f, "paths.bin: {extra} bytes after the last path"),
        }
    }
}

const MAGIC: [u8; 4] = *b"LPPA";
/// The format version this engine writes and reads.
pub const VERSION: u16 = 1;
const HEADER: usize = 8;
const VARINT_MAX: usize = 5;

fn zigzag(v: i64) -> u64 {
    ((v << 1) ^ (v >> 63)) as u64
}

fn unzigzag(z: u64) -> i64 {
    (z >> 1) as i64 ^ -((z & 1) as i64)
}

fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn varint(&mut self) -> Result<u64, FormatError> {
        let start = self.at;
        let mut v = 0u64;
        for i in 0..VARINT_MAX {
            let Some(&b) = self.bytes.get(self.at) else {
                return Err(FormatError::Short);
            };
            self.at += 1;
            v |= ((b & 0x7f) as u64) << (7 * i);
            if b & 0x80 == 0 {
                if b == 0 && i > 0 {
                    return Err(FormatError::Varint { at: start });
                }
                return Ok(v);
            }
        }
        Err(FormatError::Varint { at: start })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rand::Mulberry32;
    use alloc::vec;

    fn sample() -> Paths {
        let mut p = Paths::new();
        p.push(0, &[Point::new(0, 0), Point::new(1_000, 0), Point::new(1_000, 1_000)]);
        p.push(1, &[Point::new(-5, 7)]);
        p.push(0, &[Point::new(MAX_COORD, -MAX_COORD), Point::new(-MAX_COORD, MAX_COORD)]);
        p
    }

    #[test]
    fn paths_are_stored_flat_and_read_back() {
        let p = sample();
        assert_eq!((p.len(), p.point_count()), (3, 6));
        assert_eq!(p.path(1), Path { pen: 1, points: &[Point::new(-5, 7)] });
        assert_eq!(p.path(0).length(), 2_000.0);
        assert_eq!(p.path(0).last(), Point::new(1_000, 1_000));
        assert_eq!(p.iter().next_back().unwrap().pen, 0);
        assert_eq!(p.bounds(), Some(Rect::new(-MAX_COORD, -MAX_COORD, MAX_COORD, MAX_COORD)));
        assert_eq!(Paths::new().bounds(), None);
    }

    #[test]
    #[should_panic(expected = "at least one point")]
    fn a_path_has_a_point() {
        Paths::new().push(0, &[]);
    }

    #[test]
    #[should_panic(expected = "beyond")]
    fn points_stay_in_range() {
        Paths::new().push(0, &[Point::new(0, MAX_COORD + 1)]);
    }

    #[test]
    fn the_format_round_trips() {
        for p in [Paths::new(), sample()] {
            let bin = p.to_bin();
            assert_eq!(Paths::from_bin(&bin, Limits::DEFAULT), Ok(p));
        }
        // A known encoding: the header, 2 paths, 3 points, then the deltas.
        let mut p = Paths::new();
        p.push(0, &[Point::new(1, -1), Point::new(65, -1)]);
        p.push(2, &[Point::new(0, 0)]);
        let bin = p.to_bin();
        let body = [b'L', b'P', b'P', b'A', 1, 0, 0, 0, 2, 3, 0, 2, 2, 1, 0x80, 1, 0, 2, 1, 0x81, 1, 2];
        assert_eq!(&bin[..bin.len() - 4], &body);
        assert_eq!(&bin[bin.len() - 4..], &fnv1a32(&body).to_le_bytes());
    }

    #[test]
    fn a_random_picture_round_trips_in_about_4_bytes_a_point() {
        // Smooth walks with a point every 0.5–2 mm: each difference takes two
        // bytes. Simplified paths have fewer points, further apart.
        let mut r = Mulberry32::new(9);
        let mut p = Paths::new();
        let mut pts = Vec::new();
        for path in 0..200 {
            pts.clear();
            let (mut x, mut y) = (r.next_f64() * 400_000.0, r.next_f64() * 280_000.0);
            let mut angle = r.next_f64() * core::f64::consts::TAU;
            for _ in 0..500 {
                angle += (r.next_f64() - 0.5) * 0.4;
                let step = 500.0 + r.next_f64() * 1_500.0;
                x += step * libm::cos(angle);
                y += step * libm::sin(angle);
                pts.push(Point::from_mm(x / 1_000.0, y / 1_000.0));
            }
            p.push((path % 3) as Pen, &pts);
        }
        let bin = p.to_bin();
        assert_eq!(Paths::from_bin(&bin, Limits::DEFAULT).as_ref(), Ok(&p));
        let per_point = bin.len() as f64 / p.point_count() as f64;
        assert!((3.8..4.1).contains(&per_point), "{per_point} bytes a point");
    }

    #[test]
    fn damaged_files_are_refused() {
        let good = sample().to_bin();
        let read = |b: &[u8]| Paths::from_bin(b, Limits::DEFAULT);
        assert!(matches!(read(&good[..good.len() - 1]), Err(FormatError::Checksum { .. })));
        assert_eq!(read(&[]), Err(FormatError::Short));
        // Every single-bit flip is refused.
        for i in 0..good.len() * 8 {
            let mut b = good.clone();
            b[i / 8] ^= 1 << (i % 8);
            assert!(read(&b).is_err(), "bit {i}");
        }
        // Every cut is refused.
        for n in 0..good.len() {
            assert!(read(&good[..n]).is_err(), "cut at {n}");
        }
    }

    /// A body with a valid checksum, to reach the checks behind it.
    fn sealed(body: &[u8]) -> Vec<u8> {
        let mut b = body.to_vec();
        b.extend_from_slice(&fnv1a32(body).to_le_bytes());
        b
    }

    #[test]
    fn invalid_contents_are_refused_even_with_a_valid_checksum() {
        let read = |body: &[u8]| Paths::from_bin(&sealed(body), Limits::DEFAULT);
        let head = [b'L', b'P', b'P', b'A', 1, 0, 0, 0];
        let with = |rest: &[u8]| [&head[..], rest].concat();
        assert_eq!(read(&[b'L', b'P', b'P', b'B', 1, 0, 0, 0, 0, 0]), Err(FormatError::Magic));
        assert_eq!(read(&[b'L', b'P', b'P', b'A', 2, 0, 0, 0, 0, 0]), Err(FormatError::Version(2)));
        assert_eq!(read(&[b'L', b'P', b'P', b'A', 1, 0, 1, 0, 0, 0]), Err(FormatError::Flags(1)));
        // A needless last 0, and a varint over 5 bytes.
        assert_eq!(read(&with(&[0x80, 0x00, 0])), Err(FormatError::Varint { at: 8 }));
        assert_eq!(read(&with(&[0x80, 0x80, 0x80, 0x80, 0x80, 0x01, 0, 0])), Err(FormatError::Varint { at: 8 }));
        // An empty path, a pen over 255, points that don't add up.
        assert_eq!(read(&with(&[1, 1, 0, 0, 0, 0, 0, 0])), Err(FormatError::EmptyPath { path: 0 }));
        assert_eq!(read(&with(&[1, 1, 0x80, 0x02, 1, 0, 0])), Err(FormatError::Pen { path: 0, pen: 256 }));
        assert_eq!(read(&with(&[1, 2, 0, 1, 0, 0, 0, 0])), Err(FormatError::Count));
        assert_eq!(read(&with(&[1, 1, 0, 2, 0, 0, 0, 0])), Err(FormatError::Count));
        // Bytes after the last path.
        assert_eq!(read(&with(&[1, 1, 0, 1, 0, 0, 0, 0])), Err(FormatError::Trailing { extra: 2 }));
        // A coordinate beyond the range.
        let mut far = with(&[1, 1, 0, 1]);
        put_varint(&mut far, zigzag(MAX_COORD as i64 + 1));
        far.push(0);
        assert_eq!(read(&far), Err(FormatError::Coordinate { path: 0 }));
        // Counts over the limits, or more than the bytes can hold.
        let small = Limits { paths: 1, points: 1 };
        assert!(matches!(
            Paths::from_bin(&sealed(&with(&[2, 2, 0, 1, 0, 0, 0, 1, 0, 0])), small),
            Err(FormatError::Limit { what: "paths", .. })
        ));
        assert_eq!(read(&with(&[1, 100, 0, 1, 0, 0])), Err(FormatError::Short));
    }

    #[test]
    fn zigzag_covers_the_coordinate_differences() {
        for v in [0i64, 1, -1, 63, -64, 2 * MAX_COORD as i64, -2 * MAX_COORD as i64] {
            assert_eq!(unzigzag(zigzag(v)), v);
            let mut out = vec![];
            put_varint(&mut out, zigzag(v));
            assert!(out.len() <= VARINT_MAX);
        }
    }
}

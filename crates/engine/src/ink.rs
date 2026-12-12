//! The ink preview (PLAN.md §3, "Ink preview"; docs/research/raster-to-line.md
//! §5.5): how the paper will look once the picture is drawn.
//!
//! Lines on a screen don't darken where they pile up; ink does. So each
//! pen's lines are splatted into pixels as ink area per pixel area, the
//! *density* (1 is one full layer of ink), and the paper's colour is dimmed
//! by Beer–Lambert absorption, channel by channel, in linear light:
//!
//! ```text
//! out[c] = paper[c] · exp(−Σ over pens of absorb[c] · density)
//! ```
//!
//! then encoded to 8-bit sRGB. A port of the prototype's
//! `prototypes/generators/ink.js`, which had one pen and worked on
//! gamma-encoded values. The constants are S1's assumptions
//! ([`Profile::a3`]) until a scanned test sheet gives measured ones (S2,
//! S5).
//!
//! The splat starts from the prototype's: along each segment, a sample every
//! half pixel deposits the line's width times the sample's length, spread
//! bilinearly over the four pixels around it, with pixel centres at +0.5.
//! The prototype put all of a sample's ink on the line's centre, so a line
//! stayed a pixel or two wide at any resolution and went black when zoomed
//! in. Here each sample is also spread across the line: one sub-sample every
//! half pixel of the line's width (at least one), evenly spaced along the
//! segment's normal and centred on the line, sharing the sample's ink. A
//! line narrower than 0.75 px has one sub-sample, and gives the prototype's
//! splat bit for bit.
//!
//! A path without length deposits a dot of the pen's width w: π/4·w² of
//! ink, spread over a disc. Of the n × n sub-samples of a square w on a
//! side (n as across a line), it keeps those whose centres lie within w/2
//! of the point, row by row, and gives each π/4·w² divided by their count,
//! so the dot's ink stays exact. Which ones lie within is decided in
//! integers, so it is the same on every target. A dot under 1.75 px wide
//! (n ≤ 3) keeps every sub-sample. A dot over 32,768 px wide keeps n at
//! 65,536, so that its count is quick to make: its sub-samples are then
//! more than half a pixel apart. (That is a 4 m dot at 8 px/mm.)
//!
//! Densities are `f32`, as the prototype's `Float32Array`: each deposit is
//! computed in `f64` and the sum rounded to `f32`, which gives the same bits
//! on every target.
//!
//! Known limits, to be settled with the scan of the ink test sheet (S2):
//!
//! - Corners and curves tighter than a few line widths read too dark inside
//!   and too light outside. Each segment is spread as a rectangle with butt
//!   ends, so two segments overlap inside a corner and leave the outside
//!   bare, where a round pen tip leaves one layer at both. (A 90° corner of
//!   a 0.3 mm line, 0.1 mm inside: 1.7 layers at 8 px/mm, 2.0 at 40; 0.1 mm
//!   outside: 0.25 and 0.) Where several segments turn within a line's
//!   width, each adds a layer: the caption font's full stop at a 2.5 mm cap
//!   height, a loop smaller than the pen, reads 2.7 layers at 8 px/mm and
//!   4.0 at 20.
//! - Partial coverage previews darker at every resolution an A3 image can
//!   have, most below about 3 px/mm. Density is averaged over each pixel
//!   before the exponential, and the bilinear spread blurs each edge by a
//!   pixel either side. A hatch covering half the paper reflects 0.55 of
//!   the paper's light on paper; the preview gives 0.30 at 1 and 2 px/mm,
//!   0.45 at 8 and 0.51 at 20. Solid ink is right at every resolution.

use alloc::vec::Vec;
use core::f64::consts::PI;
use core::fmt;

use crate::geom::{Point, Rect, round_half_up};
use crate::paths::{Paths, Pen};
use crate::profile::Profile;

/// The most pixels an image may have: 2²³, room for an A3 page at 8 px/mm.
/// A preview holds four bytes a pixel for each pen it draws and four for
/// the RGBA: 96 MiB at the limit with two pens.
pub const MAX_PIXELS: u64 = 1 << 23;

/// The samples' spacing along a line, and the sub-samples' across it, in
/// pixels (about: a line is split into equal parts).
const STEP: f64 = 0.5;

/// Up to this many sub-samples across a line, all are visited: checking
/// which reach the image would cost more than the deposits it saves. Either
/// way gives the same bits.
const FEW: f64 = 16.0;

/// The most sub-samples a side of a dot. Counting those in its disc takes
/// a step for each pair of rows, once a [`density`] call.
const DOT_MOST: f64 = 65_536.0;

/// An RGBA image of the paper.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    pub width: u32,
    pub height: u32,
    /// 8-bit sRGB and an alpha of 255, four bytes a pixel, rows top to
    /// bottom.
    pub rgba: Vec<u8>,
}

/// A refusal: the image would have more than [`MAX_PIXELS`] pixels, or the
/// memory for it couldn't be had.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooLarge {
    /// The image's size in pixels ([`image_size`]).
    pub width: u32,
    pub height: u32,
}

impl fmt::Display for TooLarge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "an ink preview of {} × {} px is too large: at most {MAX_PIXELS} pixels, memory permitting",
            self.width, self.height
        )
    }
}

/// The size in pixels of an image of `view` at `px_per_mm`: each side
/// rounded down, and at least 1.
pub fn image_size(view: Rect, px_per_mm: u32) -> (u32, u32) {
    let side = |from: i32, to: i32| {
        let um = (to as i64 - from as i64).max(0) as u64;
        let px = um.saturating_mul(px_per_mm as u64) / 1_000;
        px.clamp(1, u32::MAX as u64) as u32
    };
    (side(view.x0, view.x1), side(view.y0, view.y1))
}

/// How much ink of `pen`, drawing lines `width_um` wide, lies on each pixel
/// of `view` at `px_per_mm`: ink area per pixel area, rows top to bottom
/// ([`image_size`]). Pixel (i, j) covers [i, i + 1) × [j, j + 1) pixels
/// from the view's top left corner, so the view's right and bottom edges
/// are cut to whole pixels. Lines beyond the view are left out.
///
/// [`TooLarge`] if the image would have more than [`MAX_PIXELS`], or its
/// memory can't be had.
pub fn density(paths: &Paths, pen: Pen, width_um: u32, view: Rect, px_per_mm: u32) -> Result<Vec<f32>, TooLarge> {
    let mut splat = Splat::new(view, px_per_mm, width_um)?;
    for p in paths.iter().filter(|p| p.pen == pen) {
        splat.path(p.points);
    }
    Ok(splat.density)
}

/// How `view` of the paper will look at `px_per_mm`, with the profile's
/// paper, pens' widths and inks. Paths of a pen the profile doesn't have
/// are left out.
///
/// [`TooLarge`] as [`density`].
pub fn preview(paths: &Paths, profile: &Profile, view: Rect, px_per_mm: u32) -> Result<Preview, TooLarge> {
    let (width, height, pixels) = pixels(view, px_per_mm)?;
    // The density of each pen the picture uses, in the pens' order.
    let mut layers = Vec::new();
    for (pen, p) in profile.pens.iter().enumerate().take(Pen::MAX as usize + 1) {
        let pen = pen as Pen;
        if paths.iter().any(|q| q.pen == pen) {
            layers.push((p.ink.absorb, density(paths, pen, p.width_um, view, px_per_mm)?));
        }
    }
    let channels = profile.paper.map(Channel::new);
    let mut rgba = reserve(pixels * 4, (width, height))?;
    for i in 0..pixels {
        for (c, channel) in channels.iter().enumerate() {
            let mut od = 0.0;
            for (absorb, density) in &layers {
                od += absorb[c] * density[i] as f64;
            }
            rgba.push(channel.encode(od));
        }
        rgba.push(255);
    }
    Ok(Preview { width, height, rgba })
}

/// The image's size and its number of pixels.
fn pixels(view: Rect, px_per_mm: u32) -> Result<(u32, u32, usize), TooLarge> {
    let (width, height) = image_size(view, px_per_mm);
    let n = width as u64 * height as u64;
    if n > MAX_PIXELS {
        return Err(TooLarge { width, height });
    }
    Ok((width, height, n as usize))
}

/// An empty vector with room for `n` items, or [`TooLarge`] for an image
/// of `size` if the memory can't be had.
fn reserve<T>(n: usize, size: (u32, u32)) -> Result<Vec<T>, TooLarge> {
    let mut v = Vec::new();
    v.try_reserve_exact(n).map_err(|_| TooLarge { width: size.0, height: size.1 })?;
    Ok(v)
}

/// How many sub-samples spread a sample across a line `width_px` wide: one
/// every [`STEP`], rounded half up, and at least one.
fn across(width_px: f64) -> f64 {
    at_least_one(round_half_up(width_px / STEP))
}

fn at_least_one(n: f64) -> f64 {
    if n < 1.0 { 1.0 } else { n }
}

/// The sub-samples of row j of a dot's n × n whose centres lie in its disc:
/// i0..i1. In halves of the sub-samples' spacing from the dot's centre,
/// sub-sample (i, j) lies at u = 2i + 1 − n across and v = 2j + 1 − n down,
/// and the disc's radius is n. So it lies within when u² + v² ≤ n²: the u
/// of n + 1's parity up to √(n² − v²) each way. Exact: the root is set
/// right in integers. n is at most [`DOT_MOST`], so n² fits.
fn chord(n: u64, j: u64) -> (u64, u64) {
    let v = (2 * j + 1).abs_diff(n);
    let r = isqrt(n * n - v * v);
    // v ≤ n − 1, so r ≥ 1, and one of r and r − 1 has u's parity.
    let u = if (r + n) % 2 == 1 { r } else { r - 1 };
    ((n - 1 - u) / 2, (n - 1 + u) / 2 + 1)
}

/// ⌊√x⌋, exactly, for x up to 2⁵²: the float root, set right in integers.
/// (`u64::isqrt` gives the same, but runs a few times slower in a debug
/// build, where a dot's count can take 65,536 of them.)
fn isqrt(x: u64) -> u64 {
    let mut r = libm::sqrt(x as f64) as u64;
    while r * r > x {
        r -= 1;
    }
    while (r + 1) * (r + 1) <= x {
        r += 1;
    }
    r
}

/// Narrows `t` to where p + t·d lies within `margin` px of [0, size]; false
/// where nowhere does.
fn clip(p: f64, d: f64, size: usize, margin: f64, t: &mut (f64, f64)) -> bool {
    let (lo, hi) = (-margin, size as f64 + margin);
    if d == 0.0 {
        return lo <= p && p <= hi;
    }
    let (u, v) = ((lo - p) / d, (hi - p) / d);
    let (u, v) = if u < v { (u, v) } else { (v, u) };
    if u > t.0 {
        t.0 = u;
    }
    if v < t.1 {
        t.1 = v;
    }
    t.0 <= t.1
}

/// The samples k of n, at (k + ½)/n, that lie from `t.0` to `t.1`, with a
/// sample more each way against rounding: `first..end`.
fn samples(t: (f64, f64), n: f64) -> (u64, u64) {
    let within = |k: f64| {
        if k < 0.0 {
            0.0
        } else if k > n {
            n
        } else {
            k
        }
    };
    let first = within(libm::floor(t.0 * n - 0.5) - 1.0);
    let end = within(libm::ceil(t.1 * n - 0.5) + 2.0);
    (first as u64, end as u64)
}

/// One pen's density, being filled.
struct Splat {
    /// The view's top left corner.
    origin: Point,
    px_per_mm: f64,
    width: usize,
    height: usize,
    /// The line's width, in pixels.
    line: f64,
    /// Sub-samples across it ([`across`]).
    across: f64,
    /// A dot's sub-samples a side, and the ink each one in its disc takes:
    /// made at the first dot ([`Splat::dot_grid`]).
    dot: Option<(u64, f64)>,
    density: Vec<f32>,
}

impl Splat {
    fn new(view: Rect, px_per_mm: u32, width_um: u32) -> Result<Splat, TooLarge> {
        let (width, height, pixels) = pixels(view, px_per_mm)?;
        let mut density = reserve(pixels, (width, height))?;
        density.resize(pixels, 0.0);
        let mut splat = Splat {
            origin: Point::new(view.x0, view.y0),
            px_per_mm: px_per_mm as f64,
            width: width as usize,
            height: height as usize,
            line: 0.0,
            across: 1.0,
            dot: None,
            density,
        };
        splat.line = splat.px(width_um as f64);
        splat.across = across(splat.line);
        Ok(splat)
    }

    /// Micrometres to pixels: the product, then the division, so a whole
    /// number of micrometres that makes a pixel boundary or centre lands on
    /// it exactly.
    fn px(&self, um: f64) -> f64 {
        um * self.px_per_mm / 1_000.0
    }

    /// A point in pixels from the view's top left corner.
    fn at(&self, p: Point) -> (f64, f64) {
        let dx = (p.x as i64 - self.origin.x as i64) as f64;
        let dy = (p.y as i64 - self.origin.y as i64) as f64;
        (self.px(dx), self.px(dy))
    }

    fn path(&mut self, points: &[Point]) {
        let first = points[0];
        if points.iter().all(|&p| p == first) {
            let (x, y) = self.at(first);
            self.dot(x, y);
        } else {
            for w in points.windows(2) {
                if w[0] != w[1] {
                    self.line(w[0], w[1]);
                }
            }
        }
    }

    /// A dot's sub-samples a side, n: as across a line, at most
    /// [`DOT_MOST`]. And the ink of each of those in its disc ([`chord`]):
    /// π/4·w² shared among them. Made once, at the first dot.
    fn dot_grid(&mut self) -> (u64, f64) {
        if let Some(grid) = self.dot {
            return grid;
        }
        let n = (if self.across > DOT_MOST { DOT_MOST } else { self.across }) as u64;
        // The rows pair up, j with n − 1 − j; a middle one (n odd) is whole.
        let mut count = n % 2 * n;
        for j in 0..n / 2 {
            let (i0, i1) = chord(n, j);
            count += 2 * (i1 - i0);
        }
        let w = self.line;
        let grid = (n, PI / 4.0 * w * w / count as f64);
        self.dot = Some(grid);
        grid
    }

    /// The pen's footprint at (x, y): π/4·w² of ink, shared by the
    /// sub-samples of a square w on a side that lie in its disc, row by row.
    fn dot(&mut self, x: f64, y: f64) {
        let (n, ink) = self.dot_grid();
        let (w, nf) = (self.line, n as f64);
        // Only the square's columns and rows near the image.
        let (mut columns, mut rows) = ((0.0, 1.0), (0.0, 1.0));
        if !clip(x - 0.5 * w, w, self.width, 1.0, &mut columns) || !clip(y - 0.5 * w, w, self.height, 1.0, &mut rows) {
            return;
        }
        let (i0, i1) = samples(columns, nf);
        let (j0, j1) = samples(rows, nf);
        for j in j0..j1 {
            let oy = ((j as f64 + 0.5) / nf - 0.5) * w;
            let (c0, c1) = chord(n, j);
            for i in i0.max(c0)..i1.min(c1) {
                let ox = ((i as f64 + 0.5) / nf - 0.5) * w;
                self.deposit(x + ox, y + oy, ink);
            }
        }
    }

    /// Splits the segment into n equal parts, about [`STEP`] long, and
    /// deposits each part's ink across the line at its middle.
    fn line(&mut self, a: Point, b: Point) {
        let (ax, ay) = self.at(a);
        let (bx, by) = self.at(b);
        let (dx, dy) = (bx - ax, by - ay);
        let um = a.dist(b);
        let len = self.px(um);
        let n = at_least_one(round_half_up(len / STEP));
        // The line's direction, from the exact differences in micrometres,
        // so the same wherever the view is.
        let u = ((b.x as i64 - a.x as i64) as f64 / um, (b.y as i64 - a.y as i64) as f64 / um);
        let ink = self.line * len / n / self.across;
        let Some((first, end)) = self.visible((ax, ay), (dx, dy), u, n) else {
            return;
        };
        for k in first..end {
            let t = (k as f64 + 0.5) / n;
            self.spread((ax + t * dx, ay + t * dy), (-u.1, u.0), ink);
        }
    }

    /// The samples k of n, at a + (k + ½)/n · d along a segment in
    /// direction `u`, whose ink may reach the image, with a sample more
    /// each way against rounding. The others would deposit nothing, so
    /// leaving them out changes no bit; it keeps the work to the image.
    ///
    /// A sample may reach the image if its centre is within the line's
    /// width and a pixel of it, on each axis (its sub-samples lie within
    /// half the width of the centre), and if it lies within the image's
    /// shadow on the line (its sub-samples go straight across, so beyond
    /// the shadow they miss the image, however wide the line).
    fn visible(&self, a: (f64, f64), d: (f64, f64), u: (f64, f64), n: f64) -> Option<(u64, u64)> {
        let mut t = (0.0, 1.0);
        let margin = 1.0 + self.line;
        if !clip(a.0, d.0, self.width, margin, &mut t) || !clip(a.1, d.1, self.height, margin, &mut t) {
            return None;
        }
        // The shadow: the image's corners (a pixel out) projected on the
        // line, from a, in pixels, and the segment's length the same way.
        let along = d.0 * u.0 + d.1 * u.1;
        if along > 0.0 {
            let (x0, x1) = ((-1.0 - a.0) * u.0, (self.width as f64 + 1.0 - a.0) * u.0);
            let (y0, y1) = ((-1.0 - a.1) * u.1, (self.height as f64 + 1.0 - a.1) * u.1);
            let (x0, x1) = if x0 < x1 { (x0, x1) } else { (x1, x0) };
            let (y0, y1) = if y0 < y1 { (y0, y1) } else { (y1, y0) };
            let (lo, hi) = ((x0 + y0) / along, (x1 + y1) / along);
            if lo > t.0 {
                t.0 = lo;
            }
            if hi < t.1 {
                t.1 = hi;
            }
            if t.0 > t.1 {
                return None;
            }
        }
        Some(samples(t, n))
    }

    /// Deposits a sample at `c`, on the line's centre: `across`
    /// sub-samples, each with `ink`, evenly spaced along `normal` from one
    /// side of the line to the other. Of many, only those near the image
    /// are visited; a few are cheaper to visit than to sort out.
    fn spread(&mut self, c: (f64, f64), normal: (f64, f64), ink: f64) {
        let (w, n) = (self.line, self.across);
        // Sub-sample m at c + s·normal, s = ((m + ½)/n − ½)·w: the line's
        // breadth from c − w/2·normal, by w·normal.
        let (dx, dy) = (w * normal.0, w * normal.1);
        let mut t = (0.0, 1.0);
        if n > FEW
            && (!clip(c.0 - 0.5 * dx, dx, self.width, 1.0, &mut t)
                || !clip(c.1 - 0.5 * dy, dy, self.height, 1.0, &mut t))
        {
            return;
        }
        let (first, end) = samples(t, n);
        for m in first..end {
            let s = ((m as f64 + 0.5) / n - 0.5) * w;
            self.deposit(c.0 + s * normal.0, c.1 + s * normal.1, ink);
        }
    }

    /// Spreads `ink` (px²) at (x, y) over the four pixels whose centres
    /// surround it, by bilinear weights; what falls beyond the image is
    /// lost.
    fn deposit(&mut self, x: f64, y: f64, ink: f64) {
        let (x, y) = (x - 0.5, y - 0.5);
        let (x0, y0) = (libm::floor(x), libm::floor(y));
        let touches = x0 >= -1.0 && x0 < self.width as f64 && y0 >= -1.0 && y0 < self.height as f64;
        if !touches {
            return;
        }
        let (fx, fy) = (x - x0, y - y0);
        let (i, j) = (x0 as i64, y0 as i64);
        self.add(i, j, ink * (1.0 - fx) * (1.0 - fy));
        self.add(i + 1, j, ink * fx * (1.0 - fy));
        self.add(i, j + 1, ink * (1.0 - fx) * fy);
        self.add(i + 1, j + 1, ink * fx * fy);
    }

    fn add(&mut self, i: i64, j: i64, ink: f64) {
        if i >= 0 && j >= 0 && (i as usize) < self.width && (j as usize) < self.height {
            let d = &mut self.density[j as usize * self.width + i as usize];
            *d = (*d as f64 + ink) as f32;
        }
    }
}

/// One channel's encoding: from an optical density on the paper to 8-bit
/// sRGB.
///
/// The value for a density `od` is `paper · exp(−od)`, encoded and rounded
/// half up: the number of values v = 1…255 whose lower edge, (v − ½)/255
/// decoded to linear light, the light reaches. It reaches edge e when
/// `od ≤ ln(paper / e)`. So the channel holds those 255 thresholds, and a
/// pixel takes a binary search, not an `exp` and a `pow` (on the Pi 1 they
/// cost about 2 µs a channel).
struct Channel {
    /// Decreasing: the most density at which each value v = 1…255 is
    /// still reached.
    thresholds: [f64; 255],
}

impl Channel {
    fn new(paper: u8) -> Channel {
        let paper = decode(paper as f64 / 255.0);
        let mut thresholds = [0.0; 255];
        for (v, t) in thresholds.iter_mut().enumerate() {
            let edge = decode((v as f64 + 0.5) / 255.0);
            *t = libm::log(paper / edge);
        }
        Channel { thresholds }
    }

    fn encode(&self, od: f64) -> u8 {
        self.thresholds.partition_point(|&t| od <= t) as u8
    }
}

/// sRGB's transfer function: an encoded value in [0, 1] to linear light.
fn decode(v: f64) -> f64 {
    if v <= 0.04045 { v / 12.92 } else { libm::pow((v + 0.055) / 1.055, 2.4) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::MAX_COORD;
    use crate::hash::{Fnv1a32, fnv1a32};
    use crate::profile::{Ink, Limits, Motion, PenProfile};
    use crate::rand::Mulberry32;
    use alloc::string::ToString;
    use alloc::vec;

    /// The inverse of [`decode`]: linear light to an encoded value.
    fn encode(l: f64) -> f64 {
        if l <= 0.003_130_8 { 12.92 * l } else { 1.055 * libm::pow(l, 1.0 / 2.4) - 0.055 }
    }

    /// The channel value the formula gives, before rounding.
    fn exact(paper: u8, od: f64) -> f64 {
        255.0 * encode(decode(paper as f64 / 255.0) * libm::exp(-od))
    }

    fn line(paths: &mut Paths, pen: Pen, a: (i32, i32), b: (i32, i32)) {
        paths.push(pen, &[Point::new(a.0, a.1), Point::new(b.0, b.1)]);
    }

    fn rnd(r: &mut Mulberry32, lo: i64, hi: i64) -> i64 {
        lo + (r.next_f64() * (hi - lo + 1) as f64) as i64
    }

    fn same_bits(a: &[f32], b: &[f32]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
    }

    /// 20 × 10 mm at 4 px/mm: pixels of 250 µm, centres at 125 + 250·k.
    const VIEW: Rect = Rect::mm(0, 0, 20, 10);

    /// A profile written out here, so that refitting [`Profile::a3`]'s
    /// assumed constants moves nothing in these tests. The preview reads
    /// only the paper and the pens: the paper and inks are S1's (the
    /// prototype's colours at one layer), with lines `widths` wide.
    fn profile(widths: [u32; 2]) -> Profile {
        let pen = |width_um, absorb| PenProfile { width_um, cap_um: 45_000, ink: Ink { absorb } };
        Profile {
            area: Rect::mm(0, 0, 420, 297),
            picture: Rect::mm(8, 8, 404, 281),
            caption: Rect::mm(8, 290, 404, 5),
            cell: 5_000,
            pens: vec![pen(widths[0], [2.395, 2.395, 2.391]), pen(widths[1], [2.700, 2.292, 0.496])],
            paper: [248, 247, 243],
            motion: Motion {
                draw: Limits { v: 50.0, a: 200.0 },
                travel: Limits { v: 60.0, a: 400.0 },
                junction_deviation: 0.05,
                pen_down: 0.12,
                pen_up: 0.12,
            },
            start: Point::new(0, 0),
            park: Point::new(0, 0),
        }
    }

    /// Lines two pixels wide at 4 px/mm.
    fn wide() -> Profile {
        profile([500, 500])
    }

    fn pixel(p: &Preview, x: u32, y: u32) -> [u8; 4] {
        let i = 4 * (y * p.width + x) as usize;
        [p.rgba[i], p.rgba[i + 1], p.rgba[i + 2], p.rgba[i + 3]]
    }

    /// Random paths around `view`, `extent` times its size: lines, dots,
    /// repeated points, and points exactly on its borders and corners.
    fn picture(r: &mut Mulberry32, view: Rect, count: usize, extent: f64) -> Paths {
        let (w, h) = (view.width() as f64, view.height() as f64);
        let coord = |r: &mut Mulberry32, from: i32, size: f64| {
            (from as f64 - (extent - 1.0) / 2.0 * size + r.next_f64() * extent * size) as i32
        };
        let mut paths = Paths::new();
        for _ in 0..count {
            let mut pts: Vec<Point> = Vec::new();
            for _ in 0..rnd(r, 1, 5) {
                let q = match rnd(r, 0, 5) {
                    0 => Point::new([view.x0, view.x1][rnd(r, 0, 1) as usize], coord(r, view.y0, h)),
                    1 => Point::new(coord(r, view.x0, w), [view.y0, view.y1][rnd(r, 0, 1) as usize]),
                    2 if !pts.is_empty() => *pts.last().unwrap(),
                    _ => Point::new(coord(r, view.x0, w), coord(r, view.y0, h)),
                };
                pts.push(q);
            }
            paths.push(rnd(r, 0, 1) as Pen, &pts);
        }
        paths
    }

    #[test]
    fn images_have_the_views_size() {
        assert_eq!(image_size(VIEW, 4), (80, 40));
        assert_eq!(image_size(Rect::mm(0, 0, 420, 297), 4), (1_680, 1_188));
        // Rounded down, and at least a pixel.
        assert_eq!(image_size(Rect::new(0, 0, 10_249, 0), 4), (40, 1));
        assert_eq!(image_size(Rect::new(5, 5, 0, 0), 4), (1, 1));
        assert_eq!(image_size(VIEW, 0), (1, 1));
        assert_eq!(image_size(Rect::new(i32::MIN, 0, i32::MAX, 1), u32::MAX), (u32::MAX, 4_294_967));
    }

    #[test]
    fn huge_images_are_refused() {
        // 4,096 × 2,048 px is the most.
        let most = Rect::mm(0, 0, 4_096, 2_048);
        assert_eq!(density(&Paths::new(), 0, 300, most, 1).map(|d| d.len()), Ok(1 << 23));
        let over = Rect::mm(0, 0, 4_097, 2_048);
        let refusal = TooLarge { width: 4_097, height: 2_048 };
        assert_eq!(density(&Paths::new(), 0, 300, over, 1), Err(refusal));
        assert_eq!(preview(&Paths::new(), &wide(), over, 1), Err(refusal));
        assert_eq!(
            refusal.to_string(),
            "an ink preview of 4097 × 2048 px is too large: at most 8388608 pixels, memory permitting"
        );
        // An A3 page at 8 px/mm fits, at 9 it doesn't.
        let a3 = Rect::mm(0, 0, 420, 297);
        assert!(pixels(a3, 8).is_ok() && pixels(a3, 9).is_err());
        assert!(preview(&Paths::new(), &wide(), Rect::new(i32::MIN, i32::MIN, i32::MAX, i32::MAX), u32::MAX).is_err());
        // Memory that can't be had is the same refusal.
        assert_eq!(reserve::<u8>(usize::MAX, (7, 8)), Err(TooLarge { width: 7, height: 8 }));
    }

    #[test]
    fn blank_paper_is_the_paper_colour() {
        let mut paths = Paths::new();
        // Lines and a dot far outside the view, and a pen the profile lacks.
        line(&mut paths, 0, (-50_000, -50_000), (-40_000, 5_000));
        paths.push(1, &[Point::new(100_000, 5_000)]);
        line(&mut paths, 9, (1_000, 1_000), (9_000, 9_000));
        let p = preview(&paths, &wide(), VIEW, 4).unwrap();
        assert_eq!((p.width, p.height, p.rgba.len()), (80, 40, 80 * 40 * 4));
        assert!(p.rgba.as_chunks::<4>().0.iter().all(|px| *px == [248, 247, 243, 255]));
        assert_eq!(preview(&Paths::new(), &wide(), VIEW, 4).unwrap(), p);
    }

    #[test]
    fn a_line_has_density_one_inside_its_width() {
        // Row 4 (y = 4.5 px), from x = 4 px to 16 px: 24 samples along. Two
        // pixels wide: 4 sub-samples across, at y = 3.75, 4.25, 4.75, 5.25.
        let mut paths = Paths::new();
        line(&mut paths, 0, (1_000, 1_125), (4_000, 1_125));
        let d = density(&paths, 0, 500, VIEW, 4).unwrap();
        // Along: 1 inside; at the ends, the bilinear spread of the first and
        // last samples, 7/8 in the end pixels, 1/8 beyond them. Across: the
        // middle row whole, half in the rows either side.
        let along = |x| match x {
            5..=14 => 1.0,
            4 | 15 => 0.875,
            3 | 16 => 0.125,
            _ => 0.0,
        };
        let across = |y| match y {
            4 => 1.0,
            3 | 5 => 0.5,
            _ => 0.0,
        };
        for x in 0..80 {
            for y in 0..40 {
                let v = d[y * 80 + x];
                assert_eq!(v, along(x) * across(y), "({x}, {y})");
            }
        }
        // The other pen's lines aren't this pen's.
        assert!(density(&paths, 1, 500, VIEW, 4).unwrap().iter().all(|&v| v == 0.0));
    }

    #[test]
    fn a_line_keeps_its_width_at_any_resolution() {
        // A 0.3 mm line along a row of pixel centres: across it, the ink adds
        // up to its width, and where it is whole it is one layer, whatever
        // the pixels' size (the prototype put it all in one row).
        let black = wide().pens[0].ink.absorb;
        let one_layer = Channel::new(248).encode(black[0]);
        for ppm in [2u32, 4, 10, 20] {
            let view = Rect::mm(0, 0, 10, 4);
            let (w, h) = image_size(view, ppm);
            let row = h / 2;
            let y = ((row as f64 + 0.5) * 1_000.0 / ppm as f64) as i32;
            let mut paths = Paths::new();
            line(&mut paths, 0, (1_000, y), (9_000, y));
            let d = density(&paths, 0, 300, view, ppm).unwrap();
            let column: Vec<f32> = (0..h).map(|j| d[(j * w + w / 2) as usize]).collect();
            let total: f64 = column.iter().map(|&v| v as f64).sum();
            assert!((total - 0.3 * ppm as f64).abs() < 1e-6, "{ppm} px/mm: {column:?}");
            assert!(column.iter().all(|&v| v <= 1.0), "{ppm} px/mm: {column:?}");
            if ppm >= 10 {
                // 3 and 6 px wide: whole in the middle row (10 px/mm) and
                // in the five middle rows (20 px/mm).
                let whole = column.iter().filter(|&&v| v == 1.0).count();
                assert_eq!(whole, if ppm == 10 { 1 } else { 5 }, "{column:?}");
                let profile = profile([300, 300]);
                let p = preview(&paths, &profile, view, ppm).unwrap();
                assert_eq!(pixel(&p, w / 2, row)[0], one_layer);
            }
        }
    }

    #[test]
    fn one_layer_has_the_prototypes_colour() {
        // ink.js at one layer: paper · exp(−absorb) on the encoded values,
        // with black's absorb 1.1 and blue's (1.25, 1.05, 0.22).
        let prototype = [[1.1, 1.1, 1.1], [1.25, 1.05, 0.22]];
        for (pen, absorb) in prototype.iter().enumerate() {
            let mut paths = Paths::new();
            line(&mut paths, pen as Pen, (1_000, 1_125), (4_000, 1_125));
            let p = preview(&paths, &wide(), VIEW, 4).unwrap();
            for x in 5..=14 {
                let px = pixel(&p, x, 4);
                for c in 0..3 {
                    let expected = [248.0, 247.0, 243.0][c] * libm::exp(-absorb[c]);
                    assert!((px[c] as f64 - expected).abs() <= 1.0, "pen {pen}, channel {c}: {px:?}, {expected}");
                }
                assert_eq!(px[3], 255);
            }
        }
        // Black: 248·e^(−1.1) ≈ 82.6.
        let mut paths = Paths::new();
        line(&mut paths, 0, (1_000, 1_125), (4_000, 1_125));
        let px = pixel(&preview(&paths, &wide(), VIEW, 4).unwrap(), 9, 4);
        assert!((82..=83).contains(&px[0]), "{px:?}");
    }

    #[test]
    fn stacked_lines_darken_monotonically() {
        let mut paths = Paths::new();
        let mut last = [255u8; 4];
        for layers in 0..12 {
            let p = preview(&paths, &wide(), VIEW, 4).unwrap();
            let px = pixel(&p, 9, 4);
            for c in 0..3 {
                assert!(px[c] <= last[c], "{layers} layers: {px:?} after {last:?}");
            }
            // Visibly darker with each of the first layers.
            if layers > 0 && layers <= 4 {
                assert!(px[0] < last[0] && px[1] < last[1], "{layers} layers");
            }
            last = px;
            line(&mut paths, 0, (1_000, 1_125), (4_000, 1_125));
        }
        assert!(last[0] < 5, "{last:?}");
    }

    #[test]
    fn two_pens_combine_multiplicatively() {
        // Pen 0 along row 4, pen 1 down column 9: they cross at (9, 4).
        let mut paths = Paths::new();
        line(&mut paths, 0, (1_000, 1_125), (4_000, 1_125));
        line(&mut paths, 1, (2_375, 0), (2_375, 3_000));
        let profile = wide();
        let p = preview(&paths, &profile, VIEW, 4).unwrap();
        let d0 = density(&paths, 0, 500, VIEW, 4).unwrap();
        let d1 = density(&paths, 1, 500, VIEW, 4).unwrap();
        for (x, y) in [(9, 4), (6, 4), (9, 8), (20, 20), (10, 5)] {
            let i = (y * 80 + x) as usize;
            let px = pixel(&p, x, y);
            for c in 0..3 {
                // paper · exp(−a₀d₀) · exp(−a₁d₁), rounded correctly.
                let t0 = libm::exp(-profile.pens[0].ink.absorb[c] * d0[i] as f64);
                let t1 = libm::exp(-profile.pens[1].ink.absorb[c] * d1[i] as f64);
                let paper = decode(profile.paper[c] as f64 / 255.0);
                let expected = 255.0 * encode(paper * t0 * t1);
                assert!((px[c] as f64 - expected).abs() <= 0.5 + 1e-9, "({x}, {y}) {c}: {px:?}, {expected}");
            }
        }
        // Where they cross, darker than either alone.
        let (both, one, other) = (pixel(&p, 9, 4), pixel(&p, 6, 4), pixel(&p, 9, 8));
        for c in 0..3 {
            assert!(both[c] < one[c] && both[c] < other[c], "{both:?}, {one:?}, {other:?}");
        }
    }

    #[test]
    fn the_encoding_is_the_formula_rounded_half_up() {
        let mut r = Mulberry32::new(5);
        for paper in [0u8, 1, 10, 128, 243, 247, 248, 255] {
            let channel = Channel::new(paper);
            assert_eq!(channel.encode(0.0), paper);
            for _ in 0..2_000 {
                let od = r.next_f64() * 8.0 * r.next_f64();
                let exact = exact(paper, od);
                let near_a_half = (exact - libm::floor(exact) - 0.5).abs() < 1e-9;
                if !near_a_half {
                    assert_eq!(channel.encode(od) as f64, libm::floor(exact + 0.5), "paper {paper}, od {od}");
                }
            }
            assert_eq!(channel.encode(1e9), 0);
        }
    }

    #[test]
    fn a_dot_deposits_its_area() {
        // 0.3 mm wide at 10 px/mm: 3 px, π/4·9 px², over the 32 of 6 × 6
        // sub-samples that lie in its disc (the square less 4 at each
        // corner).
        let view = Rect::mm(0, 0, 5, 5);
        let area = PI / 4.0 * 9.0;
        for (x, y) in [(2_050, 2_050), (2_013, 2_777), (1, 1), (5_000, 0)] {
            let mut paths = Paths::new();
            paths.push(0, &[Point::new(x, y)]);
            let d = density(&paths, 0, 300, view, 10).unwrap();
            let total: f64 = d.iter().map(|&v| v as f64).sum();
            if (x, y) == (2_050, 2_050) {
                // On a pixel's centre. There, 4 px² of sub-samples' share
                // (each holds π/4·9/32 px²); 2 px out, the outer column's
                // middle 4 rows, at a quarter. Blurred over the pixels
                // around: 5 × 5 less the corners, which the disc misses.
                assert!((d[20 * 50 + 20] as f64 - 9.0 * PI / 32.0).abs() < 1e-6);
                assert!((d[18 * 50 + 20] as f64 - 9.0 * PI / 256.0).abs() < 1e-6);
                assert_eq!(d.iter().filter(|&&v| v > 0.0).count(), 21);
                assert_eq!(d[18 * 50 + 18], 0.0);
            }
            if view.inset(300).contains(Point::new(x, y)) {
                assert!((total - area).abs() < 1e-5, "{total}");
            } else {
                assert!(total < area, "{total}");
            }
        }
        // A path whose points are all the same is a dot too.
        let mut paths = Paths::new();
        paths.push(0, &[Point::new(2_050, 2_050); 3]);
        let total: f64 = density(&paths, 0, 300, view, 10).unwrap().iter().map(|&v| v as f64).sum();
        assert!((total - area).abs() < 1e-5, "{total}");
        // Under 0.75 px wide, all of it at the point.
        let mut paths = Paths::new();
        paths.push(0, &[Point::new(2_250, 2_250)]);
        let d = density(&paths, 0, 300, view, 2).unwrap();
        assert!((d[4 * 10 + 4] as f64 - PI / 4.0 * 0.36).abs() < 1e-7);
    }

    #[test]
    fn a_dot_is_a_disc() {
        // The rows' chords are the sub-samples with u² + v² ≤ n², counted
        // one by one.
        for n in 1..=150u64 {
            let mut count = 0;
            for j in 0..n {
                let v = (2 * j + 1) as i64 - n as i64;
                let inside: Vec<u64> =
                    (0..n).filter(|&i| ((2 * i + 1) as i64 - n as i64).pow(2) + v * v <= (n * n) as i64).collect();
                let (i0, i1) = chord(n, j);
                assert!(i0 < i1 && inside == (i0..i1).collect::<Vec<_>>(), "n {n}, row {j}");
                count += i1 - i0;
            }
            // Up to 3 a side, the whole square.
            assert!(n > 3 || count == n * n, "n {n}");
            assert!(n <= 3 || count < n * n, "n {n}");
        }
        // The root, exact around every square up to the largest dot's n².
        let mut r = Mulberry32::new(8);
        for k in (0..=65_536u64).step_by(97).chain([1, 2, 3, 65_535, 65_536]) {
            for x in [k * k, k * k + 1, k * k + k, (k * k).saturating_sub(1), rnd(&mut r, 0, 1 << 32) as u64] {
                assert_eq!(isqrt(x), x.isqrt(), "{x}");
            }
        }
        // The largest: the middle row whole, the first row's chord short.
        let n = DOT_MOST as u64;
        assert_eq!(chord(n, n / 2), (0, n));
        assert_eq!(chord(n, 0), (n / 2 - 181, n / 2 + 181));
        // 0.3 mm at 100 px/mm: 30 px across, 60 sub-samples a side. One
        // layer inside, to 0.3 %; nothing at the square's corners; all of
        // the dot's area.
        let view = Rect::mm(0, 0, 1, 1);
        let mut paths = Paths::new();
        paths.push(0, &[Point::new(500, 500)]);
        let d = density(&paths, 0, 300, view, 100).unwrap();
        let at = |x: usize, y: usize| d[y * 100 + x] as f64;
        for (x, y) in [(50, 50), (40, 45), (37, 50), (50, 62), (59, 59)] {
            assert!((at(x, y) - 1.0).abs() < 0.003, "({x}, {y}): {}", at(x, y));
        }
        for (x, y) in [(36, 36), (63, 36), (36, 63), (63, 63), (39, 37)] {
            assert_eq!(at(x, y), 0.0, "({x}, {y})");
        }
        let total: f64 = d.iter().map(|&v| v as f64).sum();
        assert!((total - PI / 4.0 * 900.0).abs() < 1e-3, "{total}");
        // A dot many kilometres wide, its sub-samples kept to 65,536 a side:
        // quick, and no more ink than it holds.
        let tiny = Rect::new(-500, -500, 500, 500);
        let d = density(&paths, 0, u32::MAX, tiny, 100).unwrap();
        let total: f64 = d.iter().map(|&v| v as f64).sum();
        assert!(total.is_finite() && total <= 100.0 * 100.0 * 1.01, "{total}");
    }

    #[test]
    fn lines_across_the_edge_and_outside_dont_panic() {
        let mut paths = Paths::new();
        let m = MAX_COORD;
        line(&mut paths, 0, (-5_000, 5_125), (25_000, 5_125));
        line(&mut paths, 0, (10_000, -3_000), (10_000, 13_000));
        line(&mut paths, 0, (-m, -m), (m, m));
        line(&mut paths, 0, (m, -m), (-m, m));
        line(&mut paths, 0, (-m, 1_000), (-m + 1, 1_000));
        line(&mut paths, 0, (30_000, 30_000), (40_000, 40_000));
        paths.push(0, &[Point::new(m, m)]);
        paths.push(0, &[Point::new(-m, 125)]);
        let profile = wide();
        for view in [VIEW, Rect::new(5, 5, 0, 0), Rect::new(-m, -m, -m + 1_000, -m + 1_000)] {
            for ppm in [0, 1, 4] {
                let d = density(&paths, 0, 500, view, ppm).unwrap();
                assert!(d.iter().all(|v| v.is_finite() && *v >= 0.0));
                let p = preview(&paths, &profile, view, ppm).unwrap();
                assert_eq!(p.rgba.len() as u32, 4 * p.width * p.height);
            }
        }
        // Inside, the line across the view is whole.
        let d = density(&paths, 0, 500, VIEW, 4).unwrap();
        assert_eq!(d[20 * 80 + 5], 1.0);
        // A tiny view at a high resolution: the line, two kilometres long,
        // has 4·10¹¹ samples there, and is 100 px wide; only the samples and
        // sub-samples near the view are visited (all of them would take
        // hours).
        let tiny = Rect::new(0, 0, 1, 1);
        let mut long = Paths::new();
        line(&mut long, 0, (-m, 0), (m, 1));
        let d = density(&long, 0, 1, tiny, 100_000).unwrap();
        assert_eq!(d.len(), 100 * 100);
        assert!(d.iter().any(|&v| v > 0.0));
    }

    #[test]
    fn extreme_calls_neither_panic_nor_hang() {
        // Views at i32's limits, resolutions and widths from 0 to u32::MAX,
        // lines across the whole coordinate range, a pen the profile lacks,
        // no pens, odd inks.
        let m = MAX_COORD;
        let mut paths = Paths::new();
        paths.push(0, &[Point::new(-m, -m), Point::new(m, m)]);
        paths.push(0, &[Point::new(-m, m), Point::new(m, -m), Point::new(m, m), Point::new(-m, -m)]);
        paths.push(1, &[Point::new(0, 0)]);
        paths.push(1, &[Point::new(m, m); 4]);
        paths.push(0, &[Point::new(0, 0)]);
        paths.push(0, &[Point::new(m, -m)]);
        paths.push(200, &[Point::new(0, 0), Point::new(10, 10)]);
        let profile = wide();
        for view in [
            Rect::new(0, 0, 0, 0),
            Rect::new(-1, -1, 1, 1),
            Rect::new(-100, -100, 100, 100),
            Rect::new(i32::MIN, i32::MIN, i32::MIN, i32::MIN),
            Rect::new(i32::MAX, i32::MAX, i32::MAX, i32::MAX),
            Rect::new(i32::MAX, i32::MAX, i32::MIN, i32::MIN),
            Rect::new(-m, -m, m, -m + 1),
            Rect::new(-m, 0, m, 0),
        ] {
            for ppm in [0, 1, 1_000, 1_000_000, u32::MAX] {
                let (w, h) = image_size(view, ppm);
                let pixels = w as u64 * h as u64;
                if pixels > MAX_PIXELS {
                    assert_eq!(density(&paths, 0, 300, view, ppm), Err(TooLarge { width: w, height: h }));
                    continue;
                }
                for width in [0, 1, 300, u32::MAX] {
                    // A wide line inks every pixel it covers four times a
                    // pixel, slow on the big images in a debug build: they
                    // get the lines under a pixel wide.
                    if pixels > 1 << 16 && across(width as f64 * ppm as f64 / 1_000.0) > 1.0 {
                        continue;
                    }
                    let d = density(&paths, 0, width, view, ppm).unwrap();
                    assert_eq!(d.len() as u64, pixels);
                    assert!(d.iter().all(|v| !v.is_nan() && *v >= 0.0), "{view:?} at {ppm}, width {width}");
                }
                if pixels <= 1 << 16 {
                    let p = preview(&paths, &profile, view, ppm).unwrap();
                    assert_eq!(p.rgba.len() as u64, 4 * pixels);
                }
            }
        }
        let mut bare = wide();
        bare.pens.clear();
        let p = preview(&paths, &bare, Rect::mm(0, 0, 2, 2), 4).unwrap();
        assert!(p.rgba.as_chunks::<4>().0.iter().all(|px| *px == [248, 247, 243, 255]));
        let mut odd = wide();
        odd.pens[0].ink.absorb = [f64::NAN, f64::INFINITY, -1.0];
        odd.paper = [0, 255, 128];
        let p = preview(&paths, &odd, Rect::new(-1_000, -1_000, 1_000, 1_000), 4).unwrap();
        assert_eq!(p.rgba.len(), 4 * 8 * 8);
    }

    #[test]
    fn total_ink_is_the_lines_area_at_any_resolution() {
        // Random lines well inside the view: their ink, in mm², is their
        // length times the pen's width, whatever the pixels' size.
        let mut r = Mulberry32::new(7);
        let mut paths = Paths::new();
        let mut area = 0.0;
        for _ in 0..40 {
            let mut q =
                || Point::new(2_000 + (r.next_f64() * 16_000.0) as i32, 2_000 + (r.next_f64() * 6_000.0) as i32);
            let pts = [q(), q(), q()];
            paths.push(0, &pts);
            area += paths.path(paths.len() - 1).length() / 1_000.0 * 0.3;
        }
        for ppm in [1, 2, 4, 8, 13, 20] {
            let d = density(&paths, 0, 300, VIEW, ppm).unwrap();
            let total: f64 = d.iter().map(|&v| v as f64).sum();
            let mm2 = total / (ppm * ppm) as f64;
            assert!((mm2 - area).abs() < 1e-5 * area, "{ppm} px/mm: {mm2} mm², {area} mm²");
        }
    }

    #[test]
    fn the_picture_and_the_view_move_together() {
        // Moved by the same offset, the picture looks the same in the view,
        // to the bit.
        let mut r = Mulberry32::new(21);
        let view = Rect::new(1_234, -5_678, 21_234, 4_322);
        let paths = picture(&mut r, view, 60, 1.3);
        let (dx, dy) = (-123_457, 98_765);
        let mut moved = Paths::new();
        for p in paths.iter() {
            let pts: Vec<Point> = p.points.iter().map(|q| Point::new(q.x + dx, q.y + dy)).collect();
            moved.push(p.pen, &pts);
        }
        let there = Rect::new(view.x0 + dx, view.y0 + dy, view.x1 + dx, view.y1 + dy);
        for ppm in [1, 3, 4, 7, 20] {
            for (pen, width) in [(0, 300), (1, 2_000)] {
                let a = density(&paths, pen, width, view, ppm).unwrap();
                let b = density(&moved, pen, width, there, ppm).unwrap();
                assert!(same_bits(&a, &b), "{ppm} px/mm, pen {pen}");
                assert!(a.iter().any(|&v| v > 0.0));
            }
        }
    }

    #[test]
    fn repeated_points_add_nothing() {
        let p = Point::new;
        let (a, b, c) = (p(1_000, 1_125), p(4_321, 2_000), p(3_000, 9_000));
        let cases: [(&[Point], &[Point]); 4] =
            [(&[a, a, b], &[a, b]), (&[a, b, b, c], &[a, b, c]), (&[a, b, b], &[a, b]), (&[a, a, a], &[a])];
        for (with, without) in cases {
            for (ppm, width) in [(2, 300), (3, 300), (4, 500), (10, 300)] {
                let (mut x, mut y) = (Paths::new(), Paths::new());
                x.push(0, with);
                y.push(0, without);
                let (dx, dy) = (density(&x, 0, width, VIEW, ppm).unwrap(), density(&y, 0, width, VIEW, ppm).unwrap());
                assert!(same_bits(&dx, &dy), "{with:?} at {ppm} px/mm");
            }
        }
    }

    /// The prototype's splat as it was before the spreading (2026-12-04):
    /// all of a sample's ink on the line's centre.
    fn prototype(paths: &Paths, pen: Pen, width_um: u32, view: Rect, px_per_mm: u32) -> Vec<f32> {
        struct Before {
            origin: Point,
            px_per_mm: f64,
            width: usize,
            height: usize,
            density: Vec<f32>,
        }
        impl Before {
            fn px(&self, um: f64) -> f64 {
                um * self.px_per_mm / 1_000.0
            }
            fn at(&self, p: Point) -> (f64, f64) {
                let dx = (p.x as i64 - self.origin.x as i64) as f64;
                let dy = (p.y as i64 - self.origin.y as i64) as f64;
                (self.px(dx), self.px(dy))
            }
            fn path(&mut self, points: &[Point], width_px: f64) {
                let first = points[0];
                if points.iter().all(|&p| p == first) {
                    let (x, y) = self.at(first);
                    self.deposit(x, y, PI / 4.0 * width_px * width_px);
                } else {
                    for w in points.windows(2) {
                        if w[0] != w[1] {
                            self.line(w[0], w[1], width_px);
                        }
                    }
                }
            }
            fn line(&mut self, a: Point, b: Point, width_px: f64) {
                let (ax, ay) = self.at(a);
                let (bx, by) = self.at(b);
                let (dx, dy) = (bx - ax, by - ay);
                let len = self.px(a.dist(b));
                let n = round_half_up(len / STEP);
                let n = if n < 1.0 { 1.0 } else { n };
                let ink = width_px * len / n;
                let Some((first, end)) = self.visible(ax, ay, dx, dy, n) else {
                    return;
                };
                for k in first..end {
                    let t = (k as f64 + 0.5) / n;
                    self.deposit(ax + t * dx, ay + t * dy, ink);
                }
            }
            fn visible(&self, ax: f64, ay: f64, dx: f64, dy: f64, n: f64) -> Option<(u64, u64)> {
                let (mut t0, mut t1) = (0.0, 1.0);
                for (p, d, size) in [(ax, dx, self.width), (ay, dy, self.height)] {
                    let (lo, hi) = (-1.0, size as f64 + 1.0);
                    if d == 0.0 {
                        if p < lo || p > hi {
                            return None;
                        }
                    } else {
                        let (u, v) = ((lo - p) / d, (hi - p) / d);
                        let (u, v) = if u < v { (u, v) } else { (v, u) };
                        if u > t0 {
                            t0 = u;
                        }
                        if v < t1 {
                            t1 = v;
                        }
                    }
                }
                if t0 > t1 {
                    return None;
                }
                let within = |k: f64| {
                    if k < 0.0 {
                        0.0
                    } else if k > n {
                        n
                    } else {
                        k
                    }
                };
                let first = within(libm::floor(t0 * n - 0.5) - 1.0);
                let end = within(libm::ceil(t1 * n - 0.5) + 2.0);
                Some((first as u64, end as u64))
            }
            fn deposit(&mut self, x: f64, y: f64, ink: f64) {
                let (x, y) = (x - 0.5, y - 0.5);
                let (x0, y0) = (libm::floor(x), libm::floor(y));
                let touches = x0 >= -1.0 && x0 < self.width as f64 && y0 >= -1.0 && y0 < self.height as f64;
                if !touches {
                    return;
                }
                let (fx, fy) = (x - x0, y - y0);
                let (i, j) = (x0 as i64, y0 as i64);
                self.add(i, j, ink * (1.0 - fx) * (1.0 - fy));
                self.add(i + 1, j, ink * fx * (1.0 - fy));
                self.add(i, j + 1, ink * (1.0 - fx) * fy);
                self.add(i + 1, j + 1, ink * fx * fy);
            }
            fn add(&mut self, i: i64, j: i64, ink: f64) {
                if i >= 0 && j >= 0 && (i as usize) < self.width && (j as usize) < self.height {
                    let d = &mut self.density[j as usize * self.width + i as usize];
                    *d = (*d as f64 + ink) as f32;
                }
            }
        }
        let (w, h) = image_size(view, px_per_mm);
        let mut s = Before {
            origin: Point::new(view.x0, view.y0),
            px_per_mm: px_per_mm as f64,
            width: w as usize,
            height: h as usize,
            density: vec![0.0; w as usize * h as usize],
        };
        let width_px = s.px(width_um as f64);
        for p in paths.iter().filter(|p| p.pen == pen) {
            s.path(p.points, width_px);
        }
        s.density
    }

    #[test]
    fn thin_lines_are_the_prototypes_splat_bit_for_bit() {
        // Under 0.75 px wide, one sub-sample: nothing changes.
        assert_eq!((across(0.749_999), across(0.75)), (1.0, 2.0));
        let mut r = Mulberry32::new(31);
        for round in 0..40 {
            let view = Rect::new(
                rnd(&mut r, -30_000, 30_000) as i32,
                rnd(&mut r, -30_000, 30_000) as i32,
                rnd(&mut r, 30_001, 60_000) as i32,
                rnd(&mut r, 30_001, 50_000) as i32,
            );
            let paths = picture(&mut r, view, 60, 1.5);
            let ppm = [1, 2][round % 2];
            for width in [0, 1, 300, 350, 374] {
                assert_eq!(across(width as f64 * ppm as f64 / 1_000.0), 1.0);
                for pen in 0..2 {
                    let d = density(&paths, pen, width, view, ppm).unwrap();
                    let e = prototype(&paths, pen, width, view, ppm);
                    assert!(same_bits(&d, &e), "round {round}, {ppm} px/mm, width {width}, pen {pen}");
                    assert!(pen == 1 || width == 0 || d.iter().any(|&v| v > 0.0));
                }
            }
        }
    }

    /// Which samples [`reference`] visits.
    #[derive(Clone, Copy)]
    enum Visit {
        /// Every sample, and every sub-sample.
        All,
        /// Those within `margin` px of the image by its own clip (wider than
        /// the module's), and `extra` more each way.
        Near { margin: f64, extra: f64 },
    }

    /// The shape [`reference`] spreads a dot over.
    #[derive(Clone, Copy, PartialEq)]
    enum Dot {
        /// The module doc's: the sub-samples within w/2 of the point.
        Disc,
        /// Before 2026-12-04: every sub-sample of the square.
        Square,
    }

    /// The splat as the module doc states it, written again: every sample
    /// and sub-sample, or those near the image.
    fn reference(paths: &Paths, pen: Pen, width_um: u32, view: Rect, ppm: u32, visit: Visit, dot: Dot) -> Vec<f32> {
        let (w, h) = image_size(view, ppm);
        let (w, h) = (w as usize, h as usize);
        let mut d = vec![0f32; w * h];
        let ppm = ppm as f64;
        let px = |um: f64| um * ppm / 1_000.0;
        let at = |p: Point| (px((p.x as i64 - view.x0 as i64) as f64), px((p.y as i64 - view.y0 as i64) as f64));
        let width = px(width_um as f64);
        let across = {
            let n = round_half_up(width / 0.5);
            if n < 1.0 { 1.0 } else { n }
        };
        let offset = |m: u64, n: f64| ((m as f64 + 0.5) / n - 0.5) * width;
        // A dot: n a side, at most 65,536 for a disc, and which sub-samples
        // lie in it, by u² + v² ≤ n² in halves of their spacing.
        let dot_n = if dot == Dot::Disc && across > 65_536.0 { 65_536.0 } else { across };
        let inside = |i: u64, j: u64| {
            let n = dot_n as i128;
            let (u, v) = (2 * i as i128 + 1 - n, 2 * j as i128 + 1 - n);
            dot == Dot::Square || u * u + v * v <= n * n
        };
        // Their count, walking the disc's edge: from the top row (v = 1 − n)
        // to the middle, the widest u in the row only grows, a row holds
        // the u from −u to u (u + 1 of them), and the bottom half mirrors
        // the top.
        let count = if dot == Dot::Square {
            dot_n * dot_n
        } else {
            let n = dot_n as i64;
            let (mut u, mut half) = (1 - n % 2, 0);
            for v in (1..n).rev().step_by(2) {
                while (u + 2) * (u + 2) + v * v <= n * n {
                    u += 2;
                }
                half += u + 1;
            }
            (2 * half + n % 2 * n) as f64
        };
        let mut put = |x: f64, y: f64, ink: f64| {
            let (x, y) = (x - 0.5, y - 0.5);
            let (xi, yi) = (libm::floor(x), libm::floor(y));
            if !(xi >= -1.0 && xi < w as f64 && yi >= -1.0 && yi < h as f64) {
                return;
            }
            let (fx, fy) = (x - xi, y - yi);
            let (i, j) = (xi as i64, yi as i64);
            for (ii, jj, v) in [
                (i, j, ink * (1.0 - fx) * (1.0 - fy)),
                (i + 1, j, ink * fx * (1.0 - fy)),
                (i, j + 1, ink * (1.0 - fx) * fy),
                (i + 1, j + 1, ink * fx * fy),
            ] {
                if ii >= 0 && jj >= 0 && (ii as usize) < w && (jj as usize) < h {
                    let c = &mut d[jj as usize * w + ii as usize];
                    *c = (*c as f64 + v) as f32;
                }
            }
        };
        // The k of n at p + (k + ½)/n · v (2-D) that Visit picks, given the
        // margin around the image.
        let pick = |p: (f64, f64), v: (f64, f64), n: f64, grow: f64, shadow: Option<(f64, f64)>| -> (u64, u64) {
            let Visit::Near { margin, extra } = visit else {
                return (0, n as u64);
            };
            let (mut lo, mut hi) = (0.0f64, 1.0f64);
            for (p, v, size) in [(p.0, v.0, w as f64), (p.1, v.1, h as f64)] {
                let (a, b) = (-margin - grow, size + margin + grow);
                if v == 0.0 {
                    if p < a || p > b {
                        return (0, 0);
                    }
                    continue;
                }
                let (s, t) = ((a - p) / v, (b - p) / v);
                let (s, t) = if s < t { (s, t) } else { (t, s) };
                if s > lo {
                    lo = s;
                }
                if t < hi {
                    hi = t;
                }
            }
            if let Some(u) = shadow {
                // Along the line, within the image's extent along it.
                let along = v.0 * u.0 + v.1 * u.1;
                let ends = |p: f64, u: f64, size: f64| {
                    let (a, b) = ((-margin - p) * u, (size + margin - p) * u);
                    if a < b { (a, b) } else { (b, a) }
                };
                let ((x0, x1), (y0, y1)) = (ends(p.0, u.0, w as f64), ends(p.1, u.1, h as f64));
                if (x0 + y0) / along > lo {
                    lo = (x0 + y0) / along;
                }
                if (x1 + y1) / along < hi {
                    hi = (x1 + y1) / along;
                }
            }
            if lo > hi {
                return (0, 0);
            }
            ((lo * n - extra).clamp(0.0, n) as u64, (hi * n + extra).clamp(0.0, n) as u64)
        };
        for p in paths.iter().filter(|p| p.pen == pen) {
            if p.points.iter().all(|&q| q == p.points[0]) {
                let (x, y) = at(p.points[0]);
                let ink = PI / 4.0 * width * width / count;
                let (i0, i1) = pick((x - 0.5 * width, 0.0), (width, 0.0), dot_n, 0.0, None);
                let (j0, j1) = pick((0.0, y - 0.5 * width), (0.0, width), dot_n, 0.0, None);
                for j in j0..j1 {
                    for i in i0..i1 {
                        if inside(i, j) {
                            put(x + offset(i, dot_n), y + offset(j, dot_n), ink);
                        }
                    }
                }
                continue;
            }
            for s in p.points.windows(2) {
                if s[0] == s[1] {
                    continue;
                }
                let ((ax, ay), (bx, by)) = (at(s[0]), at(s[1]));
                let um = s[0].dist(s[1]);
                let len = px(um);
                let n = round_half_up(len / 0.5);
                let n = if n < 1.0 { 1.0 } else { n };
                let (ux, uy) =
                    ((s[1].x as i64 - s[0].x as i64) as f64 / um, (s[1].y as i64 - s[0].y as i64) as f64 / um);
                let ink = width * len / n / across;
                // Along: a centre within the width of the image, and within
                // the image's shadow on the line.
                let (k0, k1) = pick((ax, ay), (bx - ax, by - ay), n, width, Some((ux, uy)));
                for k in k0..k1 {
                    let t = (k as f64 + 0.5) / n;
                    let (cx, cy) = (ax + t * (bx - ax), ay + t * (by - ay));
                    let from = (cx - 0.5 * width * -uy, cy - 0.5 * width * ux);
                    let (m0, m1) = pick(from, (width * -uy, width * ux), across, 0.0, None);
                    for m in m0..m1 {
                        let o = offset(m, across);
                        put(cx + o * -uy, cy + o * ux, ink);
                    }
                }
            }
        }
        d
    }

    #[test]
    fn the_density_is_the_reference_bit_for_bit() {
        // Every sample and sub-sample visited, against `density`: random
        // pictures with dots, repeated points, segments along the borders
        // and through the corners, views off the origin, from 1 to 37 px/mm
        // and from no width to 12 px.
        let mut r = Mulberry32::new(99);
        let cases = [
            (1, 300),
            (2, 350),
            (3, 300),
            (4, 2_000),
            (7, 350),
            (10, 300),
            (13, 1),
            (37, 300),
            (20, 0),
            (5, 300),
            (8, 300),
        ];
        let (mut small, mut larger) = (0, 0);
        for round in 0..55 {
            let (ppm, width) = cases[round % cases.len()];
            // Some 40 to 120 px a side.
            let side = |r: &mut Mulberry32| (rnd(r, 40, 120) * 1_000 / ppm as i64) as i32;
            let (x0, y0) = (rnd(&mut r, -30_000, 30_000) as i32, rnd(&mut r, -30_000, 30_000) as i32);
            let view = Rect::new(x0, y0, x0 + side(&mut r), y0 + side(&mut r));
            let paths = picture(&mut r, view, 30, 1.5);
            for pen in 0..2 {
                let d = density(&paths, pen, width, view, ppm).unwrap();
                let e = reference(&paths, pen, width, view, ppm, Visit::All, Dot::Disc);
                assert!(same_bits(&d, &e), "round {round}, pen {pen}, {ppm} px/mm, width {width}, {view:?}");
                // Up to 3 sub-samples a side (dots under 1.75 px wide), the
                // disc is the whole square: the bits from before the disc.
                let square = reference(&paths, pen, width, view, ppm, Visit::All, Dot::Square);
                if across(width as f64 * ppm as f64 / 1_000.0) <= 3.0 {
                    assert!(same_bits(&d, &square), "round {round}, pen {pen}, {ppm} px/mm, width {width}");
                    small += 1;
                } else if !same_bits(&d, &square) {
                    larger += 1;
                }
            }
        }
        // 1, 2 and 3 a side among them; and with more, the disc shows.
        assert_eq!((across(0.9), across(1.5), across(2.4)), (2.0, 3.0, 5.0));
        assert!(small >= 30 && larger >= 20, "{small}, {larger}");
    }

    #[test]
    fn nothing_left_out_at_the_extremes_holds_ink() {
        // Where every sample can't be visited (a long line, a tiny view, a
        // high resolution, a line up to 300,000 px wide), the reference
        // visits those within 3 px of the image by its own clip, and 40
        // more each way, along the line and across it.
        let m = MAX_COORD;
        let mut r = Mulberry32::new(4);
        let mut inked = 0;
        for round in 0..300 {
            let ppm = [1_000, 10_000, 100_000, 50, 4][round % 5] as u32;
            // A view of a few pixels to a hundred, anywhere in range.
            let side = (rnd(&mut r, 2, 100) * 1_000 / ppm as i64).max(1) as i32;
            let x0 = rnd(&mut r, -(m as i64) + 10, m as i64 - 10 - side as i64) as i32;
            let y0 = rnd(&mut r, -(m as i64) + 10, m as i64 - 10 - side as i64) as i32;
            let view = Rect::new(x0, y0, x0 + side, y0 + rnd(&mut r, 1, side as i64) as i32);
            // A line through (or past) the view, with far ends, and a dot.
            let through = Point::new(
                x0 + rnd(&mut r, -2 * side as i64, 3 * side as i64) as i32,
                y0 + rnd(&mut r, -2 * side as i64, 3 * side as i64) as i32,
            );
            let far = |r: &mut Mulberry32| {
                Point::new(rnd(r, -(m as i64), m as i64) as i32, rnd(r, -(m as i64), m as i64) as i32)
            };
            let a = far(&mut r);
            let b = Point::new(
                (2 * through.x as i64 - a.x as i64).clamp(-(m as i64), m as i64) as i32,
                (2 * through.y as i64 - a.y as i64).clamp(-(m as i64), m as i64) as i32,
            );
            let mut paths = Paths::new();
            paths.push(0, &[a, through, b]);
            paths.push(0, &[a, b]);
            paths.push(0, &[through]);
            let width = [300, 1, 3_000, 2][rnd(&mut r, 0, 3) as usize];
            let d = density(&paths, 0, width, view, ppm).unwrap();
            let e = reference(&paths, 0, width, view, ppm, Visit::Near { margin: 3.0, extra: 40.0 }, Dot::Disc);
            assert!(same_bits(&d, &e), "round {round}: {ppm} px/mm, width {width}, {view:?}, {a:?} {through:?} {b:?}");
            if d.iter().any(|&v| v > 0.0) {
                inked += 1;
            }
        }
        assert!(inked > 100, "{inked}");
    }

    #[test]
    fn previews_are_deterministic() {
        // The exact bits, pinned, so that a change to the preview is a
        // deliberate one: the densities' f32 bits, which the golden test
        // can carry, and the RGBA. The profile and the view are written
        // out here, so refitting Profile::a3 doesn't move them.
        let view = Rect::new(-1_234, 567, 18_766, 10_567);
        let mut r = Mulberry32::new(3);
        let mut paths = Paths::new();
        for i in 0..60 {
            let mut q =
                || Point::new(view.x0 + (r.next_f64() * 20_000.0) as i32, view.y0 + (r.next_f64() * 10_000.0) as i32);
            let pts = [q(), q(), q(), q()];
            paths.push((i % 2) as Pen, &pts);
        }
        paths.push(0, &[Point::new(5_000, 5_000)]);
        let profile = profile([300, 350]);
        let bits = |d: Vec<f32>| {
            let mut h = Fnv1a32::new();
            for v in d {
                h.write_u32(v.to_bits());
            }
            h.finish()
        };
        let mut hashes = Vec::new();
        for ppm in [3, 8] {
            let p = preview(&paths, &profile, view, ppm).unwrap();
            assert_eq!(p, preview(&paths, &profile, view, ppm).unwrap());
            hashes.push(bits(density(&paths, 0, 300, view, ppm).unwrap()));
            hashes.push(bits(density(&paths, 1, 350, view, ppm).unwrap()));
            hashes.push(fnv1a32(&p.rgba));
        }
        // At 3 px/mm: pen 0's density, pen 1's, the RGBA; then at 8 px/mm.
        // (The dot, 2.4 px wide at 8 px/mm, is a disc of 21 of 5 × 5
        // sub-samples since 2026-12-04; at 3 px/mm it has 2 × 2, all in it.)
        assert_eq!(hashes, [3_751_021_761, 2_244_730_555, 3_707_507_462, 2_221_319_179, 49_203_750, 3_381_956_977]);
    }

    #[test]
    fn a_hatch_previews_darker_at_low_resolutions() {
        // The known limit in the module doc: the light a hatch reflects, on
        // average over its middle, relative to the paper (red, linear light),
        // against what lines that don't overlap reflect on paper. Solid ink
        // is right at every resolution; partial coverage previews darker,
        // less so as the resolution grows.
        let profile = profile([300, 300]);
        let absorb = profile.pens[0].ink.absorb[0];
        let paper = decode(profile.paper[0] as f64 / 255.0);
        for pitch in [300, 600, 1_200] {
            let mut paths = Paths::new();
            let mut y = 137;
            while y < 40_000 {
                line(&mut paths, 0, (0, y), (40_000, y));
                y += pitch;
            }
            let cover = 300.0 / pitch as f64;
            let truth = 1.0 - cover + cover * libm::exp(-absorb);
            let mut last = 0.0;
            for ppm in [1u32, 2, 4, 8, 20] {
                // From 5 to 35 mm, or at 20 px/mm from 17 to 23 mm (whole
                // pitches both).
                let (view, from, to) =
                    if ppm < 20 { (Rect::mm(0, 0, 40, 40), 5, 35) } else { (Rect::mm(15, 15, 10, 10), 2, 8) };
                let p = preview(&paths, &profile, view, ppm).unwrap();
                let (mut sum, mut n) = (0.0, 0.0);
                for j in from * ppm..to * ppm {
                    for i in from * ppm..to * ppm {
                        sum += decode(p.rgba[4 * (j * p.width + i) as usize] as f64 / 255.0) / paper;
                        n += 1.0;
                    }
                }
                let tone = sum / n;
                if pitch == 300 {
                    assert!((tone - truth).abs() < 0.002, "{ppm} px/mm: {tone}, {truth}");
                } else {
                    assert!(tone < truth && tone >= last - 0.001, "pitch {pitch}, {ppm} px/mm: {tone}, {truth}");
                }
                // The doc's numbers for half the paper covered.
                let doc = match ppm {
                    1 | 2 => 0.30,
                    8 => 0.45,
                    20 => 0.51,
                    _ => tone,
                };
                if pitch == 600 {
                    assert!((tone - doc).abs() < 0.005 && (truth - 0.55).abs() < 0.005, "{ppm} px/mm: {tone}");
                }
                last = tone;
            }
        }
    }

    #[test]
    fn a_tight_corner_reads_two_layers_inside_and_none_outside() {
        // The other known limit in the module doc: a 0.3 mm line turning
        // 90° at (20, 10) mm, at 8 and 40 px/mm. 0.1 mm inside the corner
        // the two segments' rectangles overlap; 0.1 mm outside, neither
        // reaches. A round pen tip leaves one layer at both.
        let mut paths = Paths::new();
        paths.push(0, &[Point::new(10_000, 10_000), Point::new(20_000, 10_000), Point::new(20_000, 20_000)]);
        let view = Rect::mm(19, 9, 2, 2);
        for (ppm, inside, outside) in [(8u32, 1.70..1.72, 0.24..0.26), (40, 1.99..2.01, 0.0..0.001)] {
            let d = density(&paths, 0, 300, view, ppm).unwrap();
            let w = image_size(view, ppm).0 as usize;
            let at = |x: i32, y: i32| {
                let (i, j) = ((x - view.x0) as u32 * ppm / 1_000, (y - view.y0) as u32 * ppm / 1_000);
                let (i, j) = (i as usize, j as usize);
                d[j * w + i] as f64
            };
            let (i, o) = (at(19_900, 10_100), at(20_100, 9_900));
            assert!(inside.contains(&i) && outside.contains(&o), "{ppm} px/mm: inside {i}, outside {o}");
            // On the straight part, one layer.
            assert!((at(19_200, 10_000) - 1.0).abs() < 0.03, "{ppm} px/mm: {}", at(19_200, 10_000));
        }
    }
}

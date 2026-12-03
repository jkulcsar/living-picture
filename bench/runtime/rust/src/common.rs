//! Shared by the tasks: random numbers, rounding, the checksum hash and the
//! mock drawing. See ../README.md for the specification both languages follow.

/// xorshift32: the same bits as the TypeScript version.
pub struct XorShift(u32);

impl XorShift {
    pub fn new(seed: u32) -> Self {
        XorShift(if seed == 0 { 1 } else { seed })
    }
    pub fn next(&mut self) -> f64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x as f64 / 4294967296.0
    }
}

/// Round half up, the same in both languages. 32-bit: the Pi 1 has no 64-bit
/// integer instructions, and every tick and position fits.
#[inline]
pub fn round(v: f64) -> i32 {
    (v + 0.5).floor() as i32
}

/// FNV-1a, 32-bit.
pub fn fnv1a(bytes: &[u8]) -> u32 {
    let mut h: u32 = 2166136261;
    for &b in bytes {
        h ^= b as u32;
        h = h.wrapping_mul(16777619);
    }
    h
}

pub struct Drawing {
    pub xs: Vec<f64>,
    pub ys: Vec<f64>,
    pub paths: usize,
    pub points: usize,
}

pub const AREA_W: f64 = 420.0;
pub const AREA_H: f64 = 297.0;

/// Random smooth walks inside the A3 area, one per path.
pub fn make_drawing(paths: usize, points: usize, seed: u32) -> Drawing {
    let (w, h) = (AREA_W, AREA_H);
    let mut r = XorShift::new(seed);
    let mut xs = vec![0.0; paths * points];
    let mut ys = vec![0.0; paths * points];
    for p in 0..paths {
        let mut x = 10.0 + r.next() * (w - 20.0);
        let mut y = 10.0 + r.next() * (h - 20.0);
        let mut dx = r.next() - 0.5;
        let mut dy = r.next() - 0.5;
        let mut n = (dx * dx + dy * dy).sqrt();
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
            n = (ndx * ndx + ndy * ndy).sqrt();
            dx = ndx / n;
            dy = ndy / n;
            let step = 0.5 + r.next() * 1.5;
            x += dx * step;
            y += dy * step;
            if x < 5.0 || x > w - 5.0 {
                dx = -dx;
                x = x.max(5.0).min(w - 5.0);
            }
            if y < 5.0 || y > h - 5.0 {
                dy = -dy;
                y = y.max(5.0).min(h - 5.0);
            }
            xs[o + i] = x;
            ys[o + i] = y;
        }
    }
    Drawing { xs, ys, paths, points }
}

//! Chladni figures: the contour lines of a square plate's standing wave,
//!
//! `f(X, Y) = cos(nπX)·cos(mπY) − cos(mπX)·cos(nπY)`,
//!
//! with `X` and `Y` running from 0 to 1 across the drawing area. Its nodal
//! lines (`f = 0`) are where sand gathers on a bowed plate; the figure
//! draws them and `2·levels` more contours around them, at
//! `k·1.8 / (levels + 1)` for `k` from `−levels` to `levels`, on a grid of
//! about 1.5 mm ([`super::contours`]).
//!
//! Ported from the generator prototype (retraject,
//! `prototypes/generators/gen.js`: `chladni`, and `GENERATORS.chladni` for
//! the defaults, `vary` and the label). The prototype normalises over its
//! inner box, 8 to 452 by 8 to 322 mm; the port over the area it is given,
//! so at that box it computes the prototype's values, with `nπX` evaluated
//! as `(n·π)·X` as JavaScript does, and `libm::cos` for `Math.cos`.
//!
//! **Against the prototype** (2026-12-04, Node 24.22, `lp gen --area
//! prototype`): for the defaults and `vary(seed)` with seeds 1 to 60, 61
//! pictures and 2,596,464 coordinates, the port draws the prototype's
//! polylines in its order with its point counts, and every coordinate is
//! the prototype's millimetres × 1,000 rounded half up: the largest
//! difference is 0.4999993 µm, the rounding alone. Before rounding, the
//! floats are not all the prototype's: libm's `cos` and V8's `Math.cos`
//! differ by one ulp on 1.18 % of the defaults' 249,480 arguments, which
//! moves 7,581 of the coordinates by up to 40 ulps (3·10⁻¹³ mm), none
//! across a micrometre's rounding. The tests hold three of these pictures
//! to the prototype's by a hash over every byte of their `paths.bin` (the
//! defaults, `n` 5 `m` 8 with 5 levels, `n` 3 `m` 10 with 6), and the
//! tracer's tests hold each marching-squares case to the prototype's. In
//! WebAssembly, `app/src/golden/prototype.test.ts` runs the prototype
//! itself beside the generator job on every `npm test` and finds the same:
//! no deviation in the defaults, every pair of [`PAIRS`] with 5 to 8
//! levels, and `vary(seed)` for 133 seeds.
//!
//! **Budgets** at the kit's A3 picture (404 × 281 mm), composed and planned
//! with `Profile::a3`: the defaults take 12.2 minutes (23.6 m of line, 198
//! lifts); `vary(seed)` for seeds 1 to 20, 4.5 to 17.0 minutes (11.6 on
//! average, 9.6 to 31.8 m of line, 59 to 299 lifts). The prototype's own
//! estimate for the defaults at its area was 9.8 minutes; the planner gives
//! 12.9 there. PLAN.md §4.1 asks for about 40 minutes, so the defaults are
//! to be re-tuned.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::f64::consts::PI;

use super::contours::{self, BoxMm, ContourJob, Grid};
use super::{GeneratorError, Param};
use crate::geom::Rect;
use crate::rand::Mulberry32;

/// The grid's step, in mm, as in the prototype.
pub const STEP_MM: f64 = 1.5;

/// The prototype's mode pairs (`CHLADNI_PAIRS`), which [`Params::vary`]
/// draws from.
pub const PAIRS: [(u32, u32); 12] =
    [(1, 4), (2, 5), (3, 7), (2, 7), (4, 7), (1, 6), (3, 8), (5, 8), (2, 9), (4, 9), (5, 9), (3, 10)];

/// The highest mode: twice the prototype's highest (10). At the kit's A3
/// picture a mode of 20 has a half wavelength of 20 mm across and 14 mm
/// down, 13 and 9 grid cells, so the grid still follows it.
pub const MAX_MODE: u32 = 20;

/// The most levels on either side of the nodal lines: 41 contour levels in
/// all. The prototype draws 5 to 8 (11 to 17 contours). At 20 levels and
/// modes 19 and 20 the kit's picture takes 220 m of line in 190,000 points
/// (174 m once capped, about three hours), a tenth of the browser's limit
/// on points.
pub const MAX_LEVELS: u32 = 20;

/// The parameters, in the order of [`Params::values`], with the ranges
/// [`Params::check`] holds them to.
pub const PARAMS: [Param; 3] = [
    Param { name: "n", min: 1, max: MAX_MODE },
    Param { name: "m", min: 1, max: MAX_MODE },
    Param { name: "levels", min: 0, max: MAX_LEVELS },
];

/// A Chladni figure's parameters: the modes `n` and `m` (1 to
/// [`MAX_MODE`], different, since `n = m` makes `f` zero everywhere), and
/// the contour levels on either side of the nodal lines (0 to
/// [`MAX_LEVELS`]; 0 draws the nodal lines alone).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Params {
    pub n: u32,
    pub m: u32,
    pub levels: u32,
}

impl Params {
    /// The prototype's defaults.
    pub const DEFAULT: Params = Params { n: 3, m: 7, levels: 7 };

    /// The prototype's `vary(seed)`: a pair from [`PAIRS`], then 5 to 8
    /// levels, from mulberry32.
    ///
    /// ```js
    /// const r = rng(seed);
    /// const [n, m] = CHLADNI_PAIRS[Math.floor(r() * CHLADNI_PAIRS.length)];
    /// return { n, m, levels: 5 + Math.floor(r() * 4) };
    /// ```
    pub fn vary(seed: u32) -> Params {
        let mut r = Mulberry32::new(seed);
        let (n, m) = PAIRS[libm::floor(r.next_f64() * PAIRS.len() as f64) as usize];
        let levels = 5 + libm::floor(r.next_f64() * 4.0) as u32;
        Params { n, m, levels }
    }

    /// `n`, `m` and `levels`, in [`PARAMS`]' order.
    pub const fn values(&self) -> [u32; 3] {
        [self.n, self.m, self.levels]
    }

    /// From `n`, `m` and `levels`, unchecked.
    pub const fn from_values([n, m, levels]: [u32; 3]) -> Params {
        Params { n, m, levels }
    }

    /// Refuses modes and levels outside their ranges ([`PARAMS`]), and
    /// equal modes.
    pub fn check(&self) -> Result<(), GeneratorError> {
        for (p, value) in PARAMS.iter().zip(self.values()) {
            if !(p.min..=p.max).contains(&value) {
                return Err(GeneratorError::Range { name: p.name, value, min: p.min, max: p.max });
            }
        }
        if self.n == self.m {
            return Err(GeneratorError::SameModes { mode: self.n });
        }
        Ok(())
    }

    /// The contour levels, lowest first: `(k·1.8) / (levels + 1)` for `k`
    /// from `−levels` to `levels`.
    pub fn contour_levels(&self) -> Vec<f64> {
        let l = self.levels as i32;
        (-l..=l).map(|k| (k as f64 * 1.8) / (l + 1) as f64).collect()
    }

    /// For the caption, in ASCII (the caption's font folds anything else to
    /// `?`): "Chladni, modes n = 3, m = 7, 15 contour levels", as the
    /// prototype's label counts them. The caller adds the seed and date.
    pub fn label(&self) -> String {
        let count = 2 * self.levels + 1;
        let s = if count == 1 { "" } else { "s" };
        format!("Chladni, modes n = {}, m = {}, {count} contour level{s}", self.n, self.m)
    }
}

impl Default for Params {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// The plate's wave over an area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    /// `n·π` and `m·π`.
    n_pi: f64,
    m_pi: f64,
    x0: f64,
    y0: f64,
    w: f64,
    h: f64,
}

impl Field {
    pub fn new(params: Params, area: BoxMm) -> Field {
        Field {
            n_pi: params.n as f64 * PI,
            m_pi: params.m as f64 * PI,
            x0: area.x0,
            y0: area.y0,
            w: area.x1 - area.x0,
            h: area.y1 - area.y0,
        }
    }
}

impl contours::Field for Field {
    fn value(&self, x: f64, y: f64) -> f64 {
        let (xn, yn) = ((x - self.x0) / self.w, (y - self.y0) / self.h);
        libm::cos(self.n_pi * xn) * libm::cos(self.m_pi * yn) - libm::cos(self.m_pi * xn) * libm::cos(self.n_pi * yn)
    }
}

fn grid(area: Rect) -> Result<Grid, GeneratorError> {
    Grid::new(BoxMm::of(area), STEP_MM).ok_or(GeneratorError::Area(area))
}

/// The figure over `area` as a resumable job, its paths with pen 0. The
/// area is checked by the caller ([`super::check_area`]).
pub fn job(params: Params, area: Rect) -> Result<ContourJob<Field>, GeneratorError> {
    params.check()?;
    let field = Field::new(params, BoxMm::of(area));
    Ok(ContourJob::new(field, grid(area)?, params.contour_levels(), 0))
}

/// The job's units, without making it.
pub fn units(params: Params, area: Rect) -> Result<u32, GeneratorError> {
    params.check()?;
    Ok(grid(area)?.units(2 * params.levels as usize + 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generators::contours::Field as _;
    use crate::generators::{Generator, generate};
    use crate::geom::Point;
    use crate::hash::fnv1a32;

    /// The prototype's `GENERATORS.chladni.vary(seed)` in Node 24, for these
    /// seeds: `(seed, n, m, levels)`.
    const VARY: [(u32, u32, u32, u32); 25] = [
        (0, 2, 7, 5),
        (1, 5, 8, 5),
        (2, 2, 9, 6),
        (3, 2, 9, 5),
        (4, 3, 10, 6),
        (5, 2, 9, 8),
        (6, 3, 8, 5),
        (7, 1, 4, 5),
        (8, 2, 5, 7),
        (9, 3, 7, 8),
        (10, 3, 8, 8),
        (11, 3, 8, 7),
        (12, 2, 7, 5),
        (13, 3, 8, 6),
        (14, 1, 6, 6),
        (15, 3, 7, 6),
        (16, 5, 8, 5),
        (17, 2, 9, 5),
        (18, 4, 7, 7),
        (19, 1, 4, 6),
        (20, 4, 9, 6),
        (42, 5, 8, 6),
        (1234, 1, 4, 7),
        (2026, 1, 6, 6),
        (0xffff_ffff, 5, 9, 5),
    ];

    #[test]
    fn vary_is_the_prototype_s() {
        for (seed, n, m, levels) in VARY {
            assert_eq!(Params::vary(seed), Params { n, m, levels }, "seed {seed}");
        }
        // Every pair and every level count comes up.
        let drawn: std::vec::Vec<Params> = (0..2_000).map(Params::vary).collect();
        for pair in PAIRS {
            assert!(drawn.iter().any(|p| (p.n, p.m) == pair), "{pair:?}");
        }
        for levels in 5..=8 {
            assert!(drawn.iter().any(|p| p.levels == levels), "{levels}");
        }
        assert!(drawn.iter().all(|p| p.check().is_ok() && (5..=8).contains(&p.levels)));
    }

    /// Some points of a picture: `(path, point, x mm, y mm)`.
    type Samples = [(usize, usize, f64, f64); 5];

    /// The prototype's `GENERATORS.chladni.run(params)` in Node 24, at its
    /// inner box (8 to 452 by 8 to 322 mm): the polylines and points, the
    /// FNV-1a hash of the whole picture as paths.bin, and some points. For
    /// the hash, each coordinate is the prototype's millimetres × 1,000
    /// rounded half up (`Math.floor(mm * 1000 + 0.5)`), every polyline with
    /// pen 0, encoded by `encodePaths` (app/src/engine/paths.ts) and hashed
    /// by its `fnv1a32`: so it holds every polyline's points, their order
    /// and their direction, where the counts and samples hold a few.
    const PROTOTYPE: [(Params, usize, usize, u32, Samples); 3] = [
        (
            Params::DEFAULT,
            198,
            22_063,
            0xd638_4227,
            [
                (0, 0, 122.48737544501992, 8.0),
                (0, 1, 122.6080191861945, 9.502392344497608),
                (0, 36, 154.17162759882004, 8.0),
                (100, 7, 445.6566460350293, 317.4928229665072),
                (197, 36, 122.48737544501992, 322.0),
            ],
        ),
        (
            Params { n: 5, m: 8, levels: 5 },
            199,
            20_179,
            0xf375_44be,
            [
                (0, 0, 100.70533057903215, 8.0),
                (0, 1, 100.89627914957917, 9.502392344497608),
                (0, 27, 124.67536584898924, 8.0),
                (100, 7, 443.0, 131.02956154756635),
                (198, 27, 335.3246341510108, 322.0),
            ],
        ),
        (
            Params { n: 3, m: 10, levels: 6 },
            293,
            26_203,
            0xc893_8756,
            [
                (0, 0, 172.58192606032895, 8.0),
                (0, 1, 172.80521653553853, 9.502392344497608),
                (0, 25, 193.56511816404128, 8.0),
                (100, 7, 87.5, 185.6343351925644),
                (292, 25, 266.4348818359588, 322.0),
            ],
        ),
    ];

    #[test]
    fn at_the_prototype_s_area_it_draws_the_prototype_s_lines() {
        let area = Rect::new(8_000, 8_000, 452_000, 322_000);
        for (params, paths, points, fnv, samples) in PROTOTYPE {
            let out = generate(Generator::Chladni(params), area).unwrap();
            assert_eq!((out.len(), out.point_count()), (paths, points), "{params:?}");
            assert_eq!(fnv1a32(&out.to_bin()), fnv, "{params:?}: not the prototype's paths.bin");
            for (path, point, x, y) in samples {
                assert_eq!(
                    out.path(path).points[point],
                    Point::from_mm(x, y),
                    "{params:?}: path {path}, point {point}"
                );
            }
            assert!(out.iter().all(|p| p.pen == 0 && p.points.len() >= 2));
        }
    }

    #[test]
    fn the_levels_are_the_prototype_s() {
        let l = Params::DEFAULT.contour_levels();
        assert_eq!(l.len(), 15);
        assert_eq!((l[0], l[7], l[14]), (-7.0 * 1.8 / 8.0, 0.0, 7.0 * 1.8 / 8.0));
        assert_eq!(l[8], 1.8 / 8.0);
        assert!(l.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(Params { levels: 0, ..Params::DEFAULT }.contour_levels(), [0.0]);
        // The prototype's levels in Node 24, `(k * 1.8) / (levels + 1)`, bit
        // for bit (`k * (1.8 / (levels + 1))` differs in some).
        let five = [-1.5, -1.2, -0.9, -0.6, -0.3, 0.0, 0.3, 0.6, 0.9, 1.2, 1.5];
        assert_eq!(Params { levels: 5, ..Params::DEFAULT }.contour_levels(), five);
        let six = [
            -1.542857142857143,
            -1.2857142857142858,
            -1.0285714285714287,
            -0.7714285714285715,
            -0.5142857142857143,
            -0.2571428571428572,
            0.0,
            0.2571428571428572,
            0.5142857142857143,
            0.7714285714285715,
            1.0285714285714287,
            1.2857142857142858,
            1.542857142857143,
        ];
        assert_eq!(Params { levels: 6, ..Params::DEFAULT }.contour_levels(), six);
    }

    #[test]
    fn the_wave_is_the_plate_s() {
        // On a square, swapping x and y changes the sign, so the diagonal is
        // a nodal line; at the corners cos·cos − cos·cos is 0.
        let f = Field::new(Params::DEFAULT, BoxMm { x0: 10.0, y0: 20.0, x1: 110.0, y1: 120.0 });
        for (x, y) in [(13.0, 57.0), (90.5, 21.0), (61.0, 100.25)] {
            let (a, b) = (f.value(x, y), f.value(y - 10.0, x + 10.0));
            assert!((a + b).abs() < 1e-12 && a.abs() > 1e-3, "{a} {b}");
        }
        assert_eq!(f.value(10.0, 20.0), 0.0);
        assert_eq!(f.value(40.0, 50.0), 0.0);
        // n = 3, m = 7 at (X, Y) = (0, 1/2): cos 0·cos(7π/2) − cos 0·cos(3π/2).
        let v = f.value(10.0, 70.0);
        assert_eq!(v, libm::cos(7.0 * PI * 0.5) - libm::cos(3.0 * PI * 0.5));
    }

    #[test]
    fn parameters_out_of_range_are_refused() {
        let check = |n, m, levels| Params { n, m, levels }.check();
        for ok in [(1, 2, 0), (20, 19, 20), (3, 7, 7), (10, 3, 5)] {
            assert_eq!(check(ok.0, ok.1, ok.2), Ok(()), "{ok:?}");
        }
        let range = |name, value, min, max| Err(GeneratorError::Range { name, value, min, max });
        assert_eq!(check(0, 7, 7), range("n", 0, 1, MAX_MODE));
        assert_eq!(check(3, 21, 7), range("m", 21, 1, MAX_MODE));
        assert_eq!(check(3, 7, 21), range("levels", 21, 0, MAX_LEVELS));
        assert_eq!(check(4, 4, 7), Err(GeneratorError::SameModes { mode: 4 }));
        assert_eq!(std::format!("{}", check(3, 0, 1).unwrap_err()), "m = 0: it takes 1 to 20");
        assert_eq!(
            std::format!("{}", check(5, 5, 1).unwrap_err()),
            "n = m = 5: equal modes cancel everywhere, so there is no figure"
        );
        // Every pair of the prototype's table is in range.
        assert!(PAIRS.iter().all(|&(n, m)| check(n, m, 8).is_ok() && check(m, n, 8).is_ok()));
    }

    #[test]
    fn the_label_is_ascii() {
        assert_eq!(Params::DEFAULT.label(), "Chladni, modes n = 3, m = 7, 15 contour levels");
        assert_eq!(Params { n: 1, m: 2, levels: 0 }.label(), "Chladni, modes n = 1, m = 2, 1 contour level");
        assert!(Params { n: 20, m: 19, levels: 20 }.label().is_ascii());
    }
}

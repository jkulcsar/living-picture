//! The frame profile (PLAN.md §5): what a picture is made for. The frame
//! will serve its own at `/api/profile`; until then, and for the studio
//! without the frame, [`Profile::a3`] holds S1's assumptions.

use alloc::vec::Vec;

use crate::geom::{Point, Rect};
use crate::ledger::{Grid, Ledger};
use crate::paths::Pen;

/// How a pen's ink darkens the paper (PLAN.md §3, the ink preview).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    /// Per channel (R, G, B), in linear light: one full layer of ink lets
    /// `exp(−absorb)` of the light through.
    pub absorb: [f64; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PenProfile {
    /// The line's width, in µm.
    pub width_um: u32,
    /// The ink cap: the most line of this pen one cell holds, in µm.
    pub cap_um: u32,
    pub ink: Ink,
}

/// A speed and an acceleration, in mm/s and mm/s².
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub v: f64,
    pub a: f64,
}

/// What the motion planner works with (PLAN.md §3, §9).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    /// Pen down: drawing.
    pub draw: Limits,
    /// Pen up: travel, rest to rest.
    pub travel: Limits,
    /// How far a corner may cut inside the path, in mm: it sets the speed
    /// through each corner.
    pub junction_deviation: f64,
    /// Seconds to put the pen down, and to lift it, at rest.
    pub pen_down: f64,
    pub pen_up: f64,
}

/// What a picture is made for.
#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    /// Where the pen can draw on the paper. Ink cells are counted from its
    /// top left corner.
    pub area: Rect,
    /// Where pictures go: the area less its margins.
    pub picture: Rect,
    /// Where the caption goes, in the margin.
    pub caption: Rect,
    /// The ink cap's cell, in µm.
    pub cell: i32,
    /// Indexed by [`Pen`].
    pub pens: Vec<PenProfile>,
    /// The paper's colour, sRGB.
    pub paper: [u8; 3],
    pub motion: Motion,
    /// Where the pen is when a drawing starts, and where it goes after.
    pub start: Point,
    pub park: Point,
}

impl Profile {
    /// S1's assumptions until the kit is measured (S5) and the ink test sheet
    /// scanned (S2):
    /// - the kit's A3 area, 420 × 297 mm, with pictures 8 mm inside it, as
    ///   in the prototype, and the caption in the bottom margin;
    /// - pen 0, a 0.3 mm fineliner with a cap of 45 mm per 5 mm cell; pen 1,
    ///   a 0.35 mm ballpoint with the sweeps prototype's placeholder cap of
    ///   300 mm;
    /// - inks matching the prototype's `ink.js` at one full layer, moved to
    ///   linear light; its paper colour;
    /// - the speeds of PLAN.md §9: pen down 50 mm/s at 200 mm/s², pen up
    ///   60 mm/s at 400 mm/s², a junction deviation of 0.05 mm, and 0.12 s
    ///   each to lower and to lift the pen;
    /// - the pen starts and parks at the bottom left corner, as in the
    ///   prototype.
    pub fn a3() -> Profile {
        let area = Rect::mm(0, 0, 420, 297);
        Profile {
            area,
            picture: area.inset(8_000),
            caption: Rect::mm(8, 290, 404, 5),
            cell: 5_000,
            pens: alloc::vec![
                PenProfile { width_um: 300, cap_um: 45_000, ink: Ink { absorb: [2.395, 2.395, 2.391] } },
                PenProfile { width_um: 350, cap_um: 300_000, ink: Ink { absorb: [2.700, 2.292, 0.496] } },
            ],
            paper: [248, 247, 243],
            motion: Motion {
                draw: Limits { v: 50.0, a: 200.0 },
                travel: Limits { v: 60.0, a: 400.0 },
                junction_deviation: 0.05,
                pen_down: 0.12,
                pen_up: 0.12,
            },
            start: Point::new(0, 297_000),
            park: Point::new(0, 297_000),
        }
    }

    pub fn pen(&self, pen: Pen) -> Option<&PenProfile> {
        self.pens.get(pen as usize)
    }

    /// The ink cap's cells over the area.
    pub fn grid(&self) -> Grid {
        Grid::covering(self.area, self.cell)
    }

    /// Each pen's cap, in µm per cell.
    pub fn caps(&self) -> Vec<u32> {
        self.pens.iter().map(|p| p.cap_um).collect()
    }

    /// What makes the profile unusable, if anything: a cell of no size, an
    /// empty area, or a pen with a cap of 0. [`Profile::ledger`] panics on
    /// each.
    pub fn check(&self) -> Result<(), &'static str> {
        if self.cell <= 0 {
            Err("its ink cell has no size")
        } else if self.area.is_empty() {
            Err("its area is empty")
        } else if self.pens.iter().any(|p| p.cap_um == 0) {
            Err("a pen has an ink cap of 0")
        } else {
            Ok(())
        }
    }

    /// An empty ledger for this profile. Panics if [`Profile::check`]
    /// fails.
    pub fn ledger(&self) -> Ledger {
        Ledger::new(self.grid(), &self.caps())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_a3_profile_fits_together() {
        let p = Profile::a3();
        for r in [p.picture, p.caption] {
            assert!(p.area.contains(Point::new(r.x0, r.y0)) && p.area.contains(Point::new(r.x1, r.y1)));
        }
        // The caption is below the picture, in the margin.
        assert!(p.caption.y0 > p.picture.y1);
        assert!(p.area.contains(p.start) && p.area.contains(p.park));
        assert_eq!(p.grid().len(), 84 * 60);
        assert_eq!(p.caps(), [45_000, 300_000]);
        assert!(p.pen(1).is_some() && p.pen(2).is_none());
    }
}

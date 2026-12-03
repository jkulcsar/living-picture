//! The look-ahead motion plan: trapezoidal speed profiles with junction speeds.
use crate::common::Drawing;

const V_DOWN: f64 = 50.0;
const A_DOWN: f64 = 200.0;
const JUNCTION_DEV: f64 = 0.05;
const V_UP: f64 = 60.0;
const A_UP: f64 = 400.0;
const DWELL: f64 = 0.12;

#[derive(Clone, Copy, Default)]
pub struct Segment {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    pub len: f64,
    pub v0: f64,
    pub v1: f64,
    pub vp: f64,
    pub acc: f64,
    pub t_start: f64,
    pub s_acc: f64,
    pub s_cr: f64,
    pub t_acc: f64,
    pub t_cr: f64,
    pub t_dec: f64,
}

pub struct Plan {
    pub segments: Vec<Segment>,
    pub total_time: f64,
    pub sum_vp: f64,
}

pub fn plan_drawing(d: &Drawing) -> Plan {
    let mut segments: Vec<Segment> = Vec::with_capacity(d.paths * d.points);
    let m = d.points - 1;
    let mut l = vec![0.0; m];
    let mut ux = vec![0.0; m];
    let mut uy = vec![0.0; m];
    let mut v2 = vec![0.0; m + 1];
    let mut t = 0.0;
    let mut sum_vp = 0.0;
    let (mut px, mut py) = (0.0, 0.0);

    let mut add = |segments: &mut Vec<Segment>, t: &mut f64, x0: f64, y0: f64, x1: f64, y1: f64,
                   len: f64, v0sq: f64, v1sq: f64, v: f64, a: f64| {
        let v0 = v0sq.sqrt();
        let v1 = v1sq.sqrt();
        let vp2 = (v * v).min((2.0 * a * len + v0sq + v1sq) / 2.0);
        let vp = vp2.sqrt();
        let s_acc = (vp2 - v0sq) / (2.0 * a);
        let s_dec = (vp2 - v1sq) / (2.0 * a);
        let s_cr = (len - s_acc - s_dec).max(0.0);
        let t_acc = (vp - v0) / a;
        let t_dec = (vp - v1) / a;
        let t_cr = if s_cr > 0.0 { s_cr / vp } else { 0.0 };
        segments.push(Segment {
            x0, y0, x1, y1, len, v0, v1, vp, acc: a, t_start: *t, s_acc, s_cr, t_acc, t_cr, t_dec,
        });
        *t += t_acc + t_cr + t_dec;
        sum_vp += vp;
    };

    let (xs, ys) = (&d.xs, &d.ys);
    for path in 0..d.paths {
        let o = path * d.points;
        let (sx, sy) = (xs[o], ys[o]);
        let tl = ((sx - px) * (sx - px) + (sy - py) * (sy - py)).sqrt();
        if tl >= 1e-9 {
            add(&mut segments, &mut t, px, py, sx, sy, tl, 0.0, 0.0, V_UP, A_UP);
        }
        t += DWELL;
        for i in 0..m {
            let dx = xs[o + i + 1] - xs[o + i];
            let dy = ys[o + i + 1] - ys[o + i];
            let li = (dx * dx + dy * dy).sqrt();
            l[i] = li;
            if li < 1e-9 {
                ux[i] = 0.0;
                uy[i] = 0.0;
            } else {
                ux[i] = dx / li;
                uy[i] = dy / li;
            }
        }
        let vmax2 = V_DOWN * V_DOWN;
        v2[0] = 0.0;
        v2[m] = 0.0;
        for i in 1..m {
            let c = -(ux[i - 1] * ux[i] + uy[i - 1] * uy[i]);
            let s = (0.5 * (1.0 - c)).sqrt();
            v2[i] = if s > 0.999999 { vmax2 } else { vmax2.min((A_DOWN * JUNCTION_DEV * s) / (1.0 - s)) };
        }
        for i in (0..m).rev() {
            v2[i] = v2[i].min(v2[i + 1] + 2.0 * A_DOWN * l[i]);
        }
        for i in 0..m {
            v2[i + 1] = v2[i + 1].min(v2[i] + 2.0 * A_DOWN * l[i]);
        }
        for i in 0..m {
            add(&mut segments, &mut t, xs[o + i], ys[o + i], xs[o + i + 1], ys[o + i + 1], l[i],
                v2[i], v2[i + 1], V_DOWN, A_DOWN);
        }
        t += DWELL;
        px = xs[o + m];
        py = ys[o + m];
    }
    Plan { segments, total_time: t, sum_vp }
}

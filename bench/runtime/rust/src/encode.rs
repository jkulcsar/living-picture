//! The plan to CoreXY step records: per-step times on the 20 kHz grid, two
//! motors merged into (dt µs, step mask, direction mask) records.
use crate::common::{fnv1a, round};
use crate::plan::{Plan, Segment};

const STEPS_PER_MM: f64 = 40.0;
const TICK_HZ: f64 = 20000.0;
const TICK_US: i64 = 50;  // dt is computed in 64 bits once per record
const KEEP_ALIVE_US: i64 = 65500;

pub struct Encoded {
    pub bytes: Vec<u8>,
    pub records: u64,
    pub sum_dt: u64,
    pub fnv: u32,
}

#[inline]
fn time_at(g: &Segment, s: f64) -> f64 {
    let a = g.acc;
    if s <= g.s_acc {
        return ((g.v0 * g.v0 + 2.0 * a * s).sqrt() - g.v0) / a;
    }
    if s <= g.s_acc + g.s_cr {
        return g.t_acc + (s - g.s_acc) / g.vp;
    }
    let sd = s - g.s_acc - g.s_cr;
    g.t_acc + g.t_cr + (g.vp - (g.vp * g.vp - 2.0 * a * sd).max(0.0).sqrt()) / a
}

struct Out {
    bytes: Vec<u8>,
    records: u64,
    sum_dt: u64,
    last_tick: i32,
}

impl Out {
    #[inline]
    fn push(&mut self, dt: i64, mask: u8, dir: u8) {
        let dt = dt as u16;
        self.bytes.extend_from_slice(&[(dt & 255) as u8, (dt >> 8) as u8, mask, dir]);
        self.records += 1;
        self.sum_dt += dt as u64;
    }
    #[inline]
    fn emit(&mut self, tick: i32, mask: u8, dir: u8) {
        let tick = tick.max(self.last_tick);
        let mut dt = (tick - self.last_tick) as i64 * TICK_US;
        while dt > KEEP_ALIVE_US {
            self.push(KEEP_ALIVE_US, 0, dir);
            dt -= KEEP_ALIVE_US;
        }
        self.push(dt, mask, dir);
        self.last_tick = tick;
    }
}

/// Step ticks of one motor over a segment, into `out`.
fn steps(g: &Segment, last: &mut i32, pos: i32, c0: f64, c1: f64, target: i32, out: &mut Vec<i32>) {
    out.clear();
    let n = (target - pos).abs();
    if n == 0 {
        return;
    }
    let d = if target > pos { 1.0 } else { -1.0 };
    let mut lt = *last;
    for j in 1..=n {
        let c = pos as f64 + d * (j as f64 - 0.5);
        let s = (g.len * (c - c0) / (c1 - c0)).clamp(0.0, g.len);
        let mut tick = round((g.t_start + time_at(g, s)) * TICK_HZ);
        if tick <= lt {
            tick = lt + 1;
        }
        lt = tick;
        out.push(tick);
    }
    *last = lt;
}

pub fn encode_plan(p: &Plan) -> Encoded {
    let mut out = Out { bytes: Vec::with_capacity(1 << 20), records: 0, sum_dt: 0, last_tick: 0 };
    let (mut dir_a, mut dir_b) = (1u8, 1u8);
    let (mut pos_a, mut pos_b) = (0i32, 0i32);
    let (mut last_a, mut last_b) = (-1i32, -1i32);
    let mut ticks_a: Vec<i32> = Vec::with_capacity(1 << 16);
    let mut ticks_b: Vec<i32> = Vec::with_capacity(1 << 16);

    for g in &p.segments {
        if g.len < 1e-9 {
            continue;
        }
        let a0 = STEPS_PER_MM * (g.x0 + g.y0);
        let a1 = STEPS_PER_MM * (g.x1 + g.y1);
        let b0 = STEPS_PER_MM * (g.x0 - g.y0);
        let b1 = STEPS_PER_MM * (g.x1 - g.y1);
        let ta = round(a1);
        let tb = round(b1);
        steps(g, &mut last_a, pos_a, a0, a1, ta, &mut ticks_a);
        steps(g, &mut last_b, pos_b, b0, b1, tb, &mut ticks_b);
        if !ticks_a.is_empty() {
            dir_a = if ta > pos_a { 1 } else { 0 };
        }
        if !ticks_b.is_empty() {
            dir_b = if tb > pos_b { 1 } else { 0 };
        }
        pos_a = ta;
        pos_b = tb;
        let dir = dir_a | (dir_b << 1);
        let (na, nb) = (ticks_a.len(), ticks_b.len());
        let (mut ia, mut ib) = (0, 0);
        while ia < na || ib < nb {
            if ib >= nb || (ia < na && ticks_a[ia] < ticks_b[ib]) {
                out.emit(ticks_a[ia], 1, dir);
                ia += 1;
            } else if ia >= na || ticks_b[ib] < ticks_a[ia] {
                out.emit(ticks_b[ib], 2, dir);
                ib += 1;
            } else {
                out.emit(ticks_a[ia], 3, dir);
                ia += 1;
                ib += 1;
            }
        }
    }
    let fnv = fnv1a(&out.bytes);
    Encoded { bytes: out.bytes, records: out.records, sum_dt: out.sum_dt, fnv }
}

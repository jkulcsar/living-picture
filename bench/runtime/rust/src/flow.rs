//! The flow generator: particles carried by RK4 through a vortex plus waves.
//!
//! Generic over where `exp`, `cos` and `sin` come from: `Std` uses the
//! platform's maths library (Apple's, glibc, or the WASM runtime's), whose
//! last bits differ between machines; `Libm` uses the pure-Rust `libm` crate,
//! which gives the same bits everywhere.
use crate::common::XorShift;
use serde::Serialize;

pub trait Maths {
    fn exp(x: f64) -> f64;
    fn cos(x: f64) -> f64;
    fn sin(x: f64) -> f64;
}

pub struct Std;
impl Maths for Std {
    #[inline]
    fn exp(x: f64) -> f64 { x.exp() }
    #[inline]
    fn cos(x: f64) -> f64 { x.cos() }
    #[inline]
    fn sin(x: f64) -> f64 { x.sin() }
}

pub struct Libm;
impl Maths for Libm {
    #[inline]
    fn exp(x: f64) -> f64 { libm::exp(x) }
    #[inline]
    fn cos(x: f64) -> f64 { libm::cos(x) }
    #[inline]
    fn sin(x: f64) -> f64 { libm::sin(x) }
}

const TWO_PI: f64 = 6.283185307179586;
const K: usize = 12;

struct Modes {
    kx: [f64; K],
    ky: [f64; K],
    amp: [f64; K],
    ph: [f64; K],
}

#[inline]
fn vel<M: Maths>(m: &Modes, x: f64, y: f64) -> (f64, f64) {
    let dx = x - 210.0;
    let dy = y - 148.5;
    let r2 = dx * dx + dy * dy;
    let f = if r2 < 1e-12 { 0.0 } else { (8000.0 / (TWO_PI * r2)) * (1.0 - M::exp(-r2 / 400.0)) };
    let mut u = -dy * f;
    let mut v = dx * f;
    for k in 0..K {
        let c = M::cos(m.kx[k] * x + m.ky[k] * y + m.ph[k]);
        u += m.amp[k] * m.ky[k] * c;
        v -= m.amp[k] * m.kx[k] * c;
    }
    (u, v)
}

#[derive(Serialize)]
pub struct FlowSummary {
    #[serde(rename = "sumX")]
    pub sum_x: f64,
    #[serde(rename = "sumY")]
    pub sum_y: f64,
}

pub fn flow<M: Maths>(particles: usize, steps: usize) -> FlowSummary {
    let mut r = XorShift::new(7);
    let mut m = Modes { kx: [0.0; K], ky: [0.0; K], amp: [0.0; K], ph: [0.0; K] };
    for k in 0..K {
        m.kx[k] = (r.next() - 0.5) * 0.2;
        m.ky[k] = (r.next() - 0.5) * 0.2;
        m.amp[k] = 20.0 + r.next() * 30.0;
        m.ph[k] = r.next() * TWO_PI;
    }
    let mut xs = vec![0.0; particles];
    let mut ys = vec![0.0; particles];
    for i in 0..particles {
        let a = r.next() * TWO_PI;
        let rad = 60.0 + r.next() * 60.0;
        xs[i] = 210.0 + rad * M::cos(a);
        ys[i] = 148.5 + rad * M::sin(a);
    }
    let dt = 0.05;
    for _ in 0..steps {
        for i in 0..particles {
            let (x, y) = (xs[i], ys[i]);
            let (k1u, k1v) = vel::<M>(&m, x, y);
            let (k2u, k2v) = vel::<M>(&m, x + 0.5 * dt * k1u, y + 0.5 * dt * k1v);
            let (k3u, k3v) = vel::<M>(&m, x + 0.5 * dt * k2u, y + 0.5 * dt * k2v);
            let (k4u, k4v) = vel::<M>(&m, x + dt * k3u, y + dt * k3v);
            xs[i] = x + (dt / 6.0) * (k1u + 2.0 * k2u + 2.0 * k3u + k4u);
            ys[i] = y + (dt / 6.0) * (k1v + 2.0 * k2v + 2.0 * k3v + k4v);
        }
    }
    FlowSummary { sum_x: xs.iter().sum(), sum_y: ys.iter().sum() }
}

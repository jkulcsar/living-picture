//! The computing half of the benchmark as a library: the same code runs
//! natively (the Mac, the Pi 1) and as WebAssembly in a browser.
pub mod common;
pub mod encode;
pub mod flow;
pub mod plan;

/// Plain exports for WebAssembly, callable from JavaScript without glue.
#[cfg(target_arch = "wasm32")]
mod wasm {
    use crate::{common, encode, flow, plan};

    #[unsafe(no_mangle)]
    pub extern "C" fn plan_total_time(paths: u32, points: u32) -> f64 {
        let d = common::make_drawing(paths as usize, points as usize, 1);
        plan::plan_drawing(&d).total_time
    }

    /// Plans and encodes; returns the FNV-1a of the records. `encode_records`
    /// gives the record count of the last call.
    static mut LAST_RECORDS: u64 = 0;

    #[unsafe(no_mangle)]
    pub extern "C" fn encode_fnv(paths: u32, points: u32) -> u32 {
        let d = common::make_drawing(paths as usize, points as usize, 1);
        let e = encode::encode_plan(&plan::plan_drawing(&d));
        unsafe { LAST_RECORDS = e.records };
        e.fnv
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn encode_records() -> f64 {
        unsafe { LAST_RECORDS as f64 }
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn flow_std_sum_x(particles: u32, steps: u32) -> f64 {
        flow::flow::<flow::Std>(particles as usize, steps as usize).sum_x
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn flow_libm_sum_x(particles: u32, steps: u32) -> f64 {
        flow::flow::<flow::Libm>(particles as usize, steps as usize).sum_x
    }
}

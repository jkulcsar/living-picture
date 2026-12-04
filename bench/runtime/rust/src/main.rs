//! lp-bench <task> [args]: runs one task and prints one JSON line.
//! Compute tasks run three times in this process and report the first run
//! (cold, as on a fresh start) and the best (warm, as in a long-running service).
mod rate;
mod tasks;

use lp_bench::{common, encode, flow, plan};
use serde_json::json;
use std::time::Instant;

const RUNS: usize = 3;

/// Peak resident memory from the kernel (Linux), in kB.
fn hwm_kb() -> Option<u64> {
    let s = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = s.lines().find(|l| l.starts_with("VmHWM:"))?;
    line.split_whitespace().nth(1)?.parse().ok()
}

/// Run `f` RUNS times; return the first and best times (ms) and the last result.
fn rep<T>(mut f: impl FnMut() -> T) -> (f64, f64, T) {
    let mut first = 0.0;
    let mut best = f64::INFINITY;
    let mut result = None;
    for i in 0..RUNS {
        let t0 = Instant::now();
        let r = f();
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        if i == 0 {
            first = ms;
        }
        best = best.min(ms);
        result = Some(r);
    }
    (first, best, result.unwrap())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let task = args.first().map(String::as_str).unwrap_or("");
    let num = |i: usize, fallback: usize| args.get(i + 1).map(|s| s.parse().unwrap()).unwrap_or(fallback);
    let out = |ms: serde_json::Value, check: serde_json::Value| {
        println!("{}", json!({ "lang": "rust", "task": task, "ms": ms, "check": check, "hwm_kb": hwm_kb() }));
    };
    match task {
        "plan" => {
            let d = common::make_drawing(num(0, 200), num(1, 300), 1);
            let (first, best, p) = rep(|| plan::plan_drawing(&d));
            out(json!({ "first": first, "best": best }),
                json!({ "segments": p.segments.len(), "totalTime": p.total_time, "sumVp": p.sum_vp }));
        }
        "encode" => {
            let d = common::make_drawing(num(0, 200), num(1, 300), 1);
            let p = plan::plan_drawing(&d);
            let (first, best, e) = rep(|| encode::encode_plan(&p));
            if let Some(path) = args.get(3) {
                std::fs::write(path, &e.bytes).expect("write records");
            }
            out(json!({ "first": first, "best": best }),
                json!({ "records": e.records, "sumDt": e.sum_dt, "fnv": e.fnv, "totalTime": p.total_time }));
        }
        "journal" => {
            let (first, best, r) = rep(|| tasks::fold_journal(&args[1]));
            out(json!({ "first": first, "best": best }), serde_json::to_value(r).unwrap());
        }
        "flow" | "flow-libm" => {
            let (n, s) = (num(0, 1000), num(1, 200));
            let (first, best, r) = if task == "flow" {
                rep(|| flow::flow::<flow::Std>(n, s))
            } else {
                rep(|| flow::flow::<flow::Libm>(n, s))
            };
            out(json!({ "first": first, "best": best }), serde_json::to_value(r).unwrap());
        }
        "serve" => tasks::serve(num(0, 8790) as u16),
        "stream" => {
            let t0 = Instant::now();
            let (r, tm) = tasks::stream(&args[1], &args[2], num(2, 100000));
            out(json!({ "stream": t0.elapsed().as_secs_f64() * 1000.0, "connect": tm.connect_ms,
                        "play": tm.play_ms, "playCpu": tm.play_cpu_ms,
                        "steady": tm.steady_ms, "steadyCpu": tm.steady_cpu_ms }),
                serde_json::to_value(r).unwrap());
        }
        // The record-rate test (PLAN.md S4a): see rate.rs.
        "serve-load" => rate::serve_load(&args[1], num(1, 8443) as u16, num(2, 1) == 1, num(3, 5), &args[5]),
        "rate-stream" => rate::rate_stream(&args[1], &args[2], num(2, usize::MAX)),
        "tls-bench" => rate::tls_bench(num(0, 50)),
        _ => {
            eprintln!("tasks: plan, encode, journal, flow, flow-libm, serve, stream, serve-load, rate-stream, tls-bench");
            std::process::exit(2);
        }
    }
}

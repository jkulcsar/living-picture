//! `lp`: the engine on the command line (PLAN.md §3). For now, the golden
//! test natively: on the Mac, and on the Pi 1 through
//! `scripts/golden-pi.sh`.

use std::process::ExitCode;
use std::time::Instant;

use engine::golden::{self, Fingerprint, Function, GOLDEN_JSON, GoldenJob, MULBERRY32_SEEDS, Sizes};
use engine::job::Job;
use serde_json::{Value, json};

const USAGE: &str = "\
usage: lp <command>

  version           the versions of lp and the engine
  golden [--json]   the golden test: compute the fingerprint in one go and
                    in steps of two sizes, compare it with golden.json and
                    time each part, and libm alone; exit status 1 on any
                    difference
  golden --emit     print golden.json as this build computes it, to bless a
                    new engine version (crates/engine/README.md)
";

/// The step sizes the job runs with, besides one go: one that divides every
/// part evenly, and a prime that doesn't.
const STEPS: [u32; 2] = [1_000, 65_521];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["version"] => {
            println!("lp {} (engine {})", env!("CARGO_PKG_VERSION"), engine::VERSION);
            ExitCode::SUCCESS
        }
        ["golden"] => golden_test(false),
        ["golden", "--json"] => golden_test(true),
        ["golden", "--emit"] => {
            let f = golden::fingerprint(Sizes::GOLDEN);
            let fingerprint: Value = serde_json::from_str(&f.to_json()).expect("the fingerprint is JSON");
            let doc = json!({ "engine": engine::VERSION, "fingerprint": fingerprint });
            println!("{}", serde_json::to_string_pretty(&doc).unwrap());
            ExitCode::SUCCESS
        }
        ["help" | "--help" | "-h"] => {
            print!("{USAGE}");
            ExitCode::SUCCESS
        }
        _ => {
            eprint!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1e3
}

/// libm alone: the function over the probe's inputs, made beforehand, with
/// no hashing. Nanoseconds a call.
fn libm_ns(f: Function, samples: u32) -> f64 {
    let inputs: Vec<(f64, f64)> = golden::Inputs::new(f).take(samples as usize).collect();
    let t = Instant::now();
    let mut sink = 0u64;
    for &(x, y) in &inputs {
        sink ^= f.eval(std::hint::black_box(x), std::hint::black_box(y)).to_bits();
    }
    std::hint::black_box(sink);
    ms(t) * 1e6 / f64::from(samples.max(1))
}

fn hex(h: u32) -> String {
    format!("{h:08x}")
}

/// Where two JSON values differ, as "path: expected …, got …" lines.
fn diff(expected: &Value, got: &Value, path: &str, out: &mut Vec<String>) {
    match (expected, got) {
        (Value::Object(a), Value::Object(b)) => {
            for key in a.keys().chain(b.keys().filter(|k| !a.contains_key(*k))) {
                let p = format!("{path}.{key}");
                diff(a.get(key).unwrap_or(&Value::Null), b.get(key).unwrap_or(&Value::Null), &p, out);
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                diff(x, y, &format!("{path}[{i}]"), out);
            }
        }
        _ if expected != got => out.push(format!("{path}: expected {expected}, got {got}")),
        _ => {}
    }
}

fn golden_test(as_json: bool) -> ExitCode {
    let golden: Value = serde_json::from_str(GOLDEN_JSON).expect("golden.json parses");
    let sizes = Sizes::GOLDEN;
    let target = format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS);
    let build = if cfg!(debug_assertions) { "debug" } else { "release" };

    // Part by part, timed: mulberry32, then each function.
    let t = Instant::now();
    let mulberry32 = golden::fingerprint(Sizes { mulberry32: sizes.mulberry32, samples: 0 }).mulberry32;
    let mulberry32_ms = ms(t);
    let parts: Vec<(golden::FunctionPrint, f64)> = Function::ALL
        .into_iter()
        .map(|f| {
            let t = Instant::now();
            let p = golden::probe(f, sizes.samples);
            (p, ms(t))
        })
        .collect();
    let libm: Vec<f64> = Function::ALL.into_iter().map(|f| libm_ns(f, sizes.samples)).collect();

    // The job, in one go and in steps of each size.
    let t = Instant::now();
    let once = golden::fingerprint(sizes);
    let once_ms = ms(t);
    let stepped: Vec<(u32, Fingerprint, f64)> = STEPS
        .into_iter()
        .map(|n| {
            let t = Instant::now();
            let mut job = GoldenJob::new(sizes);
            while !job.step(n).finished {}
            (n, job.finish(), ms(t))
        })
        .collect();

    let computed: Value = serde_json::from_str(&once.to_json()).expect("the fingerprint is JSON");
    let mut differences = Vec::new();
    diff(&golden["fingerprint"], &computed, "fingerprint", &mut differences);
    let version_ok = golden["engine"] == engine::VERSION;
    if !version_ok {
        differences.push(format!("engine: golden.json is for {}, this is {}", golden["engine"], engine::VERSION));
    }
    let steps_agree = stepped.iter().all(|(_, f, _)| *f == once);
    let parts_agree = mulberry32 == once.mulberry32 && parts.iter().zip(&once.maths).all(|((p, _), q)| p == q);
    let ok = differences.is_empty() && steps_agree && parts_agree;

    let expected = |path: &[&str]| path.iter().fold(&golden["fingerprint"], |v, k| &v[*k]).as_str().map(str::to_owned);
    if as_json {
        let mut timings = serde_json::Map::new();
        timings.insert("mulberry32".into(), json!(mulberry32_ms));
        for (p, t) in &parts {
            timings.insert(p.function.name().into(), json!(t));
        }
        timings.insert("once".into(), json!(once_ms));
        let libm_ns: serde_json::Map<String, Value> =
            Function::ALL.into_iter().zip(&libm).map(|(f, ns)| (f.name().into(), json!(ns))).collect();
        for (n, _, t) in &stepped {
            timings.insert(format!("steps of {n}"), json!(t));
        }
        let report = json!({
            "target": target,
            "build": build,
            "engine": engine::VERSION,
            "ok": ok,
            "agree": { "golden": differences.is_empty(), "steps": steps_agree, "parts": parts_agree },
            "differences": differences,
            "fingerprint": computed,
            "ms": timings,
            "libm_ns_per_call": libm_ns,
        });
        println!("{}", serde_json::to_string_pretty(&report).unwrap());
    } else {
        let mark = |same: bool| if same { "ok" } else { "DIFFERS" };
        println!("golden test: engine {}, {target}, {build} build", engine::VERSION);
        println!(
            "  {:<11} {} seeds × {:<8}  fnv {}                {:>8.1} ms  {}",
            "mulberry32",
            MULBERRY32_SEEDS.len(),
            sizes.mulberry32,
            hex(mulberry32),
            mulberry32_ms,
            mark(expected(&["mulberry32", "fnv"]) == Some(hex(mulberry32)))
        );
        for ((p, t), ns) in parts.iter().zip(&libm) {
            let name = p.function.name();
            let same = expected(&["maths", "functions", name, "inputs"]) == Some(hex(p.inputs))
                && expected(&["maths", "functions", name, "outputs"]) == Some(hex(p.outputs));
            println!(
                "  {name:<11} {:>8} samples   inputs {} outputs {} {t:>8.1} ms  {:<7}  libm alone {ns:>5.0} ns a call",
                sizes.samples,
                hex(p.inputs),
                hex(p.outputs),
                mark(same)
            );
        }
        println!("  (a part's time covers making its inputs, the calls and the hashes)");
        let steps: Vec<String> = stepped.iter().map(|(n, _, t)| format!("in steps of {n}: {t:.0} ms")).collect();
        println!(
            "  the job in one go: {once_ms:.0} ms; {}: {}",
            steps.join(", "),
            if steps_agree { "the same result" } else { "DIFFERENT RESULTS" }
        );
        if !parts_agree {
            println!("  the parts computed one by one differ from the job's");
        }
        for d in &differences {
            println!("  {d}");
        }
        println!("{}", if ok { "all agree with golden.json" } else { "FAILED" });
    }
    if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

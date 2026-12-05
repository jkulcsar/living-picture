//! `lp`: the engine on the command line (PLAN.md §3). For now, the golden
//! test natively (on the Mac, and on the Pi 1 through
//! `scripts/golden-pi.sh`), and the generators, with their pictures'
//! budgets.

use std::process::ExitCode;
use std::time::Instant;

use engine::generators::{self, Family, Generator, chladni};
use engine::geom::{Point, Rect};
use engine::golden::generators::{GeneratorsJob, GeneratorsPrint};
use engine::golden::picture::{PictureJob, PicturePrint, part_name};
use engine::golden::{self, Fingerprint, Function, GOLDEN_JSON, GoldenJob, MULBERRY32_SEEDS, Sizes};
use engine::job::Job;
use engine::ledger::{FULL, Ledger};
use engine::paths::Paths;
use engine::picture::{ComposeJob, Options};
use engine::plan;
use engine::profile::Profile;
use serde_json::{Value, json};

const USAGE: &str = "\
usage: lp <command>

  version           the versions of lp and the engine
  golden [--json]   the golden test: compute the fingerprint in one go and
                    in steps of two sizes, compare it with golden.json and
                    time each part (mulberry32, the maths, the test
                    picture, the generators), and libm alone; exit status 1
                    on any difference
  golden --emit     print golden.json as this build computes it, to bless a
                    new engine version (crates/engine/README.md)
  gen <family> [parameters | --seed S] [--area a3|prototype] [-o FILE]
                    run a generator: print its paths, points and line, write
                    its raw paths to FILE (paths.bin), then compose them
                    with no caption and print the budget and the fullest
                    5 mm cell. Families and their parameters, the defaults
                    where none is given:
                      chladni  --n N --m M (modes, 1 to 20, n != m)
                               --levels L (0 to 20 on each side)
                    --seed S draws the parameters as the prototype's
                    vary(S) does. --area a3 (the default) draws in the
                    kit's picture, 404 x 281 mm at (8, 8) on its A3 sheet;
                    --area prototype in the prototype's inner box,
                    444 x 314 mm at (8, 8) on a 460 x 330 mm sheet, with
                    A3's pens and motion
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
        ["gen", rest @ ..] => match parse_gen(rest) {
            Ok(g) => run_gen(g),
            Err(e) => {
                eprintln!("lp gen: {e}");
                eprint!("{USAGE}");
                ExitCode::from(2)
            }
        },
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

/// What `lp gen` runs.
struct Gen {
    generator: Generator,
    seed: Option<u32>,
    area: &'static str,
    profile: Profile,
    out: Option<String>,
}

/// The prototype's sheet, 460 × 330 mm, with its 8 mm margin, and A3's
/// pens and motion; the pen starts and parks at its bottom left corner.
fn prototype_profile() -> Profile {
    let mut p = Profile::a3();
    p.area = Rect::mm(0, 0, 460, 330);
    p.picture = p.area.inset(8_000);
    p.caption = Rect::mm(8, 323, 444, 5);
    p.start = Point::new(0, 330_000);
    p.park = p.start;
    p
}

fn parse_gen(args: &[&str]) -> Result<Gen, String> {
    let (&name, mut rest) = args.split_first().ok_or("which family?")?;
    let family = Family::from_name(name).ok_or_else(|| {
        let names: Vec<&str> = Family::ALL.iter().map(|f| f.name()).collect();
        format!("no family {name:?}: there is {}", names.join(", "))
    })?;
    let mut generator = family.defaults();
    let (mut seed, mut set, mut area, mut out) = (None, false, "a3", None);
    while let [flag, more @ ..] = rest {
        // The flag's value, if one follows: a flag the family doesn't know
        // is refused as such, with a value or without.
        let (value, more) = more.split_first().map_or((None, more), |(v, more)| (Some(*v), more));
        rest = more;
        let value = || value.ok_or_else(|| format!("{flag} needs a value"));
        // A number that isn't a u32 is refused here, naming the flag's
        // range; one that is but is out of range, by the family's check.
        let number = |min: u32, max: u32| {
            let v = value()?;
            v.parse::<u32>().map_err(|_| format!("{flag} takes a whole number from {min} to {max}, not {v:?}"))
        };
        match (*flag, &mut generator) {
            ("--seed", _) => seed = Some(number(0, u32::MAX)?),
            ("--area", _) => {
                area = match value()? {
                    "a3" => "a3",
                    "prototype" => "prototype",
                    v => return Err(format!("--area takes a3 or prototype, not {v:?}")),
                }
            }
            ("-o", _) => out = Some(value()?.to_owned()),
            ("--n", Generator::Chladni(p)) => (p.n, set) = (number(1, chladni::MAX_MODE)?, true),
            ("--m", Generator::Chladni(p)) => (p.m, set) = (number(1, chladni::MAX_MODE)?, true),
            ("--levels", Generator::Chladni(p)) => (p.levels, set) = (number(0, chladni::MAX_LEVELS)?, true),
            _ => return Err(format!("{name} takes no {flag}")),
        }
    }
    if let Some(s) = seed {
        if set {
            return Err("--seed draws the parameters: give one or the other".into());
        }
        generator = family.vary(s);
    }
    let profile = if area == "a3" { Profile::a3() } else { prototype_profile() };
    Ok(Gen { generator, seed, area, profile, out })
}

/// Metres, from micrometres.
fn metres(um: f64) -> f64 {
    um / 1e6
}

fn run_gen(g: Gen) -> ExitCode {
    let area = g.profile.picture;
    let Gen { generator, profile, .. } = g;
    if let Err(e) = generators::GeneratorJob::units(generator, area) {
        eprintln!("lp gen: {e}");
        return ExitCode::from(2);
    }
    let how = match g.seed {
        Some(s) => format!("seed {s}"),
        None => "parameters given or the defaults".into(),
    };
    let params = match generator {
        Generator::Chladni(chladni::Params { n, m, levels }) => format!("n {n}, m {m}, levels {levels}"),
    };
    println!("lp gen {}: {params} ({how})", generator.family().name());
    println!("  label      {}", generator.label());
    println!(
        "  area       {}: {} x {} mm at ({}, {}) mm",
        g.area,
        area.width() as f64 / 1e3,
        area.height() as f64 / 1e3,
        area.x0 as f64 / 1e3,
        area.y0 as f64 / 1e3
    );
    let t = Instant::now();
    let raw = match generators::generate(generator, area) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("lp gen: {e}");
            return ExitCode::from(2);
        }
    };
    let gen_ms = ms(t);
    println!(
        "  generated  {} paths, {} points, {:.2} m of line  ({gen_ms:.1} ms)",
        raw.len(),
        raw.point_count(),
        metres(raw.length())
    );
    if let Some(file) = &g.out {
        let bin = raw.to_bin();
        if let Err(e) = std::fs::write(file, &bin) {
            eprintln!("lp gen: {file}: {e}");
            return ExitCode::FAILURE;
        }
        println!("  wrote      {file}: paths.bin, {} bytes", bin.len());
    }
    let t = Instant::now();
    let job = match ComposeJob::new(raw, Paths::new(), &profile, Options::DEFAULT) {
        Ok(j) => j,
        Err(e) => {
            eprintln!("lp gen: composing: {e}");
            return ExitCode::FAILURE;
        }
    };
    let (composed, _) = job.finish_with_ledger();
    let compose_ms = ms(t);
    let ledger = Ledger::measure(profile.grid(), &profile.caps(), &composed);
    println!(
        "  composed   {} paths, {} points, {:.2} m of line; fullest 5 mm cell {:.1} % of its cap, {} over  ({compose_ms:.1} ms)",
        composed.len(),
        composed.point_count(),
        metres(composed.length()),
        // Floored, so a cell just under the cap doesn't read 100 %.
        (ledger.max_fill() * 1_000 / FULL) as f64 / 10.0,
        ledger.cells_over()
    );
    let t = Instant::now();
    let b = plan::budget(&composed, &profile.motion, profile.start, Some(profile.park));
    println!(
        "  budget     {:.1} min (drawing {:.1}, travel {:.1}, pen {:.1}), {} lifts, {:.2} m down, {:.2} m up  ({:.1} ms)",
        b.minutes(),
        b.draw_s / 60.0,
        b.travel_s / 60.0,
        b.pen_s / 60.0,
        b.lifts,
        b.draw_mm / 1e3,
        b.travel_mm / 1e3,
        ms(t)
    );
    ExitCode::SUCCESS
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

/// The picture part alone, its stages timed: (name, ms), in the order each
/// first comes; order's stages come round for each pen and add up.
fn picture_part(walks: u32) -> (PicturePrint, Vec<(&'static str, f64)>) {
    let mut job = PictureJob::new(walks);
    let mut times: Vec<(&'static str, f64)> = Vec::new();
    while !job.progress().finished {
        let name = part_name(job.progress().part);
        let t = Instant::now();
        // A step ends where a part begins.
        job.step(u32::MAX);
        match times.iter_mut().find(|(n, _)| *n == name) {
            Some((_, ms_)) => *ms_ += ms(t),
            None => times.push((name, ms(t))),
        }
    }
    (job.finish(), times)
}

/// The generator part alone, its stages timed as the picture's are: each
/// comes round for each generator picture, and adds up.
fn generators_part(per_family: u32) -> (GeneratorsPrint, Vec<(&'static str, f64)>) {
    let mut job = GeneratorsJob::new(per_family);
    let mut times: Vec<(&'static str, f64)> = Vec::new();
    while !job.progress().finished {
        let name = golden::generators::part_name(job.progress().part);
        let t = Instant::now();
        job.step(u32::MAX);
        match times.iter_mut().find(|(n, _)| *n == name) {
            Some((_, ms_)) => *ms_ += ms(t),
            None => times.push((name, ms(t))),
        }
    }
    (job.finish(), times)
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
    let mulberry32 =
        golden::fingerprint(Sizes { mulberry32: sizes.mulberry32, samples: 0, picture: 0, generators: 0 }).mulberry32;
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
    let (picture, picture_ms) = picture_part(sizes.picture);
    let (generators, generators_ms) = generators_part(sizes.generators);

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
    let parts_agree = mulberry32 == once.mulberry32
        && parts.iter().zip(&once.maths).all(|((p, _), q)| p == q)
        && once.picture.as_ref() == Some(&picture)
        && once.generators.as_ref() == Some(&generators);
    let ok = differences.is_empty() && steps_agree && parts_agree;

    let expected = |path: &[&str]| path.iter().fold(&golden["fingerprint"], |v, k| &v[*k]).as_str().map(str::to_owned);
    if as_json {
        let mut timings = serde_json::Map::new();
        timings.insert("mulberry32".into(), json!(mulberry32_ms));
        for (p, t) in &parts {
            timings.insert(p.function.name().into(), json!(t));
        }
        for (name, t) in picture_ms.iter().chain(&generators_ms) {
            timings.insert((*name).into(), json!(t));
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
        let p = &picture;
        let same = golden["fingerprint"]["picture"] == computed["picture"];
        println!(
            "  {:<11} {} walks, {} points in; {} paths, {} points out; {:.1} min, {} lifts  {}",
            "picture",
            p.walks,
            p.input.points,
            p.composed.paths,
            p.composed.points,
            p.plan.seconds / 60.0,
            p.plan.lifts,
            mark(same)
        );
        println!(
            "  {:<11} fullest cell {:.1} % of its cap, {} over, the job's ledger {}; dropping paths under {} mm leaves {}",
            "",
            // Floored, so a cell just under the cap doesn't read 100 %.
            (p.ledger.max_fill * 1_000 / engine::ledger::FULL) as f64 / 10.0,
            p.ledger.cells_over,
            if p.ledger.agrees { "agrees" } else { "DIFFERS" },
            engine::golden::picture::DROP_UM as f64 / 1_000.0,
            p.dropped.paths
        );
        println!(
            "  {:<11} plan fnv {}, the budget alone {}; ink {} × {} fnv {} {}",
            "",
            hex(p.plan.fnv),
            if p.plan.budget_agrees { "agrees" } else { "DIFFERS" },
            p.ink.width,
            p.ink.height,
            hex(p.ink.density),
            hex(p.ink.rgba)
        );
        let stages: Vec<String> =
            picture_ms.iter().map(|(n, t)| format!("{} {t:.1}", n.trim_start_matches("picture: "))).collect();
        println!("  {:<11} ms: {}", "", stages.join(", "));
        let same = golden["fingerprint"]["generators"] == computed["generators"];
        println!(
            "  {:<11} {} a family: the defaults, then vary(seed); raw, then composed  {}",
            "generators",
            generators.per_family,
            mark(same)
        );
        for g in &generators.pictures {
            let which = match g.seed {
                Some(seed) => format!("seed {seed}"),
                None => "defaults".into(),
            };
            println!(
                "  {:<11} {} {which}: {} paths, {} points; {} paths, {} points; fullest cell {:.1} % of its cap, {} over, the job's ledger {}",
                "",
                g.generator.family().name(),
                g.raw.paths,
                g.raw.points,
                g.composed.paths,
                g.composed.points,
                (g.ledger.max_fill * 1_000 / engine::ledger::FULL) as f64 / 10.0,
                g.ledger.cells_over,
                if g.ledger.agrees { "agrees" } else { "DIFFERS" }
            );
        }
        let total: f64 = generators_ms.iter().map(|(_, t)| t).sum();
        let stages: Vec<String> = generators_ms.iter().map(|(n, t)| format!("{n} {t:.1}")).collect();
        println!("  {:<11} ms: {}; all {total:.1}", "", stages.join(", "));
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

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(args: &[&str]) -> Gen {
        parse_gen(args).unwrap_or_else(|e| panic!("{args:?}: {e}"))
    }

    fn refused(args: &[&str]) -> String {
        parse_gen(args).err().unwrap_or_else(|| panic!("{args:?} was taken"))
    }

    #[test]
    fn gen_takes_parameters_or_a_seed() {
        let g = parsed(&["chladni"]);
        assert_eq!((g.generator, g.seed, g.area, g.out), (Family::Chladni.defaults(), None, "a3", None));
        assert_eq!(g.profile, Profile::a3());
        let g = parsed(&["chladni", "--n", "4", "--levels", "0", "--area", "prototype", "-o", "x.bin"]);
        assert_eq!(g.generator, Generator::Chladni(chladni::Params { n: 4, m: 7, levels: 0 }));
        assert_eq!((g.seed, g.area, g.out.as_deref()), (None, "prototype", Some("x.bin")));
        // The prototype's inner box on its 460 × 330 mm sheet.
        assert_eq!(g.profile.picture, Rect::mm(8, 8, 444, 314));
        // The prototype's vary(1).
        let g = parsed(&["chladni", "--seed", "1"]);
        assert_eq!(g.generator, Generator::Chladni(chladni::Params { n: 5, m: 8, levels: 5 }));
        assert_eq!(g.seed, Some(1));
        assert_eq!(parsed(&["chladni", "--seed", "4294967295"]).generator, Family::Chladni.vary(u32::MAX));
        // A whole number out of the family's range is taken here, and
        // refused by the check run_gen makes before it prints anything.
        let g = parsed(&["chladni", "--n", "0"]);
        let e = generators::GeneratorJob::units(g.generator, g.profile.picture).unwrap_err();
        assert_eq!(e.to_string(), "n = 0: it takes 1 to 20");
        let g = parsed(&["chladni", "--n", "5", "--m", "5"]);
        assert!(generators::GeneratorJob::units(g.generator, g.profile.picture).is_err());
    }

    #[test]
    fn gen_says_what_is_wrong() {
        for (args, message) in [
            (&[][..], "which family?"),
            (&["spiral"], "no family \"spiral\": there is chladni"),
            // A flag the family doesn't know, wherever it is.
            (&["chladni", "--foo", "1"], "chladni takes no --foo"),
            (&["chladni", "--bogus"], "chladni takes no --bogus"),
            (&["chladni", "--help"], "chladni takes no --help"),
            (&["chladni", "--seed", "3", "extra"], "chladni takes no extra"),
            // A flag it knows, without its value.
            (&["chladni", "--n"], "--n needs a value"),
            (&["chladni", "--seed", "1", "-o"], "-o needs a value"),
            // Values that aren't whole numbers in u32, or aren't an area.
            (
                &["chladni", "--seed", "4294967296"],
                "--seed takes a whole number from 0 to 4294967295, not \"4294967296\"",
            ),
            (&["chladni", "--seed", "-1"], "--seed takes a whole number from 0 to 4294967295, not \"-1\""),
            (&["chladni", "--n", "x"], "--n takes a whole number from 1 to 20, not \"x\""),
            (&["chladni", "--m", "99999999999"], "--m takes a whole number from 1 to 20, not \"99999999999\""),
            (&["chladni", "--levels", "1.5"], "--levels takes a whole number from 0 to 20, not \"1.5\""),
            (&["chladni", "--area", "a4"], "--area takes a3 or prototype, not \"a4\""),
            // A seed draws the parameters.
            (&["chladni", "--seed", "1", "--n", "4"], "--seed draws the parameters: give one or the other"),
            (&["chladni", "--levels", "4", "--seed", "1"], "--seed draws the parameters: give one or the other"),
        ] {
            assert_eq!(refused(args), message, "{args:?}");
        }
    }
}

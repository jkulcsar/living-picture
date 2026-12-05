//! The browser's interface to the engine (PLAN.md §3): plain `extern "C"`
//! exports, no glue code. `app/src/engine/engine.ts` is the other half.
//!
//! # The ABI, version 3
//!
//! - **Buffers** cross in the module's memory. `lp_alloc(len)` returns a
//!   block of `len` bytes aligned to 8, and `lp_free(ptr, len)` gives it
//!   back. Inputs are lent: the caller allocates a block, writes the input
//!   into it, makes the call and frees the block.
//! - **Results.** A call that can fail returns a result: a block of
//!   `8 + len` bytes, `[status: u32][len: u32][payload: len bytes]`. Status 0
//!   is success, and the payload is the output; status 1 is a refusal, and
//!   the payload a UTF-8 message. The caller copies the payload out and
//!   frees the block with `lp_free(ptr, 8 + len)`.
//! - Numbers are little-endian. A payload starts 8-byte aligned. Pointers
//!   and lengths are u32: JavaScript reads an export's i32 result as
//!   signed, so it takes a pointer with `>>> 0` (memory can pass 2 GiB).
//! - **Memory can grow** during any call, which detaches the caller's views
//!   of it: views are taken afresh after every call.
//! - **A panic traps** (WebAssembly's `unreachable`) after keeping its
//!   message for `lp_panic_message`. Rust's state is then undefined, so the
//!   caller replaces the instance. When memory runs out, `lp_alloc` panics
//!   with the block's size, unless too little is left even for the panic's
//!   message; that trap, like one inside the engine (a `Vec` growing, where
//!   std aborts), comes without a message.
//! - **Jobs** (PLAN.md §3, resumable jobs): `lp_job_start` makes one and
//!   returns its handle, `lp_job_step` runs part of it, `lp_job_finish` runs
//!   the rest and hands over the result, `lp_job_drop` cancels it.
//!   `lp_job_part_name` names the parts a step reports. The kinds: 1 the
//!   golden fingerprint, 2 the compose job, 3 the generator job.
//! - **Pictures** cross as `paths.bin` (`engine::paths`), read with the
//!   ABI's own limits: [`LIMITS`] for a picture going into the compose job
//!   (half a million paths, two million points), [`CAPTION_LIMITS`] for its
//!   caption, and [`RESULT_LIMITS`] for a composed picture, which the job
//!   hands back and `lp_budget` and `lp_ink` take. The compose job
//!   (kind 2), `lp_budget`, `lp_ink` and `lp_caption` work for the A3
//!   profile (`engine::profile::Profile::a3`) until the frame serves its
//!   own.
//! - **Generators** (PLAN.md §4.1): `lp_generator` describes a family and
//!   one generator of it (its parameters and their ranges, the values, the
//!   label), so the app asks for parameters without knowing the family; the
//!   generator job (kind 3) draws a generator's raw paths over an area,
//!   held to [`LIMITS`] so the compose job takes them. Both take a
//!   generator in one form (`read_generator`): `[family: u32]
//!   [source: u32]`, then nothing (source 0, the family's defaults),
//!   `[seed: u32]` (1, the family's `vary(seed)`, as the prototype draws
//!   it) or `[value: f64]` for each of the family's parameters in
//!   `lp_generator`'s order (2). Values cross as f64, so a family with a
//!   fractional parameter needs no new layout; a whole parameter refuses a
//!   fraction. A family is its index in `engine::generators::Family::ALL`
//!   (0 Chladni).
//! - **Memory** at those limits, the peak in Node 24, each case in a fresh
//!   instance (memory never shrinks): `lp_budget` 170 MB for one path of
//!   three million points, 39 MB for a million short paths; the compose job
//!   77–125 MB for half a million dots or short strokes, 38–77 MB for one
//!   path of two million points, under 20 MB for a caption at its limit;
//!   `lp_ink` at 4 px/mm 48–52 MB; the golden job at its most walks 39 MB;
//!   the generator job 37 MB for Chladni's most (modes 19 and 20 with 20
//!   levels over the largest area, 1,200 mm square: 93 ms), 6 MB for the
//!   same at the kit's A3 picture.
//!   With the engine's own limits (ten million points) one budget had
//!   taken 1.1 GB, and a million paths through the compose job 250 MB. How
//!   much a phone allows is not measured.
//!
//! Version 2 added the compose job, the three picture calls and
//! `lp_job_part_name`, and the golden job's picture: job kind 1 also takes `[mulberry32 count: u32]
//! [samples: u32][walks: u32]`, and with an empty input it makes the golden
//! picture too, so its JSON has a `picture` key and its parts run on to 17.
//!
//! Version 3 added the generators (engine 0.3.0, S1 item 4):
//! - the golden job's generator pictures: job kind 1 also takes
//!   `[mulberry32 count: u32][samples: u32][walks: u32][pictures per
//!   generator family: u32]`, up to `engine::golden::Sizes::MAX_GENERATORS`;
//!   with an empty input it draws the golden generator pictures too, so its
//!   JSON has a `generators` key and its parts run on to 25. The 8- and
//!   12-byte forms draw none;
//! - the generator job, kind 3, its parts numbered by family
//!   ([`GENERATOR_PART_STRIDE`]), and `lp_generator`;
//! - `lp_budget`'s ledger: its JSON also has `fullest_cell` and
//!   `cells_over`, and it refuses a pen the profile doesn't have, as
//!   `lp_ink` does.
//!
//! The exports compile natively too, so `cargo test` checks the ABI's Rust
//! half; the WebAssembly build is tested from JavaScript (`app/src/golden`
//! and `app/src/engine`).

use std::alloc::{Layout, alloc, dealloc};
use std::cell::UnsafeCell;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::ptr::NonNull;
use std::sync::{Mutex, MutexGuard};

use engine::caption::{self, Align};
use engine::generators::{Family, Generator, GeneratorJob, Param};
use engine::geom::Rect;
use engine::golden::{Function, GoldenJob, Sizes};
use engine::job::{Job, Progress};
use engine::ledger::{FULL, Ledger};
use engine::paths::{Limits, Paths};
use engine::picture::{ComposeJob, Options};
use engine::plan;
use engine::profile::Profile;
use engine::rand::Mulberry32;

/// The ABI's version, reported by `lp_version`.
pub const ABI: u32 = 3;

/// Job kind 1: the golden fingerprint (`engine::golden`).
pub const JOB_GOLDEN: u32 = 1;

/// Job kind 2: a picture through the composer and order
/// (`engine::picture::ComposeJob`).
pub const JOB_COMPOSE: u32 = 2;

/// Job kind 3: a generator's raw paths over an area
/// (`engine::generators::GeneratorJob`).
pub const JOB_GENERATOR: u32 = 3;

/// A generator job's parts, as `lp_job_step` reports them, are numbered
/// `family index × GENERATOR_PART_STRIDE + the family's own part`
/// (`engine::generators::Family::part_name`): families have parts of their
/// own (Chladni's are the contour tracer's, values then contours), so the
/// number says whose part it is, and `lp_job_part_name` names it without
/// being told the family. For Chladni, family 0, the parts are 0 "values",
/// 1 "contours" and 2 "done".
pub const GENERATOR_PART_STRIDE: u32 = 1 << 16;

/// A generator's source: the family's defaults.
pub const FROM_DEFAULTS: u32 = 0;
/// A generator's source: the family's `vary(seed)`.
pub const FROM_SEED: u32 = 1;
/// A generator's source: values given for each parameter.
pub const FROM_VALUES: u32 = 2;

/// The most a picture holds going into the compose job: past it, the job
/// would need more memory than a phone can be relied on for (the module's
/// doc gives the peaks). The engine's own limits (`Limits::DEFAULT`) are
/// for files on the Mac and the Pi.
pub const LIMITS: Limits = Limits { paths: 500_000, points: 2_000_000 };

/// The most a composed picture holds: the compose job's result, and what
/// `lp_budget` and `lp_ink` take. More than goes in, since clipping and the
/// cap add points at borders (700,000 strokes of 1 mm across cell borders
/// came out with half as many points again).
pub const RESULT_LIMITS: Limits = Limits { paths: 1_000_000, points: 3_000_000 };

/// The most the compose job's caption holds: a few times what `lp_caption`
/// makes at most (906 paths and 11,152 points, for 1,024 bytes of '{'). A
/// caption is neither simplified nor held to a minimum run, so the cap can
/// cut it into many pieces: 100,000 strokes given as a caption made 5.6
/// million points.
pub const CAPTION_LIMITS: Limits = Limits { paths: 4_096, points: 65_536 };

/// The finest ink preview `lp_ink` makes, in pixels per mm: an A3 sheet at
/// 4 px/mm is 1680 × 1188 pixels.
pub const MAX_INK_PX_PER_MM: u32 = 4;

/// The longest caption `lp_caption` sets, in bytes of UTF-8.
pub const MAX_CAPTION_BYTES: usize = 1024;

/// The caption's cap height, µm, before it shrinks to fit its box.
pub const CAPTION_HEIGHT_UM: u32 = 2_500;

/// The most values `lp_mulberry32` makes in one call (64 MB).
pub const MAX_MULBERRY32: u32 = 1 << 24;

const ALIGN: usize = 8;
const OK: u32 = 0;
const REFUSED: u32 = 1;

// ---------- memory ----------

fn layout(len: usize) -> Layout {
    Layout::from_size_align(len, ALIGN).expect("block too large")
}

/// A block of `len` bytes, aligned to 8. A trap if memory runs out.
#[unsafe(no_mangle)]
pub extern "C" fn lp_alloc(len: usize) -> *mut u8 {
    hook();
    if len == 0 {
        return NonNull::<u64>::dangling().as_ptr().cast();
    }
    let layout = layout(len);
    // SAFETY: the layout's size isn't zero.
    let p = unsafe { alloc(layout) };
    if p.is_null() {
        // A panic rather than handle_alloc_error, which aborts without
        // calling the hook: the caller then learns why the engine trapped.
        panic!("out of memory: no block of {len} bytes");
    }
    p
}

/// Gives a block back.
///
/// # Safety
/// `ptr` and `len` are a block from `lp_alloc`, or a result, not yet freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lp_free(ptr: *mut u8, len: usize) {
    if len != 0 {
        // SAFETY: the caller's promise, and lp_alloc's layout for this len.
        unsafe { dealloc(ptr, layout(len)) }
    }
}

/// # Safety
/// `ptr` and `len` are a live block from `lp_alloc`, or `len` is 0.
unsafe fn input<'a>(ptr: *const u8, len: usize) -> &'a [u8] {
    if len == 0 {
        &[]
    } else {
        // SAFETY: the caller's promise.
        unsafe { std::slice::from_raw_parts(ptr, len) }
    }
}

fn result(status: u32, payload: &[u8]) -> *mut u8 {
    let len = u32::try_from(payload.len()).expect("a payload over 4 GB");
    let block = lp_alloc(8 + payload.len());
    // SAFETY: the block holds 8 + payload.len() bytes.
    unsafe {
        block.cast::<[u8; 4]>().write(status.to_le_bytes());
        block.add(4).cast::<[u8; 4]>().write(len.to_le_bytes());
        std::ptr::copy_nonoverlapping(payload.as_ptr(), block.add(8), payload.len());
    }
    block
}

fn respond(r: Result<Vec<u8>, String>) -> *mut u8 {
    match r {
        Ok(payload) => result(OK, &payload),
        Err(message) => result(REFUSED, message.as_bytes()),
    }
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

fn f64_at(b: &[u8], at: usize) -> f64 {
    f64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}

// ---------- calls ----------

/// The versions, as JSON: `{"engine":"<engine::VERSION>","abi":<ABI>}`.
#[unsafe(no_mangle)]
pub extern "C" fn lp_version() -> *mut u8 {
    hook();
    respond(Ok(format!("{{\"engine\":\"{}\",\"abi\":{ABI}}}", engine::VERSION).into_bytes()))
}

/// mulberry32's stream. In: `[seed: u32][count: u32]`. Out: `count` u32s.
///
/// # Safety
/// `ptr` and `len` are a live block from `lp_alloc`, or `len` is 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lp_mulberry32(ptr: *const u8, len: usize) -> *mut u8 {
    hook();
    // SAFETY: the caller's promise.
    let input = unsafe { input(ptr, len) };
    respond(mulberry32(input))
}

fn mulberry32(input: &[u8]) -> Result<Vec<u8>, String> {
    if input.len() != 8 {
        return Err(format!("mulberry32 takes 8 bytes, a seed and a count; got {}", input.len()));
    }
    let (seed, count) = (u32_at(input, 0), u32_at(input, 4));
    if count > MAX_MULBERRY32 {
        return Err(format!("mulberry32 makes at most {MAX_MULBERRY32} values a call; asked for {count}"));
    }
    let mut r = Mulberry32::new(seed);
    let mut out = Vec::with_capacity(count as usize * 4);
    for _ in 0..count {
        out.extend_from_slice(&r.next_u32().to_le_bytes());
    }
    Ok(out)
}

/// libm on many inputs: the maths probe's functions, for comparing a build's
/// results input by input. In: `[function: u32][reserved: u32][f64 …]`, the
/// function by its index in `Function::ALL` (sin 0, cos 1, exp 2, ln 3,
/// atan2 4, pow 5, hypot 6), then one f64 per sample, or two (x, y) for
/// atan2, pow and hypot. Out: one f64 per sample, NaNs as libm made them.
///
/// # Safety
/// `ptr` and `len` are a live block from `lp_alloc`, or `len` is 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lp_libm(ptr: *const u8, len: usize) -> *mut u8 {
    hook();
    // SAFETY: the caller's promise.
    let input = unsafe { input(ptr, len) };
    respond(libm_many(input))
}

fn libm_many(input: &[u8]) -> Result<Vec<u8>, String> {
    if input.len() < 8 {
        return Err("libm takes [function: u32][reserved: u32][f64 …]".into());
    }
    let index = u32_at(input, 0);
    let f = Function::from_index(index).ok_or_else(|| format!("no maths function {index}"))?;
    let values = &input[8..];
    let width = 8 * f.arity();
    if !values.len().is_multiple_of(width) {
        return Err(format!("{} takes {width} bytes a sample; got {}", f.name(), values.len()));
    }
    let mut out = Vec::with_capacity(values.len() / f.arity());
    for s in values.chunks_exact(width) {
        let y = if f.arity() == 2 { f64_at(s, 8) } else { 0.0 };
        out.extend_from_slice(&f.eval(f64_at(s, 0), y).to_le_bytes());
    }
    Ok(out)
}

/// The paths in a `paths.bin`, within `limits`, or why not.
fn read_paths(bin: &[u8], limits: Limits) -> Result<Paths, String> {
    Paths::from_bin(bin, limits).map_err(|e| e.to_string())
}

/// Refuses `n` paths of `points` points past `limits`, saying whose they
/// are.
fn within(n: usize, points: usize, limits: Limits, whose: &str) -> Result<(), String> {
    if n > limits.paths as usize || points > limits.points as usize {
        return Err(format!(
            "{whose} has {n} paths and {points} points; the picture calls take at most {} paths and {} points",
            limits.paths, limits.points
        ));
    }
    Ok(())
}

/// Refuses a pen the profile doesn't have.
fn check_pens(paths: &Paths, profile: &Profile) -> Result<(), String> {
    match paths.iter().find(|p| profile.pen(p.pen).is_none()) {
        Some(p) => Err(format!("pen {}: the profile has {} pens", p.pen, profile.pens.len())),
        None => Ok(()),
    }
}

/// A float in JSON: `null` where JSON has no number for it.
fn json_number(v: f64) -> String {
    if v.is_finite() { format!("{v}") } else { "null".into() }
}

/// A string in JSON, quoted, with `"`, `\` and control characters escaped.
fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A picture's budget (`engine::plan::budget`), as JSON: `seconds`,
/// `minutes`, `draw_s`, `travel_s`, `pen_s`, `draw_mm`, `travel_mm`,
/// `lifts` and `segments`; and the ink cap's ledger measured from the
/// paths (`engine::ledger`): `fullest_cell`, the fullest 5 mm cell's ink as
/// a share of its pen's cap (1 is full), and `cells_over`, the cells over
/// their cap (none in a composed picture). In: the picture's `paths.bin`,
/// in drawing order, with the profile's pens only.
///
/// Meant for a composed picture, whose line the ink cap bounds. On raw
/// input it can take seconds in one call that can't be cancelled: one path
/// of two million points 1 µm apart took 3.5 s in a fresh instance in V8
/// (1.2 s once warm), at 112 MB.
///
/// # Safety
/// `ptr` and `len` are a live block from `lp_alloc`, or `len` is 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lp_budget(ptr: *const u8, len: usize) -> *mut u8 {
    hook();
    // SAFETY: the caller's promise.
    let input = unsafe { input(ptr, len) };
    respond(budget(input))
}

fn budget(input: &[u8]) -> Result<Vec<u8>, String> {
    let paths = read_paths(input, RESULT_LIMITS)?;
    let profile = Profile::a3();
    check_pens(&paths, &profile)?;
    let b = plan::budget(&paths, &profile.motion, profile.start, Some(profile.park));
    let ledger = Ledger::measure(profile.grid(), &profile.caps(), &paths);
    Ok(format!(
        "{{\"seconds\":{},\"minutes\":{},\"draw_s\":{},\"travel_s\":{},\"pen_s\":{},\"draw_mm\":{},\"travel_mm\":{},\"lifts\":{},\"segments\":{},\"fullest_cell\":{},\"cells_over\":{}}}",
        json_number(b.seconds),
        json_number(b.minutes()),
        json_number(b.draw_s),
        json_number(b.travel_s),
        json_number(b.pen_s),
        json_number(b.draw_mm),
        json_number(b.travel_mm),
        b.lifts,
        b.segments,
        json_number(ledger.max_fill() as f64 / FULL as f64),
        ledger.cells_over()
    )
    .into_bytes())
}

/// The ink preview of a picture over the whole sheet (`engine::ink`). In:
/// `[px_per_mm: u32][paths.bin]`, 1 to [`MAX_INK_PX_PER_MM`] pixels per mm.
/// Out: `[width: u32][height: u32]`, then the pixels' RGBA, row by row
/// from the top left.
///
/// Meant for a composed picture, as `lp_budget` is: a composed picture to
/// the cap (225 m of line) took 59 ms at 4 px/mm, its raw input (4 km)
/// 679 ms, and 100,000 segments along the sheet's diagonal 8.3 s.
///
/// # Safety
/// `ptr` and `len` are a live block from `lp_alloc`, or `len` is 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lp_ink(ptr: *const u8, len: usize) -> *mut u8 {
    hook();
    // SAFETY: the caller's promise.
    let input = unsafe { input(ptr, len) };
    respond(ink(input))
}

fn ink(input: &[u8]) -> Result<Vec<u8>, String> {
    if input.len() < 4 {
        return Err("the ink preview takes [px_per_mm: u32][paths.bin]".into());
    }
    let px_per_mm = u32_at(input, 0);
    if !(1..=MAX_INK_PX_PER_MM).contains(&px_per_mm) {
        return Err(format!("the ink preview takes 1 to {MAX_INK_PX_PER_MM} pixels per mm; got {px_per_mm}"));
    }
    let paths = read_paths(&input[4..], RESULT_LIMITS)?;
    let profile = Profile::a3();
    check_pens(&paths, &profile)?;
    let p = engine::ink::preview(&paths, &profile, profile.area, px_per_mm).map_err(|e| format!("{e}"))?;
    let mut out = Vec::with_capacity(8 + p.rgba.len());
    out.extend_from_slice(&p.width.to_le_bytes());
    out.extend_from_slice(&p.height.to_le_bytes());
    out.extend_from_slice(&p.rgba);
    Ok(out)
}

/// A caption (`engine::caption`): the text set in the profile's caption
/// box, right-aligned, with pen 0, at a 2.5 mm cap height or smaller to fit.
/// In: the text, UTF-8, at most [`MAX_CAPTION_BYTES`]. Out: its `paths.bin`.
///
/// # Safety
/// `ptr` and `len` are a live block from `lp_alloc`, or `len` is 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lp_caption(ptr: *const u8, len: usize) -> *mut u8 {
    hook();
    // SAFETY: the caller's promise.
    let input = unsafe { input(ptr, len) };
    respond(set_caption(input))
}

fn set_caption(input: &[u8]) -> Result<Vec<u8>, String> {
    if input.len() > MAX_CAPTION_BYTES {
        return Err(format!("a caption takes at most {MAX_CAPTION_BYTES} bytes; got {}", input.len()));
    }
    let text = std::str::from_utf8(input).map_err(|e| format!("a caption is UTF-8: {e}"))?;
    let profile = Profile::a3();
    Ok(caption::caption(text, profile.caption, CAPTION_HEIGHT_UM, Align::Right, 0).to_bin())
}

/// A generator family and one generator of it, as JSON, so the app asks for
/// a family's parameters, checks them and labels a picture without knowing
/// the family. In: a generator (`read_generator`). Out:
///
/// ```json
/// {"family":"chladni","index":0,
///  "params":[{"name":"n","min":1,"max":20,"whole":true},
///            {"name":"m","min":1,"max":20,"whole":true},
///            {"name":"levels","min":0,"max":20,"whole":true}],
///  "values":{"n":3,"m":7,"levels":7},"seed":null,
///  "label":"Chladni, modes n = 3, m = 7, 15 contour levels"}
/// ```
///
/// `params` are the family's parameters in the order a generator's values
/// take them, with the ranges its check holds them to
/// (`engine::generators::Param`; every one is whole so far); `values` the
/// generator's, in that order; `seed` the seed `vary` drew them from, or
/// null; `label` what the caption says of them (the caller adds the seed
/// and the date). Refuses an unknown family or source, a value that isn't
/// a whole number, and what the family's check refuses
/// (`engine::generators::GeneratorError`: a value out of range, Chladni's
/// equal modes).
///
/// # Safety
/// `ptr` and `len` are a live block from `lp_alloc`, or `len` is 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lp_generator(ptr: *const u8, len: usize) -> *mut u8 {
    hook();
    // SAFETY: the caller's promise.
    let input = unsafe { input(ptr, len) };
    respond(describe_generator(input))
}

fn describe_generator(input: &[u8]) -> Result<Vec<u8>, String> {
    let (generator, seed) = read_generator(input)?;
    let family = generator.family();
    let mut s = format!("{{\"family\":{},\"index\":{},\"params\":[", json_string(family.name()), family.index());
    for (i, p) in family.params().iter().enumerate() {
        let comma = if i == 0 { "" } else { "," };
        let _ =
            write!(s, "{comma}{{\"name\":{},\"min\":{},\"max\":{},\"whole\":true}}", json_string(p.name), p.min, p.max);
    }
    s.push_str("],\"values\":{");
    for (i, (p, v)) in family.params().iter().zip(generator.values()).enumerate() {
        let comma = if i == 0 { "" } else { "," };
        let _ = write!(s, "{comma}{}:{v}", json_string(p.name));
    }
    let seed = seed.map_or("null".into(), |s| s.to_string());
    let _ = write!(s, "}},\"seed\":{seed},\"label\":{}}}", json_string(&generator.label()));
    Ok(s.into_bytes())
}

/// The families, for a refusal: "0 chladni, 1 …".
fn families() -> String {
    let names: Vec<String> = Family::ALL.iter().map(|f| format!("{} {}", f.index(), f.name())).collect();
    names.join(", ")
}

/// A generator, in the form `lp_generator` and the generator job take:
/// `[family: u32][source: u32]`, then
/// - source 0 ([`FROM_DEFAULTS`]): nothing; the family's defaults;
/// - source 1 ([`FROM_SEED`]): `[seed: u32]`; the family's `vary(seed)`;
/// - source 2 ([`FROM_VALUES`]): `[value: f64]` for each of the family's
///   parameters, in `lp_generator`'s order.
///
/// Checked: refuses what [`Generator::check`] refuses, and a value that
/// isn't a whole number. Returns the generator and its seed, if it came
/// from one.
fn read_generator(input: &[u8]) -> Result<(Generator, Option<u32>), String> {
    if input.len() < 8 {
        return Err(format!(
            "a generator is [family: u32][source: u32], then nothing (source 0, the defaults), [seed: u32] (1, vary) or [value: f64] for each parameter (2); got {} bytes",
            input.len()
        ));
    }
    let index = u32_at(input, 0);
    let family = Family::ALL
        .get(index as usize)
        .copied()
        .ok_or_else(|| format!("no generator family {index}; the families are {}", families()))?;
    let rest = &input[8..];
    let name = family.name();
    let (generator, seed) = match u32_at(input, 4) {
        FROM_DEFAULTS if rest.is_empty() => (family.defaults(), None),
        FROM_DEFAULTS => return Err(format!("{name} from its defaults takes nothing more; got {} bytes", rest.len())),
        FROM_SEED if rest.len() == 4 => {
            let seed = u32_at(rest, 0);
            (family.vary(seed), Some(seed))
        }
        FROM_SEED => return Err(format!("{name} from a seed takes [seed: u32]; got {} bytes", rest.len())),
        FROM_VALUES if rest.len() == 8 * family.params().len() => {
            let values = family
                .params()
                .iter()
                .zip(rest.as_chunks::<8>().0)
                .map(|(p, v)| whole(p, f64::from_le_bytes(*v)))
                .collect::<Result<Vec<u32>, String>>()?;
            (Generator::from_values(family, &values).expect("a value for each parameter"), None)
        }
        FROM_VALUES => {
            let params: Vec<&str> = family.params().iter().map(|p| p.name).collect();
            return Err(format!(
                "{name} from values takes an f64 for each of {}; got {} bytes",
                params.join(", "),
                rest.len()
            ));
        }
        source => return Err(format!("no generator source {source}: 0 the defaults, 1 a seed, 2 values")),
    };
    generator.check().map_err(|e| e.to_string())?;
    Ok((generator, seed))
}

/// A parameter's value as a whole number, or why not. One past u32's range
/// is refused here; within it, by the family's check, which names the
/// range too.
fn whole(p: &Param, v: f64) -> Result<u32, String> {
    let w = v as u32;
    if w as f64 == v {
        Ok(w)
    } else {
        Err(format!("{} = {}: it takes a whole number from {} to {}", p.name, number(v), p.min, p.max))
    }
}

/// A number as JavaScript writes one: in full, except from 10^21 up and
/// below 10^-6, which take an exponent ("1e300", not 301 digits).
fn number(v: f64) -> String {
    let size = v.abs();
    if size >= 1e21 || (size < 1e-6 && size != 0.0) { format!("{v:e}") } else { format!("{v}") }
}

// ---------- jobs ----------

/// A job as the ABI sees it: bytes out.
trait AbiJob: Send {
    /// Runs about `n` units (`Job::step`), appending whatever the job made
    /// to `out`.
    fn step(&mut self, n: u32, out: &mut Vec<u8>) -> Progress;
    /// The result, or why it can't be handed over.
    fn finish(self: Box<Self>) -> Result<Vec<u8>, String>;
}

impl AbiJob for GoldenJob {
    fn step(&mut self, n: u32, _out: &mut Vec<u8>) -> Progress {
        Job::step(self, n)
    }
    fn finish(self: Box<Self>) -> Result<Vec<u8>, String> {
        Ok(Job::finish(*self).to_json().into_bytes())
    }
}

/// The compose job as the ABI runs it: a result past `limits` is refused.
struct Compose {
    job: ComposeJob,
    limits: Limits,
}

impl AbiJob for Compose {
    fn step(&mut self, n: u32, _out: &mut Vec<u8>) -> Progress {
        Job::step(&mut self.job, n)
    }
    /// Refuses a result past the limits ([`RESULT_LIMITS`]), which
    /// `lp_budget` and `lp_ink` would refuse.
    fn finish(self: Box<Self>) -> Result<Vec<u8>, String> {
        let out = Job::finish(self.job);
        within(out.len(), out.point_count(), self.limits, "the composed picture")?;
        Ok(out.to_bin())
    }
}

/// The generator job as the ABI runs it: its parts numbered by family
/// ([`GENERATOR_PART_STRIDE`]), and a result past `limits` refused.
struct Generate {
    job: GeneratorJob,
    family: Family,
    limits: Limits,
}

impl AbiJob for Generate {
    fn step(&mut self, n: u32, _out: &mut Vec<u8>) -> Progress {
        let p = Job::step(&mut self.job, n);
        Progress { part: self.family.index() * GENERATOR_PART_STRIDE + p.part, ..p }
    }
    /// Refuses a result past the limits ([`LIMITS`]), which the compose job
    /// would refuse.
    fn finish(self: Box<Self>) -> Result<Vec<u8>, String> {
        let out = Job::finish(self.job);
        within(out.len(), out.point_count(), self.limits, "the generated picture")?;
        Ok(out.to_bin())
    }
}

/// The generator job's input: `[x0: i32][y0: i32][x1: i32][y1: i32]`, the
/// area in µm (`engine::generators::check_area`: 10 to 1,200 mm a side),
/// then a generator (`read_generator`).
fn generator_job(input: &[u8]) -> Result<Generate, String> {
    if input.len() < 16 {
        return Err(format!(
            "the generator job takes [x0: i32][y0: i32][x1: i32][y1: i32], its area in µm, then a generator; got {} bytes",
            input.len()
        ));
    }
    let at = |k: usize| u32_at(input, 4 * k) as i32;
    let area = Rect::new(at(0), at(1), at(2), at(3));
    let (generator, _) = read_generator(&input[16..])?;
    let job = GeneratorJob::new(generator, area).map_err(|e| e.to_string())?;
    Ok(Generate { job, family: generator.family(), limits: LIMITS })
}

/// The compose job's input: `[picture length: u32][picture's paths.bin]`,
/// then the caption's `paths.bin`, or nothing. The picture within
/// [`LIMITS`], the caption within [`CAPTION_LIMITS`].
fn compose_job(input: &[u8]) -> Result<Compose, String> {
    const FORM: &str =
        "the compose job takes [picture length: u32][picture's paths.bin][caption's paths.bin, or nothing]";
    if input.len() < 4 {
        return Err(FORM.into());
    }
    let n = u32_at(input, 0) as usize;
    let rest = &input[4..];
    if n > rest.len() {
        return Err(format!("{FORM}; the picture's length {n} is over the {} bytes left", rest.len()));
    }
    let picture = read_paths(&rest[..n], LIMITS)?;
    let caption = if rest.len() > n {
        read_paths(&rest[n..], CAPTION_LIMITS).map_err(|e| format!("the caption: {e}"))?
    } else {
        Paths::new()
    };
    let job = ComposeJob::new(picture, caption, &Profile::a3(), Options::DEFAULT).map_err(|e| format!("{e}"))?;
    Ok(Compose { job, limits: RESULT_LIMITS })
}

struct Jobs {
    next: u32,
    live: BTreeMap<u32, Box<dyn AbiJob>>,
}

static JOBS: Mutex<Jobs> = Mutex::new(Jobs { next: 1, live: BTreeMap::new() });

fn jobs() -> MutexGuard<'static, Jobs> {
    JOBS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn no_job(handle: u32) -> String {
    format!("no job {handle}: it finished, was dropped or never started")
}

/// Starts a job. Kind 1, the golden fingerprint, takes an empty input (the
/// golden sizes), `[mulberry32 count: u32][samples: u32]` (no picture, no
/// generators), `[mulberry32 count: u32][samples: u32][walks: u32]` (no
/// generators) or `[mulberry32 count: u32][samples: u32][walks: u32]
/// [pictures per generator family: u32]`. Kind 2, the compose
/// job, takes `[picture length: u32][picture's paths.bin]` and then the
/// caption's `paths.bin`, or nothing. Kind 3, the generator job, takes
/// `[x0: i32][y0: i32][x1: i32][y1: i32]`, its area in µm, then a generator
/// as `lp_generator` takes it. The payload is the job's handle, a u32 that
/// is never 0.
///
/// # Safety
/// `ptr` and `len` are a live block from `lp_alloc`, or `len` is 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lp_job_start(kind: u32, ptr: *const u8, len: usize) -> *mut u8 {
    hook();
    // SAFETY: the caller's promise.
    let input = unsafe { input(ptr, len) };
    respond(job_start(kind, input))
}

fn job_start(kind: u32, input: &[u8]) -> Result<Vec<u8>, String> {
    let job: Box<dyn AbiJob> = match kind {
        JOB_GOLDEN => {
            let at = |k: usize| if input.len() > 4 * k { u32_at(input, 4 * k) } else { 0 };
            let sizes = match input.len() {
                0 => Sizes::GOLDEN,
                8 | 12 | 16 => Sizes { mulberry32: at(0), samples: at(1), picture: at(2), generators: at(3) },
                n => return Err(format!("the golden job takes 0, 8, 12 or 16 bytes; got {n}")),
            };
            if !sizes.is_valid() {
                return Err(format!(
                    "the golden job takes sizes up to {}, {} walks and {} generator pictures a family; got {sizes:?}",
                    Sizes::MAX,
                    Sizes::MAX_WALKS,
                    Sizes::MAX_GENERATORS
                ));
            }
            Box::new(GoldenJob::new(sizes))
        }
        JOB_COMPOSE => Box::new(compose_job(input)?),
        JOB_GENERATOR => Box::new(generator_job(input)?),
        _ => return Err(format!("no job kind {kind}")),
    };
    let mut jobs = jobs();
    let mut handle = jobs.next;
    while handle == 0 || jobs.live.contains_key(&handle) {
        handle = handle.wrapping_add(1);
    }
    jobs.next = handle.wrapping_add(1);
    jobs.live.insert(handle, job);
    Ok(handle.to_le_bytes().to_vec())
}

/// Runs at most `n` units of a job, but for the compose job, which prepares
/// a path whole: a step that starts on a path of more than `n` points does
/// all of them (one path of two million points in a zigzag took 6 s in a
/// fresh instance in V8, 1.4 s once warm). The
/// payload is `[done: u32][total: u32][finished: u32][part: u32]`, then
/// whatever the job made since its last step (nothing, so far, for any
/// kind). `part` is the part the next unit belongs to: when it changes, the
/// caller sizes the next step afresh (`Job::step`). A generator job's parts
/// are numbered by family ([`GENERATOR_PART_STRIDE`]).
#[unsafe(no_mangle)]
pub extern "C" fn lp_job_step(handle: u32, n: u32) -> *mut u8 {
    hook();
    // Out of the table while it runs, so no lock is held for long.
    let Some(mut job) = jobs().live.remove(&handle) else {
        return respond(Err(no_job(handle)));
    };
    let mut out = vec![0u8; 16];
    let p = job.step(n, &mut out);
    jobs().live.insert(handle, job);
    out[0..4].copy_from_slice(&p.done.to_le_bytes());
    out[4..8].copy_from_slice(&p.total.to_le_bytes());
    out[8..12].copy_from_slice(&(p.finished as u32).to_le_bytes());
    out[12..16].copy_from_slice(&p.part.to_le_bytes());
    respond(Ok(out))
}

/// Runs what is left of a job and hands over its result; the handle is
/// then gone. The golden fingerprint's result is its JSON, the compose
/// job's the picture's `paths.bin`, in drawing order, the generator job's
/// its raw paths' `paths.bin`, with pen 0 so far. The compose job refuses a
/// result past [`RESULT_LIMITS`], the generator job one past [`LIMITS`],
/// and the handle is gone then too.
#[unsafe(no_mangle)]
pub extern "C" fn lp_job_finish(handle: u32) -> *mut u8 {
    hook();
    let Some(job) = jobs().live.remove(&handle) else {
        return respond(Err(no_job(handle)));
    };
    respond(job.finish())
}

/// The name of a part of a job of `kind`, as `lp_job_step` numbers them,
/// for a progress bar or a report: the golden job's are
/// `engine::golden::part_name`'s, the compose job's
/// `engine::picture::ComposeJob::part_name`'s, the generator job's its
/// family's (`engine::generators::Family::part_name`: "values", "contours"
/// and "done" for Chladni), the family read from the part's number
/// ([`GENERATOR_PART_STRIDE`]). Out: the name, UTF-8. Refuses an unknown
/// kind, and a generator part of no family.
#[unsafe(no_mangle)]
pub extern "C" fn lp_job_part_name(kind: u32, part: u32) -> *mut u8 {
    hook();
    respond(match kind {
        JOB_GOLDEN => Ok(engine::golden::part_name(part).as_bytes().to_vec()),
        JOB_COMPOSE => Ok(ComposeJob::part_name(part).as_bytes().to_vec()),
        JOB_GENERATOR => {
            let index = part / GENERATOR_PART_STRIDE;
            match Family::ALL.get(index as usize) {
                Some(f) => Ok(f.part_name(part % GENERATOR_PART_STRIDE).as_bytes().to_vec()),
                None => Err(format!("part {part} is of generator family {index}; the families are {}", families())),
            }
        }
        _ => Err(format!("no job kind {kind}")),
    })
}

/// Cancels a job: 1 if there was one with this handle, 0 if not.
#[unsafe(no_mangle)]
pub extern "C" fn lp_job_drop(handle: u32) -> u32 {
    hook();
    jobs().live.remove(&handle).is_some() as u32
}

/// How many jobs are alive: for tests that nothing is left behind.
#[unsafe(no_mangle)]
pub extern "C" fn lp_jobs() -> u32 {
    hook();
    jobs().live.len() as u32
}

// ---------- panics ----------

const PANIC_CAPACITY: usize = 1024;

/// The last panic's message, for the caller to read after a trap.
struct PanicMessage(UnsafeCell<[u8; PANIC_CAPACITY]>);

// SAFETY: written only by the panic hook, which is installed only in the
// WebAssembly build, and that runs on one thread.
unsafe impl Sync for PanicMessage {}

static PANIC: PanicMessage = PanicMessage(UnsafeCell::new([0; PANIC_CAPACITY]));

/// The last panic's message: `[len: u32][UTF-8, at most 1,020 bytes]`; len
/// is 0 if nothing has panicked. Safe to call after a trap.
#[unsafe(no_mangle)]
pub extern "C" fn lp_panic_message() -> *const u8 {
    PANIC.0.get().cast()
}

/// Panics on purpose, so the caller can test that it survives a trap.
#[unsafe(no_mangle)]
pub extern "C" fn lp_test_trap() {
    hook();
    panic!("lp_test_trap: a panic on purpose");
}

/// Installs the panic hook once (WebAssembly only: natively the default
/// hook prints, and tests run on many threads).
fn hook() {
    #[cfg(target_arch = "wasm32")]
    {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            std::panic::set_hook(Box::new(|info| {
                let message = info.to_string();
                let bytes = &message.as_bytes()[..message.len().min(PANIC_CAPACITY - 4)];
                // SAFETY: one thread, and nothing else holds a reference.
                let buf = unsafe { &mut *PANIC.0.get() };
                buf[..4].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
                buf[4..4 + bytes.len()].copy_from_slice(bytes);
            }));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::golden::{Fingerprint, fingerprint};

    /// Reads and frees a result.
    fn take(block: *mut u8) -> (u32, Vec<u8>) {
        let header = unsafe { std::slice::from_raw_parts(block, 8) };
        let (status, len) = (u32_at(header, 0), u32_at(header, 4) as usize);
        let payload = unsafe { std::slice::from_raw_parts(block.add(8), len) }.to_vec();
        unsafe { lp_free(block, 8 + len) };
        (status, payload)
    }

    /// Lends `bytes` to a call, as JavaScript does.
    fn lend(bytes: &[u8], call: impl FnOnce(*const u8, usize) -> *mut u8) -> (u32, Vec<u8>) {
        let p = lp_alloc(bytes.len());
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len()) };
        let r = take(call(p, bytes.len()));
        unsafe { lp_free(p, bytes.len()) };
        r
    }

    fn ok(r: (u32, Vec<u8>)) -> Vec<u8> {
        assert_eq!(r.0, OK, "refused: {}", String::from_utf8_lossy(&r.1));
        r.1
    }

    fn refused(r: (u32, Vec<u8>)) -> String {
        assert_eq!(r.0, REFUSED);
        String::from_utf8(r.1).unwrap()
    }

    fn le32(xs: &[u32]) -> Vec<u8> {
        xs.iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    fn start(input: &[u8]) -> u32 {
        u32_at(&ok(lend(input, |p, n| unsafe { lp_job_start(JOB_GOLDEN, p, n) })), 0)
    }

    #[test]
    fn blocks_are_aligned_and_zero_is_fine() {
        for len in [0, 1, 3, 8, 13, 4096] {
            let p = lp_alloc(len);
            assert!(!p.is_null());
            assert_eq!(p as usize % ALIGN, 0);
            unsafe { lp_free(p, len) };
        }
    }

    #[test]
    fn version() {
        let v = String::from_utf8(ok(take(lp_version()))).unwrap();
        assert_eq!(v, format!("{{\"engine\":\"{}\",\"abi\":3}}", engine::VERSION));
    }

    #[test]
    fn mulberry32_in_and_out() {
        let out = ok(lend(&le32(&[1, 3]), |p, n| unsafe { lp_mulberry32(p, n) }));
        assert_eq!(out, le32(&[2693262067, 11749833, 2265367787]));
        assert_eq!(ok(lend(&le32(&[7, 0]), |p, n| unsafe { lp_mulberry32(p, n) })), Vec::<u8>::new());
    }

    #[test]
    fn mulberry32_refuses_bad_input() {
        assert!(refused(lend(&[0; 4], |p, n| unsafe { lp_mulberry32(p, n) })).contains("takes 8 bytes"));
        assert!(refused(lend(&[], |p, n| unsafe { lp_mulberry32(p, n) })).contains("takes 8 bytes"));
        let too_many = le32(&[1, MAX_MULBERRY32 + 1]);
        assert!(refused(lend(&too_many, |p, n| unsafe { lp_mulberry32(p, n) })).contains("at most"));
    }

    #[test]
    fn libm_in_and_out() {
        let mut input = le32(&[Function::Pow.index(), 0]);
        for v in [2.0f64, 10.0, 9.0, 0.5, -1.0, f64::INFINITY] {
            input.extend_from_slice(&v.to_le_bytes());
        }
        let out = ok(lend(&input, |p, n| unsafe { lp_libm(p, n) }));
        let got: Vec<f64> = out.as_chunks::<8>().0.iter().map(|c| f64::from_le_bytes(*c)).collect();
        assert_eq!(got, [1024.0, 3.0, 1.0]);
    }

    #[test]
    fn libm_refuses_bad_input() {
        assert!(refused(lend(&le32(&[9, 0]), |p, n| unsafe { lp_libm(p, n) })).contains("no maths function 9"));
        let mut odd = le32(&[Function::Hypot.index(), 0]);
        odd.extend_from_slice(&1.0f64.to_le_bytes());
        assert!(refused(lend(&odd, |p, n| unsafe { lp_libm(p, n) })).contains("16 bytes a sample"));
        assert!(refused(lend(&[1, 2], |p, n| unsafe { lp_libm(p, n) })).contains("takes [function"));
    }

    fn step(handle: u32, n: u32) -> Progress {
        let out = ok(take(lp_job_step(handle, n)));
        assert_eq!(out.len(), 16, "jobs make nothing between steps");
        Progress {
            done: u32_at(&out, 0),
            total: u32_at(&out, 4),
            finished: u32_at(&out, 8) == 1,
            part: u32_at(&out, 12),
        }
    }

    #[test]
    fn a_job_steps_and_finishes() {
        let sizes = Sizes { mulberry32: 100, samples: 300, picture: 0, generators: 0 };
        let h = start(&le32(&[sizes.mulberry32, sizes.samples]));
        assert_ne!(h, 0);
        assert_eq!(step(h, 0), Progress { done: 0, total: sizes.total(), finished: false, part: 0 });
        let mut p = step(h, 777);
        assert_eq!(p.done, 777);
        while !p.finished {
            p = step(h, 777);
        }
        assert_eq!(p.done, sizes.total());
        let json = String::from_utf8(ok(take(lp_job_finish(h)))).unwrap();
        assert_eq!(json, fingerprint(sizes).to_json());
        assert!(refused(take(lp_job_finish(h))).contains(&format!("no job {h}")));
        assert!(refused(take(lp_job_step(h, 1))).contains("no job"));
    }

    #[test]
    fn the_golden_job_takes_each_form_of_its_sizes() {
        let forms: [(&[u32], Sizes); 3] = [
            (&[3, 5], Sizes { mulberry32: 3, samples: 5, picture: 0, generators: 0 }),
            (&[3, 5, 7], Sizes { mulberry32: 3, samples: 5, picture: 7, generators: 0 }),
            (&[3, 5, 0, 1], Sizes { mulberry32: 3, samples: 5, picture: 0, generators: 1 }),
        ];
        for (input, sizes) in forms {
            let h = start(&le32(input));
            let json = String::from_utf8(ok(take(lp_job_finish(h)))).unwrap();
            assert_eq!(json, fingerprint(sizes).to_json(), "{input:?}");
        }
        // The generator part's parts are named.
        let name = |part| String::from_utf8(ok(take(lp_job_part_name(JOB_GOLDEN, part)))).unwrap();
        assert_eq!(name(engine::golden::PART_GENERATORS), "chladni: values");
        assert_eq!(name(engine::golden::PART_DONE), "done");
    }

    #[test]
    fn a_dropped_job_is_gone() {
        let h = start(&le32(&[1000, 1000]));
        step(h, 10);
        assert_eq!(lp_job_drop(h), 1);
        assert_eq!(lp_job_drop(h), 0);
        assert!(refused(take(lp_job_step(h, 1))).contains("no job"));
    }

    #[test]
    fn handles_are_distinct() {
        let a = start(&le32(&[1, 1]));
        let b = start(&le32(&[1, 1]));
        assert_ne!(a, b);
        let fa: Fingerprint =
            engine::golden::fingerprint(Sizes { mulberry32: 1, samples: 1, picture: 0, generators: 0 });
        assert_eq!(ok(take(lp_job_finish(b))), fa.to_json().into_bytes());
        assert_eq!(lp_job_drop(a), 1);
    }

    #[test]
    fn job_start_refuses_bad_input() {
        for len in [3, 4, 20] {
            let r = lend(&vec![0; len], |p, n| unsafe { lp_job_start(JOB_GOLDEN, p, n) });
            assert!(refused(r).contains("0, 8, 12 or 16 bytes"), "{len}");
        }
        let r = lend(&le32(&[Sizes::MAX + 1, 0]), |p, n| unsafe { lp_job_start(JOB_GOLDEN, p, n) });
        assert!(refused(r).contains("sizes up to"));
        let r = lend(&le32(&[1, 1, Sizes::MAX_WALKS + 1]), |p, n| unsafe { lp_job_start(JOB_GOLDEN, p, n) });
        assert!(refused(r).contains("walks"));
        let r = lend(&le32(&[1, 1, 0, Sizes::MAX_GENERATORS + 1]), |p, n| unsafe { lp_job_start(JOB_GOLDEN, p, n) });
        assert!(refused(r).contains("generator pictures a family"));
        assert!(refused(lend(&[], |p, n| unsafe { lp_job_start(99, p, n) })).contains("no job kind 99"));
    }

    fn picture_bin() -> Vec<u8> {
        engine::golden::picture::test_picture(80).to_bin()
    }

    fn compose_params(picture: &[u8], caption: &[u8]) -> Vec<u8> {
        let mut p = le32(&[picture.len() as u32]);
        p.extend_from_slice(picture);
        p.extend_from_slice(caption);
        p
    }

    #[test]
    fn a_compose_job_gives_the_composed_picture() {
        let caption = ok(lend(b"a test", |p, n| unsafe { lp_caption(p, n) }));
        let params = compose_params(&picture_bin(), &caption);
        let h = u32_at(&ok(lend(&params, |p, n| unsafe { lp_job_start(JOB_COMPOSE, p, n) })), 0);
        let mut p = step(h, 0);
        while !p.finished {
            p = step(h, 500);
        }
        let out = ok(take(lp_job_finish(h)));
        let profile = Profile::a3();
        let want = engine::picture::compose(
            Paths::from_bin(&picture_bin(), Limits::DEFAULT).unwrap(),
            Paths::from_bin(&caption, Limits::DEFAULT).unwrap(),
            &profile,
            Options::DEFAULT,
        )
        .unwrap();
        assert_eq!(out, want.to_bin());
        // Without a caption.
        let h = u32_at(
            &ok(lend(&compose_params(&picture_bin(), &[]), |p, n| unsafe { lp_job_start(JOB_COMPOSE, p, n) })),
            0,
        );
        assert!(!Paths::from_bin(&ok(take(lp_job_finish(h))), Limits::DEFAULT).unwrap().is_empty());
    }

    #[test]
    fn the_compose_job_refuses_bad_input() {
        let start = |input: &[u8]| refused(lend(input, |p, n| unsafe { lp_job_start(JOB_COMPOSE, p, n) }));
        assert!(start(&[1, 2]).contains("takes [picture length"));
        assert!(start(&le32(&[100, 0])).contains("over the 4 bytes left"));
        assert_eq!(start(&compose_params(&[0; 20], &[])), "not a paths.bin");
        assert_eq!(start(&compose_params(&picture_bin(), &[1, 2, 3])), "the caption: paths.bin: cut off");
        // The picture within LIMITS, the caption within CAPTION_LIMITS.
        let line = |n: usize| {
            let mut p = Paths::new();
            let points: Vec<_> =
                (0..n).map(|i| engine::geom::Point::new(10_000 + (i % 1_000) as i32, 10_000)).collect();
            p.push(0, &points);
            p.to_bin()
        };
        let caption_max = CAPTION_LIMITS.points as usize;
        assert_eq!(
            start(&compose_params(&picture_bin(), &line(caption_max + 1))),
            "the caption: paths.bin: 65537 points, at most 65536 taken"
        );
        assert!(
            start(&compose_params(&line(LIMITS.points as usize + 1), &[])).contains("2000001 points, at most 2000000")
        );
        let mut seven = Paths::new();
        seven.push(7, &[engine::geom::Point::new(10_000, 10_000)]);
        assert!(start(&compose_params(&seven.to_bin(), &[])).contains("pen 7: the profile has 2 pens"));
    }

    #[test]
    fn a_compose_job_past_its_result_limits_is_refused_and_gone() {
        // The test picture composed, against limits it can't meet: the
        // finish refuses, and the handle is gone.
        let profile = Profile::a3();
        let picture = engine::golden::picture::test_picture(30);
        let job = ComposeJob::new(picture, Paths::new(), &profile, Options::DEFAULT).unwrap();
        let handle = {
            let mut jobs = jobs();
            let h = jobs.next;
            jobs.next += 1;
            jobs.live.insert(h, Box::new(Compose { job, limits: Limits { paths: 10, points: 1_000_000 } }));
            h
        };
        let message = refused(take(lp_job_finish(handle)));
        assert!(message.starts_with("the composed picture has "), "{message}");
        assert!(message.ends_with("the picture calls take at most 10 paths and 1000000 points"), "{message}");
        assert_eq!(refused(take(lp_job_finish(handle))), no_job(handle));
        // The ABI's compose job holds its result to RESULT_LIMITS, which lp_budget and lp_ink take.
        assert_eq!(compose_job(&compose_params(&picture_bin(), &[])).unwrap().limits, RESULT_LIMITS);
    }

    #[test]
    fn a_result_past_the_limits_is_refused() {
        let mut p = Paths::new();
        p.push(0, &[engine::geom::Point::new(0, 0), engine::geom::Point::new(1, 0)]);
        p.push(0, &[engine::geom::Point::new(0, 0)]);
        assert_eq!(within(p.len(), p.point_count(), Limits { paths: 2, points: 3 }, "x"), Ok(()));
        assert_eq!(
            within(p.len(), p.point_count(), Limits { paths: 1, points: 3 }, "the composed picture"),
            Err("the composed picture has 2 paths and 3 points; the picture calls take at most 1 paths and 3 points"
                .into())
        );
        assert!(within(p.len(), p.point_count(), Limits { paths: 2, points: 2 }, "x").is_err());
    }

    #[test]
    fn a_budget_in_json() {
        let bin = engine::golden::picture::test_picture(30).to_bin();
        let json = String::from_utf8(ok(lend(&bin, |p, n| unsafe { lp_budget(p, n) }))).unwrap();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let paths = Paths::from_bin(&bin, Limits::DEFAULT).unwrap();
        let profile = Profile::a3();
        let b = plan::budget(&paths, &profile.motion, profile.start, Some(profile.park));
        assert_eq!(v["seconds"].as_f64().unwrap(), b.seconds);
        assert_eq!(v["lifts"], b.lifts);
        assert_eq!(v["segments"], b.segments);
        for key in ["minutes", "draw_s", "travel_s", "pen_s", "draw_mm", "travel_mm"] {
            assert!(v[key].as_f64().unwrap() > 0.0, "{key}");
        }
        assert_eq!(refused(lend(&[1, 2, 3], |p, n| unsafe { lp_budget(p, n) })), "paths.bin: cut off");
        assert_eq!(json_number(f64::NAN), "null");
    }

    #[test]
    fn an_ink_preview() {
        let mut input = le32(&[2]);
        input.extend_from_slice(&picture_bin());
        let out = ok(lend(&input, |p, n| unsafe { lp_ink(p, n) }));
        let (w, h) = (u32_at(&out, 0), u32_at(&out, 4));
        assert_eq!((w, h), (840, 594));
        assert_eq!(out.len(), 8 + 4 * 840 * 594);
        assert!(out[8..].as_chunks::<4>().0.iter().any(|px| px[0] < 200));
        let ink = |input: &[u8]| refused(lend(input, |p, n| unsafe { lp_ink(p, n) }));
        assert!(ink(&[1]).contains("takes [px_per_mm"));
        for ppm in [0, MAX_INK_PX_PER_MM + 1] {
            let mut bad = le32(&[ppm]);
            bad.extend_from_slice(&picture_bin());
            assert!(ink(&bad).contains("1 to 4 pixels per mm"), "{ppm}");
        }
        let mut seven = Paths::new();
        seven.push(7, &[engine::geom::Point::new(10_000, 10_000)]);
        let mut bad = le32(&[1]);
        bad.extend_from_slice(&seven.to_bin());
        assert!(ink(&bad).contains("pen 7"));
    }

    #[test]
    fn a_caption() {
        let out = ok(lend("Kármán, seed 42".as_bytes(), |p, n| unsafe { lp_caption(p, n) }));
        let paths = Paths::from_bin(&out, Limits::DEFAULT).unwrap();
        let box_ = Profile::a3().caption;
        assert!(paths.len() > 10);
        assert!(paths.iter().all(|p| p.points.iter().all(|&q| box_.contains(q))));
        assert!(
            Paths::from_bin(&ok(lend(b"", |p, n| unsafe { lp_caption(p, n) })), Limits::DEFAULT).unwrap().is_empty()
        );
        let caption = |input: &[u8]| refused(lend(input, |p, n| unsafe { lp_caption(p, n) }));
        assert!(caption(&[0xff, 0xfe]).contains("UTF-8"));
        assert!(caption(&[b'a'; MAX_CAPTION_BYTES + 1]).contains("at most 1024 bytes"));
    }

    // ---------- generators ----------

    use engine::generators::{GeneratorError, chladni, generate};
    use serde_json::{Value, json};

    /// A generator in the ABI's form.
    fn gen_input(family: u32, source: u32, rest: &[u8]) -> Vec<u8> {
        let mut b = le32(&[family, source]);
        b.extend_from_slice(rest);
        b
    }

    fn f64s(xs: &[f64]) -> Vec<u8> {
        xs.iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    fn describe(input: &[u8]) -> Value {
        serde_json::from_slice(&ok(lend(input, |p, n| unsafe { lp_generator(p, n) }))).unwrap()
    }

    fn describe_refused(input: &[u8]) -> String {
        refused(lend(input, |p, n| unsafe { lp_generator(p, n) }))
    }

    #[test]
    fn a_family_described_with_its_defaults() {
        let v = describe(&gen_input(0, FROM_DEFAULTS, &[]));
        assert_eq!(
            v,
            json!({
                "family": "chladni",
                "index": 0,
                "params": [
                    {"name": "n", "min": 1, "max": 20, "whole": true},
                    {"name": "m", "min": 1, "max": 20, "whole": true},
                    {"name": "levels", "min": 0, "max": 20, "whole": true},
                ],
                "values": {"n": 3, "m": 7, "levels": 7},
                "seed": null,
                "label": "Chladni, modes n = 3, m = 7, 15 contour levels",
            })
        );
        // The keys come in the order of the parameters.
        let raw = String::from_utf8(ok(lend(&gen_input(0, FROM_DEFAULTS, &[]), |p, n| unsafe { lp_generator(p, n) })))
            .unwrap();
        assert!(raw.contains("\"values\":{\"n\":3,\"m\":7,\"levels\":7}"), "{raw}");
        // Every family describes itself with its parameters.
        for f in Family::ALL {
            let v = describe(&gen_input(f.index(), FROM_DEFAULTS, &[]));
            assert_eq!(v["family"], f.name());
            let names: Vec<&str> =
                v["params"].as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap()).collect();
            let want: Vec<&str> = f.params().iter().map(|p| p.name).collect();
            assert_eq!(names, want);
            assert_eq!(v["label"], f.defaults().label());
        }
    }

    #[test]
    fn a_generator_from_a_seed_is_the_family_s_vary() {
        for seed in [0, 1, 2, 42, 1234, u32::MAX] {
            let v = describe(&gen_input(0, FROM_SEED, &le32(&[seed])));
            let g = Family::Chladni.vary(seed);
            let Generator::Chladni(p) = g;
            assert_eq!(v["values"], json!({"n": p.n, "m": p.m, "levels": p.levels}), "{seed}");
            assert_eq!(v["seed"], seed);
            assert_eq!(v["label"], g.label());
        }
    }

    #[test]
    fn a_generator_from_values_is_checked() {
        let v = describe(&gen_input(0, FROM_VALUES, &f64s(&[2.0, 9.0, 0.0])));
        assert_eq!(v["values"], json!({"n": 2, "m": 9, "levels": 0}));
        assert_eq!(v["seed"], Value::Null);
        assert_eq!(v["label"], "Chladni, modes n = 2, m = 9, 1 contour level");
        // -0 is 0.
        assert_eq!(describe(&gen_input(0, FROM_VALUES, &f64s(&[2.0, 9.0, -0.0])))["values"]["levels"], 0);
        let values = |xs: &[f64]| describe_refused(&gen_input(0, FROM_VALUES, &f64s(xs)));
        assert_eq!(values(&[3.5, 7.0, 7.0]), "n = 3.5: it takes a whole number from 1 to 20");
        assert_eq!(values(&[3.0, f64::NAN, 7.0]), "m = NaN: it takes a whole number from 1 to 20");
        assert_eq!(values(&[3.0, 7.0, -1.0]), "levels = -1: it takes a whole number from 0 to 20");
        assert_eq!(values(&[3.0, 7.0, f64::INFINITY]), "levels = inf: it takes a whole number from 0 to 20");
        assert_eq!(values(&[1e10, 7.0, 7.0]), "n = 10000000000: it takes a whole number from 1 to 20");
        // From 10^21 up and below 10^-6, with an exponent, as JavaScript writes them.
        assert_eq!(values(&[1e20, 7.0, 7.0]), "n = 100000000000000000000: it takes a whole number from 1 to 20");
        assert_eq!(values(&[3.0, 7.0, 1e300]), "levels = 1e300: it takes a whole number from 0 to 20");
        assert_eq!(values(&[3.0, -1e21, 7.0]), "m = -1e21: it takes a whole number from 1 to 20");
        assert_eq!(values(&[3.0, 7.0, 5e-324]), "levels = 5e-324: it takes a whole number from 0 to 20");
        assert_eq!(values(&[3.0, 7.0, 2.5e-7]), "levels = 2.5e-7: it takes a whole number from 0 to 20");
        assert_eq!(values(&[3.0, 7.0, 0.000001]), "levels = 0.000001: it takes a whole number from 0 to 20");
        // Whole but out of range, or equal modes: the family's check.
        assert_eq!(values(&[0.0, 7.0, 7.0]), "n = 0: it takes 1 to 20");
        assert_eq!(values(&[3.0, 7.0, 21.0]), "levels = 21: it takes 0 to 20");
        assert_eq!(values(&[4294967295.0, 7.0, 7.0]), "n = 4294967295: it takes 1 to 20");
        assert_eq!(values(&[5.0, 5.0, 1.0]), "n = m = 5: equal modes cancel everywhere, so there is no figure");
        assert_eq!(values(&[5.0, 5.0, 1.0]), GeneratorError::SameModes { mode: 5 }.to_string());
    }

    #[test]
    fn a_generator_in_a_bad_form_is_refused() {
        assert!(describe_refused(&[]).starts_with("a generator is [family: u32][source: u32]"));
        assert!(describe_refused(&[0; 7]).ends_with("got 7 bytes"));
        assert_eq!(describe_refused(&gen_input(1, 0, &[])), "no generator family 1; the families are 0 chladni");
        assert_eq!(
            describe_refused(&gen_input(0, 3, &[])),
            "no generator source 3: 0 the defaults, 1 a seed, 2 values"
        );
        assert_eq!(
            describe_refused(&gen_input(0, FROM_DEFAULTS, &[0; 4])),
            "chladni from its defaults takes nothing more; got 4 bytes"
        );
        assert_eq!(
            describe_refused(&gen_input(0, FROM_SEED, &[])),
            "chladni from a seed takes [seed: u32]; got 0 bytes"
        );
        assert_eq!(
            describe_refused(&gen_input(0, FROM_SEED, &[0; 8])),
            "chladni from a seed takes [seed: u32]; got 8 bytes"
        );
        assert_eq!(
            describe_refused(&gen_input(0, FROM_VALUES, &f64s(&[3.0, 7.0]))),
            "chladni from values takes an f64 for each of n, m, levels; got 16 bytes"
        );
        assert_eq!(
            describe_refused(&gen_input(0, FROM_VALUES, &f64s(&[3.0, 7.0, 7.0, 7.0]))),
            "chladni from values takes an f64 for each of n, m, levels; got 32 bytes"
        );
        assert_eq!(
            describe_refused(&gen_input(0, FROM_VALUES, &[0; 25])),
            "chladni from values takes an f64 for each of n, m, levels; got 25 bytes"
        );
    }

    #[test]
    fn json_strings_are_escaped() {
        assert_eq!(json_string("a \"b\" \\ c\n\u{1}é"), "\"a \\\"b\\\" \\\\ c\\u000a\\u0001é\"");
        let back: String = serde_json::from_str(&json_string("a \"b\" \\ c\n\u{1}é")).unwrap();
        assert_eq!(back, "a \"b\" \\ c\n\u{1}é");
    }

    /// The generator job's input: an area, then a generator.
    fn gen_job_input(area: Rect, generator: &[u8]) -> Vec<u8> {
        let mut b: Vec<u8> = [area.x0, area.y0, area.x1, area.y1].iter().flat_map(|v| v.to_le_bytes()).collect();
        b.extend_from_slice(generator);
        b
    }

    fn gen_start(input: &[u8]) -> Result<u32, String> {
        let (status, payload) = lend(input, |p, n| unsafe { lp_job_start(JOB_GENERATOR, p, n) });
        if status == OK { Ok(u32_at(&payload, 0)) } else { Err(String::from_utf8(payload).unwrap()) }
    }

    #[test]
    fn a_generator_job_gives_the_generator_s_paths() {
        let area = Profile::a3().picture;
        let g = Family::Chladni.vary(4);
        let want = generate(g, area).unwrap().to_bin();
        let Generator::Chladni(p) = g;
        let values = f64s(&[p.n as f64, p.m as f64, p.levels as f64]);
        // From a seed and from the same values, in steps: the same paths.
        for generator in [gen_input(0, FROM_SEED, &le32(&[4])), gen_input(0, FROM_VALUES, &values)] {
            let h = gen_start(&gen_job_input(area, &generator)).unwrap();
            let mut parts = vec![step(h, 0).part];
            let mut p = step(h, 0);
            while !p.finished {
                p = step(h, 150);
                if parts.last() != Some(&p.part) {
                    parts.push(p.part);
                }
            }
            // Chladni is family 0: its own parts, values, contours, done.
            assert_eq!(parts, [0, 1, 2]);
            assert_eq!(ok(take(lp_job_finish(h))), want);
        }
        // The defaults, in one go.
        let h = gen_start(&gen_job_input(area, &gen_input(0, FROM_DEFAULTS, &[]))).unwrap();
        assert_eq!(ok(take(lp_job_finish(h))), generate(Family::Chladni.defaults(), area).unwrap().to_bin());
        // At the prototype's area too.
        let proto = Rect::new(8_000, 8_000, 452_000, 322_000);
        let h = gen_start(&gen_job_input(proto, &gen_input(0, FROM_VALUES, &f64s(&[5.0, 8.0, 5.0])))).unwrap();
        let want = generate(Generator::Chladni(chladni::Params { n: 5, m: 8, levels: 5 }), proto).unwrap();
        assert_eq!(ok(take(lp_job_finish(h))), want.to_bin());
    }

    #[test]
    fn a_generator_job_s_parts_are_named_by_family() {
        let name = |part| String::from_utf8(ok(take(lp_job_part_name(JOB_GENERATOR, part)))).unwrap();
        assert_eq!(name(0), "values");
        assert_eq!(name(1), "contours");
        assert_eq!(name(2), "done");
        assert_eq!(name(GENERATOR_PART_STRIDE - 1), "done");
        for f in Family::ALL {
            for part in 0..=f.parts() {
                assert_eq!(name(f.index() * GENERATOR_PART_STRIDE + part), f.part_name(part));
            }
        }
        let past = Family::ALL.len() as u32 * GENERATOR_PART_STRIDE;
        assert_eq!(
            refused(take(lp_job_part_name(JOB_GENERATOR, past))),
            format!("part {past} is of generator family 1; the families are 0 chladni")
        );
    }

    #[test]
    fn the_generator_job_refuses_bad_input() {
        let defaults = gen_input(0, FROM_DEFAULTS, &[]);
        assert_eq!(
            gen_start(&[0; 12]).unwrap_err(),
            "the generator job takes [x0: i32][y0: i32][x1: i32][y1: i32], its area in µm, then a generator; got 12 bytes"
        );
        // No generator after the area.
        assert!(gen_start(&gen_job_input(Profile::a3().picture, &[])).unwrap_err().starts_with("a generator is"));
        let small = Rect::new(0, 0, 9_999, 50_000);
        assert_eq!(gen_start(&gen_job_input(small, &defaults)).unwrap_err(), GeneratorError::Area(small).to_string());
        let backwards = Rect::new(50_000, 0, 0, 50_000);
        assert!(gen_start(&gen_job_input(backwards, &defaults)).unwrap_err().starts_with("the area, -50 by 50 mm"));
        let same = gen_input(0, FROM_VALUES, &f64s(&[4.0, 4.0, 2.0]));
        assert!(gen_start(&gen_job_input(Profile::a3().picture, &same)).unwrap_err().starts_with("n = m = 4"));
        assert!(
            gen_start(&gen_job_input(Profile::a3().picture, &gen_input(9, 0, &[]))).unwrap_err().contains("family 9")
        );
    }

    #[test]
    fn a_generator_job_past_its_limits_is_refused_and_gone() {
        let job = GeneratorJob::new(Family::Chladni.defaults(), Profile::a3().picture).unwrap();
        let handle = {
            let mut jobs = jobs();
            let h = jobs.next;
            jobs.next += 1;
            let limits = Limits { paths: 1_000_000, points: 100 };
            jobs.live.insert(h, Box::new(Generate { job, family: Family::Chladni, limits }));
            h
        };
        let message = refused(take(lp_job_finish(handle)));
        assert!(message.starts_with("the generated picture has 198 paths and "), "{message}");
        assert!(message.ends_with("the picture calls take at most 1000000 paths and 100 points"), "{message}");
        assert_eq!(refused(take(lp_job_finish(handle))), no_job(handle));
        // The ABI's generator job holds its result to LIMITS, so the compose job takes it.
        let defaults = gen_job_input(Profile::a3().picture, &gen_input(0, FROM_DEFAULTS, &[]));
        assert_eq!(generator_job(&defaults).unwrap().limits, LIMITS);
    }

    #[test]
    fn a_budget_measures_the_ledger_too() {
        // A dense figure composed: the cap holds every cell, the fullest
        // nearly full (99.9 %, `lp gen chladni --n 19 --m 20 --levels 20`).
        let area = Profile::a3().picture;
        let raw = generate(Generator::Chladni(chladni::Params { n: 19, m: 20, levels: 20 }), area).unwrap();
        let profile = Profile::a3();
        let composed = engine::picture::compose(raw.clone(), Paths::new(), &profile, Options::DEFAULT).unwrap();
        let v: Value =
            serde_json::from_slice(&ok(lend(&composed.to_bin(), |p, n| unsafe { lp_budget(p, n) }))).unwrap();
        let ledger = Ledger::measure(profile.grid(), &profile.caps(), &composed);
        assert_eq!(v["fullest_cell"].as_f64().unwrap(), ledger.max_fill() as f64 / FULL as f64);
        assert!(v["fullest_cell"].as_f64().unwrap() > 0.99 && v["fullest_cell"].as_f64().unwrap() <= 1.0);
        assert_eq!(v["cells_over"], 0);
        // The knot at the test picture's centre, uncomposed, is over.
        let knots = engine::golden::picture::test_picture(30).to_bin();
        let v: Value = serde_json::from_slice(&ok(lend(&knots, |p, n| unsafe { lp_budget(p, n) }))).unwrap();
        assert!(v["fullest_cell"].as_f64().unwrap() > 1.0);
        assert!(v["cells_over"].as_u64().unwrap() > 0);
        let mut seven = Paths::new();
        seven.push(7, &[engine::geom::Point::new(10_000, 10_000)]);
        assert_eq!(refused(lend(&seven.to_bin(), |p, n| unsafe { lp_budget(p, n) })), "pen 7: the profile has 2 pens");
    }

    #[test]
    fn no_panic_message_yet() {
        let p = lp_panic_message();
        assert_eq!(u32_at(unsafe { std::slice::from_raw_parts(p, 4) }, 0), 0);
    }
}

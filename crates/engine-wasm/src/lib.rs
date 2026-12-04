//! The browser's interface to the engine (PLAN.md §3): plain `extern "C"`
//! exports, no glue code. `app/src/engine/engine.ts` is the other half.
//!
//! # The ABI, version 1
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
//!
//! The exports compile natively too, so `cargo test` checks the ABI's Rust
//! half; the WebAssembly build is tested from JavaScript (`app/src/golden`).

use std::alloc::{Layout, alloc, dealloc};
use std::cell::UnsafeCell;
use std::collections::BTreeMap;
use std::ptr::NonNull;
use std::sync::{Mutex, MutexGuard};

use engine::golden::{Function, GoldenJob, Sizes};
use engine::job::{Job, Progress};
use engine::rand::Mulberry32;

/// The ABI's version, reported by `lp_version`.
pub const ABI: u32 = 1;

/// Job kind 1: the golden fingerprint (`engine::golden`).
pub const JOB_GOLDEN: u32 = 1;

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

/// The versions, as JSON: `{"engine":"0.1.0","abi":1}`.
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

// ---------- jobs ----------

/// A job as the ABI sees it: bytes out.
trait AbiJob: Send {
    /// Runs at most `n` units, appending whatever the job made to `out`.
    fn step(&mut self, n: u32, out: &mut Vec<u8>) -> Progress;
    fn finish(self: Box<Self>) -> Vec<u8>;
}

impl AbiJob for GoldenJob {
    fn step(&mut self, n: u32, _out: &mut Vec<u8>) -> Progress {
        Job::step(self, n)
    }
    fn finish(self: Box<Self>) -> Vec<u8> {
        Job::finish(*self).to_json().into_bytes()
    }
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
/// golden sizes) or `[mulberry32 count: u32][samples: u32]`. The payload is
/// the job's handle, a u32 that is never 0.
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
            let sizes = match input.len() {
                0 => Sizes::GOLDEN,
                8 => Sizes { mulberry32: u32_at(input, 0), samples: u32_at(input, 4) },
                n => return Err(format!("the golden job takes 0 or 8 bytes; got {n}")),
            };
            if !sizes.is_valid() {
                return Err(format!("the golden job takes sizes up to {}; got {sizes:?}", Sizes::MAX));
            }
            Box::new(GoldenJob::new(sizes))
        }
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

/// Runs at most `n` units of a job. The payload is
/// `[done: u32][total: u32][finished: u32][part: u32]`, then whatever the
/// job made since its last step (nothing, for the golden fingerprint).
/// `part` is the part the next unit belongs to: when it changes, the caller
/// sizes the next step afresh (`Job::step`). It was reserved in ABI 1's
/// first build and read as 0, so the ABI stays 1.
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
/// then gone. The golden fingerprint's result is its JSON.
#[unsafe(no_mangle)]
pub extern "C" fn lp_job_finish(handle: u32) -> *mut u8 {
    hook();
    let Some(job) = jobs().live.remove(&handle) else {
        return respond(Err(no_job(handle)));
    };
    respond(Ok(job.finish()))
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
        assert_eq!(v, format!("{{\"engine\":\"{}\",\"abi\":1}}", engine::VERSION));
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
        assert_eq!(out.len(), 16, "the golden job makes nothing between steps");
        Progress {
            done: u32_at(&out, 0),
            total: u32_at(&out, 4),
            finished: u32_at(&out, 8) == 1,
            part: u32_at(&out, 12),
        }
    }

    #[test]
    fn a_job_steps_and_finishes() {
        let sizes = Sizes { mulberry32: 100, samples: 300 };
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
        let fa: Fingerprint = engine::golden::fingerprint(Sizes { mulberry32: 1, samples: 1 });
        assert_eq!(ok(take(lp_job_finish(b))), fa.to_json().into_bytes());
        assert_eq!(lp_job_drop(a), 1);
    }

    #[test]
    fn job_start_refuses_bad_input() {
        let r = lend(&[0; 3], |p, n| unsafe { lp_job_start(JOB_GOLDEN, p, n) });
        assert!(refused(r).contains("0 or 8 bytes"));
        let r = lend(&le32(&[Sizes::MAX + 1, 0]), |p, n| unsafe { lp_job_start(JOB_GOLDEN, p, n) });
        assert!(refused(r).contains("sizes up to"));
        assert!(refused(lend(&[], |p, n| unsafe { lp_job_start(99, p, n) })).contains("no job kind 99"));
    }

    #[test]
    fn no_panic_message_yet() {
        let p = lp_panic_message();
        assert_eq!(u32_at(unsafe { std::slice::from_raw_parts(p, 4) }, 0), 0);
    }
}

//! The picture engine (PLAN.md §3): pure computation that gives the same
//! bits natively (the Mac, the Pi 1) and as WebAssembly (V8, Safari).
//!
//! It is `no_std` with `alloc`, so it has no I/O, no clock, no threads and no
//! hash maps by construction, and std's float functions (which differ
//! between targets) aren't there to call: maths goes through `libm`.
//! Random numbers come from [`rand::Mulberry32`]. The [`golden`] fingerprint
//! shows that the builds agree.
#![no_std]

extern crate alloc;
#[cfg(test)]
extern crate std;

pub mod caption;
pub mod compose;
pub mod generators;
pub mod geom;
pub mod golden;
pub mod hash;
pub mod ink;
pub mod job;
pub mod ledger;
pub mod order;
pub mod paths;
pub mod picture;
pub mod plan;
pub mod profile;
pub mod rand;

/// The engine version. A recipe regenerates the same paths only under the
/// same engine version, so it changes whenever a golden hash changes
/// (`golden.json`).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

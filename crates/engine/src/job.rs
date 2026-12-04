//! Resumable jobs (PLAN.md §3).
//!
//! A call into WebAssembly runs to its end, and the browser's worker can't
//! read a "cancel" message meanwhile. So long stages work in steps: the
//! worker makes a job, calls [`Job::step`] with a number of units sized to
//! about 30–50 ms, posts a preview between steps, and cancels by dropping
//! the job. The result must not depend on the step sizes; the golden test
//! runs every job with two.

/// Where a job stands after a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    /// Units of work done so far.
    pub done: u32,
    /// Units of work in all. A job that can't know it in advance gives an
    /// estimate, and `done` may then stop short of it.
    pub total: u32,
    /// Whether the job has no work left: [`Job::finish`] then only hands the
    /// result over.
    pub finished: bool,
    /// The part the next unit belongs to. Within a part a unit costs about
    /// the same; a job with one kind of unit stays at part 0.
    pub part: u32,
}

/// A long stage that runs in steps.
pub trait Job {
    type Output;

    /// Runs at most `n` units of work. `step(0)` only reports progress.
    /// A job whose unit can't be split may say otherwise: the compose job
    /// prepares a path whole, so a step that starts on a path of more than
    /// `n` points does that path's points (`picture::ComposeJob`).
    ///
    /// The caller sizes `n` from the last step's time, so a step ends early
    /// where a new part begins (where the cost of a unit changes): otherwise
    /// the step that crosses into a costlier part runs many times too long.
    /// When [`Progress::part`] changes, the caller sizes the next step
    /// afresh. A short step alone isn't the signal: a step can end exactly
    /// where a part begins.
    fn step(&mut self, n: u32) -> Progress;

    /// Runs whatever work is left and returns the result.
    fn finish(self) -> Self::Output;
}

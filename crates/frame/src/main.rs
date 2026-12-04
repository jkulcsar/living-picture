//! The frame service (PLAN.md §5): the store, the journal, the scheduler,
//! the player and the API, on the Pi. A stub until S3; it links the engine
//! natively, as the service will.

fn main() {
    println!("frame {} (engine {}): a stub until S3", env!("CARGO_PKG_VERSION"), engine::VERSION);
}

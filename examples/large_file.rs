//! Streams a generated input of a given size and prints the elapsed time and the peak tracked blocks.
//!
//! Run with: `cargo run --release --example large_file -- 1` (the size is in GiB; the default is 1).

use std::error::Error;
use std::time::Instant;

use rust_prefix_cache_estimator::synthetic::SyntheticReader;
use rust_prefix_cache_estimator::{CacheConfig, RequestReader, Simulator};

fn main() -> Result<(), Box<dyn Error>> {
    let gib: u64 = match std::env::args().nth(1) {
        Some(value) => value.parse()?,
        None => 1,
    };
    let bytes = gib.checked_mul(1 << 30).ok_or("the size is too large")?;
    let mut simulator = Simulator::new(CacheConfig {
        block_size: 16,
        capacity_blocks: 1024,
    })?;
    let start = Instant::now();
    for request in RequestReader::new(SyntheticReader::new(bytes)) {
        simulator.add(&request?);
    }
    let estimate = simulator.finish();
    println!(
        "processed {gib} GiB in {:?}; peak tracked blocks: {}",
        start.elapsed(),
        estimate.peak_tracked_blocks
    );
    Ok(())
}

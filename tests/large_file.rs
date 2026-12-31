//! Streaming tests: memory stays bounded by the cache capacity and the group limit.

use rust_prefix_cache_estimator::synthetic::SyntheticReader;
use rust_prefix_cache_estimator::{CacheConfig, Estimate, RequestReader, Simulator};

const CAPACITY: usize = 1024;
const MAX_GROUPS: usize = 8;

fn stream(total_bytes: u64) -> Estimate {
    let config = CacheConfig {
        block_size: 16,
        capacity_blocks: CAPACITY,
    };
    let mut sim = Simulator::new(config).unwrap().with_max_groups(MAX_GROUPS);
    for item in RequestReader::new(SyntheticReader::new(total_bytes)) {
        sim.add(&item.unwrap());
    }
    sim.finish()
}

#[test]
fn streams_64_mib_with_bounded_memory() {
    let total = 64u64 << 20;
    let estimate = stream(total);
    assert!(estimate.total_units >= total / 2);
    assert_eq!(estimate.peak_tracked_blocks, CAPACITY);
    assert!(estimate.evicted_blocks > 0);
    assert!(estimate.groups.len() <= MAX_GROUPS);
    assert!(estimate.breaks.len() <= MAX_GROUPS);
    assert!(estimate.reusable_units > 0);
}

#[test]
fn the_synthetic_stream_reports_its_lines() {
    let mut reader = SyntheticReader::new(10);
    let mut out = Vec::new();
    std::io::Read::read_to_end(&mut reader, &mut out).unwrap();
    assert_eq!(reader.lines_generated(), 1);
    assert!(out.ends_with(b"\n"));
}

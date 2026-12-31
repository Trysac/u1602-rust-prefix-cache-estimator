# trysac-rust-prefix-cache-estimator

Estimates how much of your prompts a model server can reuse from its prefix cache, and what breaks the reuse.

**Every figure is an estimate from a simulation, not a measurement of a real server.** Text is counted in
bytes when no token ids are given; token requests are counted in token ids. There is no tokenizer and no
connection to any server.

## Installation

The package is not published yet; install from the repository:

```sh
cargo install --git https://github.com/Trysac/u1602-rust-prefix-cache-estimator trysac-rust-prefix-cache-estimator
```

## Usage

Input is JSON Lines: one object per line with an `id` and either `text` or `tokens` (an array of ids).

```rust
use rust_prefix_cache_estimator::{CacheConfig, Request, Simulator};

let mut sim = Simulator::new(CacheConfig { block_size: 4, capacity_blocks: 64 }).unwrap();
sim.add(&Request::from_text("a", "Date: 2024-05-01. Summarise the report."));
sim.add(&Request::from_text("b", "Date: 2024-05-02. Summarise the report."));
let estimate = sim.finish();
assert_eq!(estimate.reusable_units, 12);
assert_eq!(estimate.breaks[0].position, 6);
```

The simulator caches only full blocks, a block matches only when every block before it matches, and the
least recently used block is evicted at capacity. `Estimate::breaks` names the variable part that cuts a
shared prefix (`Date`, `Identifier`, `Name` or `Other`) and its position in the prompt. `suggest_order(requests, config)` returns a sending order
and the estimated gain over the given order, never an order worse than the given one.
`RequestReader::new(reader)` streams requests and reports a bad line as `ReadError::Line { line, .. }`.

## Command line

```sh
trysac-rust-prefix-cache-estimator [--block-size N] [--capacity-blocks N] [--format text|json] [file]
```

The command reads standard input without a file. Exit code 0 is success, 1 a bad input line, 2 bad
arguments. The cargo package installs the executable as `trysac-rust-prefix-cache-estimator`.

## Memory

Memory is bounded by the cache capacity, the number of tracked groups and the line limit (1 MiB), not by
the file size. `Estimate::peak_tracked_blocks` reports the most blocks held.

## How to verify

```sh
make ci
cargo test
cargo run --release --example large_file -- 1
```

The last command streams a generated input of the given size in GiB and prints the elapsed time and the peak tracked blocks.

## Limits

Blocks are identified by a 128-bit chained hash, so a collision is possible in theory. Shared starts and
breaks are looked at up to 1024 units into a prompt. Dates, identifiers and names are found with simple
rules, not a language model.

# Architecture

The crate is a library with a thin executable.

- `reader`: streams JSON Lines into `Request` values with a per-line size limit.
- `cache`: block cache. Each block is keyed by a 128-bit hash chained from the start of the prompt, so a
  block matches only when all blocks before it match. Recency is kept in a `BTreeMap` by tick; the oldest
  block is evicted at capacity.
- `simulator`: feeds prompts to the cache, tracks groups of prompts with the same first block (at most the
  configured number, evicting the smallest) and records where prompts diverge from their group.
- `classify`: names the divergent word as `Date`, `Identifier`, `Name` or `Other`.
- `order`: compares the given order with a sorted one and a grouped one, and returns the best, so the result
  is never worse than the given order.
- `cli` and `main`: the command line; `main` only calls `cli::run`.
- `synthetic`: a generated stream for large-input measurements.

All results are estimates from a simulation. Units are bytes for text and ids for tokens.

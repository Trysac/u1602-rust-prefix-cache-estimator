# Identify cache blocks by a chained 128-bit hash and bound tracking state

Status: accepted (generated, pending human review)

## Context

A prefix cache matches a block only if all earlier blocks match. The estimator must stream inputs of any size with memory bounded by the cache capacity and a group limit.

## Decision

Key each block by a 128-bit hash chained from the prompt start, kept in a map with a tick-ordered BTreeMap for LRU eviction. Track shared-start groups and breaks in capped maps, with a representative prefix capped at 1024 units. Classify variable words with simple rules.

## Consequences

Memory is independent of input size and results match a brute-force cache in property tests. Hash collisions are possible in theory but negligible in practice. Group and break detail is approximate beyond 1024 units and when more groups exist than the limit.

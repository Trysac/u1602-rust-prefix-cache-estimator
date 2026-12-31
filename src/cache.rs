//! Block cache with least-recently-used eviction. Blocks are identified by a 128-bit chained hash
//! of every unit from the start of the prompt up to the end of the block.

use std::collections::{BTreeMap, HashMap};

use crate::config::CacheConfig;

pub type Key = (u64, u64);

const SEED: Key = (0x243f_6a88_85a3_08d3, 0x1319_8a2e_0370_7344);

pub fn chain_hash(prev: Key, block: &[u64]) -> Key {
    let mut a = prev.0 ^ 0xcbf2_9ce4_8422_2325;
    let mut b = prev.1 ^ 0x9e37_79b9_7f4a_7c15;
    for &unit in block {
        a = (a ^ unit).wrapping_mul(0x0000_0100_0000_01b3);
        a ^= a >> 29;
        b = (b.rotate_left(31) ^ unit).wrapping_mul(0xff51_afd7_ed55_8ccd);
        b ^= b >> 32;
    }
    (a ^ prev.1.rotate_left(7), b ^ prev.0.rotate_left(13))
}

pub fn first_key(block: &[u64]) -> Key {
    chain_hash(SEED, block)
}

#[derive(Debug)]
pub struct Cache {
    block_size: usize,
    capacity: usize,
    tick: u64,
    entries: HashMap<Key, u64>,
    order: BTreeMap<u64, Key>,
    evicted: u64,
    peak: usize,
}

impl Cache {
    pub fn new(config: &CacheConfig) -> Self {
        Self {
            block_size: config.block_size,
            capacity: config.capacity_blocks,
            tick: 0,
            entries: HashMap::new(),
            order: BTreeMap::new(),
            evicted: 0,
            peak: 0,
        }
    }

    /// Looks up and inserts every full block of the prompt; returns how many leading blocks hit.
    pub fn access(&mut self, units: &[u64]) -> usize {
        let mut chain = SEED;
        let mut matching = true;
        let mut hits = 0;
        for block in units.chunks_exact(self.block_size) {
            chain = chain_hash(chain, block);
            self.tick += 1;
            if let Some(old) = self.entries.get_mut(&chain) {
                self.order.remove(old);
                *old = self.tick;
                self.order.insert(self.tick, chain);
                if matching {
                    hits += 1;
                }
            } else {
                matching = false;
                if self.entries.len() >= self.capacity
                    && let Some((_, victim)) = self.order.pop_first()
                {
                    self.entries.remove(&victim);
                    self.evicted += 1;
                }
                self.entries.insert(chain, self.tick);
                self.order.insert(self.tick, chain);
                self.peak = self.peak.max(self.entries.len());
            }
        }
        hits
    }

    pub fn evicted(&self) -> u64 {
        self.evicted
    }

    pub fn peak(&self) -> usize {
        self.peak
    }
}

//! The prefix-cache simulator and its estimate.

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;

use crate::cache::{Cache, Key, first_key};
use crate::classify::variable_part;
use crate::config::{CacheConfig, ConfigError};
use crate::reader::Request;

/// Default maximum number of tracked groups and tracked breaks.
pub const DEFAULT_MAX_GROUPS: usize = 100;

const REP_CAP: usize = 1024;
const ID_CHARS: usize = 80;
const SAMPLE_CHARS: usize = 32;

pub(crate) fn percent(part: u64, total: u64) -> f64 {
    if total == 0 {
        return 0.0;
    }
    let basis = u128::from(part).min(u128::from(total)) * 10_000 / u128::from(total);
    f64::from(u32::try_from(basis).unwrap_or(10_000)) / 100.0
}

fn to_u64(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

fn truncate(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

/// What kind of variable part cuts a shared prefix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub enum BreakKind {
    /// A date such as `2024-05-02`.
    Date,
    /// An identifier: a word with digits such as `req-1234`.
    Identifier,
    /// A capitalised word that looks like a name.
    Name,
    /// Anything else, and every token-id request.
    Other,
}

/// A group of prompts that share the same first block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Group {
    /// Number of prompts in the group.
    pub requests: u64,
    /// Units shared by every prompt of the group (looked at up to 1024 units).
    pub shared_units: usize,
    /// Identifier of the first prompt of the group.
    pub first_id: String,
}

/// A variable part that cuts a shared prefix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Break {
    /// Kind of the variable part.
    pub kind: BreakKind,
    /// Offset in units where the variable word starts.
    pub position: usize,
    /// 1-based line of the variable word (text requests only).
    pub line: Option<usize>,
    /// How many prompts were cut at this place.
    pub occurrences: u64,
    /// An example of the variable word, at most 32 characters.
    pub sample: String,
}

/// The result of a simulation. Every figure is an estimate, not a measurement of a real server.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Estimate {
    /// Prompts simulated.
    pub requests: u64,
    /// All units seen, including partial blocks.
    pub total_units: u64,
    /// Units served from the cache.
    pub reusable_units: u64,
    /// `reusable_units` as a percentage of `total_units`.
    pub reusable_percent: f64,
    /// Blocks evicted at capacity.
    pub evicted_blocks: u64,
    /// Most blocks the cache held at once.
    pub peak_tracked_blocks: usize,
    /// Groups of at least two prompts that share a start.
    pub groups: Vec<Group>,
    /// Variable parts that cut shared prefixes.
    pub breaks: Vec<Break>,
}

#[derive(Debug)]
struct GroupState {
    rep: Vec<u64>,
    requests: u64,
    shared: usize,
    first_id: String,
    last_seen: u64,
}

#[derive(Debug)]
struct BreakState {
    line: Option<usize>,
    occurrences: u64,
    sample: String,
}

/// Simulates a block cache over a stream of prompts. Memory is bounded by the capacity and the
/// maximum number of groups, not by the number of prompts.
#[derive(Debug)]
pub struct Simulator {
    config: CacheConfig,
    cache: Cache,
    max_groups: usize,
    requests: u64,
    total_units: u64,
    reusable_units: u64,
    clock: u64,
    groups: HashMap<(Key, bool), GroupState>,
    breaks: BTreeMap<(BreakKind, usize), BreakState>,
}

fn common_prefix(a: &[u64], b: &[u64]) -> usize {
    a.iter().zip(b).take_while(|(x, y)| x == y).count()
}

impl Simulator {
    /// Creates a simulator.
    ///
    /// # Errors
    ///
    /// Returns a [`ConfigError`] when a size is zero or too large.
    pub fn new(config: CacheConfig) -> Result<Self, ConfigError> {
        config.validate()?;
        Ok(Self {
            config,
            cache: Cache::new(&config),
            max_groups: DEFAULT_MAX_GROUPS,
            requests: 0,
            total_units: 0,
            reusable_units: 0,
            clock: 0,
            groups: HashMap::new(),
            breaks: BTreeMap::new(),
        })
    }

    /// Sets how many groups and breaks are tracked (default 100, at least 1).
    #[must_use]
    pub fn with_max_groups(mut self, max: usize) -> Self {
        self.max_groups = max.max(1);
        self
    }

    /// Simulates one prompt.
    pub fn add(&mut self, request: &Request) {
        let units = request.units();
        self.requests = self.requests.saturating_add(1);
        self.total_units = self.total_units.saturating_add(to_u64(units.len()));
        let hits = self.cache.access(&units);
        self.reusable_units = self
            .reusable_units
            .saturating_add(to_u64(hits.saturating_mul(self.config.block_size)));
        self.track(request, &units);
    }

    fn track(&mut self, request: &Request, units: &[u64]) {
        let size = self.config.block_size;
        if units.len() < size {
            return;
        }
        self.clock += 1;
        let key = (first_key(&units[..size]), request.text.is_some());
        let divergence = if let Some(group) = self.groups.get_mut(&key) {
            group.requests += 1;
            group.last_seen = self.clock;
            let common = common_prefix(&group.rep, units);
            group.shared = group.shared.min(common);
            (common < group.rep.len() && common < units.len()).then_some(common)
        } else {
            self.insert_group(key, request, units);
            None
        };
        if let Some(at) = divergence {
            self.record_break(request, at);
        }
    }

    fn insert_group(&mut self, key: (Key, bool), request: &Request, units: &[u64]) {
        if self.groups.len() >= self.max_groups {
            let victim = self
                .groups
                .iter()
                .min_by_key(|(_, g)| (g.requests, g.last_seen))
                .map(|(k, _)| *k);
            if let Some(victim) = victim {
                self.groups.remove(&victim);
            }
        }
        let rep = units[..units.len().min(REP_CAP)].to_vec();
        self.groups.insert(
            key,
            GroupState {
                shared: rep.len(),
                rep,
                requests: 1,
                first_id: truncate(&request.id, ID_CHARS),
                last_seen: self.clock,
            },
        );
    }

    fn record_break(&mut self, request: &Request, at: usize) {
        let (kind, position, line, sample) = match &request.text {
            Some(text) => {
                let (kind, start, line, word) = variable_part(text.as_bytes(), at);
                (kind, start, Some(line), truncate(&word, SAMPLE_CHARS))
            }
            None => (BreakKind::Other, at, None, String::new()),
        };
        let key = (kind, position);
        if let Some(entry) = self.breaks.get_mut(&key) {
            entry.occurrences += 1;
        } else if self.breaks.len() < self.max_groups {
            self.breaks.insert(
                key,
                BreakState {
                    line,
                    occurrences: 1,
                    sample,
                },
            );
        }
    }

    /// Ends the simulation and returns the estimate.
    #[must_use]
    pub fn finish(self) -> Estimate {
        let mut groups: Vec<Group> = self
            .groups
            .into_values()
            .filter(|g| g.requests >= 2)
            .map(|g| Group {
                requests: g.requests,
                shared_units: g.shared,
                first_id: g.first_id,
            })
            .collect();
        groups.sort_by(|a, b| {
            b.requests
                .cmp(&a.requests)
                .then(b.shared_units.cmp(&a.shared_units))
                .then_with(|| a.first_id.cmp(&b.first_id))
        });
        let mut breaks: Vec<Break> = self
            .breaks
            .into_iter()
            .map(|((kind, position), s)| Break {
                kind,
                position,
                line: s.line,
                occurrences: s.occurrences,
                sample: s.sample,
            })
            .collect();
        breaks.sort_by(|a, b| {
            b.occurrences
                .cmp(&a.occurrences)
                .then(a.position.cmp(&b.position))
        });
        Estimate {
            requests: self.requests,
            total_units: self.total_units,
            reusable_units: self.reusable_units,
            reusable_percent: percent(self.reusable_units, self.total_units),
            evicted_blocks: self.cache.evicted(),
            peak_tracked_blocks: self.cache.peak(),
            groups,
            breaks,
        }
    }
}

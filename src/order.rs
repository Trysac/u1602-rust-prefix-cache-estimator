//! Suggests a sending order that reuses more of the cache.

use std::collections::HashMap;

use crate::cache::{Cache, Key, first_key};
use crate::config::{CacheConfig, ConfigError};
use crate::reader::Request;
use crate::simulator::percent;

/// A suggested sending order and its estimated gain. Every figure is an estimate.
#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    /// Indices into the given slice, in the suggested sending order.
    pub order: Vec<usize>,
    /// Reusable units when sending in the suggested order.
    pub reusable_units: u64,
    /// Reusable units when sending in the given order.
    pub given_reusable_units: u64,
    /// `reusable_units - given_reusable_units`; never negative.
    pub gain_units: u64,
    /// Gain in percentage points of the total units.
    pub gain_percent: f64,
    /// All units of the requests.
    pub total_units: u64,
}

fn reusable(config: &CacheConfig, units: &[Vec<u64>], order: &[usize]) -> u64 {
    let mut cache = Cache::new(config);
    let mut sum = 0u64;
    for &i in order {
        let hits = cache.access(&units[i]);
        let part = u64::try_from(hits.saturating_mul(config.block_size)).unwrap_or(u64::MAX);
        sum = sum.saturating_add(part);
    }
    sum
}

/// Suggests a sending order for `requests`; the result is never worse than the given order.
///
/// # Errors
///
/// Returns a [`ConfigError`] when the configuration is invalid.
pub fn suggest_order(
    requests: &[Request],
    config: &CacheConfig,
) -> Result<Suggestion, ConfigError> {
    config.validate()?;
    let units: Vec<Vec<u64>> = requests.iter().map(Request::units).collect();
    let identity: Vec<usize> = (0..units.len()).collect();
    let mut sorted = identity.clone();
    sorted.sort_by(|&a, &b| units[a].cmp(&units[b]));
    let mut ranks: HashMap<Key, usize> = HashMap::new();
    let rank: Vec<usize> = units
        .iter()
        .map(|u| {
            if u.len() < config.block_size {
                usize::MAX
            } else {
                let next = ranks.len();
                *ranks
                    .entry(first_key(&u[..config.block_size]))
                    .or_insert(next)
            }
        })
        .collect();
    let mut grouped = identity.clone();
    grouped.sort_by_key(|&i| rank[i]);
    let given = reusable(config, &units, &identity);
    let mut best = (identity, given);
    for candidate in [sorted, grouped] {
        let score = reusable(config, &units, &candidate);
        if score > best.1 {
            best = (candidate, score);
        }
    }
    let total: u64 = units.iter().fold(0u64, |acc, u| {
        acc.saturating_add(u64::try_from(u.len()).unwrap_or(u64::MAX))
    });
    let gain = best.1.saturating_sub(given);
    Ok(Suggestion {
        order: best.0,
        reusable_units: best.1,
        given_reusable_units: given,
        gain_units: gain,
        gain_percent: percent(gain, total),
        total_units: total,
    })
}

//! Cache configuration and its validation.

use std::fmt;

/// Largest accepted block size, in units.
pub const MAX_BLOCK_SIZE: usize = 1 << 20;
/// Largest accepted cache capacity, in blocks.
pub const MAX_CAPACITY_BLOCKS: usize = 10_000_000;

/// Shape of the simulated block cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheConfig {
    /// Units (bytes or token ids) per block; only full blocks are cached.
    pub block_size: usize,
    /// Number of blocks the cache holds before it evicts the least recently used one.
    pub capacity_blocks: usize,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            block_size: 16,
            capacity_blocks: 4096,
        }
    }
}

impl CacheConfig {
    /// Checks that both sizes are positive and within the limits.
    ///
    /// # Errors
    ///
    /// Returns a [`ConfigError`] naming the offending size.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.block_size == 0 {
            return Err(ConfigError::ZeroBlockSize);
        }
        if self.capacity_blocks == 0 {
            return Err(ConfigError::ZeroCapacity);
        }
        if self.block_size > MAX_BLOCK_SIZE {
            return Err(ConfigError::BlockSizeTooLarge);
        }
        if self.capacity_blocks > MAX_CAPACITY_BLOCKS {
            return Err(ConfigError::CapacityTooLarge);
        }
        Ok(())
    }
}

/// Why a [`CacheConfig`] was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigError {
    /// The block size is zero.
    ZeroBlockSize,
    /// The capacity is zero.
    ZeroCapacity,
    /// The block size exceeds [`MAX_BLOCK_SIZE`].
    BlockSizeTooLarge,
    /// The capacity exceeds [`MAX_CAPACITY_BLOCKS`].
    CapacityTooLarge,
}

impl ConfigError {
    /// Stable machine-readable code.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::ZeroBlockSize => "config_zero_block_size",
            Self::ZeroCapacity => "config_zero_capacity",
            Self::BlockSizeTooLarge => "config_block_size_too_large",
            Self::CapacityTooLarge => "config_capacity_too_large",
        }
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroBlockSize => f.write_str("block size must be at least 1"),
            Self::ZeroCapacity => f.write_str("capacity must be at least 1 block"),
            Self::BlockSizeTooLarge => write!(f, "block size exceeds {MAX_BLOCK_SIZE}"),
            Self::CapacityTooLarge => write!(f, "capacity exceeds {MAX_CAPACITY_BLOCKS} blocks"),
        }
    }
}

impl std::error::Error for ConfigError {}

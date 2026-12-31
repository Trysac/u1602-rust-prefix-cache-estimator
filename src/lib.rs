#![doc = include_str!("../README.md")]
#![warn(missing_docs)]

mod cache;
mod classify;
pub mod cli;
mod config;
mod order;
mod reader;
mod simulator;
pub mod synthetic;

pub use config::{CacheConfig, ConfigError};
pub use order::{Suggestion, suggest_order};
pub use reader::{ReadError, Request, RequestReader};
pub use simulator::{Break, BreakKind, Estimate, Group, Simulator};

//! Command line front end.

use std::fmt::Write as _;
use std::fs::File;
use std::io::{Read, Write};
use std::path::PathBuf;

use clap::{Parser, ValueEnum};

use crate::{CacheConfig, Estimate, RequestReader, Simulator};

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Format {
    Text,
    Json,
}

#[derive(Debug, Parser)]
#[command(
    name = "rust-prefix-cache-estimator",
    version,
    about = "Estimates how much of your prompts a model server can reuse from its prefix cache"
)]
struct Args {
    /// Units (bytes, or token ids) per cache block.
    #[arg(long, default_value_t = 16)]
    block_size: usize,
    /// Blocks the simulated cache holds.
    #[arg(long, default_value_t = 4096)]
    capacity_blocks: usize,
    /// Output format.
    #[arg(long, value_enum, default_value_t = Format::Text)]
    format: Format,
    /// JSON Lines file to read; standard input when absent.
    file: Option<PathBuf>,
}

fn render_text(e: &Estimate) -> String {
    let mut s = String::new();
    let _ = writeln!(
        s,
        "Estimate only: a simulation, not a measurement of a real server."
    );
    let _ = writeln!(s, "Units are bytes for text and token ids for tokens.");
    let _ = writeln!(s, "requests: {}", e.requests);
    let _ = writeln!(
        s,
        "units: {} total, {} reusable ({:.2}%)",
        e.total_units, e.reusable_units, e.reusable_percent
    );
    let _ = writeln!(s, "evicted blocks: {}", e.evicted_blocks);
    let _ = writeln!(s, "peak tracked blocks: {}", e.peak_tracked_blocks);
    let _ = writeln!(s, "groups sharing a start: {}", e.groups.len());
    for g in &e.groups {
        let _ = writeln!(
            s,
            "  {} requests share {} units (first: {})",
            g.requests, g.shared_units, g.first_id
        );
    }
    let _ = writeln!(
        s,
        "variable parts that cut a shared prefix: {}",
        e.breaks.len()
    );
    for b in &e.breaks {
        let line = b.line.map_or_else(String::new, |l| format!(", line {l}"));
        let _ = writeln!(
            s,
            "  {:?} at unit {}{line}: {} time(s), e.g. {:?}",
            b.kind, b.position, b.occurrences, b.sample
        );
    }
    s
}

fn process<R: Read>(
    reader: R,
    mut simulator: Simulator,
    format: Format,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    for item in RequestReader::new(reader) {
        match item {
            Ok(request) => simulator.add(&request),
            Err(e) => {
                let _ = writeln!(stderr, "error [{}]: {e}", e.code());
                return 1;
            }
        }
    }
    let estimate = simulator.finish();
    let out = match format {
        Format::Text => render_text(&estimate),
        Format::Json => serde_json::to_string_pretty(&estimate).unwrap_or_default() + "\n",
    };
    if stdout.write_all(out.as_bytes()).is_err() {
        return 1;
    }
    0
}

/// Runs the command. `args` includes the program name first. Returns the exit code:
/// 0 on success, 1 for a bad input line or a read failure, 2 for bad arguments.
pub fn run(
    args: &[String],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let parsed = match Args::try_parse_from(args) {
        Ok(a) => a,
        Err(e) => {
            let rendered = e.to_string();
            return if e.use_stderr() {
                let _ = stderr.write_all(rendered.as_bytes());
                2
            } else {
                let _ = stdout.write_all(rendered.as_bytes());
                0
            };
        }
    };
    let config = CacheConfig {
        block_size: parsed.block_size,
        capacity_blocks: parsed.capacity_blocks,
    };
    let simulator = match Simulator::new(config) {
        Ok(s) => s,
        Err(e) => {
            let _ = writeln!(stderr, "error [{}]: {e}", e.code());
            return 2;
        }
    };
    match &parsed.file {
        Some(path) => match File::open(path) {
            Ok(file) => process(file, simulator, parsed.format, stdout, stderr),
            Err(e) => {
                let _ = writeln!(stderr, "error: cannot open input: {}", e.kind());
                2
            }
        },
        None => process(stdin, simulator, parsed.format, stdout, stderr),
    }
}

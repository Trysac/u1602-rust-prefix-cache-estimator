//! A generated JSON Lines stream for measuring large inputs without a file on disk.

use std::io::{self, Read, Write};

/// Generates fictitious requests that share a long start and differ in a date and a tail.
/// Only one line is held in memory at a time.
#[derive(Debug)]
pub struct SyntheticReader {
    remaining: u64,
    counter: u64,
    buf: Vec<u8>,
    pos: usize,
    prefix: String,
    tail: String,
}

impl SyntheticReader {
    /// Creates a stream of at least `total_bytes` bytes (whole lines are always produced).
    #[must_use]
    pub fn new(total_bytes: u64) -> Self {
        Self {
            remaining: total_bytes,
            counter: 0,
            buf: Vec::new(),
            pos: 0,
            prefix: "You are a helpful assistant for the fictitious Example Shop. ".repeat(34),
            tail: "lorem ipsum dolor sit amet. ".repeat(36),
        }
    }

    /// Number of lines generated so far.
    #[must_use]
    pub fn lines_generated(&self) -> u64 {
        self.counter
    }

    fn fill(&mut self) {
        self.buf.clear();
        self.pos = 0;
        let n = self.counter;
        self.counter += 1;
        let day = n % 28 + 1;
        let _ = writeln!(
            self.buf,
            r#"{{"id":"req-{n}","text":"{}Date: 2024-05-{day:02}. Question {n}: {}"}}"#,
            self.prefix, self.tail
        );
        let len = u64::try_from(self.buf.len()).unwrap_or(u64::MAX);
        self.remaining = self.remaining.saturating_sub(len);
    }
}

impl Read for SyntheticReader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.pos >= self.buf.len() {
            if self.remaining == 0 {
                return Ok(0);
            }
            self.fill();
        }
        let n = out.len().min(self.buf.len() - self.pos);
        out[..n].copy_from_slice(&self.buf[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

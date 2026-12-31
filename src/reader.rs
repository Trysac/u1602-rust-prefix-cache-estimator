//! Streaming JSON Lines reader for prompt requests.

use std::fmt;
use std::io::{BufRead, BufReader, Read};

use serde::Deserialize;

/// Default maximum size of one input line, in bytes.
pub const DEFAULT_MAX_LINE_BYTES: usize = 1 << 20;

const MAX_REASON_CHARS: usize = 120;

/// One prompt. Exactly one of `text` and `tokens` is set when read from JSON Lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// Caller-chosen identifier.
    pub id: String,
    /// Prompt text, counted in bytes.
    pub text: Option<String>,
    /// Prompt as token ids, counted in tokens.
    pub tokens: Option<Vec<u64>>,
}

impl Request {
    /// Builds a text request (units are bytes).
    #[must_use]
    pub fn from_text(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            text: Some(text.into()),
            tokens: None,
        }
    }

    /// Builds a token request (units are token ids).
    #[must_use]
    pub fn from_tokens(id: impl Into<String>, tokens: Vec<u64>) -> Self {
        Self {
            id: id.into(),
            text: None,
            tokens: Some(tokens),
        }
    }

    /// The prompt as a sequence of units: bytes for text, ids for tokens.
    #[must_use]
    pub fn units(&self) -> Vec<u64> {
        match (&self.text, &self.tokens) {
            (Some(text), _) => text.bytes().map(u64::from).collect(),
            (None, Some(tokens)) => tokens.clone(),
            (None, None) => Vec::new(),
        }
    }
}

#[derive(Deserialize)]
struct Raw {
    id: String,
    text: Option<String>,
    tokens: Option<Vec<u64>>,
}

/// Why reading a request failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadError {
    /// The line is not a valid request.
    Line {
        /// 1-based line number.
        line: usize,
        /// Short description, never more than 120 characters.
        reason: String,
    },
    /// The underlying reader failed.
    Io {
        /// 1-based line number being read.
        line: usize,
        /// Kind of the I/O error.
        reason: String,
    },
}

impl ReadError {
    /// Stable machine-readable code.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Line { .. } => "read_bad_line",
            Self::Io { .. } => "read_io",
        }
    }
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Line { line, reason } => write!(f, "line {line}: {reason}"),
            Self::Io { line, reason } => write!(f, "line {line}: read failed: {reason}"),
        }
    }
}

impl std::error::Error for ReadError {}

/// Iterator over the requests of a JSON Lines stream. Memory use is bounded by the line limit.
#[derive(Debug)]
pub struct RequestReader<R: Read> {
    inner: BufReader<R>,
    buf: Vec<u8>,
    line: usize,
    max_line_bytes: usize,
    done: bool,
}

impl<R: Read> RequestReader<R> {
    /// Wraps a reader; blank lines are skipped.
    #[must_use]
    pub fn new(reader: R) -> Self {
        Self {
            inner: BufReader::new(reader),
            buf: Vec::new(),
            line: 0,
            max_line_bytes: DEFAULT_MAX_LINE_BYTES,
            done: false,
        }
    }

    /// Sets the maximum line size in bytes (default 1 MiB); longer lines give a line error.
    #[must_use]
    pub fn with_max_line_bytes(mut self, max: usize) -> Self {
        self.max_line_bytes = max.max(1);
        self
    }

    fn drain_line(&mut self) -> std::io::Result<()> {
        loop {
            let (consumed, found) = {
                let chunk = self.inner.fill_buf()?;
                if chunk.is_empty() {
                    return Ok(());
                }
                match chunk.iter().position(|&b| b == b'\n') {
                    Some(i) => (i + 1, true),
                    None => (chunk.len(), false),
                }
            };
            self.inner.consume(consumed);
            if found {
                return Ok(());
            }
        }
    }

    fn io_error(&mut self, e: &std::io::Error) -> ReadError {
        self.done = true;
        ReadError::Io {
            line: self.line,
            reason: e.kind().to_string(),
        }
    }
}

fn parse_line(bytes: &[u8]) -> Result<Request, String> {
    let raw: Raw = serde_json::from_slice(bytes).map_err(|e| {
        e.to_string()
            .chars()
            .take(MAX_REASON_CHARS)
            .collect::<String>()
    })?;
    match (raw.text, raw.tokens) {
        (Some(_), Some(_)) => Err("a request carries either text or tokens, not both".to_string()),
        (None, None) => Err("a request needs text or tokens".to_string()),
        (text, tokens) => Ok(Request {
            id: raw.id,
            text,
            tokens,
        }),
    }
}

impl<R: Read> Iterator for RequestReader<R> {
    type Item = Result<Request, ReadError>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if self.done {
                return None;
            }
            self.buf.clear();
            let limit = u64::try_from(self.max_line_bytes)
                .unwrap_or(u64::MAX)
                .saturating_add(1);
            let read = (&mut self.inner)
                .take(limit)
                .read_until(b'\n', &mut self.buf);
            match read {
                Err(e) => {
                    self.line += 1;
                    return Some(Err(self.io_error(&e)));
                }
                Ok(0) => {
                    self.done = true;
                    return None;
                }
                Ok(_) => {}
            }
            self.line += 1;
            if self.buf.last() == Some(&b'\n') {
                self.buf.pop();
                if self.buf.last() == Some(&b'\r') {
                    self.buf.pop();
                }
            } else if self.buf.len() > self.max_line_bytes {
                if let Err(e) = self.drain_line() {
                    return Some(Err(self.io_error(&e)));
                }
                return Some(Err(ReadError::Line {
                    line: self.line,
                    reason: "line exceeds the size limit".to_string(),
                }));
            }
            if self.buf.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            let line = self.line;
            return Some(parse_line(&self.buf).map_err(|reason| ReadError::Line { line, reason }));
        }
    }
}

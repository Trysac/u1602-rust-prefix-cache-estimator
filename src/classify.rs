//! Names the variable part of a prompt that cuts a shared prefix.

use crate::simulator::BreakKind;

const MAX_WORD: usize = 64;

/// Returns the kind, the start offset, the 1-based line and the text of the word at `at`.
pub fn variable_part(text: &[u8], at: usize) -> (BreakKind, usize, usize, String) {
    let at = at.min(text.len());
    let start = text[..at]
        .iter()
        .rposition(u8::is_ascii_whitespace)
        .map_or(0, |i| i + 1);
    let end = text[at..]
        .iter()
        .position(u8::is_ascii_whitespace)
        .map_or(text.len(), |i| at + i);
    let raw = &text[start..end];
    let raw = &raw[..raw.len().min(MAX_WORD)];
    let word = trim_punctuation(raw);
    let line = text[..start].split(|&b| b == b'\n').count();
    (
        classify(word),
        start,
        line,
        String::from_utf8_lossy(word).into_owned(),
    )
}

fn trim_punctuation(mut word: &[u8]) -> &[u8] {
    while let Some(&last) = word.last() {
        if matches!(
            last,
            b'.' | b',' | b';' | b':' | b'!' | b'?' | b')' | b'"' | b'\''
        ) {
            word = &word[..word.len() - 1];
        } else {
            break;
        }
    }
    word
}

pub fn classify(word: &[u8]) -> BreakKind {
    if is_date(word) {
        BreakKind::Date
    } else if is_identifier(word) {
        BreakKind::Identifier
    } else if is_name(word) {
        BreakKind::Name
    } else {
        BreakKind::Other
    }
}

fn is_date(word: &[u8]) -> bool {
    let word = if word.len() > 10 && word[10] == b'T' {
        &word[..10]
    } else {
        word
    };
    let parts: Vec<&[u8]> = word.split(|b| matches!(*b, b'-' | b'/' | b'.')).collect();
    if parts.len() != 3 {
        return false;
    }
    if !parts
        .iter()
        .all(|p| !p.is_empty() && p.iter().all(u8::is_ascii_digit))
    {
        return false;
    }
    let (x, y, z) = (parts[0].len(), parts[1].len(), parts[2].len());
    (x == 4 && y <= 2 && z <= 2) || (x <= 2 && y <= 2 && (z == 2 || z == 4))
}

fn is_identifier(word: &[u8]) -> bool {
    word.len() >= 4
        && word.iter().any(u8::is_ascii_digit)
        && word
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(*b, b'-' | b'_' | b':'))
}

fn is_name(word: &[u8]) -> bool {
    word.len() >= 2
        && word[0].is_ascii_uppercase()
        && word[1..]
            .iter()
            .all(|b| b.is_ascii_alphabetic() || matches!(*b, b'\'' | b'-'))
}

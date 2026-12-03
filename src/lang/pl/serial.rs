// Copyright (c) 2026 Zyphra, Inc. Licensed under the Apache License, Version 2.0.
use super::number_names::{Case, Gender, cardinal};
use super::numeric::digits;
const FIXED: &[(&str, &str)] = &[
    ("COVID-19", "COVID dziewiętnaście"),
    ("covid-19", "covid dziewiętnaście"),
    ("5G", "pięć G"),
    ("5g", "pięć g"),
    ("4K", "cztery K"),
    ("4k", "cztery k"),
    ("CO2", "C O dwa"),
    ("BA249", "BA dwa cztery dziewięć"),
];

// Enumerate accepted segment endings, not full segmentations. A dot
// between digits can also continue the numeric run within this segment.
fn endings(s: &[u8], mut emit: impl FnMut(usize)) {
    let mut previous = None;
    let mut runs = 0;
    for (i, &b) in s.iter().enumerate() {
        let alpha = b.is_ascii_alphabetic();
        if alpha || b.is_ascii_digit() {
            if previous != Some(alpha) {
                runs += 1;
                if runs > 3 {
                    return;
                }
                previous = Some(alpha);
            }
        } else {
            if i > 0 && b"-/:_.".contains(&b) {
                emit(i);
            }
            if b != b'.' || previous != Some(false) || !s.get(i + 1).is_some_and(u8::is_ascii_digit) {
                return;
            }
        }
    }
    if runs != 0 {
        emit(s.len());
    }
}

#[derive(Clone, Copy)]
struct Path {
    count: i32,
    rank: i32,
    dots: usize,
    end: usize,
}

/// Keep the cheapest path and its original DFS emission rank. Earlier
/// higher-cost readings still count towards the lattice tie-break, but their
/// text is never needed. Counts saturate at the largest representable rank.
pub(super) fn best(s: &str, build: bool) -> Option<(String, f64, i32)> {
    if let Some(&(_, word)) = FIXED.iter().find(|&&(k, _)| k == s) {
        return Some((if build { word.into() } else { String::new() }, -0.5, 0));
    }
    let bytes = s.as_bytes();
    let mut paths: Vec<Option<Path>> = vec![None; s.len() + 1];
    for i in (0..s.len()).rev().filter(|&i| i == 0 || b"-/:_.".contains(&bytes[i - 1])) {
        let mut count = 0i32;
        let mut winner: Option<Path> = None;
        endings(&bytes[i..], |offset| {
            let end = i + offset;
            if end == s.len() {
                // The unsplit reading was emitted before every split.
                winner = Some(Path { count: 0, rank: 0, dots: 0, end });
                count = count.saturating_add(1);
            } else if let Some(tail) = paths[end + 1] {
                let dots = tail.dots + usize::from(bytes[end] == b'.');
                if winner.is_none_or(|old| dots < old.dots) {
                    winner = Some(Path { count: 0, rank: count.saturating_add(tail.rank), dots, end });
                }
                count = count.saturating_add(tail.count);
            }
        });
        paths[i] = winner.map(|path| Path { count, ..path });
    }
    let first = paths[0]?;
    let mut words = String::new();
    if build {
        let mut i = 0;
        loop {
            let end = paths[i]?.end;
            if i != 0 {
                words.push(' ');
            }
            words.push_str(&segment(&s[i..end])?);
            if end == s.len() {
                break;
            }
            i = end + 1;
        }
    }
    Some((words, 0.1 * first.dots as f64, first.rank))
}
fn number(s: &str) -> Option<String> {
    cardinal(s, Gender::Masculine, Case::Nominative)
        .or_else(|| if (s.starts_with('0') && s.len() > 1) || s.len() >= 13 { digits(s) } else { None })
}
fn segment(s: &str) -> Option<String> {
    let mut chunks: Vec<&str> = Vec::new();
    let mut start = 0;
    let mut prev = None;
    for (i, c) in s.char_indices() {
        let kind = if c.is_ascii_alphabetic() {
            0
        } else if c.is_ascii_digit() {
            1
        } else if c == '.' {
            2
        } else {
            return None;
        };
        if let Some(p) = prev {
            if p != kind {
                chunks.push(&s[start..i]);
                start = i;
            }
        }
        prev = Some(kind);
    }
    if s.is_empty() {
        return None;
    }
    chunks.push(&s[start..]);
    let mut types = Vec::new();
    let mut words = Vec::new();
    let mut i = 0;
    while i < chunks.len() {
        let ch = chunks[i];
        if ch.as_bytes()[0].is_ascii_alphabetic() {
            types.push(0);
            words.push(ch.to_string());
            i += 1;
        } else if ch.as_bytes()[0].is_ascii_digit() {
            types.push(1);
            let mut word = number(ch)?;
            i += 1;
            while i + 1 < chunks.len() && chunks[i] == "." && chunks[i + 1].as_bytes()[0].is_ascii_digit() {
                word.push_str(" kropka ");
                word.push_str(&number(chunks[i + 1])?);
                i += 2;
            }
            words.push(word);
        } else {
            return None;
        }
    }
    if types.len() > 3 || types.windows(2).any(|p| p[0] == p[1]) {
        return None;
    }
    Some(words.join(" "))
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dotted_serial_keeps_its_original_rank() {
        // Of the four possible dot partitions before '/', retaining both
        // numeric dots costs least but was emitted last.
        assert_eq!(best("1.2.3/X", true), Some(("jeden kropka dwa kropka trzy X".into(), 0.0, 3)));
        assert!(best("1..2", false).is_none());
    }
}

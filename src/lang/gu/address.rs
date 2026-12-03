//! Keyword-gated address transducer from `measure.py`.
use super::{numeric, serial};
use crate::lattice::Candidate;
use crate::text::{Cost, cost, is_nemo_space};
use std::borrow::Cow;
const CONTEXT: &str = include_str!("../../../data/gu/address/context.tsv");
const LETTERS: &str = include_str!("../../../data/gu/address/letters.tsv");
const SYMBOLS: &str = include_str!("../../../data/gu/address/special_characters.tsv");
pub(super) struct KeywordIndex {
    ascii: [Vec<&'static str>; 128],
    gujarati: [Vec<&'static str>; 128],
    other: std::collections::HashMap<char, Vec<&'static str>>,
}
impl KeywordIndex {
    pub(super) fn new() -> Self {
        Self {
            ascii: std::array::from_fn(|_| Vec::new()),
            gujarati: std::array::from_fn(|_| Vec::new()),
            other: Default::default(),
        }
    }
    pub(super) fn insert(&mut self, word: &'static str) {
        let Some(c) = word.chars().next() else { return };
        let n = c as usize;
        if n < 128 {
            self.ascii[n].push(word);
        } else if (0x0a80..=0x0aff).contains(&n) {
            self.gujarati[n - 0x0a80].push(word);
        } else {
            self.other.entry(c).or_default().push(word);
        }
    }
    pub(super) fn get(&self, c: char) -> &[&'static str] {
        let n = c as usize;
        if n < 128 {
            &self.ascii[n]
        } else if (0x0a80..=0x0aff).contains(&n) {
            &self.gujarati[n - 0x0a80]
        } else {
            self.other.get(&c).map(Vec::as_slice).unwrap_or(&[])
        }
    }
}
// `allowed` only admits keywords at the beginning or after a boundary, with
// at most five preceding words. Indexing those positions avoids scanning the
// entire remaining sentence for every lattice start.
pub(crate) fn keyword_bounds(s: &str) -> Option<(usize, usize)> {
    static KEYWORDS: std::sync::LazyLock<KeywordIndex> = std::sync::LazyLock::new(|| {
        let mut index = KeywordIndex::new();
        for word in CONTEXT.lines().map(|line| line.trim_end_matches('\r').split('\t').next().unwrap_or("")) {
            index.insert(word);
        }
        index
    });
    let mut words = 0;
    let mut in_word = false;
    let mut earliest: Option<usize> = None;
    let mut latest: Option<usize> = None;
    for (i, c) in s.char_indices() {
        if boundary(c) {
            in_word = false;
        } else if !in_word {
            if words > 5 {
                break;
            }
            for keyword in KEYWORDS.get(c) {
                if s[i..].starts_with(*keyword) {
                    let end = i + keyword.len();
                    earliest = Some(earliest.map_or(end, |old| old.min(end)));
                    let rest = &s[end..];
                    let mut last = end;
                    if rest.chars().next().is_some_and(boundary) {
                        let mut after_words = 0;
                        let mut after_word = false;
                        last = s.len();
                        for (j, ch) in rest.char_indices() {
                            if boundary(ch) {
                                after_word = false;
                            } else if !after_word {
                                after_words += 1;
                                if after_words > 5 {
                                    last = end + j;
                                    break;
                                }
                                after_word = true;
                            }
                        }
                    }
                    latest = Some(latest.map_or(last, |old| old.max(last)));
                }
            }
            words += 1;
            in_word = true;
        }
    }
    earliest.zip(latest)
}
pub(crate) fn has_keyword(s: &str) -> bool {
    keyword_bounds(s).is_some()
}
fn rows(data: &'static str) -> impl Iterator<Item = (&'static str, &'static str)> {
    data.lines().filter_map(|s| s.trim_end_matches('\r').split_once('\t'))
}
fn map_char(data: &'static str, c: char) -> Option<&'static str> {
    use std::collections::HashMap;
    use std::sync::LazyLock;
    fn index(data: &'static str) -> HashMap<char, &'static str> {
        let mut out = HashMap::new();
        for (key, value) in rows(data) {
            let mut chars = key.chars();
            if let (Some(c), None) = (chars.next(), chars.next()) {
                out.entry(c).or_insert(value);
            }
        }
        out
    }
    static LETTER_INDEX: LazyLock<HashMap<char, &'static str>> = LazyLock::new(|| index(LETTERS));
    static SYMBOL_INDEX: LazyLock<HashMap<char, &'static str>> = LazyLock::new(|| index(SYMBOLS));
    if std::ptr::eq(data, LETTERS) { LETTER_INDEX.get(&c).copied() } else { SYMBOL_INDEX.get(&c).copied() }
}
fn boundary(c: char) -> bool {
    is_nemo_space(c) || matches!(c, ',' | '।' | '.')
}
fn window(s: &str) -> bool {
    if s.is_empty() {
        return true;
    }
    if s.chars().next().is_some_and(boundary) {
        return false;
    }
    let mut count = 0;
    let mut in_word = false;
    for c in s.chars() {
        if boundary(c) {
            in_word = false;
        } else if !in_word {
            count += 1;
            in_word = true;
        }
    }
    count <= 5
}
fn allowed(s: &str) -> bool {
    for row in CONTEXT.lines() {
        let keyword = row.trim_end_matches('\r').split('\t').next().unwrap_or("");
        if keyword.is_empty() {
            continue;
        }
        for (pos, _) in s.match_indices(keyword) {
            let before = &s[..pos];
            let after = &s[pos + keyword.len()..];
            if before.is_empty() && after.chars().next().is_some_and(boundary) {
                let after = after.trim_start_matches(boundary);
                if window(after) {
                    return true;
                }
            }
            if !before.is_empty() && before.chars().last().is_some_and(boundary) {
                let before = before.trim_end_matches(boundary);
                if !window(before) {
                    continue;
                }
                if after.is_empty() {
                    return true;
                }
                if after.chars().next().is_some_and(boundary) && window(after.trim_start_matches(boundary)) {
                    return true;
                }
            }
        }
    }
    false
}
// For a given span every address reading has the same lattice transition and
// rank. Keep the cheapest, breaking ties by the raw output's lexical order
// (the old BTreeMap order). Work backwards: prepending a fixed fragment to
// competing suffixes preserves their order, even when one is a prefix.
struct Step<'a> {
    next: usize,
    cost: Cost,
    space: bool,
    fragment: Cow<'a, str>,
}

fn fragments<'a>(step: &'a Step<'a>, suffixes: &'a [Option<Step<'a>>]) -> impl Iterator<Item = &'a str> {
    std::iter::successors(Some(step), |s| suffixes[s.next].as_ref())
        .flat_map(|s| [if s.space { " " } else { "" }, s.fragment.as_ref()])
}

pub fn classify<'s>(s: &'s str, end: usize, out: &mut Vec<Candidate>) {
    if !allowed(s) {
        return;
    }
    let build = super::lazy::building();
    let mut suffixes: Vec<Option<Step<'_>>> = (0..=s.len()).map(|_| None).collect();
    let last_digit = s.rfind(|c| super::numbers::digit(c).is_some());
    let mut other_end = None;
    for (i, c) in s.char_indices().rev() {
        let next = i + c.len_utf8();
        let mut best = None;
        let add = |best: &mut Option<Step<'s>>, j: usize, fragment, weight: Cost, space| {
            let cost = if j == s.len() {
                weight
            } else if let Some(tail) = &suffixes[j] {
                weight + tail.cost
            } else {
                return;
            };
            let step = Step { next: j, cost, space, fragment };
            if best.as_ref().is_none_or(|old| {
                cost < old.cost
                    || (build
                        && cost == old.cost
                        && fragments(&step, &suffixes)
                            .flat_map(str::bytes)
                            .cmp(fragments(old, &suffixes).flat_map(str::bytes))
                            .is_lt())
            }) {
                *best = Some(step);
            }
        };
        // An other-word run either stops after c or extends the best such run
        // starting at next. Extending any run prepends the same c for no extra cost.
        let digit_start = super::numbers::digit(c).is_some();
        let letter = map_char(LETTERS, c);
        if !is_nemo_space(c) && !digit_start && !matches!(c, '-' | '/' | ',') && letter.is_none() {
            add(&mut best, next, s[i..next].into(), cost(0.1), true);
            if let Some(j) = other_end {
                add(&mut best, j, s[i..j].into(), cost(0.1), true);
            }
            other_end = best.as_ref().map(|step| step.next);
        } else {
            other_end = None;
        }
        if c == ' ' {
            add(&mut best, next, " ".into(), 0, false);
        }
        if let Some(rest) = s[i..].trim_start_matches(is_nemo_space).strip_prefix(',') {
            add(&mut best, s.len() - rest.len(), ",".into(), 0, false);
        }
        if matches!(c, '-' | '/') {
            if let Some(v) = map_char(SYMBOLS, c) {
                add(&mut best, next, v.into(), 0, true);
            }
        }
        if let Some(v) = letter {
            add(&mut best, next, v.into(), 0, true);
        }
        let mut all_upper = c.is_ascii_uppercase();
        let mut all_digits = digit_start;
        let mut mixed = last_digit.is_some_and(|last| last >= i);
        let mut has_digit = false;
        for (offset, ch) in s[i..].char_indices() {
            let is_digit = super::numbers::digit(ch).is_some();
            all_upper &= ch.is_ascii_uppercase();
            all_digits &= is_digit;
            mixed &= is_digit || serial::alpha(ch) || matches!(ch, '-' | '/');
            if !all_upper && !mixed && !digit_start {
                break;
            }
            let j = i + offset + ch.len_utf8();
            let part = &s[i..j];
            if all_upper && offset > 0 {
                add(&mut best, j, part.into(), 0, true);
            }
            if all_digits {
                for (v, w) in serial::code_number(part) {
                    add(&mut best, j, v.into(), w + cost(0.5), true);
                }
            }
            has_digit |= is_digit;
            if mixed && has_digit {
                for (v, w) in serial::mixed_readings(part) {
                    add(&mut best, j, v.into(), w, true);
                }
            }
            if digit_start && !all_digits && numeric::lexical_ending(part) {
                let mut ordinals = Vec::new();
                super::lazy::with_build(true, || numeric::classify(part, end, &mut ordinals));
                for ordinal in ordinals {
                    if let Some(v) =
                        ordinal.tag.strip_prefix("ordinal { integer: \"").and_then(|v| v.strip_suffix("\" }"))
                    {
                        let spoken = if build { Cow::Owned(v.to_owned()) } else { Cow::Borrowed("") };
                        add(&mut best, j, spoken, ordinal.cost - cost(1.1) + cost(-0.0001), true);
                    }
                }
            }
        }
        suffixes[i] = best;
    }
    if let Some(first) = &suffixes[0] {
        out.push(Candidate {
            end,
            cost: cost(1.1) + first.cost,
            rank: 6,
            tag: super::lazy::tag(|| {
                let mut tag = String::from("measure { units: \"address\" cardinal { integer: \"");
                let mut leading = true;
                for part in fragments(first, &suffixes) {
                    let part = if leading { part.trim_start_matches(' ') } else { part };
                    leading &= part.is_empty();
                    tag.push_str(part);
                }
                tag.push_str("\" } preserve_order: true }");
                tag
            }),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_keywords_in_prose() {
        // Check the bound on a small span first: a regression should fail
        // here rather than exhaust memory on the full sentence.
        let short = "અમારું ગામ";
        let mut readings = Vec::new();
        classify(short, short.chars().count(), &mut readings);
        assert_eq!(readings.len(), 1, "only the winning address reading belongs in the lattice");

        let prose = "અમારા ગામ નજીક આવેલા સુંદર સરોવરમાં કમળ ખીલે છે";
        assert_eq!(crate::normalize(prose, "gu"), prose);
        // Copied uppercase groups and spelled letters tie; the lexically
        // first reading splits ABCD, and the number must still be spoken.
        assert_eq!(crate::normalize("ઘર ABCD ૭", "gu"), "ઘર AB CD સાત");
    }
}

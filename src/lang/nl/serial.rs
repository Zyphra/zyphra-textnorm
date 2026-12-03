//! Serial number, version and exponent paths.
use super::{cardinal, numeric::Reading};

/// Two short numeric serial segments have four raw/digit path costs.
pub(super) fn simple_weights(s: &str) -> Option<[f64; 4]> {
    let (a, b) = s.split_once(['-', '/', ':', '_'])?;
    fn raw_weight(s: &str) -> Option<f64> {
        if s.is_empty() || s.len() > 3 || (s.len() > 1 && s.starts_with('0')) || !s.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        let n = s.parse::<u16>().ok()?;
        Some(if (101..=109).contains(&n) { 0.01 } else { 0.0 })
    }
    let a = raw_weight(a)?;
    let b = raw_weight(b)?;
    Some([a + b, a + 0.1, 0.1 + b, 0.2])
}
fn number(s: &str) -> Vec<Reading> {
    let mut out = cardinal::paths(s);
    if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) {
        out.push((s.chars().map(|c| cardinal::digit(c).unwrap()).collect::<Vec<_>>().join(" "), 0.1));
    }
    out
}
fn version(s: &str, words: &mut String) -> Option<f64> {
    let mut weight = 0.0;
    for (i, part) in s.split('.').enumerate() {
        let (word, extra) = super::numeric::cheapest(number(part))?;
        if i != 0 {
            words.push_str(" punt ");
        }
        words.push_str(&word);
        weight += extra;
    }
    Some(weight)
}
fn segment(s: &str, words: &mut String) -> Option<f64> {
    let mut runs = 0;
    let mut weight = 0.0;
    let mut start = 0;
    let mut last = None;
    for (i, c) in s.char_indices() {
        let alpha = c.is_ascii_alphabetic();
        if !alpha && !c.is_ascii_digit() && c != '.' {
            return None;
        }
        if let Some(prev) = last {
            if alpha != prev {
                // A segment accepts at most three alternating letter/number runs.
                if runs == 2 {
                    return None;
                }
                if prev {
                    words.push_str(&s[start..i]);
                } else {
                    weight += version(&s[start..i], words)?;
                }
                words.push(' ');
                runs += 1;
                start = i;
            }
        }
        last = Some(alpha);
    }
    if last? {
        words.push_str(&s[start..]);
    } else {
        weight += version(&s[start..], words)?;
    }
    Some(weight)
}
pub(super) fn parse(s: &str) -> Vec<Reading> {
    let mut out = Vec::new();
    if s.chars().any(|c| c.is_ascii_digit()) {
        let mut words = String::new();
        let mut weight = 0.0;
        if s.split(['-', '/', ':', '_']).all(|part| {
            if !words.is_empty() {
                words.push(' ');
            }
            if let Some(extra) = segment(part, &mut words) {
                weight += extra;
                true
            } else {
                false
            }
        }) {
            out.push((words, weight));
        }
    }
    let mut chars = s.chars();
    if let Some(c) = chars.next().filter(|c| c.is_ascii_alphabetic()) {
        let rest = chars.as_str();
        if rest == "^2" || rest == "²" {
            out.push((format!("{c} kwadraat"), 0.0));
        }
        if rest == "^3" || rest == "³" {
            out.push((format!("{c} tot de derde macht"), 0.0));
        }
        if let Some(n) = rest.strip_prefix('^') {
            for (v, w) in number(n) {
                out.push((format!("{c} tot de macht {v}"), w));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ambiguous_years_inside_versions_and_lists() {
        assert_eq!(parse("v1100.1100.1100"), [("v elfhonderd punt elfhonderd punt elfhonderd".into(), 0.0)]);
        assert_eq!(
            super::super::numeric::cardinal("1100,1100,1100"),
            [("elfhonderd, elfhonderd, elfhonderd".into(), 0.95)]
        );
    }
}

//! Non-functional source branches whose alternatives have the same input span.
use super::graph_utils::{Gender, digit};
use super::numbers::{cardinal, decimal};

pub fn decimal_paths(s: &str) -> Vec<(String, f64)> {
    let mut out = Vec::new();
    if let Some((v, w)) = decimal(s) {
        let unsigned = s.strip_prefix('-').or_else(|| s.strip_prefix('−')).unwrap_or(s);
        if let Some(i) = unsigned.rfind(|c| c == ',' || c == '.') {
            let frac = &unsigned[i + 1..];
            if frac.len() >= 2 && frac.bytes().all(|b| b.is_ascii_digit()) {
                let digits = if frac.len() == 2 && frac.as_bytes()[0] >= b'2' {
                    cardinal(frac).unwrap_or_default()
                } else {
                    frac.bytes().map(|b| digit((b - b'0') as usize, Gender::Default)).collect::<Vec<_>>().join(" ")
                };
                // Remove the fractional part at the word boundary after "celá/celé/celých".
                for marker in [" celá ", " celé ", " celých "] {
                    if let Some((whole, _)) = v.split_once(marker) {
                        let candidate = format!("{whole}{marker}{digits}");
                        if candidate != v {
                            out.push((candidate, w))
                        }
                        break;
                    }
                }
            }
        }
    }
    out
}
pub fn leading_zero_path(s: &str) -> Option<String> {
    let (sign, s) =
        if let Some(x) = s.strip_prefix('-').or_else(|| s.strip_prefix('−')) { ("mínus ", x) } else { ("", s) };
    if !s.starts_with('0') || s.len() < 3 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let zeros = s.bytes().take_while(|b| *b == b'0').count();
    if s.len() - zeros < 2 {
        return None;
    }
    let v = s.bytes().map(|b| digit((b - b'0') as usize, Gender::Default)).collect::<Vec<_>>().join(" ");
    if cardinal(s).as_deref() == Some(v.as_str()) {
        return None;
    }
    Some(format!("{sign}{v}"))
}

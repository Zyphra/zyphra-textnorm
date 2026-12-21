//! 'bg' rules: the port of the workbench's `langrules/bg.py` (ids `bg.*`).
//!
//! Bulgarian has no case, but the grammar reads every number in its neuter/feminine counting form (едно, две) whatever
//! noun follows, leaves the definite ordinal endings (2-рата), the scale abbreviations (хил., млн., млрд.) and several
//! units (ч., мин., кв. м) unread, and takes г after a number for a year. These rules start from the grammar's own
//! reading of the number and change only the word that depends on the noun.

use fancy_regex::Captures;

#[allow(unused_imports)]
use super::super::{Ctx, g, py_int, re_escape, rx, search};
use super::da::pad_cents;
#[allow(unused_imports)]
use super::{LangRule, digit_words, words};
use crate::text::{py_capitalize, py_strip};

pub(super) const RULES: &[LangRule] = &[
    ("bg.abbrev", bg_abbrev),
    ("bg.roman", bg_roman),
    ("bg.model-code", bg_model_code),
    ("bg.decade", bg_decade),
    ("bg.date-range", bg_date_range),
    ("bg.ordinal-def", bg_ordinal_def),
    ("bg.money-range", bg_money_range),
    ("bg.money-decimal", bg_money_decimal),
    ("bg.range", bg_range),
    ("bg.scale", bg_scale),
    ("bg.big-words", bg_big_words),
    ("bg.money-groups", bg_money_groups),
    ("bg.big-groups", bg_big_groups),
    ("bg.money-code", bg_money_code),
    ("bg.per-unit", bg_per_unit),
    ("bg.units", bg_units),
    ("bg.half", bg_half),
    ("bg.gender", bg_gender),
];

const NUM: &str = r"\d{1,3}(?:[ \x{A0}]\d{3}){1,4}|\d{1,15}";
const LB: &str = r"(?<![\w\-–—.,/:+])";
const RB: &str = r"(?![\d]|[.,:/\-]\d|[^\W\d_])";
const SP: &str = r"[ \x{A0}]";
const SKIP: &str = "\u{e000}[^\u{e001}]*\u{e001}|";

fn skipped(m: &Captures<'_, str>) -> bool {
    m[0].starts_with('\u{e000}')
}

fn start(m: &Captures<'_, str>) -> usize {
    m.get(0).unwrap().start()
}

fn end(m: &Captures<'_, str>) -> usize {
    m.get(0).unwrap().end()
}

/// `re.match(pat, s)`: the captures of a pattern anchored with `^`.
fn caps<'t>(pat: &str, s: &'t str) -> Option<Captures<'t, str>> {
    rx(pat).captures(s).ok().flatten()
}

fn to_int(s: &str) -> u64 {
    py_int(s) as u64
}

/// The counting form of the last word for each gender (the grammar writes the neuter/feminine one).
fn gender_form(gender: &str, w: &str) -> Option<&'static str> {
    match (gender, w) {
        ("m", "едно") => Some("един"),
        ("m", "две") => Some("два"),
        ("f", "едно") => Some("една"),
        ("mp", "две") => Some("двама"),
        ("mp", "три") => Some("трима"),
        ("mp", "четири") => Some("четирима"),
        ("mp", "пет") => Some("петима"),
        ("mp", "шест") => Some("шестима"),
        _ => None,
    }
}

/// The cardinal n with the counting form of its last word for `gender` (m, f, n, mp: masculine persons).
fn card(n: u64, gender: &str) -> String {
    let w = words(&n.to_string(), "bg");
    let mut parts: Vec<&str> = w.split(' ').collect();
    let last = parts.len() - 1;
    if let Some(f) = gender_form(gender, parts[last]) {
        parts[last] = f;
    }
    parts.join(" ")
}

/// (the words before the last one, the stem of the last word, the last word): 21 → ("двадесет и", "първ", "първи"),
/// 100 → ("", "стотн", "стотен").
fn ordinal_stem(n: u64) -> (String, String, String) {
    let w = words(&format!("{n}-ти"), "bg");
    let (head, last) = match w.rsplit_once(' ') {
        Some((h, l)) => (h.to_string(), l.to_string()),
        None => (String::new(), w.clone()),
    };
    let cut = |k: usize| -> String {
        let chars: Vec<char> = last.chars().collect();
        chars[..chars.len() - k].iter().collect()
    };
    if last.ends_with("ен") {
        let stem = format!("{}н", cut(2));
        return (head, stem, last);
    }
    let stem = cut(1);
    (head, stem, last)
}

const ORD_END: [&str; 5] = ["ият", "ия", "ата", "ото", "ите"];

/// The ordinal n with `ending` on its stem: и (the masculine: първи, стотен), ият, ия, ата, ото, ите.
fn ordinal(n: u64, ending: &str) -> String {
    let (head, stem, last) = ordinal_stem(n);
    let word = if ending == "и" { last } else { format!("{stem}{ending}") };
    if head.is_empty() { word } else { format!("{head} {word}") }
}

/// Roman ordinals before Bulgarian world wars and coordinated centuries
/// (`I и II световна война`, `II световна война`, `XIX и XX век`).
fn bg_roman(t: String, c: &mut Ctx) -> String {
    let rom = r"(?:X{0,2}(?:IX|IV|VI{0,3}|I{1,3})|X{1,2})";
    let chain_rx = format!(r"({rom}(?:(?:\s*(?:и|или|до)\s*|\s*,\s*|\s*[–-]\s*){rom})*)");
    let pat = format!(
        r"{SKIP}(?<![\w\-.]){chain_rx}{SP}+([Сс]ветовна{SP}+война|[Сс]ветовни{SP}+войни|век(?:а|ове)?|в\.)(?![\w])"
    );
    c.sub(&rx(&pat), &t, |m| {
        if skipped(m) {
            return None;
        }
        let (chain, noun) = (g(m, 1), g(m, 2));
        let roms = rx(r"[IVX]+");
        let count = roms.find_iter(chain).count();
        let nl = noun.to_lowercase();
        let is_war = nl.starts_with("световн");
        if !is_war && count < 2 {
            return None;
        }
        let ending = if is_war { "а" } else { "и" };
        let mut ok = true;
        let spoken = super::super::sub_plain(&roms, chain, |r| {
            let n = super::ko::roman_value(g(r, 0));
            if !(1..=39).contains(&n) {
                ok = false;
                return None;
            }
            Some(ordinal(n as u64, ending))
        });
        if !ok {
            return None;
        }
        let noun_out = if nl == "в." {
            let rest = &t[end(m)..];
            let dot = if py_strip(rest).is_empty() || search(r"^[ \t]*\n|^\s+[А-ЯA-Z]", rest) { "." } else { "" };
            format!("век{dot}")
        } else {
            noun.to_string()
        };
        Some(format!("{spoken} {noun_out}"))
    })
}

/// Common Bulgarian function words that may appear capitalized at sentence start before a real negative number
/// (e.g. `От -5 до +5`, `При -10 градуса`), so they must not be mistaken for a model prefix like `Il -76` or `Су -27`.
const BG_CODE_STOP: &[&str] = &[
    "а", "аз", "ако", "без", "бе", "в", "вие", "във", "го", "ги", "да", "до", "е", "за", "и", "из", "или", "им",
    "към", "ли", "му", "на", "над", "не", "ние", "но", "още", "плюс", "по", "под", "при", "с", "са", "само", "си",
    "със", "те", "ти", "то", "той", "тя", "че",
];

/// Spaced hyphenated model/equipment codes (`Il -76`, `MiG -29`, `Су -27`): strip the stray hyphen so the grammar
/// does not read `-76` as a negative number (`минус седемдесет и шест`).
fn bg_model_code(t: String, c: &mut Ctx) -> String {
    let pat = format!(
        r"{SKIP}(?<![\w\-])([A-Z][A-Za-z]{{0,4}}|[А-Я][А-Яа-я]{{0,3}}){SP}+-(\d{{1,5}}){RB}(?!{SP}?(?:°|%|‰|градус|лв\.?|€|\$|EUR|USD|BGN))"
    );
    c.sub(&rx(&pat), &t, |m| {
        if skipped(m) {
            return None;
        }
        let prefix = g(m, 1);
        if BG_CODE_STOP.contains(&prefix.to_lowercase().as_str()) {
            return None;
        }
        Some(format!("{prefix} {}", g(m, 2)))
    })
}

fn bg_decade(t: String, c: &mut Ctx) -> String {
    let pat = format!(r"{SKIP}{LB}(\d{{0,2}}[1-9]0){SP}*-{SP}*те{SP}+(години|год\.|г\.)(?![\w])");
    let t = c.sub(&rx(&pat), &t, |m| {
        if skipped(m) {
            return None;
        }
        let rest = &t[end(m)..];
        let dot = if g(m, 2).ends_with('.') && (py_strip(rest).is_empty() || search(r"^[ \t]*\n|^\s+[А-ЯA-Z]", rest))
        {
            "."
        } else {
            ""
        };
        Some(format!("{}-те{dot}", g(m, 1)))
    });
    // Spaced decade without trailing `години`, e.g. `1970 - те` or `през 70 - те`.
    let pat4 = format!(r"{SKIP}{LB}((?:19|20)[1-9]0)(?:{SP}+-{SP}*|-{SP}+)те(?![\w\-])");
    let t = c.sub(&rx(&pat4), &t, |m| (!skipped(m)).then(|| format!("{}-те", g(m, 1))));
    let pat2 = format!(r"{SKIP}{LB}([1-9]0)(?:{SP}+-{SP}*|-{SP}+)те(?![\w\-])");
    c.sub(&rx(&pat2), &t, |m| {
        if skipped(m) {
            return None;
        }
        if !search(r"(?i)(?:^|[^\w])(?:от|през|след|до|в|във|около|на)[ \x{A0}]+$", &t[..start(m)]) {
            return None;
        }
        if search(&format!(r"^{SP}+(?:са|бяха|имат|ще|не|се|си)(?![\w])"), &t[end(m)..]) {
            return None;
        }
        Some(format!("{}-те", g(m, 1)))
    })
}

const MONTHS: [&str; 12] = [
    "януари",
    "февруари",
    "март",
    "април",
    "май",
    "юни",
    "юли",
    "август",
    "септември",
    "октомври",
    "ноември",
    "декември",
];

fn bg_date_range(t: String, c: &mut Ctx) -> String {
    let pat = format!(
        r"{SKIP}(?:(?<![\w\-])([Оо]т|[Мм]ежду){SP}+)?{LB}(\d{{1,2}})({SP}*[-–—]{SP}*|{SP}+(?:до|и){SP}+)(\d{{1,2}}){SP}+({})(?![\w])",
        MONTHS.join("|")
    );
    c.sub(&rx(&pat), &t, |m| {
        if skipped(m) {
            return None;
        }
        let (mut prep, a, sep, b, month) =
            (g(m, 1).to_string(), py_int(g(m, 2)) as u64, g(m, 3), py_int(g(m, 4)) as u64, g(m, 5));
        if !((1..=31).contains(&a) && (1..=31).contains(&b)) {
            return None;
        }
        let mut s = py_strip(sep).to_lowercase();
        let p = prep.to_lowercase();
        if s == "и" && p != "между" || s == "до" && !(p == "от" || p.is_empty()) {
            return None;
        }
        if s == "-" || s == "–" || s == "—" {
            s = "до".to_string();
            if !(p.is_empty() || p == "от") {
                return None;
            }
            if prep.is_empty() {
                prep = "от".to_string();
            }
        }
        Some(format!("{prep} {} {s} {} {month}", ordinal(a, "и"), ordinal(b, "и")))
    })
}

fn bg_ordinal_def(t: String, c: &mut Ctx) -> String {
    let pat = format!(r"{SKIP}{LB}(\d{{1,9}}){SP}*-{SP}*([а-я]{{1,6}})(?![\w\-])");
    c.sub(&rx(&pat), &t, |m| {
        if skipped(m) {
            return None;
        }
        let (n, suffix) = (py_int(g(m, 1)) as u64, g(m, 2));
        let tight = format!("{}-{suffix}", g(m, 1));
        if !search(r"\d", &words(&tight, "bg")) {
            return None; // the grammar reads it
        }
        for e in ORD_END {
            if let Some(pre) = suffix.strip_suffix(e) {
                let stem = ordinal_stem(n).1;
                if !pre.is_empty() && !stem.ends_with(pre) {
                    return None;
                }
                return Some(ordinal(n, e));
            }
        }
        None
    })
}

fn scale(tok: &str) -> (&'static str, &'static str, &'static str) {
    match tok {
        "хил." | "хил" => ("f", "хиляда", "хиляди"),
        "млн." | "млн" => ("m", "милион", "милиона"),
        "млрд." | "млрд" => ("m", "милиард", "милиарда"),
        _ => ("m", "трилион", "трилиона"),
    }
}

fn currency(tok: &str) -> &'static str {
    match tok {
        "лв." | "лв" => "лева",
        "€" | "евро" | "EUR" => "евро",
        _ => "долара",
    }
}

const DENOM: [&str; 3] = ["десет", "стотн", "хилядн"];

/// i,frac: два цяло и пет десети (the whole part agrees with the noun after the number).
fn decimal(i: u64, frac: &str, gender: &str) -> String {
    let f = py_int(frac) as u64;
    let num = card(f, "f");
    let den = format!("{}{}", DENOM[frac.chars().count() - 1], if f % 10 == 1 && f % 100 != 11 { "а" } else { "и" });
    format!("{} цяло и {num} {den}", card(i, gender))
}

fn drop_dot(tok: &str, rest: &str) -> &'static str {
    if tok.ends_with('.') && (py_strip(rest).is_empty() || search(r"^[ \t]*\n|^\s+[А-ЯA-Z]", rest)) {
        "."
    } else {
        ""
    }
}

fn bg_scale(t: String, c: &mut Ctx) -> String {
    let pat = format!(
        r"{SKIP}{LB}({NUM})(?:,(\d{{1,3}}))?{RB}{SP}?(хил\.?|млн\.?|млрд\.?|трлн\.?)(?![\w])(?:{SP}?(лв\.?|€|евро|EUR|\$|USD)(?![\w]))?"
    );
    c.sub(&rx(&pat), &t, |m| {
        if skipped(m) {
            return None;
        }
        let (whole, frac, sc, cur) = (g(m, 1), g(m, 2), g(m, 3), g(m, 4));
        let (gnd, one, many) = scale(sc);
        let n = to_int(whole);
        let mut out = if !frac.is_empty() {
            format!("{} {many}", decimal(n, frac, gnd))
        } else if n == 1 {
            if gnd == "f" { one.to_string() } else { format!("{} {one}", card(1, gnd)) }
        } else {
            format!("{} {many}", card(n, gnd))
        };
        if !cur.is_empty() {
            out += &format!(" {}", currency(cur));
        }
        let tok = if cur.is_empty() { sc } else { cur };
        Some(format!("{out}{}", drop_dot(tok, &t[end(m)..])))
    })
}

const GROUPED: &str = r"[1-9]\d{0,2}(?:[ \x{A0}]\d{3}){1,3}";
const EURO_AFTER: &str = r"(?:€|EUR|MXN|PHP|₱)(?![\w])";

fn ungroup(s: &str) -> String {
    s.chars().filter(|&ch| !matches!(ch, ' ' | '\u{a0}')).collect()
}

fn bg_money_groups(t: String, c: &mut Ctx) -> String {
    let pat = format!(
        r"{SKIP}{LB}(?<!\d{SP})(?<!~)(-?)(?:({GROUPED}|\d{{1,12}})({SP}?[-–—]{SP}?))?({GROUPED}|\d{{1,12}})(?=(?:,\d{{1,2}})?{SP}?{EURO_AFTER})"
    );
    let t = c.sub(&rx(&pat), &t, |m| {
        if skipped(m) {
            return None;
        }
        let out = format!("{}{}{}{}", g(m, 1), ungroup(g(m, 2)), g(m, 3), ungroup(g(m, 4)));
        if out == m[0] { None } else { Some(out) }
    });
    let pat = format!(r"{SKIP}(?<![\w])(€|EUR)({SP}?)({GROUPED})(?=(?:,\d{{2}})?{RB})");
    c.sub(&rx(&pat), &t, |m| {
        if skipped(m) {
            return None;
        }
        Some(format!("{}{}{}", g(m, 1), g(m, 2), ungroup(g(m, 3))))
    })
}

/// A number from a billion up to 15 digits in words: the trillions and billions written here, the rest read by the
/// grammar, with its “и” before a last part below a million (един милиард и сто).
fn bg_big(n: u64) -> Option<String> {
    let mut parts = Vec::new();
    let mut rest = n;
    for (size, one, many) in [(1_000_000_000_000u64, "трилион", "трилиона"), (1_000_000_000, "милиард", "милиарда")]
    {
        let k = rest / size;
        rest %= size;
        if k == 1 {
            parts.push(format!("един {one}"));
        } else if k > 0 {
            parts.push(format!("{} {many}", card(k, "m")));
        }
    }
    if rest == 0 {
        return Some(parts.join(" "));
    }
    let low = words(&rest.to_string(), "bg");
    if search(r"\d", &low) {
        return None;
    }
    let conn = if rest < 1_000_000 && words(&(1_000_000 + rest).to_string(), "bg").starts_with("един милион и ")
    {
        " и "
    } else {
        " "
    };
    Some(format!("{}{conn}{low}", parts.join(" ")))
}

const BIG_CUR: &str = r"лв\.?|€|EUR|\$|USD|BGN";

fn bg_big_words(t: String, c: &mut Ctx) -> String {
    let pat = format!(
        r"{SKIP}{LB}(?<!\d{SP})(?:([1-9]\d{{0,2}}(?:{SP}\d{{3}}){{3,4}})|([1-9]\d{{9,14}})){RB}(?!{SP}\d)(?:({SP}?)({BIG_CUR})(?![\w]))?"
    );
    c.sub(&rx(&pat), &t, |m| {
        if skipped(m) {
            return None;
        }
        let num = if g(m, 1).is_empty() { g(m, 2) } else { g(m, 1) };
        let n = to_int(num);
        let cur = g(m, 4);
        if !g(m, 2).is_empty() && n >= 1_000_000_000_000 && cur.is_empty() {
            return None;
        }
        if n < 1_000_000_000_000 && !search(r"\d", &words(&n.to_string(), "bg")) {
            return None;
        }
        let mut out = bg_big(n)?;
        if !cur.is_empty() {
            let base = words("5000000", "bg");
            let w = words(&format!("5000000 {cur}"), "bg");
            if !w.starts_with(&format!("{base} ")) || search(r"\d", &w) {
                return None;
            }
            out = format!("{out} {}{}", &w[base.len() + 1..], drop_dot(cur, &t[end(m)..]));
        }
        Some(out)
    })
}

fn bg_code(code: &str) -> (&'static str, &'static str, &'static str) {
    match code {
        "RON" => ("f", "румънска лея", "румънски леи"),
        "RSD" => ("m", "сръбски динар", "сръбски динара"),
        _ => ("m", "македонски денар", "македонски денара"),
    }
}

fn bg_money_code(t: String, c: &mut Ctx) -> String {
    let say = |code: &str, num: &str| -> String {
        let (gnd, one, many) = bg_code(code);
        let n = to_int(num);
        format!("{} {}", card(n, gnd), if n == 1 { one } else { many })
    };
    let p = format!(r"{SKIP}{LB}({NUM}){RB}{SP}?(RON|RSD|MKD)(?![\w])");
    let t = c.sub(&rx(&p), &t, |m| (!skipped(m)).then(|| say(g(m, 2), g(m, 1))));
    let p = format!(r"{SKIP}(?<![\w])(RON|RSD|MKD){SP}?({NUM}){RB}");
    c.sub(&rx(&p), &t, |m| (!skipped(m)).then(|| say(g(m, 1), g(m, 2))))
}

const BG_PER: &[(&str, &str)] = &[
    ("месец", "на месец"),
    ("мес.", "на месец"),
    ("мес", "на месец"),
    ("ден", "на ден"),
    ("денонощие", "на денонощие"),
    ("седмица", "на седмица"),
    ("година", "на година"),
    ("год.", "на година"),
    ("нощувка", "на нощувка"),
    ("нощ", "на нощ"),
    ("човек", "на човек"),
    ("бр.", "на брой"),
    ("брой", "на брой"),
    ("кв. м", "на квадратен метър"),
    ("кв.м", "на квадратен метър"),
    ("м²", "на квадратен метър"),
    ("м2", "на квадратен метър"),
    ("л", "на литър"),
    ("км", "на километър"),
    ("м", "на метър"),
    ("час", "на час"),
];

fn bg_per_unit(t: String, c: &mut Ctx) -> String {
    let mut sorted: Vec<&(&str, &str)> = BG_PER.iter().collect();
    sorted.sort_by_key(|x| std::cmp::Reverse(x.0.chars().count()));
    let alt: Vec<String> = sorted.iter().map(|x| re_escape(x.0)).collect();
    let pat = format!(r"{SKIP}(\d{SP}?)(лв\.|лв|€|\$|EUR|USD|BGN)/({})(?![\w²])", alt.join("|"));
    c.sub(&rx(&pat), &t, |m| {
        if skipped(m) {
            return None;
        }
        let unit = g(m, 3);
        let spoken = BG_PER.iter().rev().find(|x| x.0 == unit)?.1;
        Some(format!("{}{} {spoken}{}", g(m, 1), g(m, 2), drop_dot(unit, &t[end(m)..])))
    })
}

fn bg_big_groups(t: String, c: &mut Ctx) -> String {
    let pat = format!(r"{SKIP}{LB}(?<!\d{SP})([1-9]\d{{0,2}}(?:{SP}\d{{3}}){{3}}){RB}(?!{SP}\d)");
    c.sub(&rx(&pat), &t, |m| if skipped(m) { None } else { Some(ungroup(g(m, 1))) })
}

const BG_CUR: &str = r"лв\.?|€|EUR|\$|USD|BGN|£|GBP|CHF|TRY|₺|₽|RUB";
const BG_MINUS_CUR: &str = r"£|GBP|CHF|TRY|₺|₽|RUB";

fn bg_money_range(t: String, c: &mut Ctx) -> String {
    let t = c.sub(&rx(&format!(r"{SKIP}(?<=\d){SP}?~{SP}?(?=\d)")), &t, |m| (!skipped(m)).then(|| "–".to_string()));
    let p = format!(r"{SKIP}(?<![\w.,\-−])(?<!\d{SP})(€|\$|£){SP}?[-−](?=\d)");
    let t = c.sub(&rx(&p), &t, |m| (!skipped(m)).then(|| format!("-{}", g(m, 1))));
    let p = format!(r"{SKIP}{LB}({NUM})-({NUM}){RB}(?={SP}?(?:{BG_CUR})(?![\w]))");
    let t = c.sub(&rx(&p), &t, |m| (!skipped(m)).then(|| format!("{}–{}", g(m, 1), g(m, 2))));
    let p =
        format!(r"{SKIP}(?<![\w.,])(€|\$|£|EUR|USD){SP}?({NUM}){SP}?[-–]{SP}?({NUM}){RB}(?!{SP}?(?:{BG_CUR})(?![\w]))");
    let t = c.sub(&rx(&p), &t, |m| (!skipped(m)).then(|| format!("{}–{} {}", g(m, 2), g(m, 3), g(m, 1))));
    let p = format!(
        r"{SKIP}(?<![\w.,)\]\-−+*/=^])[-−](?=(?:{BG_MINUS_CUR}){SP}?\d|(?:{NUM})(?:,\d+)?{SP}?(?:{BG_MINUS_CUR})(?![\w]))"
    );
    let t = c.sub(&rx(&p), &t, |m| (!skipped(m)).then(|| "минус ".to_string()));
    let p = format!(r"{SKIP}(?<![\w.])(?<!\d{SP})(лв|BGN|лв\.){SP}?({NUM}(?:,\d{{1,2}})?){RB}");
    c.sub(&rx(&p), &t, |m| (!skipped(m)).then(|| format!("{} {}", g(m, 2), g(m, 1))))
}

const BG_CENTS: &str = r"лв\.?|€|EUR|\$|USD|BGN";

fn bg_money_decimal(t: String, c: &mut Ctx) -> String {
    let p = format!(r"{SKIP}{LB}(\d+,\d{{1,2}}){SP}?[-–]{SP}?(\d+(?:,\d{{1,2}})?)({SP}?)({BG_CENTS})(?![\w])");
    let t = c.sub(&rx(&p), &t, |m| {
        if skipped(m) {
            return None;
        }
        let (sp, cur) = (g(m, 3), g(m, 4));
        Some(format!("от {}{sp}{cur} до {}{sp}{cur}", pad_cents(g(m, 1)), pad_cents(g(m, 2))))
    });
    let p = format!(r"{SKIP}{LB}({NUM}),(\d)(?={SP}?(?:{BG_CENTS})(?![\w]))");
    let t = c.sub(&rx(&p), &t, |m| (!skipped(m)).then(|| format!("{},{}0", g(m, 1), g(m, 2))));
    let p = format!(r"{SKIP}(?<![\w])(€|\$|EUR|USD)({SP}?)(\d+),(\d){RB}");
    c.sub(&rx(&p), &t, |m| (!skipped(m)).then(|| format!("{}{}{},{}0", g(m, 1), g(m, 2), g(m, 3), g(m, 4))))
}

fn bg_range(t: String, c: &mut Ctx) -> String {
    // Equal hyphenated numbers (`6-6`, `0-0`, `3-3`): never an ordinal range (`шеста до шеста`), read as score (`шест на шест`).
    let eq_pat = format!(
        r"{SKIP}{LB}(0|[1-9]\d{{0,2}})[-–](0|[1-9]\d{{0,2}}){RB}(?!{SP}?(?:%|€|\$|лв\.?|EUR|USD|BGN|kg|mg|km|cm|mm|ml|кг|км|см|мм|мл|[gmlлм](?![\w])|{UNIT_RX}))"
    );
    let t = c.sub(&rx(&eq_pat), &t, |m| {
        if skipped(m) || g(m, 1) != g(m, 2) {
            return None;
        }
        let w = words(g(m, 1), "bg");
        Some(format!("{w} на {w}"))
    });
    let pat = format!(r"{SKIP}{LB}({NUM}){SP}?[–—]{SP}?({NUM}){RB}(?:({SP}?){UNIT_RX})?(?={SP}?\S)");
    c.sub(&rx(&pat), &t, |m| {
        if skipped(m) {
            return None;
        }
        let (a, b, sp, u, dot) = (g(m, 1), g(m, 2), g(m, 3), g(m, 4), g(m, 5));
        let (na, nb) = (to_int(a), to_int(b));
        if na >= nb || (1000..=2100).contains(&na) && (1000..=2100).contains(&nb) {
            return None; // a score (2–1) or a range of years
        }
        let rest = &t[end(m)..];
        if !search(RANGE_PREP_RX, &t[..start(m)].to_lowercase()) {
            return Some(format!("от {a} до {b}{sp}{u}{dot}"));
        }
        // after a preposition: N-M (в 2–3 пъти → в два-три пъти, за 5–10 мин. → за пет-десет минути)
        if !u.is_empty() {
            let key = u.replace('\u{a0}', " ");
            if key == "г" && !dot.is_empty() {
                return None;
            }
            let (gnd, _, many) = unit(&key)?;
            let tok = format!("{u}{dot}");
            return Some(format!("{}-{} {many}{}", card(na, gnd), card(nb, gnd), drop_dot(&tok, rest)));
        }
        let nm = caps(&format!(r"^{SP}+([а-я]{{3,}})(?![\w])"), rest)?;
        let noun_w = g(&nm, 1);
        if words(&format!("5 {noun_w}"), "bg") != format!("пет {noun_w}") {
            return None;
        }
        let gnd = match noun_gender(noun_w, nb) {
            "" => "n",
            "mp" => "m",
            x => x,
        };
        Some(format!("{}-{}", card(na, gnd), card(nb, gnd)))
    })
}

const RANGE_PREP_RX: &str =
    r#"(?<![^\s(«\"„“])(?:в|във|на|за|с|със|от|до|около|между|по|над|под|при|без|след|преди)[ \x{A0}]*$"#;

/// Units the grammar leaves unread: token → (gender, singular, counted form).
fn unit(tok: &str) -> Option<(&'static str, &'static str, &'static str)> {
    match tok {
        "ч." | "ч" => Some(("m", "час", "часа")),
        "мин." | "мин" => Some(("f", "минута", "минути")),
        "сек." | "сек" => Some(("f", "секунда", "секунди")),
        "кв. м" | "кв.м" => Some(("m", "квадратен метър", "квадратни метра")),
        "кв. км" | "кв.км" => Some(("m", "квадратен километър", "квадратни километра")),
        "куб. м" | "куб.м" => Some(("m", "кубичен метър", "кубични метра")),
        "г" => Some(("m", "грам", "грама")),
        "т" => Some(("m", "тон", "тона")),
        "ха" => Some(("m", "хектар", "хектара")),
        "дка" => Some(("m", "декар", "декара")),
        "mi" => Some(("f", "миля", "мили")),
        "yd" => Some(("m", "ярд", "ярда")),
        "ft" => Some(("m", "фут", "фута")),
        "lb" | "lbs" => Some(("m", "фунт", "фунта")),
        "oz" => Some(("f", "унция", "унции")),
        "gal" => Some(("m", "галон", "галона")),
        "mph" => Some(("f", "миля в час", "мили в час")),
        "nmi" => Some(("f", "морска миля", "морски мили")),
        _ => None,
    }
}

const UNIT_RX: &str = r"(кв\.[ \x{A0}]?км|кв\.[ \x{A0}]?м|куб\.[ \x{A0}]?м|мин\.?|сек\.?|ч\.?|г|дка|ха(?!-)|т(?!\.[^\W\d_])|nmi|mph|lbs|lb|mi|yd|ft|oz|gal)(?![\w])(\.?)";

fn abbrev_dot(tok: &str, rest: &str) -> &'static str {
    if tok.ends_with('.') && (py_strip(rest).is_empty() || search(r"^[ \t]*\n", rest)) { "." } else { "" }
}

fn bg_abbrev(t: String, c: &mut Ctx) -> String {
    const TABLE: &[(&str, &str)] = &[
        ("Д-р.", "Доктор"),
        ("Д-р", "Доктор"),
        ("Г-н.", "Господин"),
        ("Г-н", "Господин"),
        ("Г-жа.", "Госпожа"),
        ("Г-жа", "Госпожа"),
        ("Г-ца.", "Госпожица"),
        ("Г-ца", "Госпожица"),
        ("Проф.", "Професор"),
        ("Доц.", "Доцент"),
        ("Инж.", "Инженер"),
        ("Арх.", "Архитект"),
        ("Адв.", "Адвокат"),
        ("Ул.", "Улица"),
        ("Бул.", "Булевард"),
        ("Ет.", "Етаж"),
        ("Ап.", "Апартамент"),
        ("Тел.", "Телефон"),
        ("акад.", "академик"),
        ("м-р", "магистър"),
        ("пл.", "площад"),
        ("обл.", "област"),
        ("кв.", "квартал"),
        ("чл.-кор.", "член-кореспондент"),
    ];
    let pat = format!(
        r"{SKIP}(?<![\w\-.])(Чл\.-кор\.|чл\.-кор\.|Д-р\.?|Г-н\.?|Г-жа\.?|Г-ца\.?|Проф\.|Доц\.|Инж\.|Арх\.|Адв\.|Ул\.|Бул\.|Ет\.|Ап\.|Тел\.|[Аа]кад\.|[Мм]-р(?={SP}+[А-Я][а-я])|[Пп]л\.|[Оо]бл\.|[Кк]в\.(?!{SP}*(?:к?м|см|мм)(?![\w])))(?![\w])"
    );
    let s: &str = &t;
    c.sub(&rx(&pat), &t, |m| {
        if skipped(m) {
            return None;
        }
        let tok = g(m, 1);
        let exp = if let Some(&(_, v)) = TABLE.iter().find(|&&(k, _)| k == tok) {
            v.to_string()
        } else {
            let low = tok.to_lowercase();
            let &(_, base) = TABLE.iter().find(|&&(k, _)| k == low)?;
            if tok.chars().next().is_some_and(char::is_uppercase) {
                py_capitalize(base)
            } else {
                base.to_string()
            }
        };
        Some(format!("{exp}{}", abbrev_dot(tok, &s[end(m)..])))
    })
}

fn bg_units(t: String, c: &mut Ctx) -> String {
    let pat = format!(r"{SKIP}{LB}({NUM}){RB}{SP}?{UNIT_RX}");
    c.sub(&rx(&pat), &t, |m| {
        if skipped(m) {
            return None;
        }
        let (whole, u, dot) = (g(m, 1), g(m, 2), g(m, 3));
        let n = to_int(whole);
        let key = u.replace('\u{a0}', " ");
        if key == "г" && (!dot.is_empty() || (1000..=2100).contains(&n)) {
            return None;
        }
        let (gnd, one, many) = unit(&key)?;
        let tok = format!("{u}{dot}");
        Some(format!("{} {}{}", card(n, gnd), if n == 1 { one } else { many }, drop_dot(&tok, &t[end(m)..])))
    })
}

fn bg_half(t: String, c: &mut Ctx) -> String {
    let pat = format!(r"{SKIP}{LB}(?:(\d{{1,9}}){SP}+)?1/2(?![\d/])");
    let t = c.sub(&rx(&pat), &t, |m| {
        if skipped(m) {
            return None;
        }
        let whole = g(m, 1);
        let nm = caps(&format!(r"^{SP}+([а-я]{{3,}})(?![\w])"), &t[end(m)..])?;
        let noun_w = g(&nm, 1);
        if words(&format!("5 {noun_w}"), "bg") != format!("пет {noun_w}") {
            return None; // not a plain noun (1/2 кг: the unit pass below)
        }
        if !whole.is_empty() {
            let n = py_int(whole) as u64;
            let gnd = noun_gender(noun_w, n);
            let gnd = if gnd == "mp" {
                "m"
            } else if gnd.is_empty() {
                "n"
            } else {
                gnd
            };
            return Some(format!("{} и половина", card(n, gnd)));
        }
        Some("половин".to_string())
    });
    let pat = format!(r"{SKIP}{LB}1/2{SP}?((?:кг|г|гр\.?|л|мл|км|м|см|ч\.?|мин\.?)(?![\w]))");
    c.sub(&rx(&pat), &t, |m| {
        if skipped(m) {
            return None;
        }
        let tok = g(m, 1);
        if let Some((_, one, _)) = unit(tok) {
            return Some(format!("половин {one}{}", drop_dot(tok, &t[end(m)..])));
        }
        let gw = words(&format!("1 {tok}"), "bg");
        let um = caps(r"^(?:един|една|едно) (.+)$", &gw)?;
        if g(&um, 1) == tok {
            return None;
        }
        Some(format!("половин {}{}", g(&um, 1), drop_dot(tok, &t[end(m)..])))
    })
}

/// Masculine nouns in the counted form (два хляба, два часа) and the plurals that take два (два дни, два пъти).
const MASC_COUNT: &[&str] = &[
    "часа",
    "дни",
    "пъти",
    "месеца",
    "века",
    "етажа",
    "лева",
    "долара",
    "хляба",
    "стола",
    "града",
    "билета",
    "телефона",
    "компютъра",
    "автобуса",
    "влака",
    "самолета",
    "банана",
    "лимона",
    "домата",
    "зъба",
    "крака",
    "пръста",
    "плода",
    "начина",
    "въпроса",
    "отговора",
    "проблема",
    "случая",
    "урока",
    "филма",
    "сайта",
    "файла",
    "документа",
    "процента",
    "градуса",
    "килограма",
    "грама",
    "литра",
    "метра",
    "километра",
    "сантиметра",
    "милиметра",
    "броя",
    "пакета",
    "чифта",
    "сезона",
    "мача",
    "гола",
    "апартамента",
    "дома",
    "магазина",
    "ресторанта",
    "хотела",
    "парка",
    "моста",
    "острова",
    "езика",
    "учебника",
    "романа",
    "подаръка",
    "ключа",
    "вида",
    "варианта",
    "етапа",
    "кръга",
    "тома",
    "листа",
    "реда",
    "текста",
    "знака",
    "примера",
    "опита",
    "курса",
    "класа",
    "милиона",
    "милиарда",
    "сина",
    "внука",
];
/// Masculine persons (двама братя, трима студенти).
const MASC_PERSONS: &[&str] = &[
    "братя",
    "мъже",
    "синове",
    "сина",
    "студенти",
    "ученици",
    "учители",
    "лекари",
    "войници",
    "работници",
    "служители",
    "участници",
    "приятели",
    "гости",
    "туристи",
    "пътници",
    "играчи",
    "футболисти",
    "депутати",
    "журналисти",
    "полицаи",
    "пациенти",
    "клиенти",
    "кандидати",
    "министри",
    "съдии",
    "души",
    "човека",
    "внуци",
    "внука",
    "племенници",
    "адвокати",
    "инженери",
    "програмисти",
    "артисти",
    "певци",
    "пилоти",
    "шофьори",
    "бизнесмени",
    "мъжа",
    "членове",
    "кмета",
    "кметове",
    "братовчеди",
];
/// Masculine nouns in -а/-я/-о (баща, съдия, чичо) and neuter nouns in -и/-у (такси, меню).
const MASC_SG: &[&str] = &["баща", "съдия", "чичо", "дядо", "владика", "колега", "слуга"];
const NEUT_SG: &[&str] = &["такси", "меню", "бижу", "кафе", "евро"];
const LABEL_RX: &str = r"(?i)(?:^|[^\w])(?:глава|член|точка|алинея|раздел|част|том|номер|параграф|приложение|страница|таблица|фигура|вариант|етап|ниво|урок|задача|въпрос|стъпка|серия|сезон|епизод|версия|[а-я]{1,4}\.|№)[ \x{A0}]*$";

/// The gender a number takes from the noun after it: m, f, n or mp (masculine persons); "" when unsure.
fn noun_gender(noun_w: &str, n: u64) -> &'static str {
    let w = noun_w.to_lowercase();
    if MASC_PERSONS.contains(&w.as_str()) {
        return "mp";
    }
    if n == 1 {
        if MASC_SG.contains(&w.as_str()) {
            return "m";
        }
        if NEUT_SG.contains(&w.as_str()) || search(r"[оеиую]$", &w) {
            return "n";
        }
        if search(r"[ая]$", &w) {
            return "f";
        }
        return "m";
    }
    if MASC_COUNT.contains(&w.as_str()) {
        return "m";
    }
    ""
}

fn bg_gender(t: String, c: &mut Ctx) -> String {
    let pat = format!(r"{SKIP}{LB}({NUM}){RB}");
    c.sub(&rx(&pat), &t, |m| {
        if skipped(m) {
            return None;
        }
        let n = to_int(g(m, 1));
        if search(LABEL_RX, &t[..start(m)]) {
            return None;
        }
        let nm = caps(&format!(r"^{SP}+(?:до{SP}+\d+{SP}+)?([а-я]+)"), &t[end(m)..])?;
        let noun_w = g(&nm, 1);
        if noun_w.chars().count() < 2 || (11..=19).contains(&(n % 100)) || super::shared::is_op_word("bg", noun_w) {
            return None; // (1 плюс 77 е равно на 78: an equation, not a count)
        }
        if words(&format!("5 {noun_w}"), "bg") != format!("пет {noun_w}") && noun_w != "година" {
            return None; // a unit or abbreviation the grammar reads (1 лв., 1 кг); година is read as a year
        }
        let mut gnd = noun_gender(noun_w, n);
        let last = n % 10;
        if gnd.is_empty() && last == 1 && n != 1 && search(r"и$", noun_w) {
            gnd = "f"; // двадесет и една години
        }
        if gnd.is_empty()
            || gnd == "n"
            || gnd == "mp" && !(1..=6).contains(&last)
            || gnd != "mp" && last != 1 && last != 2
        {
            return None;
        }
        if gnd == "mp" && last == 1 {
            gnd = "m";
        }
        let out = card(n, gnd);
        if out == words(g(m, 1), "bg") { None } else { Some(out) }
    })
}

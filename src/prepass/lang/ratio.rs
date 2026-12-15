//! Colon pairs share clock and token boundaries, not the way the two numbers are read.

use super::super::{Ctx, chars_after, chars_before, g, matches_at_start, py_int, rx, search};
use super::{ar, cs, fi, hu, ka, ko, pl, ru, shared, sk, ta, tr, uk, words};

/// The joiner (including spacing) and local cues which can disambiguate a clock-shaped ratio like 16:10.
fn reading(lang: &str) -> Option<(&'static str, &'static str)> {
    Some(match lang {
        "en" => (" to ", "ratio|ratios|odds|scale|mix|split|aspect|margin|majority|lead|win|victory|vote"),
        "de" => (" zu ", "verhältnis|seitenverhältnis|maßstab|spielstand"),
        "es" => (" a ", "relación|proporción|relación de aspecto|escala|marcador"),
        "fr" => (" pour ", "rapport|proportion|format|échelle|score"),
        "it" => (" a ", "rapporto|proporzione|formato|scala|punteggio"),
        "pt" => (" para ", "relação|proporção|razão|escala|placar"),
        "ja" => ("対", "比率|縦横比|アスペクト比|画面比|スコア"),
        "zh" => ("比", "比例|比率|宽高比|寬高比|长宽比|比分"),
        "ko" => (" 대 ", "비율|화면비|종횡비|점수"),
        "nl" => (" op ", "verhouding|beeldverhouding|schaal|stand"),
        "pl" => (" do ", "stosunek|proporcje|format|skala|wynik"),
        "tr" => (" ", "oran|oranı|ölçek|skor"),
        "uk" => (" до ", "співвідношення|пропорція|масштаб|рахунок"),
        "cs" => (" ku ", "poměr|poměr stran|měřítko|skóre"),
        "da" => (" til ", "forhold|format|billedformat|målestok|stilling"),
        "fi" => (" suhde ", "suhde|kuvasuhde|mittakaava|tilanne"),
        "el" => (" προς ", "αναλογία|λόγος|κλίμακα|σκορ"),
        "nb" => (" til ", "forhold|sideforhold|format|målestokk|stilling"),
        "ro" => (" la ", "raport|proporție|format|scară|scor"),
        "sk" => (" ku ", "pomer|pomer strán|mierka|skóre"),
        "bg" => (" към ", "съотношение|пропорция|формат|мащаб|резултат"),
        "he" => (" ל", "יחס|היחס|ביחס|יחס גובה-רוחב|תוצאה"),
        "th" => ("ต่อ", "อัตราส่วน|สัดส่วน|คะแนน"),
        "tl" => (" laban sa ", "proporsyon|rasyo|iskor"),
        "ms" => (" nisbah ", "nisbah|skala|skor"),
        "ka" => (" შეფარდებული ", "შეფარდება|თანაფარდობა|მასშტაბი|ანგარიში"),
        "ta" => (" ", "விகிதம்|விகிதத்தில்|ஸ்கோர்"),
        "gu" => (" ગુણોત્તર ", "ગુણોત્તર|પ્રમાણ|સ્કોર"),
        "kn" => (" ಅನುಪಾತ ", "ಅನುಪಾತ|ಅನುಪಾತವು|ಸ್ಕೋರ್"),
        "ml" => (" ", "അനുപാതം|സ്കോർ"),
        "pa" => (" ਅਨੁਪਾਤ ", "ਅਨੁਪਾਤ|ਅਨੁਪਾਤ ਵਿੱਚ|ਸਕੋਰ"),
        "or" => (" ଅନୁପାତ ", "ଅନୁପାତ|ସ୍କୋର"),
        "ru" => (" к ", "отношение|соотношение|соотношение сторон|формат|масштаб|счёт|счет"),
        "sv" => (" till ", "förhållande|bildförhållande|format|skala|ställning"),
        "hu" => (" a ", "arány|képarány|méretarány|eredmény"),
        "ar" => (" إلى ", "نسبة|النسبة|بنسبة|والنسبة|نسبة العرض إلى الارتفاع|نسبة الأبعاد|النتيجة"),
        "vi" => (" trên ", "tỷ lệ|tỉ lệ|tỷ số|tỉ số"),
        "id" => (" banding ", "rasio|perbandingan|skala|skor"),
        "hi" => (" अनुपात ", "अनुपात|स्कोर"),
        "bn" => (" অনুপাত ", "অনুপাত|স্কোর"),
        "te" => (" నిష్పత్తి ", "నిష్పత్తి|స్కోరు"),
        "mr" => (" प्रमाण ", "गुणोत्तर|प्रमाण|स्कोअर"),
        "ur" => (" نسبت ", "تناسب|نسبت|اسکور"),
        _ => return None,
    })
}

/// Run before clocks unless a local rule must run first (proclitics, sports scores, English ranges).
pub(super) fn early(t: String, c: &mut Ctx) -> String {
    match c.lang() {
        "ar" | "en" | "ja" | "zh" | "ko" | "bn" | "gu" | "hi" | "mr" | "or" | "pa" | "ur" => t,
        _ => apply(t, c),
    }
}

pub(in crate::prepass) fn apply(t: String, c: &mut Ctx) -> String {
    pairs(t, c, "")
}

// A preceding reference is stronger evidence than the shape of a bare pair (Psalm 23:4, not a ratio).
const REFERENCE: &str = concat!(
    r"(?i)\b(?:verse|chapter|section|article|genesis|exodus|leviticus|numbers|deuteronomy|joshua|judges|ruth|",
    r"samuel|kings|chronicles|ezra|nehemiah|esther|job|psalms?|proverbs|ecclesiastes|isaiah|jeremiah|ezekiel|",
    r"daniel|matthew|mark|luke|john|acts|romans|corinthians|galatians|ephesians|philippians|colossians|",
    r"timothy|hebrews|james|peter|revelation|qur['’]?an|surah?|verset|versículo|psaume|salmo|johannes|",
    r"juan|jean|сура|псалом|стих|سورة|الآية|القرآن|آية|البقرة|פסוק|תהילים)\s+$"
);

fn cued(head: &str, tail: &str, cues: &str, glued: bool) -> bool {
    // Japanese preserves spaces between Latin text and numbers with verbatim marks.
    let head = head.trim_end_matches([' ', '\t', ':', '=', '\u{e000}', '\u{e001}']).to_lowercase();
    let tail = tail.trim_start_matches([' ', '\t', '\u{e000}', '\u{e001}']).to_lowercase();
    let head = head.rsplit_once(' ').map_or(head.as_str(), |(stem, word)| match word {
        "is" | "of" | "are" | "was" | "were" | "de" | "es" | "est" | "ist" | "on" | "هي" | "هو" => stem,
        _ => &head,
    });
    let head = head.strip_suffix(['は', '是', '为', '為', '은', '는']).unwrap_or(head);
    cues.split('|').chain(["ratio", "ratios"]).any(|cue| {
        head.strip_suffix(cue).is_some_and(|s| glued || s.chars().next_back().is_none_or(|c| !c.is_alphanumeric()))
            || tail.strip_prefix(cue).is_some_and(|s| {
                // In “10:30 والنسبة 3:2” the cue belongs to the following pair.
                (glued || s.chars().next().is_none_or(|c| !c.is_alphanumeric()))
                    && !s.trim_start_matches([' ', '\t', ':', '=']).starts_with(char::is_numeric)
            })
    })
}

pub(super) fn pairs(t: String, c: &mut Ctx, score_cue: &str) -> String {
    if !t.contains([':', '：']) {
        return t;
    }
    let Some((join, cues)) = reading(c.lang()) else { return t };
    let lang = c.lang().to_string();
    let glued = matches!(lang.as_str(), "ja" | "zh" | "ko" | "th");
    let pat = if glued {
        r"\x{E000}[^\x{E001}]*\x{E001}|(?<![\d:.：/@A-Za-z])(?<!\w_)(\d{1,9})[:：](\d{1,9})(?![\d:：/@A-Za-z_]|\.\d)"
    } else {
        r"\x{E000}[^\x{E001}]*\x{E001}|(?<![\w.:/@#=+\-])(\d{1,9}):(\d{1,9})(?![\w:/@-]|[.,]\d)"
    };
    let mut cue_end = None;
    c.sub(&rx(pat), &t, |m| {
        let a = m.get(1)?.as_str();
        let b = g(m, 2);
        let w = m.get(0)?;
        let head = chars_before(&t, w.start(), 48);
        let tail = chars_after(&t, w.end(), 36);
        if search(REFERENCE, head) {
            return None;
        }
        let max_hour = if matches!(lang.as_str(), "ja" | "es") { 24 } else { 23 };
        let minutes = (b.chars().count() == 2 && a.chars().count() <= 2 && py_int(a) <= max_hour)
            .then(|| py_int(b))
            .filter(|&n| n < 60);
        let explicit = cue_end.is_some_and(|end| {
            matches!(t[end..w.start()].trim(), "," | "and" | "or" | ", and" | ", or")
        }) || cued(head, tail, cues, glued);
        // A zero-padded minute is strong clock evidence even next to a ratio heading.
        if minutes.is_some_and(|n| !explicit || n < 10) && (score_cue.is_empty() || !matches_at_start(score_cue, tail)) {
            return None;
        }
        if explicit {
            cue_end = Some(w.end());
        }
        match lang.as_str() {
            // Preserve the local grammar's spacing, counter handling and Korean weekday guards.
            "ja" | "zh" => Some(format!("{a}{join}{b}")),
            "ko" => Some(ko::put(&t, w.start(), &format!("{}{join}{}", words(a, "ko"), words(b, "ko")))),
            _ => {
                let said = render(a, b, &lang, join);
                // Several native grammars already handle unambiguous pairs, including in larger spans.
                if minutes.is_none()
                    && matches!(
                        lang.as_str(),
                        "bg" | "da" | "el" | "id" | "ml" | "ms" | "nb" | "pl" | "ro" | "th" | "tl" | "uk"
                    )
                    && words(w.as_str(), &lang) == said
                {
                    return None;
                }
                Some(shared::verbatim(&said))
            }
        }
    })
}

fn render(a: &str, b: &str, lang: &str, join: &str) -> String {
    let number = |s: &str| shared::code_number(s, lang);
    let left = number(a);
    // The separator governs the second number in some languages, the first in others.
    let right = match lang {
        "ar" => ar::oblique(&number(b)),
        "cs" => cs::card(py_int(b), "dat", "m").unwrap_or_else(|| number(b)),
        "sk" => sk::card(py_int(b), "dat", "m").unwrap_or_else(|| number(b)),
        "pl" => pl::gen_numeral(py_int(b)).unwrap_or_else(|| number(b)),
        "ru" => ru::card(py_int(b) as u64, ru::DAT, "m"),
        "uk" => uk::card(py_int(b) as u64, uk::GEN, "m"),
        "fi" => match py_int(b) {
            0 => "nollaan".to_string(),
            n => fi::cardinal(n, "ill"),
        },
        _ => number(b),
    };
    match lang {
        "tr" => format!("{} {right}", tr::attach(&left, "ya")),
        "ta" => format!("{} {right}", ta::inflect(&left, "க்கு").unwrap_or(left)),
        "ka" => format!("{left}{join}{}თან", ka::trunc(&right)),
        "hu" => {
            let article = if right.starts_with(['a', 'e', 'é', 'ö']) { "az" } else { "a" };
            format!("{left} {article} {right}{}", hu::harmonize("hoz", &right))
        }
        "ml" => match left.strip_suffix('്') {
            Some(stem) => format!("{stem}േ {right}"),
            None => format!("{left} {right}"),
        },
        _ => format!("{left}{join}{right}"),
    }
}

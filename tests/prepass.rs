//! The opt-in pre-pass (`--features prepass`, `Normalizer::with_prepass`).
//!
//! - `golden`: every golden row (`tests/golden/`) through a pre-pass normalizer with the oracle's markup tags. A row in
//!   `tests/prepass/golden.jsonl.zst` must give its listed output (each is a reviewed verdict, a group verdict, or pinned
//!   while unreviewed: the `status` field); every other row must give exactly what the normalizer gives without the
//!   pre-pass (the oracle's output or a listed tie, which `golden.rs` checks).
//! - `cases`: the workbench cases (`tests/prepass/cases.jsonl`: chat and markdown text from the dogfood reports, the
//!   markup rules, breakages found in fineweb-edu) give their listed output.
//!
//! Both files are written by the workbench (`export_prepass_tests.py`) from the reviewed outputs; a rule change that
//! moves any golden row shows up here. `PREPASS_LANG=en` restricts `golden`, `GOLDEN_LIMIT=n` caps the mismatches
//! printed. `cargo test --release --features prepass --test prepass`.
#![cfg(feature = "prepass")]

mod common;

use std::collections::HashMap;

use serde::Deserialize;
use zyphra_textnorm::Normalizer;

const ORACLE_MARKUP_TAGS: [&str; 7] = ["laugh", "breath", "sigh", "cough", "panting", "shouting", "crying"];
const STATUSES: [&str; 3] = ["reviewed", "group", "unreviewed"];

#[derive(Deserialize)]
struct Golden {
    text: String,
}

#[derive(Deserialize)]
struct Expected {
    lang: String,
    text: String,
    out: String,
    status: String,
}

#[derive(Deserialize)]
struct Case {
    group: String,
    lang: String,
    text: String,
    out: String,
}

fn limit() -> usize {
    std::env::var("GOLDEN_LIMIT").ok().and_then(|s| s.parse().ok()).unwrap_or(20)
}

/// `tests/prepass/<name>`, one JSON object per line; a `.zst` file is decompressed first.
fn jsonl<T: for<'de> Deserialize<'de>>(name: &str) -> Vec<T> {
    let path = common::tests_dir().join("prepass").join(name);
    let src = if name.ends_with(".zst") {
        use std::io::Read;
        let file = std::fs::File::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let mut decoder = ruzstd::decoding::StreamingDecoder::new(std::io::BufReader::new(file))
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let mut text = String::new();
        decoder.read_to_string(&mut text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        text
    } else {
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    };
    src.lines().filter(|l| !l.trim().is_empty()).map(|l| serde_json::from_str(l).unwrap()).collect()
}

#[test]
fn golden() {
    let only = std::env::var("PREPASS_LANG").ok();
    let mut expected: HashMap<(String, String), Expected> = HashMap::new();
    for e in jsonl::<Expected>("golden.jsonl.zst") {
        assert!(STATUSES.contains(&e.status.as_str()), "status {:?} of {:?}", e.status, e.text);
        expected.insert((e.lang.clone(), e.text.clone()), e);
    }
    let plain = Normalizer::with_markup_tags(ORACLE_MARKUP_TAGS).with_prepass(false);
    let pre = Normalizer::with_markup_tags(ORACLE_MARKUP_TAGS);
    let (mut total_bad, mut listed_seen) = (0usize, 0usize);
    for lang in zyphra_textnorm::LANGUAGES {
        if only.as_deref().is_some_and(|o| o != lang) || !zyphra_textnorm::supported(lang) {
            continue;
        }
        let (mut n, mut bad, mut listed) = (0usize, 0usize, 0usize);
        for line in common::golden_lines(lang) {
            let row: Golden = serde_json::from_str(&line).unwrap();
            n += 1;
            let got = pre.normalize(&row.text, lang);
            let want = match expected.get(&(lang.to_string(), row.text.clone())) {
                Some(e) => {
                    listed += 1;
                    e.out.clone()
                }
                None => plain.normalize(&row.text, lang),
            };
            if got != want {
                bad += 1;
                if bad <= limit() {
                    eprintln!("[{lang}] {:?}\n    want {want:?}\n    got  {got:?}", row.text);
                }
            }
        }
        eprintln!("[{lang}] {n} rows, {listed} with a listed pre-pass output, {bad} mismatches");
        total_bad += bad;
        listed_seen += listed;
    }
    assert_eq!(total_bad, 0, "pre-pass outputs differ from tests/prepass/golden.jsonl.zst or change an unlisted row");
    if only.is_none() {
        assert!(listed_seen >= expected.len(), "tests/prepass/golden.jsonl.zst lists rows that are not in the goldens");
    }
}

#[test]
fn cases() {
    let tn = Normalizer::new().with_prepass(true);
    let mut bad = 0usize;
    let cases = jsonl::<Case>("cases.jsonl");
    for c in &cases {
        let got = tn.normalize(&c.text, &c.lang);
        if got != c.out {
            bad += 1;
            eprintln!("[{} {}] {:?}\n    want {:?}\n    got  {got:?}", c.group, c.lang, c.text, c.out);
        }
    }
    assert_eq!(bad, 0, "{bad} of {} cases differ", cases.len());
}

#[test]
fn on_by_default() {
    let tn = Normalizer::new();
    assert!(tn.prepass());
    assert_eq!(tn.normalize("This is **really** important.", "en"), "This is really important.");
    assert_eq!(zyphra_textnorm::normalize("2 - 7 = -5", "es"), "dos menos siete es igual a menos cinco");
    let parity = Normalizer::new().with_prepass(false);
    assert!(!parity.prepass());
    assert_eq!(
        parity.normalize("This is **really** important.", "en"),
        "This is asterisk asterisk really asterisk asterisk important."
    );
}

#[test]
fn multilingual_numeric_boundaries() {
    let tn = Normalizer::new();
    for lang in zyphra_textnorm::LANGUAGES {
        if !zyphra_textnorm::supported(lang) {
            continue;
        }
        let ratio = match lang {
            "en" => "three to two",
            "de" => "drei zu zwei",
            "es" => "tres a dos",
            "fr" => "trois pour deux",
            "it" => "tre a due",
            "pt" => "três para dois",
            "ja" => "三対二",
            "zh" => "三比二",
            "ko" => "삼 대 이",
            "nl" => "drie op twee",
            "pl" => "trzy do dwóch",
            "tr" => "üçe iki",
            "uk" => "три до двох",
            "cs" => "tři ku dvěma",
            "da" => "tre til to",
            "fi" => "kolme suhde kahteen",
            "el" => "τρία προς δύο",
            "nb" => "tre til to",
            "ro" => "trei la doi",
            "sk" => "tri ku dvom",
            "bg" => "три към две",
            "he" => "שלוש לשתיים",
            "th" => "สามต่อสอง",
            "tl" => "tatlo laban sa dalawa",
            "ms" => "tiga nisbah dua",
            "ka" => "სამი შეფარდებული ორთან",
            "ta" => "மூன்றுக்கு இரண்டு",
            "gu" => "ત્રણ ગુણોત્તર બે",
            "kn" => "ಮೂರು ಅನುಪಾತ ಎರಡು",
            "ml" => "മൂന്നേ രണ്ട്",
            "pa" => "ਤਿੰਨ ਅਨੁਪਾਤ ਦੋ",
            "or" => "ତିନି ଅନୁପାତ ଦୁଇ",
            "ru" => "три к двум",
            "sv" => "tre till två",
            "hu" => "három a kettőhöz",
            "ar" => "ثلاثة إلى اثنين",
            "vi" => "ba trên hai",
            "id" => "tiga banding dua",
            "hi" => "तीन अनुपात दो",
            "bn" => "তিন অনুপাত দুই",
            "te" => "మూడు నిష్పత్తి రెండు",
            "mr" => "तीन प्रमाण दोन",
            "ur" => "تین نسبت دو",
            _ => panic!("missing ratio reading for {lang}"),
        };
        assert_eq!(tn.normalize("3:2", lang), ratio, "{lang}");
        for text in ["16:9", "COVID-19", "802.11a."] {
            let spoken = tn.normalize(text, lang);
            assert!(!spoken.contains([':', '：']) && !spoken.chars().any(char::is_numeric), "{lang}: {text} → {spoken}");
            assert!(!spoken.trim().is_empty(), "{lang}: {text} dropped");
        }
        let marked = "\u{e000}3:2 COVID-19 לNASA لNPWS 802.11a\u{e001}";
        assert_eq!(tn.normalize(marked, lang), marked, "{lang}");
    }
}

#[test]
fn ambiguous_numeric_boundaries() {
    let tn = Normalizer::new();
    for (lang, text, expected) in [
        ("en", "Aspect ratio 16:10 at 10:30.", "Aspect ratio sixteen to ten at ten thirty."),
        ("ar", "النسبة ١٦:١٠", "النسبة ستة عشر إلى عشرة"),
        ("de", "Seitenverhältnis 16:10", "Seitenverhältnis sechzehn zu zehn"),
        ("zh", "比例16:10", "比例十六比十"),
        ("ja", "画面比16:10", "画面比十六対十"),
        ("ko", "비율 16:10", "비율 십육 대 십"),
        ("hi", "अनुपात ३:२", "अनुपात तीन अनुपात दो"),
        ("ar", "الساعة ٣:٠٢", "الساعة الثالثة ودقيقتان"),
        ("ar", "الساعة 10:30 والنسبة 3:2", "الساعة العاشرة والنصف والنسبة ثلاثة إلى اثنين"),
        ("ja", "ratio 16:10", "ratio 十六対十"),
        ("nb", "COVID-19", "COVID nitten"),
        ("he", "המאה ה-XXI", "המאה העשרים ואחת"),
        ("ar", "إصدار‑١١", "إصدار أحد عشر"),
        ("ar", "وتحديداً 802.11a.", "وتحديداً ثمان مئة واثنان نقطة أحد عشر إيه."),
    ] {
        assert_eq!(tn.normalize(text, lang), expected, "{lang}: {text}");
    }

    let pre = |text, lang| zyphra_textnorm::prepass::apply(text, lang, &[] as &[&str]).0;
    for (lang, text, expected) in [
        ("he", "בNASA וBBC", "ב NASA ו BBC"),
        ("ar", "لNPWS وNASA", "ل NPWS و NASA"),
        ("bg", "вBBC", "в BBC"),
        ("hi", "औरNASA", "और NASA"),
    ] {
        assert_eq!(pre(text, lang), expected, "{lang}: {text}");
    }
    for (lang, text) in [
        ("en", "John 3:16 and Psalm 23:4"),
        ("en", "12:34:56 192.168.1.1:80 1:2:3 3:2.5 v3:2"),
        ("ar", "كوفيد-19a -19 ١٩-٢٠ 3:02:05"),
        ("ar", "وOpenAI قبلNPWS"),
        ("he", "לOpenAI"),
        ("de", "AB-123-CD UTC-3"),
        ("en", "Jan-15 I-95"),
    ] {
        assert_eq!(pre(text, lang), text, "{lang}: {text}");
    }
}

#[test]
fn en_durations() {
    let tn = Normalizer::new();
    for (text, expected) in [
        ("The run took 2h 15m.", "The run took two hours fifteen minutes."),
        ("The video is 1m 30s long.", "The video is one minute thirty seconds long."),
        ("The build took 90s.", "The build took ninety seconds."),
        ("It takes 30s to load.", "It takes thirty seconds to load."),
        ("Uptime: 4d 6h.", "Uptime: four days six hours."),
        ("Done in 1h2m3s", "Done in one hour two minutes three seconds"),
        ("A 2h 15m flight.", "A two hour fifteen minute flight."),
        ("ETA: 3h 05m.", "ETA: three hours five minutes."),
    ] {
        assert_eq!(tn.normalize(text, "en"), expected, "{text}");
    }
    let pre = |text| zyphra_textnorm::prepass::apply(text, "en", &[] as &[&str]).0;
    for text in [
        "The wall is 15m high.",
        "music from the 90s.",
        "He is in his 30s.",
        "After 1990s.",
        "It took 90s fashion mainstream.",
    ] {
        assert_eq!(pre(text), text);
    }
}

#[test]
fn hits_name_the_rules() {
    let (out, hits) = zyphra_textnorm::prepass::apply("Loving it #blessed 😀", "en", &[] as &[&str]);
    assert_eq!(out, "Loving it blessed grinning face emoji");
    let rules: Vec<&str> = hits.iter().map(|h| h.rule).collect();
    assert_eq!(rules, ["ch.emoji", "md.hashtag"]);
    for id in zyphra_textnorm::prepass::ORDER {
        assert_eq!(zyphra_textnorm::prepass::ORDER.iter().filter(|x| **x == id).count(), 1, "{id} twice");
    }
}

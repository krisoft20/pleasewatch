/// One row per language we know by name.
struct Lang {
    /// ISO 639-1, as subtitle sites, browsers and whisper use it
    iso1: &'static str,
    /// ISO 639-2/B, as video files tag their tracks and our database stores them
    bib: &'static str,
    /// ISO 639-2/T, as tesseract names its language data
    term: &'static str,
    /// English names; the first one is shown
    names: &'static [&'static str],
}

const fn lang(
    iso1: &'static str,
    bib: &'static str,
    term: &'static str,
    names: &'static [&'static str],
) -> Lang {
    Lang {
        iso1,
        bib,
        term,
        names,
    }
}

const LANGS: &[Lang] = &[
    lang("en", "eng", "eng", &["English"]),
    lang("pl", "pol", "pol", &["Polish"]),
    lang("de", "ger", "deu", &["German"]),
    lang("es", "spa", "spa", &["Spanish"]),
    lang("fr", "fre", "fra", &["French"]),
    lang("it", "ita", "ita", &["Italian"]),
    lang("pt", "por", "por", &["Portuguese"]),
    lang("ru", "rus", "rus", &["Russian"]),
    lang("ja", "jpn", "jpn", &["Japanese"]),
    lang("ko", "kor", "kor", &["Korean"]),
    lang("zh", "chi", "zho", &["Chinese"]),
    lang("ar", "ara", "ara", &["Arabic"]),
    lang("tr", "tur", "tur", &["Turkish"]),
    lang("nl", "dut", "nld", &["Dutch"]),
    lang("sv", "swe", "swe", &["Swedish"]),
    lang("no", "nor", "nor", &["Norwegian"]),
    lang("da", "dan", "dan", &["Danish"]),
    lang("fi", "fin", "fin", &["Finnish"]),
    lang("cs", "cze", "ces", &["Czech"]),
    lang("sk", "slo", "slk", &["Slovak"]),
    lang("hu", "hun", "hun", &["Hungarian"]),
    lang("ro", "rum", "ron", &["Romanian"]),
    lang("el", "gre", "ell", &["Greek"]),
    lang("he", "heb", "heb", &["Hebrew"]),
    lang("hi", "hin", "hin", &["Hindi"]),
    lang("id", "ind", "ind", &["Indonesian"]),
    lang("ms", "may", "msa", &["Malay"]),
    lang("th", "tha", "tha", &["Thai"]),
    lang("vi", "vie", "vie", &["Vietnamese"]),
    lang("uk", "ukr", "ukr", &["Ukrainian"]),
    lang("bg", "bul", "bul", &["Bulgarian"]),
    lang("sr", "srp", "srp", &["Serbian"]),
    lang("hr", "hrv", "hrv", &["Croatian"]),
    lang("sl", "slv", "slv", &["Slovenian"]),
    lang("bs", "bos", "bos", &["Bosnian"]),
    lang("mk", "mac", "mkd", &["Macedonian"]),
    lang("et", "est", "est", &["Estonian"]),
    lang("lv", "lav", "lav", &["Latvian"]),
    lang("lt", "lit", "lit", &["Lithuanian"]),
    lang("ca", "cat", "cat", &["Catalan"]),
    lang("ga", "gle", "gle", &["Irish"]),
    lang("is", "ice", "isl", &["Icelandic"]),
    lang("fa", "per", "fas", &["Persian"]),
    lang("ur", "urd", "urd", &["Urdu"]),
    lang("bn", "ben", "ben", &["Bengali"]),
    lang("ta", "tam", "tam", &["Tamil"]),
    lang("te", "tel", "tel", &["Telugu"]),
    lang("ml", "mal", "mal", &["Malayalam"]),
    lang("mr", "mar", "mar", &["Marathi"]),
    lang("gu", "guj", "guj", &["Gujarati"]),
    lang("pa", "pan", "pan", &["Punjabi"]),
    lang("sw", "swa", "swa", &["Swahili"]),
    lang("af", "afr", "afr", &["Afrikaans"]),
    lang("tl", "tgl", "tgl", &["Filipino", "Tagalog"]),
    lang("az", "aze", "aze", &["Azerbaijani"]),
    lang("kk", "kaz", "kaz", &["Kazakh"]),
    lang("ka", "geo", "kat", &["Georgian"]),
    lang("hy", "arm", "hye", &["Armenian"]),
    lang("be", "bel", "bel", &["Belarusian"]),
];

/// The code stored for a language nobody could tell.
pub const UNKNOWN_LANG: &str = "und";
/// Codes that mean "language not known".
const UNKNOWN_CODES: &[&str] = &[UNKNOWN_LANG, "", "unknown"];

/// The row for a two- or three-letter code or an English name, with any region
/// ("en-US", "pt_BR") ignored.
fn find(code: &str) -> Option<&'static Lang> {
    let lc = code.trim().to_lowercase();
    let short = lc.split(['-', '_']).next().unwrap_or(lc.as_str());
    LANGS.iter().find(|l| {
        l.iso1 == short
            || l.bib == short
            || l.term == short
            || l.names.iter().any(|n| n.eq_ignore_ascii_case(short))
    })
}

pub fn lang_name(code: &str) -> String {
    if UNKNOWN_CODES.contains(&code.trim().to_lowercase().as_str()) {
        return "Unknown".to_string();
    }
    match find(code) {
        Some(l) => l.names[0].to_string(),
        None => code.to_string(),
    }
}

/// The ISO 639-2/B code we store, for any spelling of a language.
pub fn canon_lang_code(code: &str) -> Option<&'static str> {
    find(code).map(|l| l.bib)
}

/// The ISO 639-1 code, for any spelling of a language.
pub fn iso1_code(code: &str) -> Option<&'static str> {
    find(code).map(|l| l.iso1)
}

/// The code tesseract names its language data after.
pub fn ocr_code(code: &str) -> Option<&'static str> {
    find(code).map(|l| l.term)
}

/// Whether two codes or names stand for the same language.
pub fn same_lang(a: &str, b: &str) -> bool {
    match (canon_lang_code(a), canon_lang_code(b)) {
        (Some(x), Some(y)) => x == y,
        _ => a.eq_ignore_ascii_case(b),
    }
}

/// A language named in a free-text label such as "English (SDH)" or "Forced Polish".
pub fn lang_code_from_label(label: &str) -> Option<&'static str> {
    let mut cleaned = String::with_capacity(label.len() + 2);
    cleaned.push(' ');
    for ch in label.chars() {
        if ch.is_ascii_alphabetic() {
            cleaned.push(ch.to_ascii_lowercase());
        } else {
            cleaned.push(' ');
        }
    }
    cleaned.push(' ');

    LANGS
        .iter()
        .find(|l| {
            l.names
                .iter()
                .any(|n| cleaned.contains(&format!(" {} ", n.to_lowercase())))
        })
        .map(|l| l.bib)
}

pub fn looks_like_raw_code(s: &str) -> bool {
    let len = s.len();
    if len < 2 || len > 4 {
        return false;
    }
    s.chars().all(|c| c.is_ascii_alphabetic())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_spelling_finds_the_same_language() {
        for code in ["fr", "fre", "fra", "French", "fr-CA", "FRE"] {
            assert_eq!(canon_lang_code(code), Some("fre"), "{code}");
        }
        assert_eq!(iso1_code("ger"), Some("de"));
        assert_eq!(ocr_code("ger"), Some("deu"));
        assert_eq!(canon_lang_code("und"), None);
        assert_eq!(lang_name("und"), "Unknown");
        assert_eq!(lang_name("tgl"), "Filipino");
        assert_eq!(lang_name("xx"), "xx");
    }

    #[test]
    fn same_lang_across_code_kinds() {
        assert!(same_lang("en", "eng"));
        assert!(same_lang("pol", "Polish"));
        assert!(!same_lang("en", "pl"));
        assert!(same_lang("xx", "XX"));
    }

    #[test]
    fn language_from_a_track_label() {
        assert_eq!(lang_code_from_label("English (SDH)"), Some("eng"));
        assert_eq!(lang_code_from_label("Forced Polish"), Some("pol"));
        assert_eq!(lang_code_from_label("Tagalog subs"), Some("tgl"));
        assert_eq!(lang_code_from_label("Commentary"), None);
    }
}

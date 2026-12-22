//! How words of a learned language are shortened and joined in running text, so a
//! word with no dictionary entry of its own can still be explained: "geht's" is
//! "geht es", "wär" is "wäre", "Zielkalibrierung" is "Ziel" + "Kalibrierung".

/// Characters subtitles use as an apostrophe; the first is the one stored.
pub const APOSTROPHES: &[char] = &['\'', '\u{2019}', '\u{02BC}'];

pub struct LangRules {
    pub lang: &'static str,
    /// endings joined on with an apostrophe and the word each stands for
    pub clitics: &'static [(&'static str, &'static str)],
    /// endings dropped in speech, tried when a word has no entry, in this order
    pub dropped_endings: &'static [&'static str],
    /// endings put back on a first part of a compound, in this order: verb stems
    /// ("Fress" in "Fressorgie" is "fressen") before nouns ("Schul" is "Schule")
    pub part_endings: &'static [&'static str],
    /// letters that may join two parts of a compound, longest first
    pub linkers: &'static [&'static str],
    /// whether the language writes compounds as one word
    pub compounds: bool,
}

const RULES: &[LangRules] = &[LangRules {
    lang: "de",
    clitics: &[
        ("s", "es"),
        ("n", "ein"),
        ("ne", "eine"),
        ("nem", "einem"),
        ("nen", "einen"),
    ],
    dropped_endings: &["e", "en"],
    part_endings: &["en", "e"],
    linkers: &["es", "en", "er", "s", "n", "e"],
    compounds: true,
}];

pub fn rules_for(lang: &str) -> Option<&'static LangRules> {
    RULES.iter().find(|r| r.lang == lang)
}

/// Whether the word has an apostrophe, as short forms like "geht's" do.
pub fn is_contracted(word: &str) -> bool {
    word.contains(APOSTROPHES)
}

/// The word with every apostrophe written the same way.
pub fn normalize_apostrophes(word: &str) -> String {
    word.chars()
        .map(|c| {
            if APOSTROPHES.contains(&c) {
                APOSTROPHES[0]
            } else {
                c
            }
        })
        .collect()
}

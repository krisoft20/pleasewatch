//! Dictionary for the learning mode, built from Wiktionary extracts (wiktextract
//! data from kaikki.org, CC BY-SA 4.0). Each source edition is downloaded once,
//! the entries for the languages being learned are kept in a SQLite file beside
//! the main database, and lookups at runtime are plain table reads.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

use super::wordrules::{self, LangRules};
use super::{EXPLAIN_LANGS, LEARN_LANGS};

/// Where wiktextract publishes one extract per Wiktionary edition.
const KAIKKI_EXTRACT_URL: &str =
    "https://kaikki.org/dictionary/downloads/{edition}/{edition}-extract.jsonl.gz";
/// Wiktionary editions read. The edition's own language is the language its
/// definitions are written in, so the Polish edition gives Polish meanings and the
/// German edition German definitions, inflection tables and translations.
const EDITIONS: &[&str] = &["de", "pl"];
/// Raised when the stored layout or the import rules change, to rebuild the file.
const DICT_VERSION: &str = "3";
const DICT_FILE: &str = "learn-dict.db";
const DOWNLOAD_DIR: &str = "learn-dict-src";
/// Lines between progress messages while importing.
const PROGRESS_EVERY: u64 = 200_000;
/// Inflected forms with these tags are other words (Häuschen) or shorthand, not
/// forms of the entry.
const SKIP_FORM_TAGS: &[&str] = &["diminutive", "abbreviation"];
/// The tag wiktextract puts on senses that only point to another entry.
const FORM_OF_TAG: &str = "form-of";
/// Most senses and translations returned for one entry.
const MAX_SENSES: usize = 8;
const MAX_TRANSLATIONS: usize = 4;
/// Tags naming the base form, used to find the article and plural of a noun.
const BASE_FORM_TAGS: &[&str] = &["nominative", "singular"];
const PLURAL_FORM_TAGS: &[&str] = &["nominative", "plural"];
/// Tags that say nothing a learner needs (German adjective declension types,
/// default voice and mood). Dropping them lets identical forms share one row.
const DROP_FORM_TAGS: &[&str] = &[
    "positive",
    "strong",
    "weak",
    "mixed",
    "active",
    "indicative",
];
/// Separates tag groups of one form in the form table.
const TAG_GROUP_SEP: char = '|';
/// Longest tag list kept for one form; further groups are not stored.
const MAX_FORM_TAGS_LEN: i64 = 200;
/// Tag groups shown for a looked-up form, simplest first.
const MAX_FORM_TAG_GROUPS: usize = 2;
/// Part of speech whose article and plural are shown.
const NOUN_POS: &str = "noun";

/// Shortest part a compound is split into ("Eis", "Tag").
const MIN_COMPOUND_PART: usize = 3;
/// Most parts one compound is split into.
const MAX_COMPOUND_PARTS: usize = 4;
/// Parts of speech a compound part can be; names, pronouns and articles are not
/// parts ("Manfredi" is not "man" + "Alfred").
const COMPOUND_POS: &[&str] = &["noun", "verb", "adj", "adv", "num"];
/// Meanings shown next to each part of a compound.
const PART_GLOSS_ITEMS: usize = 2;
pub const ATTRIBUTION: &str = "Wiktionary (CC BY-SA 4.0), via kaikki.org";

#[derive(Clone, Copy, Serialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum DictState {
    Building,
    Ready,
    Failed,
}

static STATE: RwLock<DictState> = RwLock::new(DictState::Building);
static CONN: RwLock<Option<Arc<Mutex<Connection>>>> = RwLock::new(None);

pub fn state() -> DictState {
    *STATE.read().unwrap()
}

fn set_state(s: DictState) {
    *STATE.write().unwrap() = s;
}

fn dict_path() -> PathBuf {
    crate::db::data_dir().join(DICT_FILE)
}

fn connection() -> Option<Arc<Mutex<Connection>>> {
    CONN.read().unwrap().clone()
}

/// Opens the dictionary if it is built and current, otherwise builds it in the
/// background. Lookups answer "building" until it is ready.
pub fn spawn_build() {
    tokio::spawn(async {
        if let Some(conn) = open_current(&dict_path()) {
            *CONN.write().unwrap() = Some(Arc::new(Mutex::new(conn)));
            set_state(DictState::Ready);
            crate::pi!("[learn] dictionary ready");
            return;
        }
        match build().await {
            Ok(()) => match open_current(&dict_path()) {
                Some(conn) => {
                    *CONN.write().unwrap() = Some(Arc::new(Mutex::new(conn)));
                    set_state(DictState::Ready);
                    crate::pi!("[learn] dictionary built");
                }
                None => {
                    set_state(DictState::Failed);
                    crate::pe!("[learn] dictionary built but cannot be opened");
                }
            },
            Err(e) => {
                set_state(DictState::Failed);
                crate::pe!("[learn] dictionary build failed: {e}");
            }
        }
    });
}

fn open_current(path: &Path) -> Option<Connection> {
    if !path.exists() {
        return None;
    }
    let conn =
        Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    let version: Option<String> = conn
        .query_row("SELECT value FROM meta WHERE key = 'version'", [], |r| {
            r.get(0)
        })
        .optional()
        .ok()?;
    (version.as_deref() == Some(DICT_VERSION)).then_some(conn)
}

async fn build() -> Result<(), String> {
    let src_dir = crate::db::data_dir().join(DOWNLOAD_DIR);
    tokio::fs::create_dir_all(&src_dir)
        .await
        .map_err(|e| e.to_string())?;
    let mut files = Vec::new();
    for edition in EDITIONS {
        files.push((*edition, download(edition, &src_dir).await?));
    }
    let final_path = dict_path();
    let tmp = final_path.with_extension("building");
    tokio::task::spawn_blocking(move || -> Result<(), String> {
        let _ = std::fs::remove_file(&tmp);
        let mut conn = Connection::open(&tmp).map_err(|e| e.to_string())?;
        create_schema(&conn).map_err(|e| e.to_string())?;
        for (edition, file) in &files {
            import(&mut conn, edition, file)?;
        }
        finish(&conn).map_err(|e| e.to_string())?;
        drop(conn);
        std::fs::rename(&tmp, &final_path).map_err(|e| e.to_string())?;
        for (_, file) in &files {
            let _ = std::fs::remove_file(file);
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())??;
    let _ = tokio::fs::remove_dir(&src_dir).await;
    Ok(())
}

async fn download(edition: &str, dir: &Path) -> Result<PathBuf, String> {
    use tokio::io::AsyncWriteExt;
    let dest = dir.join(format!("{edition}.jsonl.gz"));
    if dest.exists() {
        return Ok(dest);
    }
    let url = KAIKKI_EXTRACT_URL.replace("{edition}", edition);
    crate::pi!("[learn] downloading {url}");
    let mut resp = reqwest::get(&url).await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("{url}: http {}", resp.status()));
    }
    let part = dest.with_extension("part");
    let mut file = tokio::fs::File::create(&part)
        .await
        .map_err(|e| e.to_string())?;
    while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
    }
    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);
    tokio::fs::rename(&part, &dest)
        .await
        .map_err(|e| e.to_string())?;
    Ok(dest)
}

fn create_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "PRAGMA journal_mode=OFF; PRAGMA synchronous=OFF;
         CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
         CREATE TABLE entry (
             id      INTEGER PRIMARY KEY,
             edition TEXT NOT NULL,
             lang    TEXT NOT NULL,
             word    TEXT NOT NULL,
             pos     TEXT NOT NULL,
             tags    TEXT NOT NULL,
             ipa     TEXT,
             form_of INTEGER NOT NULL
         );
         CREATE TABLE gloss (entry_id INTEGER NOT NULL, ord INTEGER NOT NULL, text TEXT NOT NULL);
         CREATE TABLE trans (entry_id INTEGER NOT NULL, lang TEXT NOT NULL, sense TEXT NOT NULL, word TEXT NOT NULL);
         CREATE TABLE form (
             lang    TEXT NOT NULL,
             form    TEXT NOT NULL,
             lemma   TEXT NOT NULL,
             tags    TEXT NOT NULL,
             article TEXT,
             PRIMARY KEY (lang, form, lemma)
         ) WITHOUT ROWID;",
    )
}

fn finish(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE INDEX entry_word ON entry(lang, word);
         CREATE INDEX gloss_entry ON gloss(entry_id);
         CREATE INDEX trans_entry ON trans(entry_id, lang);
         CREATE INDEX form_lemma ON form(lang, lemma);",
    )?;
    conn.execute(
        "INSERT INTO meta (key, value) VALUES ('version', ?1), ('built_at', datetime('now'))",
        params![DICT_VERSION],
    )?;
    conn.execute_batch("VACUUM;")
}

#[derive(Deserialize)]
struct Line {
    word: String,
    lang_code: String,
    #[serde(default)]
    pos: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    senses: Vec<LineSense>,
    #[serde(default)]
    translations: Vec<LineTrans>,
    #[serde(default)]
    forms: Vec<LineForm>,
    #[serde(default)]
    sounds: Vec<LineSound>,
}

#[derive(Deserialize)]
struct LineSense {
    #[serde(default)]
    glosses: Vec<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    form_of: Vec<LineFormOf>,
}

#[derive(Deserialize)]
struct LineFormOf {
    word: String,
}

#[derive(Deserialize)]
struct LineTrans {
    #[serde(default)]
    lang_code: String,
    #[serde(default)]
    word: String,
    #[serde(default)]
    sense: String,
}

#[derive(Deserialize)]
struct LineForm {
    form: String,
    #[serde(default)]
    tags: Vec<String>,
    article: Option<String>,
}

#[derive(Deserialize)]
struct LineSound {
    ipa: Option<String>,
}

/// Tags of one form without the ones that say nothing to a learner.
fn clean_tags(tags: &str) -> String {
    tags.split_whitespace()
        .filter(|t| !DROP_FORM_TAGS.contains(t))
        .collect::<Vec<_>>()
        .join(" ")
}

fn has_tags(group: &str, want: &[&str]) -> bool {
    want.iter().all(|t| group.split(' ').any(|x| x == *t))
}

fn names_base_or_plural(group: &str) -> bool {
    has_tags(group, BASE_FORM_TAGS) || has_tags(group, PLURAL_FORM_TAGS)
}

/// The tag groups stored for a form, simplest first.
fn tag_groups(tags: &str) -> Vec<Vec<String>> {
    let mut groups: Vec<Vec<String>> = tags
        .split(TAG_GROUP_SEP)
        .map(split_tags)
        .filter(|g| !g.is_empty())
        .collect();
    groups.sort_by_key(Vec::len);
    groups.dedup();
    groups
}

/// Inflected forms worth a lookup row: single words that are forms of the entry.
fn keep_form(f: &LineForm, lemma: &str) -> bool {
    !f.form.is_empty()
        && f.form != "-"
        && !f.form.contains(' ')
        && f.form != lemma
        && !f.tags.iter().any(|t| SKIP_FORM_TAGS.contains(&t.as_str()))
}

fn import(conn: &mut Connection, edition: &str, file: &Path) -> Result<(), String> {
    let learn: HashSet<&str> = LEARN_LANGS.iter().copied().collect();
    let reader = std::io::BufReader::new(flate2::read::MultiGzDecoder::new(
        std::fs::File::open(file).map_err(|e| e.to_string())?,
    ));
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let (mut lines, mut kept) = (0u64, 0u64);
    {
        let mut ins_entry = tx
            .prepare("INSERT INTO entry (edition, lang, word, pos, tags, ipa, form_of) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)")
            .map_err(|e| e.to_string())?;
        let mut ins_gloss = tx
            .prepare("INSERT INTO gloss (entry_id, ord, text) VALUES (?1, ?2, ?3)")
            .map_err(|e| e.to_string())?;
        let mut ins_trans = tx
            .prepare("INSERT INTO trans (entry_id, lang, sense, word) VALUES (?1, ?2, ?3, ?4)")
            .map_err(|e| e.to_string())?;
        let mut ins_form = tx
            .prepare(
                "INSERT INTO form (lang, form, lemma, tags, article) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (lang, form, lemma) DO UPDATE SET
                     tags = CASE
                         WHEN excluded.tags = '' OR length(tags) > ?6
                              OR instr('|' || tags || '|', '|' || excluded.tags || '|') > 0 THEN tags
                         WHEN tags = '' THEN excluded.tags
                         ELSE tags || '|' || excluded.tags END,
                     article = COALESCE(article, excluded.article)",
            )
            .map_err(|e| e.to_string())?;
        for raw in reader.lines() {
            let raw = raw.map_err(|e| e.to_string())?;
            lines += 1;
            if lines % PROGRESS_EVERY == 0 {
                crate::pi!("[learn] {edition}: {lines} lines read, {kept} entries kept");
            }
            let Ok(line) = serde_json::from_str::<Line>(&raw) else {
                continue;
            };
            if !learn.contains(line.lang_code.as_str()) || line.word.is_empty() {
                continue;
            }
            let form_of = !line.senses.is_empty()
                && line
                    .senses
                    .iter()
                    .all(|s| s.tags.iter().any(|t| t == FORM_OF_TAG));
            let mut add_form = |form: &str, lemma: &str, tags: &str, article: Option<&str>| {
                let group = clean_tags(tags);
                let article = article.filter(|_| names_base_or_plural(&group));
                ins_form
                    .execute(params![
                        line.lang_code,
                        form,
                        lemma,
                        group,
                        article,
                        MAX_FORM_TAGS_LEN
                    ])
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            };
            for sense in &line.senses {
                let tags: Vec<&str> = sense
                    .tags
                    .iter()
                    .map(String::as_str)
                    .filter(|t| *t != FORM_OF_TAG)
                    .collect();
                for target in &sense.form_of {
                    add_form(&line.word, &target.word, &tags.join(" "), None)?;
                }
            }
            if form_of {
                // a form page in the language's own edition says no more than its
                // tags; a page in another edition explains the form in that language
                if edition == line.lang_code {
                    continue;
                }
            } else {
                for f in line.forms.iter().filter(|f| keep_form(f, &line.word)) {
                    add_form(&f.form, &line.word, &f.tags.join(" "), f.article.as_deref())?;
                }
                // the base form, so its article is found like any other form's
                if let Some(base) = line.forms.iter().find(|f| {
                    f.form == line.word
                        && BASE_FORM_TAGS.iter().all(|t| f.tags.iter().any(|x| x == t))
                }) {
                    add_form(
                        &base.form,
                        &line.word,
                        &base.tags.join(" "),
                        base.article.as_deref(),
                    )?;
                }
            }
            let ipa = line.sounds.iter().find_map(|s| s.ipa.clone());
            ins_entry
                .execute(params![
                    edition,
                    line.lang_code,
                    line.word,
                    line.pos,
                    line.tags.join(" "),
                    ipa,
                    form_of
                ])
                .map_err(|e| e.to_string())?;
            let id = tx.last_insert_rowid();
            kept += 1;
            for (ord, sense) in line.senses.iter().enumerate() {
                if let Some(text) = sense.glosses.first().filter(|g| !g.is_empty()) {
                    ins_gloss
                        .execute(params![id, ord as i64, text])
                        .map_err(|e| e.to_string())?;
                }
            }
            for t in line
                .translations
                .iter()
                .filter(|t| !t.word.is_empty() && EXPLAIN_LANGS.contains(&t.lang_code.as_str()))
            {
                ins_trans
                    .execute(params![id, t.lang_code, t.sense, t.word])
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    crate::pi!("[learn] {edition}: done, {lines} lines read, {kept} entries kept");
    Ok(())
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Sense {
    /// definition in the learned language
    pub definition: String,
    /// translations into the asked language
    pub translations: Vec<String>,
}

#[derive(Serialize, Debug)]
pub struct Meaning {
    pub lemma: String,
    pub pos: String,
    pub tags: Vec<String>,
    pub ipa: Option<String>,
    pub article: Option<String>,
    pub plural: Option<String>,
    /// how the looked-up word relates to the lemma, e.g. ["dative", "plural"]
    pub form_tags: Vec<Vec<String>>,
    /// meanings written in the asked language
    pub glosses: Vec<String>,
    pub senses: Vec<Sense>,
}

/// One part of a compound.
#[derive(Serialize, Debug)]
pub struct Part {
    /// the part as written inside the word, joining letters included ("Kriminalitäts")
    pub text: String,
    pub lemma: String,
    /// a short meaning in the asked language
    pub gloss: Option<String>,
}

/// A word with no entry of its own, explained by its parts.
#[derive(Serialize, Debug)]
pub struct Compound {
    pub lemma: String,
    pub article: Option<String>,
    pub plural: Option<String>,
    pub parts: Vec<Part>,
}

#[derive(Serialize)]
pub struct Lookup {
    pub word: String,
    /// what a short form stands for: "geht's" is "geht es", "wär" is "wäre"
    pub expanded: Option<String>,
    /// the word looked up in place of a short form ("geht" for "geht's")
    pub base: Option<String>,
    pub compound: Option<Compound>,
    /// meanings of the word, of its full form, or of the last part of a compound
    pub meanings: Vec<Meaning>,
}

/// Spellings to try for a word as it appears in a subtitle: as written, lower
/// case, and capitalised (German nouns are capitalised, sentence starts too).
fn spellings(word: &str) -> Vec<String> {
    let lower = word.to_lowercase();
    let cap = capitalised(&lower);
    let mut out = vec![word.to_string()];
    for s in [lower, cap] {
        if !out.contains(&s) {
            out.push(s);
        }
    }
    out
}

/// The word with its first letter in upper case.
fn capitalised(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn starts_upper(word: &str) -> bool {
    word.chars().next().is_some_and(char::is_uppercase)
}

fn split_tags(s: &str) -> Vec<String> {
    s.split_whitespace().map(str::to_string).collect()
}

/// The lemmas a written word may belong to, best guess first, each with the tag
/// groups that link the word to it. The spelling as written comes before other
/// spellings; for each, a headword of the language's own edition comes first, then
/// lemmas the word is an inflected form of, then pages other editions keep for the
/// form itself (the Polish edition has pages like "Häuser: plural of Haus").
fn lemmas_of(
    conn: &Connection,
    lang: &str,
    word: &str,
) -> rusqlite::Result<Vec<(String, Vec<Vec<String>>)>> {
    // (spelling index, kind) orders the candidates
    let mut found: Vec<((usize, u8), String, Vec<Vec<String>>)> = Vec::new();
    let mut add = |rank: (usize, u8), lemma: String, groups: Vec<Vec<String>>| match found
        .iter_mut()
        .find(|(_, l, _)| *l == lemma)
    {
        Some((r, _, g)) => {
            *r = (*r).min(rank);
            for group in groups {
                if !g.contains(&group) {
                    g.push(group);
                }
            }
        }
        None => found.push((rank, lemma, groups)),
    };
    let mut entry = conn.prepare_cached(
        "SELECT edition = ?1 FROM entry WHERE lang = ?1 AND word = ?2 AND form_of = 0",
    )?;
    let mut form =
        conn.prepare_cached("SELECT lemma, tags FROM form WHERE lang = ?1 AND form = ?2")?;
    let variants = spellings(word);
    for (si, s) in variants.iter().enumerate() {
        let editions: Vec<bool> = entry
            .query_map(params![lang, s], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        if editions.iter().any(|own| *own) {
            add((si, 0), s.clone(), Vec::new());
        } else if !editions.is_empty() {
            add((si, 2), s.clone(), Vec::new());
        }
        for row in form.query_map(params![lang, s], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })? {
            let (lemma, tags) = row?;
            let groups = tag_groups(&tags);
            // the base-form row of a lemma maps the lemma to itself
            let is_base = groups
                .iter()
                .any(|g| BASE_FORM_TAGS.iter().all(|t| g.iter().any(|x| x == t)));
            if variants.contains(&lemma) && is_base {
                add((si, 0), lemma, Vec::new());
            } else {
                add((si, 1), lemma, groups);
            }
        }
    }
    found.sort_by_key(|(rank, _, _)| *rank);
    Ok(found
        .into_iter()
        .map(|(_, lemma, mut groups)| {
            groups.sort_by_key(Vec::len);
            groups.truncate(MAX_FORM_TAG_GROUPS);
            (lemma, groups)
        })
        .collect())
}

fn form_with(
    conn: &Connection,
    lang: &str,
    lemma: &str,
    want: &[&str],
) -> rusqlite::Result<Option<(String, Option<String>)>> {
    let mut q = conn.prepare_cached(
        "SELECT form, tags, article FROM form INDEXED BY form_lemma WHERE lang = ?1 AND lemma = ?2",
    )?;
    let rows = q.query_map(params![lang, lemma], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, Option<String>>(2)?,
        ))
    })?;
    for row in rows {
        let (form, tags, article) = row?;
        if tags.split(TAG_GROUP_SEP).any(|g| has_tags(g, want)) {
            return Ok(Some((form, article)));
        }
    }
    Ok(None)
}

struct EntryRow {
    id: i64,
    edition: String,
    pos: String,
    tags: String,
    ipa: Option<String>,
}

fn meaning_of(
    conn: &Connection,
    lang: &str,
    lemma: &str,
    form_tags: &[Vec<String>],
    gloss_lang: &str,
) -> rusqlite::Result<Vec<Meaning>> {
    let mut q = conn.prepare_cached(
        "SELECT id, edition, pos, tags, ipa FROM entry WHERE lang = ?1 AND word = ?2 AND form_of = 0 ORDER BY id",
    )?;
    let rows: Vec<EntryRow> = q
        .query_map(params![lang, lemma], |r| {
            Ok(EntryRow {
                id: r.get(0)?,
                edition: r.get(1)?,
                pos: r.get(2)?,
                tags: r.get(3)?,
                ipa: r.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut glosses_q =
        conn.prepare_cached("SELECT text FROM gloss WHERE entry_id = ?1 ORDER BY ord")?;
    let mut trans_q =
        conn.prepare_cached("SELECT sense, word FROM trans WHERE entry_id = ?1 AND lang = ?2")?;

    // one meaning per part of speech, merged across editions
    let mut by_pos: BTreeMap<String, Meaning> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();
    for row in rows {
        let m = by_pos.entry(row.pos.clone()).or_insert_with(|| {
            order.push(row.pos.clone());
            Meaning {
                lemma: lemma.to_string(),
                pos: row.pos.clone(),
                tags: Vec::new(),
                ipa: None,
                article: None,
                plural: None,
                form_tags: form_tags.to_vec(),
                glosses: Vec::new(),
                senses: Vec::new(),
            }
        });
        for t in split_tags(&row.tags) {
            if !m.tags.contains(&t) {
                m.tags.push(t);
            }
        }
        if m.ipa.is_none() {
            m.ipa = row.ipa;
        }
        let glosses: Vec<String> = glosses_q
            .query_map(params![row.id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        if row.edition == gloss_lang {
            for g in glosses.iter().take(MAX_SENSES) {
                if !m.glosses.contains(g) {
                    m.glosses.push(g.clone());
                }
            }
        }
        if row.edition == lang {
            let trans: Vec<(String, String)> = trans_q
                .query_map(params![row.id, gloss_lang], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            for g in glosses.iter() {
                if m.senses.len() >= MAX_SENSES {
                    break;
                }
                let mut tr: Vec<String> = Vec::new();
                for (sense, word) in &trans {
                    if sense == g && !tr.contains(word) && tr.len() < MAX_TRANSLATIONS {
                        tr.push(word.clone());
                    }
                }
                m.senses.push(Sense {
                    definition: g.clone(),
                    translations: tr,
                });
            }
        }
    }
    let mut out = Vec::new();
    for pos in order {
        let mut m = by_pos.remove(&pos).unwrap();
        if m.pos == NOUN_POS {
            if let Some((_, article)) = form_with(conn, lang, lemma, BASE_FORM_TAGS)? {
                m.article = article;
            }
            m.plural = form_with(conn, lang, lemma, PLURAL_FORM_TAGS)?
                .map(|(form, article)| article.map_or(form.clone(), |a| format!("{a} {form}")));
        }
        out.push(m);
    }
    Ok(out)
}

/// Explanations written for a form itself ("Präteritum of gehen"), used when no
/// lemma could be found.
fn form_notes(
    conn: &Connection,
    lang: &str,
    word: &str,
    gloss_lang: &str,
) -> rusqlite::Result<Vec<Meaning>> {
    let mut q = conn.prepare_cached(
        "SELECT e.word, e.pos, g.text FROM entry e JOIN gloss g ON g.entry_id = e.id
         WHERE e.lang = ?1 AND e.word = ?2 AND e.form_of = 1 AND e.edition = ?3 ORDER BY e.id, g.ord",
    )?;
    let mut out: Vec<Meaning> = Vec::new();
    for s in spellings(word) {
        for row in q.query_map(params![lang, s, gloss_lang], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })? {
            let (w, pos, text) = row?;
            match out.iter_mut().find(|m| m.lemma == w && m.pos == pos) {
                Some(m) => m.glosses.push(text),
                None => out.push(Meaning {
                    lemma: w,
                    pos,
                    tags: Vec::new(),
                    ipa: None,
                    article: None,
                    plural: None,
                    form_tags: Vec::new(),
                    glosses: vec![text],
                    senses: Vec::new(),
                }),
            }
        }
    }
    Ok(out)
}

/// Whether any edition has an entry for the lemma as a word that can be a compound part.
fn is_content_word(conn: &Connection, lang: &str, lemma: &str) -> rusqlite::Result<bool> {
    let mut q =
        conn.prepare_cached("SELECT pos FROM entry WHERE lang = ?1 AND word = ?2 AND form_of = 0")?;
    let pos: Vec<String> = q
        .query_map(params![lang, lemma], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(pos.iter().any(|p| COMPOUND_POS.contains(&p.as_str())))
}

/// The spelling of a word that is a headword of the language's own edition and can
/// be a compound part.
fn part_headword(conn: &Connection, lang: &str, word: &str) -> rusqlite::Result<Option<String>> {
    let mut q = conn.prepare_cached(
        "SELECT pos FROM entry WHERE lang = ?1 AND edition = ?1 AND word = ?2 AND form_of = 0",
    )?;
    for s in spellings(word) {
        let pos: Vec<String> = q
            .query_map(params![lang, s], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        if pos.iter().any(|p| COMPOUND_POS.contains(&p.as_str())) {
            return Ok(Some(s));
        }
    }
    Ok(None)
}

/// What a short form stands for and the word to look up in its place:
/// "geht's" gives ("geht es", "geht"), "wär" gives ("wäre", "wäre").
fn short_form(
    conn: &Connection,
    lang: &str,
    word: &str,
) -> rusqlite::Result<Option<(String, String)>> {
    let Some(rules) = wordrules::rules_for(lang) else {
        return Ok(None);
    };
    let word = wordrules::normalize_apostrophes(word);
    let (stem, clitic) = match word.split_once(wordrules::APOSTROPHES[0]) {
        Some((stem, end)) => {
            let end = end.to_lowercase();
            match rules.clitics.iter().find(|(c, _)| *c == end) {
                Some((_, full)) => (stem.to_string(), Some(*full)),
                None => return Ok(None),
            }
        }
        None => (word.clone(), None),
    };
    if stem.is_empty() {
        return Ok(None);
    }
    // the stem as written only when an apostrophe was cut off, it has no entry otherwise
    let as_written = clitic.map(|_| stem.clone());
    let restored = rules.dropped_endings.iter().map(|e| format!("{stem}{e}"));
    for base in as_written.into_iter().chain(restored) {
        if !lemmas_of(conn, lang, &base)?.is_empty() {
            let expanded = clitic.map_or_else(|| base.clone(), |full| format!("{base} {full}"));
            return Ok(Some((expanded, base)));
        }
    }
    Ok(None)
}

/// A part of a compound found while splitting it.
struct Piece {
    text: String,
    lemma: String,
    /// how the text relates to the lemma, for the last part ("Kräfte" is plural of "Kraft")
    tags: Vec<Vec<String>>,
}

/// The headword a first part of a compound stands for: as written, without its
/// joining letters, or with a dropped ending put back ("Hilfs" is "Hilfe").
fn modifier_lemma(
    conn: &Connection,
    lang: &str,
    text: &str,
    rules: &LangRules,
) -> rusqlite::Result<Option<String>> {
    let mut candidates = vec![text.to_string()];
    for linker in rules.linkers {
        if let Some(stem) = text.strip_suffix(linker) {
            if stem.chars().count() >= MIN_COMPOUND_PART {
                candidates.push(stem.to_string());
                candidates.extend(rules.part_endings.iter().map(|e| format!("{stem}{e}")));
            }
        }
    }
    candidates.extend(rules.part_endings.iter().map(|e| format!("{text}{e}")));
    for c in candidates {
        if let Some(h) = part_headword(conn, lang, &c)? {
            return Ok(Some(h));
        }
    }
    Ok(None)
}

/// Splits a compound into known parts, trying the longest last part first, since
/// the last part carries the meaning and the inflection. `room` is how many parts
/// are still allowed.
fn split_compound(
    conn: &Connection,
    lang: &str,
    word: &str,
    rules: &LangRules,
    room: usize,
) -> rusqlite::Result<Option<Vec<Piece>>> {
    let chars: Vec<char> = word.chars().collect();
    if room < 2 || chars.len() < 2 * MIN_COMPOUND_PART {
        return Ok(None);
    }
    // a compound written with a capital is a noun, so its last part is one too
    let noun = starts_upper(word);
    for i in MIN_COMPOUND_PART..=chars.len() - MIN_COMPOUND_PART {
        let written: String = chars[i..].iter().collect();
        let head = if noun {
            capitalised(&written)
        } else {
            written.clone()
        };
        let mut last = None;
        for (lemma, tags) in lemmas_of(conn, lang, &head)? {
            if is_content_word(conn, lang, &lemma)? {
                last = Some((lemma, tags));
                break;
            }
        }
        let Some((head_lemma, tags)) = last else {
            continue;
        };
        let text: String = chars[..i].iter().collect();
        let last = Piece {
            text: written,
            lemma: head_lemma,
            tags,
        };
        if let Some(lemma) = modifier_lemma(conn, lang, &text, rules)? {
            let first = Piece {
                text,
                lemma,
                tags: Vec::new(),
            };
            return Ok(Some(vec![first, last]));
        }
        if let Some(mut pieces) = split_compound(conn, lang, &text, rules, room - 1)? {
            pieces.push(last);
            return Ok(Some(pieces));
        }
    }
    Ok(None)
}

/// The parts of a word written as a compound, in languages that write them.
fn compound_pieces(
    conn: &Connection,
    lang: &str,
    word: &str,
) -> rusqlite::Result<Option<Vec<Piece>>> {
    match wordrules::rules_for(lang) {
        Some(rules) if rules.compounds && word.chars().all(char::is_alphabetic) => {
            split_compound(conn, lang, word, rules, MAX_COMPOUND_PARTS)
        }
        _ => Ok(None),
    }
}

/// The first parts as written, then the last part's own form: "Superkräfte" has
/// the lemma "Superkraft".
fn compound_form(pieces: &[Piece], last_form: &str) -> String {
    let prefix: String = pieces[..pieces.len() - 1]
        .iter()
        .map(|p| p.text.as_str())
        .collect();
    format!("{prefix}{}", last_form.to_lowercase())
}

/// A few words of a lemma's meaning, for showing next to a compound part.
fn short_gloss(meanings: &[Meaning]) -> Option<String> {
    for m in meanings {
        if !m.glosses.is_empty() {
            return Some(m.glosses[..m.glosses.len().min(PART_GLOSS_ITEMS)].join("; "));
        }
        let mut tr: Vec<&str> = Vec::new();
        for t in m.senses.iter().flat_map(|s| &s.translations) {
            if !tr.contains(&t.as_str()) && tr.len() < PART_GLOSS_ITEMS {
                tr.push(t);
            }
        }
        if !tr.is_empty() {
            return Some(tr.join(", "));
        }
    }
    None
}

/// The compound with a meaning for each part, and the meanings of its last part.
fn compound_of(
    conn: &Connection,
    lang: &str,
    pieces: &[Piece],
    gloss_lang: &str,
) -> rusqlite::Result<(Compound, Vec<Meaning>)> {
    let mut parts = Vec::with_capacity(pieces.len());
    let mut last_meanings = Vec::new();
    for p in pieces {
        last_meanings = meaning_of(conn, lang, &p.lemma, &p.tags, gloss_lang)?;
        parts.push(Part {
            text: p.text.clone(),
            lemma: p.lemma.clone(),
            gloss: short_gloss(&last_meanings),
        });
    }
    let last = &pieces[pieces.len() - 1];
    let is_noun = last_meanings.iter().any(|m| m.pos == NOUN_POS);
    let article = last_meanings
        .iter()
        .find(|m| m.pos == NOUN_POS)
        .and_then(|m| m.article.clone());
    let plural = if is_noun {
        form_with(conn, lang, &last.lemma, PLURAL_FORM_TAGS)?.map(|(form, article)| {
            let w = compound_form(pieces, &form);
            article.map_or_else(|| w.clone(), |a| format!("{a} {w}"))
        })
    } else {
        None
    };
    let compound = Compound {
        lemma: compound_form(pieces, &last.lemma),
        article,
        plural,
        parts,
    };
    Ok((compound, last_meanings))
}

fn meanings_of_word(
    conn: &Connection,
    lang: &str,
    word: &str,
    gloss_lang: &str,
) -> rusqlite::Result<Vec<Meaning>> {
    let mut meanings = Vec::new();
    for (lemma, tags) in lemmas_of(conn, lang, word)? {
        meanings.extend(meaning_of(conn, lang, &lemma, &tags, gloss_lang)?);
    }
    Ok(meanings)
}

/// Whether the meanings say anything in the asked language.
fn explains(meanings: &[Meaning]) -> bool {
    short_gloss(meanings).is_some()
}

pub fn lookup_in(
    conn: &Connection,
    lang: &str,
    word: &str,
    gloss_lang: &str,
) -> rusqlite::Result<Lookup> {
    let mut found = Lookup {
        word: word.to_string(),
        expanded: None,
        base: None,
        compound: None,
        meanings: Vec::new(),
    };
    let expand = |found: &mut Lookup| -> rusqlite::Result<()> {
        if let Some((expanded, base)) = short_form(conn, lang, word)? {
            found.meanings = meanings_of_word(conn, lang, &base, gloss_lang)?;
            found.expanded = Some(expanded);
            found.base = Some(base);
        }
        Ok(())
    };
    // "geht's" is read as "geht es" before any entry for the short form itself,
    // which explains it only in German
    let contracted = wordrules::is_contracted(word);
    if contracted {
        expand(&mut found)?;
    }
    if found.meanings.is_empty() {
        found.meanings = meanings_of_word(conn, lang, word, gloss_lang)?;
    }
    if found.meanings.is_empty() {
        found.meanings = form_notes(conn, lang, word, gloss_lang)?;
    }
    if found.meanings.is_empty() && !contracted {
        expand(&mut found)?;
    }
    // a compound with no meaning in the asked language is explained by its parts
    if !explains(&found.meanings) {
        if let Some(pieces) = compound_pieces(conn, lang, word)? {
            let (compound, last_meanings) = compound_of(conn, lang, &pieces, gloss_lang)?;
            found.compound = Some(compound);
            if found.meanings.is_empty() {
                found.meanings = last_meanings;
            }
        }
    }
    Ok(found)
}

/// The lemma of a written word: its own, the one of its full form when it is a
/// short form, or the compound built from its parts.
fn lemma_of(conn: &Connection, lang: &str, word: &str) -> rusqlite::Result<Option<String>> {
    let first = |w: &str| -> rusqlite::Result<Option<String>> {
        Ok(lemmas_of(conn, lang, w)?.into_iter().next().map(|(l, _)| l))
    };
    let contracted = wordrules::is_contracted(word);
    if contracted {
        if let Some((_, base)) = short_form(conn, lang, word)? {
            return first(&base);
        }
    }
    if let Some(lemma) = first(word)? {
        return Ok(Some(lemma));
    }
    if !contracted {
        if let Some((_, base)) = short_form(conn, lang, word)? {
            return first(&base);
        }
    }
    Ok(compound_pieces(conn, lang, word)?.map(|p| compound_form(&p, &p[p.len() - 1].lemma)))
}

/// The lemma each written word most likely belongs to, for colouring words by
/// how well they are known. Words with no entry map to themselves in lower case.
pub fn lemmas_in(
    conn: &Connection,
    lang: &str,
    words: &[String],
) -> rusqlite::Result<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    for w in words {
        let lemma = lemma_of(conn, lang, w)?.unwrap_or_else(|| w.to_lowercase());
        out.insert(w.clone(), lemma);
    }
    Ok(out)
}

/// Runs `f` on the dictionary, or returns None while it is not ready.
pub fn with_dict<T>(
    f: impl FnOnce(&Connection) -> rusqlite::Result<T>,
) -> Option<rusqlite::Result<T>> {
    let conn = connection()?;
    let guard = conn.lock().unwrap();
    Some(f(&guard))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a dictionary from extract lines written as JSON, one per edition.
    fn dict(editions: &[(&str, &[&str])]) -> Connection {
        let dir = std::env::temp_dir().join(format!("pw-dict-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut conn = Connection::open_in_memory().unwrap();
        create_schema(&conn).unwrap();
        for (edition, lines) in editions {
            let file = dir.join(format!("{edition}.jsonl.gz"));
            let mut gz = flate2::write::GzEncoder::new(
                std::fs::File::create(&file).unwrap(),
                flate2::Compression::fast(),
            );
            for l in *lines {
                std::io::Write::write_all(
                    &mut gz,
                    format!("{}\n", l.replace('\n', " ")).as_bytes(),
                )
                .unwrap();
            }
            gz.finish().unwrap();
            import(&mut conn, edition, &file).unwrap();
        }
        finish(&conn).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        conn
    }

    const HAUS_DE: &str = r#"{"word":"Haus","lang_code":"de","pos":"noun","tags":["neuter"],"sounds":[{"ipa":"[haʊ̯s]"}],
        "senses":[{"glosses":["zu einem bestimmten Zweck erbautes Gebäude"]}],
        "translations":[{"lang_code":"pl","word":"dom","sense":"zu einem bestimmten Zweck erbautes Gebäude"},
                        {"lang_code":"en","word":"house","sense":"zu einem bestimmten Zweck erbautes Gebäude"}],
        "forms":[{"form":"Häuschen","tags":["diminutive"]},
                 {"form":"Haus","tags":["nominative","singular"],"article":"das"},
                 {"form":"Häuser","tags":["nominative","plural"],"article":"die"},
                 {"form":"Häusern","tags":["dative","plural"],"article":"den"}]}"#;
    const HAUS_PL: &str = r#"{"word":"Haus","lang_code":"de","pos":"noun","tags":["neuter"],"senses":[{"glosses":["dom"]},{"glosses":["firma"]}]}"#;
    const GING_DE: &str = r#"{"word":"ging","lang_code":"de","pos":"verb","senses":[{"glosses":["1. Person Singular Präteritum des Verbs gehen"],"tags":["form-of"],"form_of":[{"word":"gehen"}]}]}"#;
    const POLISH_WORD: &str =
        r#"{"word":"dom","lang_code":"pl","pos":"noun","senses":[{"glosses":["budynek"]}]}"#;
    const GING_PL: &str = r#"{"word":"ging","lang_code":"de","pos":"verb","senses":[{"glosses":["czas przeszły prosty (Präteritum) czasownika gehen"],"tags":["form-of"]}]}"#;

    #[test]
    fn an_inflected_form_finds_its_lemma_with_article_and_plural() {
        let conn = dict(&[("de", &[HAUS_DE, GING_DE, POLISH_WORD]), ("pl", &[HAUS_PL])]);
        let found = lookup_in(&conn, "de", "Häusern", "pl").unwrap();
        assert_eq!(found.meanings.len(), 1);
        let m = &found.meanings[0];
        assert_eq!(m.lemma, "Haus");
        assert_eq!(m.article.as_deref(), Some("das"));
        assert_eq!(m.plural.as_deref(), Some("die Häuser"));
        assert_eq!(
            m.form_tags,
            vec![vec!["dative".to_string(), "plural".to_string()]]
        );
        assert_eq!(m.glosses, vec!["dom", "firma"]);
        assert_eq!(m.senses[0].translations, vec!["dom"]);
        assert_eq!(m.ipa.as_deref(), Some("[haʊ̯s]"));
    }

    #[test]
    fn the_lemma_itself_has_no_form_note_and_the_diminutive_is_not_a_form() {
        let conn = dict(&[("de", &[HAUS_DE])]);
        let m = &lookup_in(&conn, "de", "haus", "en").unwrap().meanings[0];
        assert!(m.form_tags.is_empty(), "{:?}", m.form_tags);
        assert_eq!(m.senses[0].translations, vec!["house"]);
        assert!(lookup_in(&conn, "de", "Häuschen", "en")
            .unwrap()
            .meanings
            .is_empty());
    }

    #[test]
    fn a_form_of_entry_points_to_its_verb_and_other_languages_are_left_out() {
        let conn = dict(&[("de", &[HAUS_DE, GING_DE, POLISH_WORD]), ("pl", &[GING_PL])]);
        let lemmas =
            lemmas_in(&conn, "de", &["ging".into(), "Häuser".into(), "xyz".into()]).unwrap();
        assert_eq!(lemmas["ging"], "gehen");
        assert_eq!(lemmas["Häuser"], "Haus");
        assert_eq!(lemmas["xyz"], "xyz");
        assert!(lookup_in(&conn, "pl", "dom", "pl")
            .unwrap()
            .meanings
            .is_empty());
        // the form page of the German edition is not kept, the Polish one explains the form
        let n: i64 = conn
            .query_row(
                "SELECT count(*) FROM entry WHERE word = 'ging' AND edition = 'de'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 0);
        let ging = lookup_in(&conn, "de", "ging", "pl").unwrap();
        assert_eq!(
            ging.meanings[0].glosses,
            vec!["czas przeszły prosty (Präteritum) czasownika gehen"]
        );
    }

    const HAEUSER_PL: &str =
        r#"{"word":"Häuser","lang_code":"de","pos":"noun","senses":[{"glosses":["lm od: Haus"]}]}"#;
    const SCHNELL_DE: &str = r#"{"word":"schnell","lang_code":"de","pos":"adj","senses":[{"glosses":["eine hohe Geschwindigkeit habend"]}],
        "forms":[{"form":"schneller","tags":["comparative"]},
                 {"form":"schneller","tags":["positive","strong","nominative","masculine","singular"]},
                 {"form":"schneller","tags":["positive","mixed","nominative","masculine","singular"]},
                 {"form":"schneller","tags":["positive","strong","genitive","plural"]}]}"#;

    #[test]
    fn the_lemma_comes_before_another_edition_s_page_for_the_form() {
        let conn = dict(&[("de", &[HAUS_DE]), ("pl", &[HAEUSER_PL, HAUS_PL])]);
        let found = lookup_in(&conn, "de", "Häuser", "pl").unwrap();
        assert_eq!(found.meanings[0].lemma, "Haus");
        assert_eq!(found.meanings[1].glosses, vec!["lm od: Haus"]);
        assert_eq!(
            lemmas_in(&conn, "de", &["Häuser".into()]).unwrap()["Häuser"],
            "Haus"
        );
    }

    #[test]
    fn identical_forms_share_a_row_and_show_the_simplest_tags() {
        let conn = dict(&[("de", &[SCHNELL_DE])]);
        let rows: i64 = conn
            .query_row(
                "SELECT count(*) FROM form WHERE form = 'schneller'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(rows, 1);
        let m = &lookup_in(&conn, "de", "schneller", "pl").unwrap().meanings[0];
        assert_eq!(m.lemma, "schnell");
        assert_eq!(m.form_tags[0], vec!["comparative".to_string()]);
        assert_eq!(m.form_tags.len(), MAX_FORM_TAG_GROUPS);
        assert!(m.plural.is_none() && m.article.is_none());
    }
    const ZIEL_PL: &str =
        r#"{"word":"Ziel","lang_code":"de","pos":"noun","senses":[{"glosses":["cel"]}]}"#;
    const ZIEL_DE: &str = r#"{"word":"Ziel","lang_code":"de","pos":"noun","senses":[{"glosses":["Ort, den man erreichen will"]}],
        "forms":[{"form":"Ziel","tags":["nominative","singular"],"article":"das"}]}"#;
    const KALIBRIERUNG_DE: &str = r#"{"word":"Kalibrierung","lang_code":"de","pos":"noun","senses":[{"glosses":["das Kalibrieren"]}],
        "translations":[{"lang_code":"pl","word":"kalibracja","sense":"das Kalibrieren"}],
        "forms":[{"form":"Kalibrierung","tags":["nominative","singular"],"article":"die"},
                 {"form":"Kalibrierungen","tags":["nominative","plural"],"article":"die"}]}"#;
    const KRAFT_DE: &str = r#"{"word":"Kraft","lang_code":"de","pos":"noun","senses":[{"glosses":["Stärke"]}],
        "translations":[{"lang_code":"pl","word":"siła","sense":"Stärke"}],
        "forms":[{"form":"Kraft","tags":["nominative","singular"],"article":"die"},
                 {"form":"Kräfte","tags":["nominative","plural"],"article":"die"}]}"#;
    const SUPER_DE: &str =
        r#"{"word":"super","lang_code":"de","pos":"adj","senses":[{"glosses":["großartig"]}]}"#;
    const FRESSEN_DE: &str = r#"{"word":"fressen","lang_code":"de","pos":"verb","senses":[{"glosses":["Nahrung aufnehmen (Tiere)"]}]}"#;
    const FRESSE_DE: &str =
        r#"{"word":"Fresse","lang_code":"de","pos":"noun","senses":[{"glosses":["Mund (derb)"]}]}"#;
    const ORGIE_DE: &str = r#"{"word":"Orgie","lang_code":"de","pos":"noun","senses":[{"glosses":["Ausschweifung"]}],
        "forms":[{"form":"Orgien","tags":["nominative","plural"]}]}"#;
    const KRAEFTEN_DE: &str = r#"{"word":"kräften","lang_code":"de","pos":"verb","senses":[{"glosses":["stärken"]}],
        "forms":[{"form":"kräfte","tags":["first-person","singular","present"]}]}"#;
    const HILFE_DE: &str = r#"{"word":"Hilfe","lang_code":"de","pos":"noun","senses":[{"glosses":["Unterstützung"]}],
        "forms":[{"form":"Hilfe","tags":["nominative","singular"],"article":"die"}]}"#;
    const TRAINER_DE: &str = r#"{"word":"Trainer","lang_code":"de","pos":"noun","senses":[{"glosses":["jemand, der trainiert"]}]}"#;
    const GEHEN_DE: &str = r#"{"word":"gehen","lang_code":"de","pos":"verb","senses":[{"glosses":["sich zu Fuß fortbewegen"]}],
        "translations":[{"lang_code":"pl","word":"iść","sense":"sich zu Fuß fortbewegen"}],
        "forms":[{"form":"geht","tags":["third-person","singular","present"]}]}"#;
    const HABEN_DE: &str = r#"{"word":"haben","lang_code":"de","pos":"verb","senses":[{"glosses":["besitzen"]}],
        "forms":[{"form":"habe","tags":["first-person","singular","present"]}]}"#;

    #[test]
    fn a_compound_is_explained_by_its_parts() {
        let conn = dict(&[("de", &[ZIEL_DE, KALIBRIERUNG_DE]), ("pl", &[ZIEL_PL])]);
        let found = lookup_in(&conn, "de", "Zielkalibrierung", "pl").unwrap();
        let c = found.compound.expect("compound");
        assert_eq!(c.lemma, "Zielkalibrierung");
        assert_eq!(c.article.as_deref(), Some("die"));
        assert_eq!(c.plural.as_deref(), Some("die Zielkalibrierungen"));
        let parts: Vec<(&str, Option<&str>)> = c
            .parts
            .iter()
            .map(|p| (p.lemma.as_str(), p.gloss.as_deref()))
            .collect();
        assert_eq!(
            parts,
            vec![("Ziel", Some("cel")), ("Kalibrierung", Some("kalibracja"))]
        );
        assert_eq!(found.meanings[0].lemma, "Kalibrierung");
    }

    const MAN_DE: &str = r#"{"word":"man","lang_code":"de","pos":"pron","senses":[{"glosses":["eine unbestimmte Person"]}]}"#;
    const ALFRED_DE: &str = r#"{"word":"Alfred","lang_code":"de","pos":"name","senses":[{"glosses":["männlicher Vorname"]}],
        "forms":[{"form":"Fredi","tags":["nominative","singular"]}]}"#;
    const RATE_DE: &str = r#"{"word":"Rate","lang_code":"de","pos":"noun","senses":[{"glosses":["Anteil"]}],
        "translations":[{"lang_code":"pl","word":"wskaźnik","sense":"Anteil"}]}"#;
    const KRIMINALITAET_DE: &str = r#"{"word":"Kriminalität","lang_code":"de","pos":"noun","senses":[{"glosses":["Straftaten"]}],
        "translations":[{"lang_code":"pl","word":"przestępczość","sense":"Straftaten"}]}"#;
    const KRIMINALITAETSRATE_DE: &str = r#"{"word":"Kriminalitätsrate","lang_code":"de","pos":"noun","senses":[{"glosses":["Anteil der Straftaten"]}]}"#;

    #[test]
    fn names_and_pronouns_are_not_compound_parts() {
        let conn = dict(&[("de", &[MAN_DE, ALFRED_DE])]);
        let lemmas = lemmas_in(&conn, "de", &["Manfredi".into()]).unwrap();
        assert_eq!(lemmas["Manfredi"], "manfredi");
    }

    #[test]
    fn a_compound_with_no_translation_is_still_split() {
        let conn = dict(&[("de", &[RATE_DE, KRIMINALITAET_DE, KRIMINALITAETSRATE_DE])]);
        let found = lookup_in(&conn, "de", "Kriminalitätsrate", "pl").unwrap();
        let glosses: Vec<Option<&str>> = found
            .compound
            .as_ref()
            .unwrap()
            .parts
            .iter()
            .map(|p| p.gloss.as_deref())
            .collect();
        assert_eq!(glosses, vec![Some("przestępczość"), Some("wskaźnik")]);
        assert_eq!(found.meanings[0].lemma, "Kriminalitätsrate");
        // a word explained in the asked language is not split
        let rate = lookup_in(&conn, "de", "Rate", "pl").unwrap();
        assert!(rate.compound.is_none());
    }

    #[test]
    fn compound_parts_lose_joining_letters_and_the_last_part_its_inflection() {
        let conn = dict(&[(
            "de",
            &[
                KRAFT_DE,
                SUPER_DE,
                HILFE_DE,
                TRAINER_DE,
                HAUS_DE,
                FRESSEN_DE,
                FRESSE_DE,
                ORGIE_DE,
                KRAEFTEN_DE,
            ],
        )]);
        let lemmas = lemmas_in(
            &conn,
            "de",
            &[
                "Superkräfte".into(),
                "Hilfstrainer".into(),
                "Manfredi".into(),
                "Fressorgien".into(),
            ],
        )
        .unwrap();
        assert_eq!(lemmas["Superkräfte"], "Superkraft");
        assert_eq!(lemmas["Fressorgien"], "Fressorgie");
        assert_eq!(lemmas["Hilfstrainer"], "Hilfstrainer");
        assert_eq!(lemmas["Manfredi"], "manfredi");
        let c = lookup_in(&conn, "de", "Hilfstrainer", "pl")
            .unwrap()
            .compound
            .unwrap();
        assert_eq!(c.parts[0].text, "Hilfs");
        assert_eq!(c.parts[0].lemma, "Hilfe");
        let fress = lookup_in(&conn, "de", "Fressorgien", "pl")
            .unwrap()
            .compound
            .unwrap();
        assert_eq!(fress.parts[0].lemma, "fressen");
        let kraft = lookup_in(&conn, "de", "Superkräfte", "pl").unwrap();
        assert_eq!(
            kraft.meanings[0].form_tags,
            vec![vec!["nominative".to_string(), "plural".to_string()]]
        );
    }

    #[test]
    fn short_forms_are_read_as_the_full_words() {
        // Wiktionary keeps "gehts" as an abbreviation, explained only in German
        const GEHTS_DE: &str = r#"{"word":"gehts","lang_code":"de","pos":"abbrev","senses":[{"glosses":["geht es"]}],
            "forms":[{"form":"geht’s","tags":["alternative"]}]}"#;
        let conn = dict(&[("de", &[GEHEN_DE, HABEN_DE, GEHTS_DE])]);
        let gehts = lookup_in(&conn, "de", "geht\u{2019}s", "pl").unwrap();
        assert_eq!(gehts.expanded.as_deref(), Some("geht es"));
        assert_eq!(gehts.base.as_deref(), Some("geht"));
        assert_eq!(gehts.meanings[0].lemma, "gehen");
        assert_eq!(gehts.meanings[0].senses[0].translations, vec!["iść"]);
        let hab = lookup_in(&conn, "de", "hab", "pl").unwrap();
        assert_eq!(hab.expanded.as_deref(), Some("habe"));
        let lemmas = lemmas_in(&conn, "de", &["geht's".into(), "hab".into()]).unwrap();
        assert_eq!(lemmas["geht's"], "gehen");
        assert_eq!(lemmas["hab"], "haben");
        assert!(lookup_in(&conn, "de", "geht'x", "pl")
            .unwrap()
            .meanings
            .is_empty());
    }
}

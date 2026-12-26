//! Learning a language from what you watch: a dictionary for subtitle words, how
//! well each word is known, and flashcards cut from the scene a word came from,
//! scheduled with FSRS.

pub mod dict;
mod wordrules;

use crate::{middleware::AuthUser, AppState};
use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Extension, Json, Router,
};
use chrono::{DateTime, SecondsFormat, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Languages that can be learned (ISO 639-1). The dictionary keeps entries for
/// these only; explanations can be in any language a Wiktionary edition covers.
pub const LEARN_LANGS: &[&str] = &["de"];
/// Languages explanations are shown in (ISO 639-1). Word translations into other
/// languages are left out of the dictionary.
pub const EXPLAIN_LANGS: &[&str] = &["pl", "en", "de"];
/// Folder under the media root for card audio and stills.
const CARD_MEDIA_DIR: &str = "learn";
/// Audio kept before and after the subtitle line on a card.
const CARD_AUDIO_PAD_SECS: f64 = 0.4;
/// Longest line a card can be cut from.
const MAX_CARD_SECS: f64 = 30.0;
const CARD_AUDIO_BITRATE: &str = "96k";
const CARD_IMAGE_HEIGHT: u32 = 360;
/// A word counts as known once its card is not due again for this many days.
const KNOWN_AFTER_DAYS: i64 = 21;
/// Most words one analyze request may ask about.
const MAX_ANALYZE_WORDS: usize = 400;
/// Longest text accepted in a card's sentence and translation fields.
const MAX_TEXT_LEN: usize = 1000;
const MAX_DUE_CARDS: i64 = 200;

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum WordStatus {
    New,
    Learning,
    Known,
    Ignored,
}

impl WordStatus {
    fn as_str(self) -> &'static str {
        match self {
            WordStatus::New => "new",
            WordStatus::Learning => "learning",
            WordStatus::Known => "known",
            WordStatus::Ignored => "ignored",
        }
    }
}

pub fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS learn_words (
            user_id    TEXT NOT NULL,
            lang       TEXT NOT NULL,
            lemma      TEXT NOT NULL,
            status     TEXT NOT NULL,
            updated_at TEXT NOT NULL DEFAULT (datetime('now')),
            PRIMARY KEY (user_id, lang, lemma)
        );

        CREATE TABLE IF NOT EXISTS learn_cards (
            id          TEXT PRIMARY KEY,
            user_id     TEXT NOT NULL,
            lang        TEXT NOT NULL,
            lemma       TEXT NOT NULL,
            headword    TEXT,
            word        TEXT NOT NULL,
            sentence    TEXT NOT NULL,
            translation TEXT,
            meaning     TEXT,
            media_id    TEXT,
            episode_id  TEXT,
            start_sec   REAL,
            end_sec     REAL,
            audio_path  TEXT,
            image_path  TEXT,
            fsrs        TEXT NOT NULL,
            due         TEXT NOT NULL,
            created_at  TEXT NOT NULL DEFAULT (datetime('now'))
        );

        CREATE INDEX IF NOT EXISTS idx_learn_cards_due ON learn_cards(user_id, lang, due);",
    )
}

pub fn routes(state: Arc<AppState>) -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/learn/status", get(status))
        .route("/api/learn/lookup", get(lookup))
        .route("/api/learn/analyze", post(analyze))
        .route("/api/learn/words", get(list_words).put(set_word))
        .route("/api/learn/cards", get(list_cards).post(create_card))
        .route("/api/learn/cards/{id}", axum::routing::delete(delete_card))
        .route("/api/learn/cards/{id}/review", post(review_card))
        .route("/api/learn/cards/{id}/audio", get(card_audio))
        .route("/api/learn/cards/{id}/image", get(card_image))
        .layer(axum::middleware::from_fn_with_state(
            state,
            crate::middleware::require_auth,
        ))
}

fn err(status: StatusCode, msg: &str) -> Response {
    (status, msg.to_string()).into_response()
}

fn db_err(e: impl std::fmt::Display) -> Response {
    crate::pe!("[learn] db: {e}");
    err(StatusCode::INTERNAL_SERVER_ERROR, "db error")
}

/// The learned language for a code in any spelling, if it can be learned.
fn learn_lang(code: &str) -> Option<&'static str> {
    crate::lang::iso1_code(code).filter(|c| LEARN_LANGS.contains(c))
}

fn ts(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Secs, true)
}

#[derive(Serialize)]
struct StatusResp {
    dictionary: dict::DictState,
    langs: &'static [&'static str],
    attribution: &'static str,
}

async fn status() -> Json<StatusResp> {
    Json(StatusResp {
        dictionary: dict::state(),
        langs: LEARN_LANGS,
        attribution: dict::ATTRIBUTION,
    })
}

/// The dictionary answer while it is not built yet.
fn not_ready() -> Response {
    let msg = match dict::state() {
        dict::DictState::Failed => "dictionary unavailable",
        _ => "dictionary is being built",
    };
    err(StatusCode::SERVICE_UNAVAILABLE, msg)
}

#[derive(Deserialize)]
struct LookupQuery {
    lang: String,
    word: String,
    gloss: String,
}

async fn lookup(Query(q): Query<LookupQuery>) -> Response {
    let Some(lang) = learn_lang(&q.lang) else {
        return err(StatusCode::UNPROCESSABLE_ENTITY, "language not supported");
    };
    let gloss = crate::lang::iso1_code(&q.gloss).unwrap_or(lang).to_string();
    let word = q.word.trim().to_string();
    let res = tokio::task::spawn_blocking(move || {
        dict::with_dict(|c| dict::lookup_in(c, lang, &word, &gloss))
    })
    .await;
    match res {
        Ok(Some(Ok(found))) => Json(found).into_response(),
        Ok(Some(Err(e))) => db_err(e),
        Ok(None) => not_ready(),
        Err(e) => db_err(e),
    }
}

#[derive(Deserialize)]
struct AnalyzeReq {
    lang: String,
    words: Vec<String>,
}

#[derive(Serialize)]
struct AnalyzeResp {
    /// written word -> lemma
    lemmas: std::collections::BTreeMap<String, String>,
}

async fn analyze(Json(req): Json<AnalyzeReq>) -> Response {
    let Some(lang) = learn_lang(&req.lang) else {
        return err(StatusCode::UNPROCESSABLE_ENTITY, "language not supported");
    };
    if req.words.len() > MAX_ANALYZE_WORDS {
        return err(StatusCode::PAYLOAD_TOO_LARGE, "too many words");
    }
    let words = req.words;
    let res =
        tokio::task::spawn_blocking(move || dict::with_dict(|c| dict::lemmas_in(c, lang, &words)))
            .await;
    match res {
        Ok(Some(Ok(lemmas))) => Json(AnalyzeResp { lemmas }).into_response(),
        Ok(Some(Err(e))) => db_err(e),
        Ok(None) => not_ready(),
        Err(e) => db_err(e),
    }
}

#[derive(Deserialize)]
struct LangQuery {
    lang: String,
    #[serde(default)]
    due: bool,
}

#[derive(Serialize)]
struct WordRow {
    lemma: String,
    status: WordStatus,
}

fn parse_status(s: &str) -> WordStatus {
    match s {
        "learning" => WordStatus::Learning,
        "known" => WordStatus::Known,
        "ignored" => WordStatus::Ignored,
        _ => WordStatus::New,
    }
}

async fn list_words(
    State(state): State<Arc<AppState>>,
    Extension(auth): Extension<AuthUser>,
    Query(q): Query<LangQuery>,
) -> Response {
    let Some(lang) = learn_lang(&q.lang) else {
        return err(StatusCode::UNPROCESSABLE_ENTITY, "language not supported");
    };
    let db = state.db.lock().await;
    let rows = db
        .conn()
        .prepare_cached("SELECT lemma, status FROM learn_words WHERE user_id = ?1 AND lang = ?2")
        .and_then(|mut s| {
            s.query_map(params![auth.id, lang], |r| {
                Ok(WordRow {
                    lemma: r.get(0)?,
                    status: parse_status(&r.get::<_, String>(1)?),
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()
        });
    match rows {
        Ok(rows) => Json(rows).into_response(),
        Err(e) => db_err(e),
    }
}

fn store_word_status(
    conn: &Connection,
    user: &str,
    lang: &str,
    lemma: &str,
    status: WordStatus,
) -> rusqlite::Result<()> {
    if status == WordStatus::New {
        conn.execute(
            "DELETE FROM learn_words WHERE user_id = ?1 AND lang = ?2 AND lemma = ?3",
            params![user, lang, lemma],
        )?;
    } else {
        conn.execute(
            "INSERT INTO learn_words (user_id, lang, lemma, status) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(user_id, lang, lemma) DO UPDATE SET status = excluded.status, updated_at = datetime('now')",
            params![user, lang, lemma, status.as_str()],
        )?;
    }
    Ok(())
}

#[derive(Deserialize)]
struct SetWordReq {
    lang: String,
    lemma: String,
    status: WordStatus,
}

async fn set_word(
    State(state): State<Arc<AppState>>,
    Extension(auth): Extension<AuthUser>,
    Json(req): Json<SetWordReq>,
) -> Response {
    let Some(lang) = learn_lang(&req.lang) else {
        return err(StatusCode::UNPROCESSABLE_ENTITY, "language not supported");
    };
    let lemma = req.lemma.trim();
    if lemma.is_empty() || lemma.len() > MAX_TEXT_LEN {
        return err(StatusCode::BAD_REQUEST, "bad word");
    }
    let db = state.db.lock().await;
    match store_word_status(db.conn(), &auth.id, lang, lemma, req.status) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => db_err(e),
    }
}

#[derive(Serialize)]
struct CardResp {
    id: String,
    lang: String,
    lemma: String,
    /// the lemma as shown, with article and plural ("das Haus · die Häuser")
    headword: Option<String>,
    word: String,
    sentence: String,
    translation: Option<String>,
    meaning: Option<String>,
    media_id: Option<String>,
    episode_id: Option<String>,
    start: Option<f64>,
    has_audio: bool,
    has_image: bool,
    due: String,
    reps: i32,
    /// seconds until the card would be due again after each answer, again..easy
    intervals: [i64; 4],
}

const RATINGS: [rs_fsrs::Rating; 4] = [
    rs_fsrs::Rating::Again,
    rs_fsrs::Rating::Hard,
    rs_fsrs::Rating::Good,
    rs_fsrs::Rating::Easy,
];

fn scheduler() -> rs_fsrs::FSRS {
    rs_fsrs::FSRS::default()
}

fn intervals(card: &rs_fsrs::Card, now: DateTime<Utc>) -> [i64; 4] {
    let fsrs = scheduler();
    RATINGS.map(|r| {
        (fsrs.next(card.clone(), now, r).card.due - now)
            .num_seconds()
            .max(0)
    })
}

fn card_row(r: &rusqlite::Row, now: DateTime<Utc>) -> rusqlite::Result<CardResp> {
    let fsrs: String = r.get("fsrs")?;
    let card: rs_fsrs::Card = serde_json::from_str(&fsrs).unwrap_or_else(|_| rs_fsrs::Card::new());
    Ok(CardResp {
        id: r.get("id")?,
        lang: r.get("lang")?,
        lemma: r.get("lemma")?,
        headword: r.get("headword")?,
        word: r.get("word")?,
        sentence: r.get("sentence")?,
        translation: r.get("translation")?,
        meaning: r.get("meaning")?,
        media_id: r.get("media_id")?,
        episode_id: r.get("episode_id")?,
        start: r.get("start_sec")?,
        has_audio: r.get::<_, Option<String>>("audio_path")?.is_some(),
        has_image: r.get::<_, Option<String>>("image_path")?.is_some(),
        due: r.get("due")?,
        reps: card.reps,
        intervals: intervals(&card, now),
    })
}

async fn list_cards(
    State(state): State<Arc<AppState>>,
    Extension(auth): Extension<AuthUser>,
    Query(q): Query<LangQuery>,
) -> Response {
    let Some(lang) = learn_lang(&q.lang) else {
        return err(StatusCode::UNPROCESSABLE_ENTITY, "language not supported");
    };
    let now = Utc::now();
    let db = state.db.lock().await;
    let conn = db.conn();
    let rows = if q.due {
        conn.prepare_cached(
            "SELECT * FROM learn_cards WHERE user_id = ?1 AND lang = ?2 AND due <= ?3 ORDER BY due LIMIT ?4",
        )
        .and_then(|mut s| {
            s.query_map(params![auth.id, lang, ts(now), MAX_DUE_CARDS], |r| card_row(r, now))?
                .collect::<rusqlite::Result<Vec<_>>>()
        })
    } else {
        conn.prepare_cached(
            "SELECT * FROM learn_cards WHERE user_id = ?1 AND lang = ?2 ORDER BY created_at DESC",
        )
        .and_then(|mut s| {
            s.query_map(params![auth.id, lang], |r| card_row(r, now))?
                .collect::<rusqlite::Result<Vec<_>>>()
        })
    };
    match rows {
        Ok(rows) => Json(rows).into_response(),
        Err(e) => db_err(e),
    }
}

#[derive(Deserialize)]
struct CreateCardReq {
    lang: String,
    lemma: String,
    headword: Option<String>,
    word: String,
    sentence: String,
    translation: Option<String>,
    meaning: Option<String>,
    media_id: Option<String>,
    episode_id: Option<String>,
    start: Option<f64>,
    end: Option<f64>,
    #[serde(default)]
    audio_track: u32,
}

fn too_long(s: &Option<String>) -> bool {
    s.as_ref().is_some_and(|s| s.len() > MAX_TEXT_LEN)
}

async fn create_card(
    State(state): State<Arc<AppState>>,
    Extension(auth): Extension<AuthUser>,
    Json(req): Json<CreateCardReq>,
) -> Response {
    let Some(lang) = learn_lang(&req.lang) else {
        return err(StatusCode::UNPROCESSABLE_ENTITY, "language not supported");
    };
    let (lemma, word, sentence) = (req.lemma.trim(), req.word.trim(), req.sentence.trim());
    if lemma.is_empty()
        || word.is_empty()
        || sentence.is_empty()
        || sentence.len() > MAX_TEXT_LEN
        || too_long(&req.translation)
        || too_long(&req.meaning)
        || too_long(&req.headword)
    {
        return err(StatusCode::BAD_REQUEST, "bad card");
    }
    let clip = match (req.start, req.end) {
        (Some(s), Some(e)) if s >= 0.0 && e > s && e - s <= MAX_CARD_SECS => Some((s, e)),
        _ => None,
    };
    let id = uuid::Uuid::new_v4().to_string();
    let now = Utc::now();
    let card = rs_fsrs::Card::new();
    let fsrs = serde_json::to_string(&card).unwrap_or_default();
    {
        let db = state.db.lock().await;
        let conn = db.conn();
        let res = conn
            .execute(
                "INSERT INTO learn_cards (id, user_id, lang, lemma, headword, word, sentence, translation, meaning,
                    media_id, episode_id, start_sec, end_sec, fsrs, due)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                params![
                    id,
                    auth.id,
                    lang,
                    lemma,
                    req.headword,
                    word,
                    sentence,
                    req.translation,
                    req.meaning,
                    req.media_id,
                    req.episode_id,
                    clip.map(|c| c.0),
                    clip.map(|c| c.1),
                    fsrs,
                    ts(now)
                ],
            )
            .and_then(|_| store_word_status(conn, &auth.id, lang, lemma, WordStatus::Learning));
        if let Err(e) = res {
            return db_err(e);
        }
    }
    let stream_id = req.episode_id.or(req.media_id);
    if let (Some((start, end)), Some(stream_id)) = (clip, stream_id) {
        let state = state.clone();
        let id = id.clone();
        let track = req.audio_track;
        tokio::spawn(
            async move { cut_card_media(&state, &id, &stream_id, track, start, end).await },
        );
    }
    Json(serde_json::json!({ "id": id })).into_response()
}

fn card_media_dir(state: &AppState) -> std::path::PathBuf {
    std::path::Path::new(&state.media_root).join(CARD_MEDIA_DIR)
}

/// Cuts the line's audio and a still from the middle of it for a card.
async fn cut_card_media(
    state: &AppState,
    id: &str,
    stream_id: &str,
    track: u32,
    start: f64,
    end: f64,
) {
    let src = match crate::clips::video_file(state, stream_id).await {
        Ok(p) => p,
        Err(why) => {
            crate::pe!("[learn] card {id}: {why}");
            return;
        }
    };
    let dir = card_media_dir(state);
    let _ = std::fs::create_dir_all(&dir);
    let (audio_name, image_name) = (format!("{id}.m4a"), format!("{id}.jpg"));
    let (audio, image) = (dir.join(&audio_name), dir.join(&image_name));
    let from = (start - CARD_AUDIO_PAD_SECS).max(0.0);
    let span = end - from + CARD_AUDIO_PAD_SECS;
    let middle = (start + end) / 2.0;
    let (audio_c, image_c) = (audio.clone(), image.clone());
    let res = tokio::task::spawn_blocking(move || {
        (
            crate::ffmpeg::cut_audio(&src, track, from, span, CARD_AUDIO_BITRATE, &audio_c),
            crate::ffmpeg::grab_frame(&src, middle, CARD_IMAGE_HEIGHT, &image_c),
        )
    })
    .await;
    let Ok((audio_res, image_res)) = res else {
        return;
    };
    let rel = |name: &str| format!("{CARD_MEDIA_DIR}/{name}");
    let audio_rel = match audio_res {
        Ok(()) => Some(rel(&audio_name)),
        Err(e) => {
            crate::pe!("[learn] card {id}: {e}");
            None
        }
    };
    let image_rel = match image_res {
        Ok(()) => Some(rel(&image_name)),
        Err(e) => {
            crate::pe!("[learn] card {id}: {e}");
            None
        }
    };
    let db = state.db.lock().await;
    let updated = db
        .conn()
        .execute(
            "UPDATE learn_cards SET audio_path = ?2, image_path = ?3 WHERE id = ?1",
            params![id, audio_rel, image_rel],
        )
        .unwrap_or(0);
    if updated == 0 {
        // the card was deleted while its media was cut
        let _ = std::fs::remove_file(&audio);
        let _ = std::fs::remove_file(&image);
    }
}

fn owned_card_paths(
    conn: &Connection,
    id: &str,
    user: &str,
) -> rusqlite::Result<Option<(Option<String>, Option<String>)>> {
    conn.query_row(
        "SELECT audio_path, image_path FROM learn_cards WHERE id = ?1 AND user_id = ?2",
        params![id, user],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
}

async fn delete_card(
    State(state): State<Arc<AppState>>,
    Extension(auth): Extension<AuthUser>,
    Path(id): Path<String>,
) -> Response {
    let db = state.db.lock().await;
    let paths = match owned_card_paths(db.conn(), &id, &auth.id) {
        Ok(Some(p)) => p,
        Ok(None) => return err(StatusCode::NOT_FOUND, "not found"),
        Err(e) => return db_err(e),
    };
    if let Err(e) = db
        .conn()
        .execute("DELETE FROM learn_cards WHERE id = ?1", params![id])
    {
        return db_err(e);
    }
    for rel in [paths.0, paths.1].into_iter().flatten() {
        let _ = std::fs::remove_file(std::path::Path::new(&state.media_root).join(rel));
    }
    StatusCode::NO_CONTENT.into_response()
}

#[derive(Deserialize)]
struct ReviewReq {
    /// 1 again, 2 hard, 3 good, 4 easy
    rating: u8,
}

async fn review_card(
    State(state): State<Arc<AppState>>,
    Extension(auth): Extension<AuthUser>,
    Path(id): Path<String>,
    Json(req): Json<ReviewReq>,
) -> Response {
    let Some(rating) = (req.rating as usize)
        .checked_sub(1)
        .and_then(|i| RATINGS.get(i))
        .copied()
    else {
        return err(StatusCode::BAD_REQUEST, "rating must be 1-4");
    };
    let db = state.db.lock().await;
    let conn = db.conn();
    let row: Option<(String, String, String)> = match conn
        .query_row(
            "SELECT fsrs, lang, lemma FROM learn_cards WHERE id = ?1 AND user_id = ?2",
            params![id, auth.id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
    {
        Ok(r) => r,
        Err(e) => return db_err(e),
    };
    let Some((fsrs, lang, lemma)) = row else {
        return err(StatusCode::NOT_FOUND, "not found");
    };
    let card: rs_fsrs::Card = serde_json::from_str(&fsrs).unwrap_or_else(|_| rs_fsrs::Card::new());
    let now = Utc::now();
    let next = scheduler().next(card, now, rating).card;
    let res = conn
        .execute(
            "UPDATE learn_cards SET fsrs = ?2, due = ?3 WHERE id = ?1",
            params![
                id,
                serde_json::to_string(&next).unwrap_or_default(),
                ts(next.due)
            ],
        )
        .and_then(|_| {
            if next.scheduled_days >= KNOWN_AFTER_DAYS {
                store_word_status(conn, &auth.id, &lang, &lemma, WordStatus::Known)
            } else {
                Ok(())
            }
        });
    match res {
        Ok(_) => Json(serde_json::json!({ "due": ts(next.due) })).into_response(),
        Err(e) => db_err(e),
    }
}

async fn card_file(
    state: &AppState,
    user: &str,
    id: &str,
    headers: &HeaderMap,
    audio: bool,
) -> Response {
    let paths = {
        let db = state.db.lock().await;
        owned_card_paths(db.conn(), id, user)
    };
    let rel = match paths {
        Ok(Some((a, i))) => {
            if audio {
                a
            } else {
                i
            }
        }
        Ok(None) => None,
        Err(e) => return db_err(e),
    };
    let Some(rel) = rel else {
        return err(StatusCode::NOT_FOUND, "not found");
    };
    let path = std::path::Path::new(&state.media_root).join(rel);
    let ctype = if audio { "audio/mp4" } else { "image/jpeg" };
    crate::clips::serve_file(&path, headers, ctype).await
}

async fn card_audio(
    State(state): State<Arc<AppState>>,
    Extension(auth): Extension<AuthUser>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    card_file(&state, &auth.id, &id, &headers, true).await
}

async fn card_image(
    State(state): State<Arc<AppState>>,
    Extension(auth): Extension<AuthUser>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    card_file(&state, &auth.id, &id, &headers, false).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_card_is_due_now_and_good_waits_longer_than_again() {
        let now = Utc::now();
        let iv = intervals(&rs_fsrs::Card::new(), now);
        assert!(iv[0] <= iv[1] && iv[1] <= iv[2] && iv[2] <= iv[3], "{iv:?}");
        let card = rs_fsrs::Card::new();
        let json = serde_json::to_string(&card).unwrap();
        let back: rs_fsrs::Card = serde_json::from_str(&json).unwrap();
        assert_eq!(back.reps, card.reps);
    }

    #[test]
    fn word_status_round_trips_and_new_removes_the_row() {
        let conn = Connection::open_in_memory().unwrap();
        migrate(&conn).unwrap();
        store_word_status(&conn, "u", "de", "Haus", WordStatus::Learning).unwrap();
        store_word_status(&conn, "u", "de", "Haus", WordStatus::Known).unwrap();
        let s: String = conn
            .query_row(
                "SELECT status FROM learn_words WHERE lemma = 'Haus'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(parse_status(&s), WordStatus::Known);
        store_word_status(&conn, "u", "de", "Haus", WordStatus::New).unwrap();
        let n: i64 = conn
            .query_row("SELECT count(*) FROM learn_words", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
        assert_eq!(learn_lang("ger"), Some("de"));
        assert_eq!(learn_lang("pol"), None);
    }
}

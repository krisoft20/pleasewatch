use crate::AppState;
use axum::{
    body::Body,
    extract::{Multipart, Path as AxPath, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::{
    net::{IpAddr, SocketAddr},
    path::Path,
    sync::Arc,
    time::Duration,
};

const MAX_FETCHED_SUBTITLE_BYTES: usize = 16 * 1024 * 1024;
const MAX_SUBTITLE_REDIRECTS: usize = 5;
const SUBTITLE_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const SUBTITLE_REQUEST_TIMEOUT: Duration = Duration::from_secs(120);
const SUBTITLE_FETCH_DEADLINE: Duration = Duration::from_secs(180);
const SUBTITLE_TRANSLATE_DEADLINE: Duration = Duration::from_secs(600);
/// Language asked of the AI translation when the request names none we know.
const AI_TRANSLATE_FALLBACK_LANG: &str = "eng";

/// pw-whisper-sync (backend/scripts) and what it hands back.
pub const WHISPER_SYNC_BIN: &str = "pw-whisper-sync";
pub const ALASS_BIN: &str = "alass";
pub const FFSUBSYNC_BIN: &str = "ffsubsync";
const WHISPER_LOG_PREFIX: &str = "[pw-whisper]";
const WHISPER_EXIT_SYNCED: i32 = 0;
const WHISPER_EXIT_OTHER_LANGUAGE: i32 = 4;
const WHISPER_EXIT_ALREADY_RIGHT: i32 = 7;
/// Folder under the media root for the saved transcripts.
const WHISPER_CACHE_DIR: &str = "whisper";
/// Seconds around a cue in which a spoken word still counts as on screen
/// (the same PAD as in pw-whisper-sync).
const ON_SCREEN_PAD: f64 = 0.15;
/// Share of the target's lines a reference needs, forced subtitles have only a few.
const MIN_REFERENCE_SHARE: f64 = 0.5;
const MAX_REFERENCES: usize = 3;
/// Language assumed for a video with no language given on any audio track.
const UNTAGGED_AUDIO_LANG: &str = "eng";
/// Share of lines a sync may move before the start of the video, room for a recap.
const MAX_CUT_SHARE: f64 = 0.1;
/// Most seconds a sync may move a line (the same MAX_SHIFT as in pw-whisper-sync).
const MAX_SYNC_SHIFT: f64 = 900.0;
/// Limits for "the same dialogue", measured on 400 stored files. Right files score about
/// 0.7 in both, another episode at most 0.15 in shared starts and 0.48 in overlap.
const MIN_SHARED_STARTS: f64 = 0.2;
const MIN_OVERLAP: f64 = 0.6;
/// The same for a transcript: right files from 0.5, another episode at most 0.4.
const MIN_SPEECH_OVERLAP: f64 = 0.45;
/// Seconds a spoken word lasts, a transcript has only the start.
const SPOKEN_WORD: f64 = 0.4;
/// Seconds two lines may start apart and still count as the same moment.
const SAME_START: f64 = 0.3;
/// Shifts in seconds giving the share of starts shared by chance.
const CHANCE_SHIFTS: [f64; 8] = [5.0, 9.0, 14.0, 20.0, 27.0, 35.0, 44.0, 54.0];
/// Steps per second of the on-screen timeline.
const TIMELINE_RATE: f64 = 10.0;
/// Files tried for the episode asked for, and for each episode next to it.
const OWN_CANDIDATES: usize = 5;
const NEIGHBOUR_CANDIDATES: usize = 2;
/// Lines at 0:00 from which a stored file counts as damaged by an old sync.
const DAMAGED_FROM: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SubtitleFetchError {
    InvalidUrl,
    BlockedAddress,
    ResolveFailed,
    RequestFailed,
    TimedOut,
    TooManyRedirects,
    TooLarge,
}

impl SubtitleFetchError {
    fn label(self) -> &'static str {
        match self {
            Self::InvalidUrl => "invalid url",
            Self::BlockedAddress => "blocked address",
            Self::ResolveFailed => "dns failed",
            Self::RequestFailed => "request failed",
            Self::TimedOut => "timed out",
            Self::TooManyRedirects => "too many redirects",
            Self::TooLarge => "response too large",
        }
    }
}

struct FetchedSubtitle {
    status: StatusCode,
    content_type: String,
    bytes: Vec<u8>,
}

fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            !(a == 0
                || a == 10
                || a == 127
                || (a == 100 && (64..=127).contains(&b))
                || (a == 169 && b == 254)
                || (a == 172 && (16..=31).contains(&b))
                || (a == 192 && b == 0 && c == 0)
                || (a == 192 && b == 0 && c == 2)
                || (a == 192 && b == 88 && c == 99)
                || (a == 192 && b == 168)
                || (a == 198 && (b == 18 || b == 19))
                || (a == 198 && b == 51 && c == 100)
                || (a == 203 && b == 0 && c == 113)
                || a >= 224)
        }
        IpAddr::V6(ip) => {
            if let Some(v4) = ip.to_ipv4() {
                return is_public_ip(IpAddr::V4(v4));
            }

            let segments = ip.segments();
            let first = segments[0];
            if first & 0xfe00 == 0xfc00
                || first & 0xffc0 == 0xfe80
                || first & 0xffc0 == 0xfec0
                || first & 0xff00 == 0xff00
                || (segments[0] == 0x2001 && segments[1] < 0x0200)
                || (segments[0] == 0x2001 && segments[1] == 0x0db8)
                || (segments[0] == 0x3fff && segments[1] & 0xf000 == 0)
            {
                return false;
            }

            first & 0xe000 == 0x2000
        }
    }
}

fn parse_subtitle_url(raw: &str) -> Result<reqwest::Url, SubtitleFetchError> {
    let url = reqwest::Url::parse(raw).map_err(|_| SubtitleFetchError::InvalidUrl)?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.host_str().is_none()
        || url.port_or_known_default().is_none()
    {
        return Err(SubtitleFetchError::InvalidUrl);
    }

    if let Some(ip) = url.host_str().and_then(|host| {
        host.strip_prefix('[')
            .and_then(|host| host.strip_suffix(']'))
            .unwrap_or(host)
            .parse::<IpAddr>()
            .ok()
    }) {
        if !is_public_ip(ip) {
            return Err(SubtitleFetchError::BlockedAddress);
        }
    }

    Ok(url)
}

async fn resolve_public_addrs(
    url: &reqwest::Url,
) -> Result<(String, Vec<SocketAddr>, bool), SubtitleFetchError> {
    let raw_host = url.host_str().ok_or(SubtitleFetchError::InvalidUrl)?;
    let host = raw_host
        .strip_prefix('[')
        .and_then(|host| host.strip_suffix(']'))
        .unwrap_or(raw_host)
        .to_string();
    let port = url
        .port_or_known_default()
        .ok_or(SubtitleFetchError::InvalidUrl)?;
    let literal_ip = host.parse::<IpAddr>().ok();

    let addrs = if let Some(ip) = literal_ip {
        vec![SocketAddr::new(ip, port)]
    } else {
        tokio::net::lookup_host((host.as_str(), port))
            .await
            .map_err(|_| SubtitleFetchError::ResolveFailed)?
            .collect::<Vec<_>>()
    };

    if addrs.is_empty() {
        return Err(SubtitleFetchError::ResolveFailed);
    }
    if addrs.iter().any(|addr| !is_public_ip(addr.ip())) {
        return Err(SubtitleFetchError::BlockedAddress);
    }

    Ok((host, addrs, literal_ip.is_some()))
}

async fn fetch_public_subtitle_once(raw_url: &str) -> Result<FetchedSubtitle, SubtitleFetchError> {
    let mut url = parse_subtitle_url(raw_url)?;

    for redirect in 0..=MAX_SUBTITLE_REDIRECTS {
        let (host, addrs, literal_ip) = resolve_public_addrs(&url).await?;
        let mut builder = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(SUBTITLE_CONNECT_TIMEOUT)
            .timeout(SUBTITLE_REQUEST_TIMEOUT)
            .no_proxy();
        if !literal_ip {
            builder = builder.resolve_to_addrs(&host, &addrs);
        }
        let client = builder
            .build()
            .map_err(|_| SubtitleFetchError::RequestFailed)?;
        let mut response = client
            .get(url.clone())
            .header(
                header::ACCEPT,
                "text/vtt, application/x-subrip, text/plain, */*",
            )
            .send()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    SubtitleFetchError::TimedOut
                } else {
                    SubtitleFetchError::RequestFailed
                }
            })?;

        if response.status().is_redirection() {
            if redirect == MAX_SUBTITLE_REDIRECTS {
                return Err(SubtitleFetchError::TooManyRedirects);
            }
            let location = response
                .headers()
                .get(header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or(SubtitleFetchError::InvalidUrl)?;
            url = parse_subtitle_url(
                url.join(location)
                    .map_err(|_| SubtitleFetchError::InvalidUrl)?
                    .as_str(),
            )?;
            continue;
        }

        let status = response.status();
        let content_type = response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_string();
        if !status.is_success() {
            return Ok(FetchedSubtitle {
                status,
                content_type,
                bytes: Vec::new(),
            });
        }
        if response
            .content_length()
            .is_some_and(|size| size > MAX_FETCHED_SUBTITLE_BYTES as u64)
        {
            return Err(SubtitleFetchError::TooLarge);
        }

        let mut bytes = Vec::with_capacity(
            response
                .content_length()
                .unwrap_or_default()
                .min(MAX_FETCHED_SUBTITLE_BYTES as u64) as usize,
        );
        while let Some(chunk) = response.chunk().await.map_err(|e| {
            if e.is_timeout() {
                SubtitleFetchError::TimedOut
            } else {
                SubtitleFetchError::RequestFailed
            }
        })? {
            if bytes.len().saturating_add(chunk.len()) > MAX_FETCHED_SUBTITLE_BYTES {
                return Err(SubtitleFetchError::TooLarge);
            }
            bytes.extend_from_slice(&chunk);
        }

        return Ok(FetchedSubtitle {
            status,
            content_type,
            bytes,
        });
    }

    Err(SubtitleFetchError::TooManyRedirects)
}

pub fn detect_lang_from_file(path: &Path) -> Option<&'static str> {
    let raw = std::fs::read_to_string(path).ok()?;
    detect_lang_from_text(&raw)
}

pub fn detect_lang_from_text(raw: &str) -> Option<&'static str> {
    let mut body = String::with_capacity(raw.len() / 2);
    for line in raw.lines() {
        let l = line.trim();
        if l.is_empty() {
            continue;
        }
        if l.starts_with("WEBVTT") {
            continue;
        }
        if l.starts_with("NOTE") {
            continue;
        }
        if l.starts_with("STYLE") {
            continue;
        }
        if l.contains("-->") {
            continue;
        }
        if l.chars().all(|c| {
            c.is_ascii_digit()
                || c == '.'
                || c == ':'
                || c == ','
                || c == ' '
                || c == '-'
                || c == '>'
        }) {
            continue;
        }
        body.push_str(&l.to_lowercase());
        body.push(' ');
    }

    let mut en = 0u32;
    let mut pl = 0u32;
    let mut total = 0u32;
    for word in body.split(|c: char| !c.is_alphabetic() && c != '\'') {
        if word.is_empty() {
            continue;
        }
        total += 1;
        if EN_MARKERS.contains(&word) {
            en += 1;
        } else if PL_MARKERS.contains(&word) {
            pl += 1;
        }
    }

    if total < 30 {
        return None;
    }

    if pl >= 4 && pl as f32 >= en as f32 * 1.5 {
        return Some("pol");
    }
    if en >= 4 && en as f32 >= pl as f32 * 1.5 {
        return Some("eng");
    }
    None
}

fn wyzie_source_name(code: &str) -> Option<&'static str> {
    match code.to_lowercase().as_str() {
        "bravo" => Some("Subf2m"),
        "charlie" => Some("OpenSubtitles"),
        "foxtrot" => Some("Jimaku"),
        "india" => Some("YIFY"),
        "juliet" => Some("Ajatt-Tools"),
        "lima" => Some("IndexSubtitle"),
        "mike" => Some("Mike"),
        "november" => Some("November"),
        _ => None,
    }
}

const EN_MARKERS: &[&str] = &[
    "the", "and", "you", "that", "have", "for", "this", "with", "but", "not", "what", "your",
    "they", "from", "would", "there", "could", "about", "their", "which", "she", "him", "his",
    "her", "who", "why", "how", "when", "are", "was", "were", "been",
];

const PL_MARKERS: &[&str] = &[
    "się",
    "jest",
    "może",
    "tylko",
    "czy",
    "być",
    "tego",
    "jeszcze",
    "który",
    "która",
    "tutaj",
    "wszystko",
    "naprawdę",
    "powiedzieć",
    "wiem",
    "robić",
    "dlaczego",
    "musisz",
    "jak",
    "nie",
    "tak",
    "ale",
    "więc",
    "żeby",
    "gdzie",
    "kiedy",
    "muszę",
    "chcę",
    "wszyscy",
    "nigdy",
    "zawsze",
    "trochę",
    "bardzo",
    "moja",
    "swoje",
    "miałem",
];

pub fn routes(state: Arc<AppState>) -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/subtitles/{owner_id}", get(list))
        .route("/api/subtitle/{id}", get(serve).delete(remove))
        .route("/api/subtitle/upload", post(upload))
        .route("/api/subtitle/{id}/sync", post(sync_ffsubsync))
        .route("/api/subtitle/{id}/sync_alass", post(sync_alass))
        .route("/api/subtitle/{id}/sync_whisper", post(sync_whisper))
        .route("/api/subtitles/search/{owner_id}", get(search_wyzie))
        .route("/api/subtitles/translate/{owner_id}", post(ai_translate))
        .route("/api/subtitle/fetch", post(fetch_from_url))
        .layer(axum::middleware::from_fn_with_state(
            state,
            crate::middleware::require_auth,
        ))
}

async fn list(
    State(state): State<Arc<AppState>>,
    AxPath(owner_id): AxPath<String>,
) -> impl IntoResponse {
    let db = state.db.lock().await;
    match db.list_subtitles_for_owner(&owner_id) {
        Ok(mut subs) => {
            for s in subs.iter_mut() {
                if crate::lang::looks_like_raw_code(&s.label)
                    && (s.label.eq_ignore_ascii_case(&s.language)
                        || crate::lang::lang_name(&s.label) != s.label)
                {
                    let lang_for_lookup = if !s.language.is_empty() {
                        &s.language
                    } else {
                        &s.label
                    };
                    s.label = crate::lang::lang_name(lang_for_lookup);
                }
            }
            Json(subs).into_response()
        }
        Err(e) => {
            crate::pe!("[subs] list failed: {e}");
            (StatusCode::INTERNAL_SERVER_ERROR, "db error").into_response()
        }
    }
}

async fn upload(State(state): State<Arc<AppState>>, mut multipart: Multipart) -> Response {
    let mut owner_id: Option<String> = None;
    let mut language = String::from("und");
    let mut label = String::new();
    let mut is_default = false;
    let mut file_bytes: Option<Vec<u8>> = None;
    let mut filename: Option<String> = None;

    while let Ok(Some(field)) = multipart.next_field().await {
        let name = field.name().unwrap_or("").to_string();
        match name.as_str() {
            "owner_id" => owner_id = field.text().await.ok(),
            "language" => {
                if let Ok(v) = field.text().await {
                    language = v;
                }
            }
            "label" => {
                if let Ok(v) = field.text().await {
                    label = v;
                }
            }
            "is_default" => {
                if let Ok(v) = field.text().await {
                    is_default = v == "true" || v == "1";
                }
            }
            "file" => {
                filename = field.file_name().map(|s| s.to_string());
                file_bytes = field.bytes().await.ok().map(|b| b.to_vec());
            }
            _ => {
                let _ = field.bytes().await;
            }
        }
    }

    let Some(owner_id) = owner_id.filter(|s| !s.is_empty()) else {
        return (StatusCode::BAD_REQUEST, "owner_id required").into_response();
    };
    let Some(bytes) = file_bytes.filter(|b| !b.is_empty()) else {
        return (StatusCode::BAD_REQUEST, "file required").into_response();
    };

    let src_ext = filename
        .as_deref()
        .and_then(|n| n.rsplit('.').next())
        .map(|s| s.to_ascii_lowercase())
        .filter(|s| matches!(s.as_str(), "srt" | "vtt" | "ass" | "ssa"))
        .unwrap_or_else(|| "srt".into());

    let target_ext = if src_ext == "srt" {
        "vtt"
    } else {
        src_ext.as_str()
    }
    .to_string();

    if label.is_empty() {
        label = lang_label(&language).to_string();
    }

    let sub_id = uuid::Uuid::new_v4().to_string();
    let upload_dir = upload_dir(&state);
    if let Err(e) = std::fs::create_dir_all(&upload_dir) {
        crate::pe!("[subs] mkdir uploads: {e}");
        return (StatusCode::INTERNAL_SERVER_ERROR, "mkdir failed").into_response();
    }
    let staging = upload_dir.join(format!("{sub_id}.in.{src_ext}"));
    if let Err(e) = std::fs::write(&staging, &bytes) {
        crate::pe!("[subs] staging write: {e}");
        return (StatusCode::INTERNAL_SERVER_ERROR, "write failed").into_response();
    }

    let dest = upload_dir.join(format!("{sub_id}.{target_ext}"));
    let ok = crate::ffmpeg::convert_sub(&staging, &dest, &language);
    let _ = std::fs::remove_file(&staging);
    if !ok {
        return (StatusCode::UNPROCESSABLE_ENTITY, "convert failed").into_response();
    }

    let sub = crate::models::Subtitle {
        id: sub_id,
        owner_id,
        language,
        label,
        format: target_ext,
        file_path: dest.to_string_lossy().into_owned(),
        is_default,
        media_id: None,
    };
    let db = state.db.lock().await;
    if let Err(e) = db.create_subtitle(&sub) {
        crate::pe!("[subs] db insert: {e}");
        let _ = std::fs::remove_file(&dest);
        return (StatusCode::INTERNAL_SERVER_ERROR, "db error").into_response();
    }
    Json(sub).into_response()
}

async fn remove(State(state): State<Arc<AppState>>, AxPath(id): AxPath<String>) -> Response {
    let path = {
        let db = state.db.lock().await;
        match db.delete_subtitle(&id) {
            Ok(p) => p,
            Err(e) => {
                crate::pe!("[subs] delete failed: {e}");
                return (StatusCode::INTERNAL_SERVER_ERROR, "db error").into_response();
            }
        }
    };
    let Some(rel) = path else {
        return (StatusCode::NOT_FOUND, "not found").into_response();
    };
    let p = if std::path::Path::new(&rel).is_absolute() {
        std::path::PathBuf::from(&rel)
    } else {
        std::path::Path::new(&state.media_root).join(&rel)
    };
    let _ = std::fs::remove_file(&p);
    StatusCode::NO_CONTENT.into_response()
}

fn wyzie_encoding_for_lang(lang: &str) -> &'static str {
    match lang {
        "pol" | "pl" | "ces" | "cze" | "cs" | "slk" | "slo" | "sk" | "hun" | "hu" | "hrv"
        | "hr" | "scc" | "ron" | "rum" | "ro" => "Windows-1250",
        "rus" | "ru" | "ukr" | "uk" | "bul" | "bg" | "srp" | "sr" | "bel" | "be" => "Windows-1251",
        "ell" | "gre" | "el" => "Windows-1253",
        "tur" | "tr" => "Windows-1254",
        "heb" | "he" | "iw" => "Windows-1255",
        "ara" | "ar" => "Windows-1256",
        "tha" | "th" => "Windows-874",
        "vie" | "vi" => "Windows-1258",
        "jpn" | "ja" => "Shift_JIS",
        "kor" | "ko" => "EUC-KR",
        "chi" | "zho" | "zh" => "GB18030",
        _ => "UTF-8",
    }
}

fn rewrite_wyzie_encoding(url: &str, lang: &str) -> String {
    if url.contains("/translate") || url.contains("target=") {
        return url.to_string();
    }
    let enc = wyzie_encoding_for_lang(lang);
    let (base, query) = match url.split_once('?') {
        Some((b, q)) => (b, q),
        None => return format!("{url}?encoding={enc}"),
    };
    let mut kept: Vec<String> = query
        .split('&')
        .filter(|p| !p.starts_with("encoding="))
        .map(|p| p.to_string())
        .collect();
    kept.push(format!("encoding={enc}"));
    format!("{base}?{}", kept.join("&"))
}

fn is_wyzie_url(url: &reqwest::Url) -> bool {
    url.host_str()
        .is_some_and(|host| host.eq_ignore_ascii_case("sub.wyzie.io"))
}

fn is_wyzie_translate_url(url: &reqwest::Url) -> bool {
    is_wyzie_url(url)
        && (url.path().contains("/translate") || url.query_pairs().any(|(key, _)| key == "target"))
}

pub fn lang_label(code: &str) -> &'static str {
    match code.to_ascii_lowercase().as_str() {
        "eng" | "en" => "English",
        "pol" | "pl" => "Polish",
        "ger" | "de" | "deu" => "German",
        "fre" | "fr" | "fra" => "French",
        "spa" | "es" => "Spanish",
        "ita" | "it" => "Italian",
        "por" | "pt" => "Portuguese",
        "rus" | "ru" => "Russian",
        "jpn" | "ja" => "Japanese",
        "kor" | "ko" => "Korean",
        "chi" | "zho" | "zh" => "Chinese",
        "ara" | "ar" => "Arabic",
        "tur" | "tr" => "Turkish",
        "dut" | "nld" | "nl" => "Dutch",
        "swe" | "sv" => "Swedish",
        "nor" | "nob" | "nno" | "no" => "Norwegian",
        "dan" | "da" => "Danish",
        "fin" | "fi" => "Finnish",
        "ces" | "cze" | "cs" => "Czech",
        "slk" | "slo" | "sk" => "Slovak",
        "slv" | "sl" => "Slovenian",
        "hun" | "hu" => "Hungarian",
        "rom" | "ron" | "rum" | "ro" => "Romanian",
        "bul" | "bg" => "Bulgarian",
        "hrv" | "hr" => "Croatian",
        "srp" | "sr" => "Serbian",
        "ukr" | "uk" => "Ukrainian",
        "gre" | "ell" | "el" => "Greek",
        "heb" | "he" => "Hebrew",
        "hin" | "hi" => "Hindi",
        "tha" | "th" => "Thai",
        "vie" | "vi" => "Vietnamese",
        "ind" | "id" => "Indonesian",
        "msa" | "may" | "ms" => "Malay",
        "tgl" | "fil" => "Filipino",
        "cat" | "ca" => "Catalan",
        "baq" | "eus" | "eu" => "Basque",
        "glg" | "gl" => "Galician",
        "fas" | "per" | "fa" => "Persian",
        "est" | "et" => "Estonian",
        "lav" | "lv" => "Latvian",
        "lit" | "lt" => "Lithuanian",
        "aze" | "az" => "Azerbaijani",
        "ben" | "bn" => "Bengali",
        "tam" | "ta" => "Tamil",
        "tel" | "te" => "Telugu",
        "mal" | "ml" => "Malayalam",
        "mar" | "mr" => "Marathi",
        "urd" | "ur" => "Urdu",
        "und" => "Unknown",
        _ => "Unknown",
    }
}

pub fn pretty_label(code: &str, raw_label: &str) -> String {
    let base = lang_label(code);
    let raw = raw_label.trim();

    if raw.is_empty() {
        return if base == "Unknown" {
            "subtitle".to_string()
        } else {
            base.to_string()
        };
    }

    let raw_lower = raw.to_lowercase();
    if matches!(raw_lower.as_str(), "unknown" | "und" | "undefined") {
        return if base == "Unknown" {
            "subtitle".into()
        } else {
            base.into()
        };
    }

    if matches!(code.to_ascii_lowercase().as_str(), "chi" | "zho" | "zh") {
        if raw_lower.contains("simplif") {
            return "Simplified Chinese".into();
        }
        if raw_lower.contains("traditi") {
            return "Traditional Chinese".into();
        }
    }

    if base != "Unknown" {
        if raw_lower.contains("sdh") || raw_lower.contains("hearing") {
            return format!("{base} (SDH)");
        }
        if raw_lower == "cc" || raw_lower.starts_with("cc ") || raw_lower.ends_with(" cc") {
            return format!("{base} (CC)");
        }
        if raw_lower.contains("forced") {
            return format!("{base} (forced)");
        }
        if raw_lower.contains(&base.to_lowercase()) {
            return raw.to_string();
        }
        return format!("{base}, {raw}");
    }

    if raw_lower.contains("sdh") || raw_lower.contains("hearing") {
        return "English (SDH)".into();
    }
    if raw_lower == "cc" {
        return "English (CC)".into();
    }

    raw.to_string()
}

async fn sync_ffsubsync(
    State(state): State<Arc<AppState>>,
    AxPath(id): AxPath<String>,
) -> Response {
    run_sync_tool(&state, &id, SyncTool::Ffsubsync).await
}

async fn sync_alass(State(state): State<Arc<AppState>>, AxPath(id): AxPath<String>) -> Response {
    run_sync_tool(&state, &id, SyncTool::Alass).await
}

async fn sync_whisper(State(state): State<Arc<AppState>>, AxPath(id): AxPath<String>) -> Response {
    run_sync_tool(&state, &id, SyncTool::Whisper).await
}

#[derive(Clone, Copy)]
enum SyncTool {
    Ffsubsync,
    Alass,
    Whisper,
}

impl SyncTool {
    fn bin(&self) -> &'static str {
        match self {
            SyncTool::Ffsubsync => FFSUBSYNC_BIN,
            SyncTool::Alass => ALASS_BIN,
            SyncTool::Whisper => WHISPER_SYNC_BIN,
        }
    }
    fn tag(&self) -> &'static str {
        match self {
            SyncTool::Ffsubsync => FFSUBSYNC_BIN,
            SyncTool::Alass => ALASS_BIN,
            SyncTool::Whisper => "whisper",
        }
    }
    fn needs_srt_input(&self) -> bool {
        matches!(self, SyncTool::Alass | SyncTool::Whisper)
    }
}

async fn run_sync_tool(state: &Arc<AppState>, id: &str, tool: SyncTool) -> Response {
    let (owner_id, sub_path) = {
        let db = state.db.lock().await;
        match db.find_subtitle_owner(id) {
            Ok(Some(v)) => v,
            Ok(None) => return (StatusCode::NOT_FOUND, "subtitle not found").into_response(),
            Err(e) => {
                crate::pe!("[subs] sync lookup: {e}");
                return (StatusCode::INTERNAL_SERVER_ERROR, "db error").into_response();
            }
        }
    };

    let video_path = match resolve_video(state, &owner_id).await {
        Some(p) => p,
        None => return (StatusCode::CONFLICT, "video file not found").into_response(),
    };

    let abs_sub = absolutise(&state.media_root, &sub_path);
    if !abs_sub.exists() {
        return (StatusCode::NOT_FOUND, "subtitle file missing on disk").into_response();
    }

    let tag = tool.tag();
    let bin = tool.bin();

    let dest_ext = abs_sub
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("vtt")
        .to_string();

    let mut cleanup: Vec<std::path::PathBuf> = Vec::new();
    let input_for_tool = if tool.needs_srt_input() && dest_ext != "srt" {
        let tmp_in = abs_sub.with_extension(format!("sync.{}.in.srt", tag));
        if !crate::ffmpeg::convert_sub(&abs_sub, &tmp_in, "und") {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                "pre-convert to srt failed",
            )
                .into_response();
        }
        cleanup.push(tmp_in.clone());
        tmp_in
    } else {
        abs_sub.clone()
    };

    let tmp = abs_sub.with_extension(format!("sync.{}.tmp", tag));
    let words = whisper_cache(state, &owner_id);

    let bin_owned = bin.to_string();
    let video_clone = video_path.clone();
    let sub_clone = input_for_tool.clone();
    let tmp_clone = tmp.clone();
    let result = tokio::task::spawn_blocking(move || match tool {
        SyncTool::Ffsubsync => std::process::Command::new(&bin_owned)
            .arg(&video_clone)
            .arg("-i")
            .arg(&sub_clone)
            .arg("-o")
            .arg(&tmp_clone)
            .output(),
        SyncTool::Alass => std::process::Command::new(&bin_owned)
            .arg(&video_clone)
            .arg(&sub_clone)
            .arg(&tmp_clone)
            .output(),
        SyncTool::Whisper => {
            let mut cmd = std::process::Command::new(&bin_owned);
            cmd.arg(&video_clone)
                .arg(&sub_clone)
                .arg(&tmp_clone)
                .arg("")
                .arg(&words);
            crate::ffmpeg::throttled(cmd)
        }
    })
    .await;

    let drop_tmps = |extra: &[&std::path::Path]| {
        for p in &cleanup {
            let _ = std::fs::remove_file(p);
        }
        for p in extra {
            let _ = std::fs::remove_file(p);
        }
    };

    let out = match result {
        Ok(Ok(o)) => o,
        Ok(Err(e)) => {
            crate::pe!("[subs] {tag} spawn: {e}");
            drop_tmps(&[]);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("{tag} not installed"),
            )
                .into_response();
        }
        Err(e) => {
            crate::pe!("[subs] {tag} join: {e}");
            drop_tmps(&[]);
            return (StatusCode::INTERNAL_SERVER_ERROR, "join error").into_response();
        }
    };

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        crate::pe!("[subs] {tag} fail: {stderr}");
        drop_tmps(&[&tmp]);
        return (StatusCode::UNPROCESSABLE_ENTITY, format!("{tag} failed")).into_response();
    }

    if std::fs::metadata(&tmp)
        .map(|m| m.len() < 32)
        .unwrap_or(true)
    {
        drop_tmps(&[&tmp]);
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            "sync produced empty output",
        )
            .into_response();
    }

    if !accept_sync(&input_for_tool, &tmp, None) {
        drop_tmps(&[&tmp]);
        return (StatusCode::UNPROCESSABLE_ENTITY, "sync result refused").into_response();
    }

    let final_dest = abs_sub.clone();

    if dest_ext == "srt" {
        if let Err(e) = std::fs::rename(&tmp, &final_dest) {
            crate::pe!("[subs] {tag} rename: {e}");
            drop_tmps(&[&tmp]);
            return (StatusCode::INTERNAL_SERVER_ERROR, "write failed").into_response();
        }
    } else {
        let ok = crate::ffmpeg::convert_sub(&tmp, &final_dest, "und");
        drop_tmps(&[&tmp]);
        if !ok {
            return (StatusCode::INTERNAL_SERVER_ERROR, "post-convert failed").into_response();
        }
    }

    drop_tmps(&[]);
    crate::pi!("[subs] {tag} ok: {}", final_dest.display());
    StatusCode::NO_CONTENT.into_response()
}

async fn resolve_video(state: &Arc<AppState>, owner_id: &str) -> Option<std::path::PathBuf> {
    let db = state.db.lock().await;
    if let Ok(Some(ep)) = db.find_episode_by_id(owner_id) {
        if let Some(p) = ep.file_path {
            return Some(absolutise(&state.media_root, &p));
        }
    }
    if let Ok(Some(m)) = db.find_media_by_id(owner_id) {
        if let Some(p) = m.file_path {
            return Some(absolutise(&state.media_root, &p));
        }
    }
    None
}

pub(crate) fn absolutise(root: &str, p: &str) -> std::path::PathBuf {
    if std::path::Path::new(p).is_absolute() {
        std::path::PathBuf::from(p)
    } else {
        std::path::Path::new(root).join(p)
    }
}

async fn serve(State(state): State<Arc<AppState>>, AxPath(id): AxPath<String>) -> Response {
    let path = {
        let db = state.db.lock().await;
        db.find_subtitle_path(&id).ok().flatten()
    };
    let Some(rel) = path else {
        return (StatusCode::NOT_FOUND, "not found").into_response();
    };

    let p = if std::path::Path::new(&rel).is_absolute() {
        std::path::PathBuf::from(&rel)
    } else {
        std::path::Path::new(&state.media_root).join(&rel)
    };

    let bytes = match tokio::fs::read(&p).await {
        Ok(b) => b,
        Err(_) => return (StatusCode::NOT_FOUND, "missing on disk").into_response(),
    };
    let ctype = match p.extension().and_then(|e| e.to_str()) {
        Some("vtt") => "text/vtt; charset=utf-8",
        Some("srt") => "application/x-subrip; charset=utf-8",
        Some("ass") | Some("ssa") => "text/x-ssa; charset=utf-8",
        _ => "text/plain; charset=utf-8",
    };
    Response::builder()
        .header(header::CONTENT_TYPE, ctype)
        .header(header::CACHE_CONTROL, "private, max-age=300")
        .body(Body::from(bytes))
        .unwrap()
}

#[derive(Deserialize)]
struct WyzieQuery {
    language: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
struct WyzieEntry {
    id: Option<String>,
    display: Option<String>,
    language: Option<String>,
    encoding: Option<String>,
    format: Option<String>,
    media: Option<String>,
    source: Option<String>,
    url: String,
    release: Option<String>,
    origin: Option<String>,
    #[serde(rename = "fileName")]
    file_name: Option<String>,
    #[serde(rename = "downloadCount", default)]
    download_count: Option<i64>,
    #[serde(rename = "matchedRelease")]
    matched_release: Option<String>,
    #[serde(rename = "isHearingImpaired", default)]
    hearing_impaired: bool,
}

/// What the subtitle search needs to know about a video.
#[derive(Clone, Copy)]
struct Wanted<'a> {
    owner_id: &'a str,
    tmdb_id: i64,
    season: Option<i32>,
    episode: Option<i32>,
}

pub async fn auto_fetch_for_owner(
    state: &Arc<AppState>,
    owner_id: &str,
    tmdb_id: i64,
    season: Option<i32>,
    episode: Option<i32>,
    langs: &[&str],
) -> usize {
    let keys = state.wyzie_keys_rotated().await;
    if keys.is_empty() {
        crate::pe!("[subs] auto-fetch: no wyzie key");
        return 0;
    }

    let existing = {
        let db = state.db.lock().await;
        db.list_subtitles_for_owner(owner_id).unwrap_or_default()
    };
    let already_have = |lang: &str| existing.iter().any(|s| s.language == lang);

    let video = Wanted {
        owner_id,
        tmdb_id,
        season,
        episode,
    };
    let mut saved = 0usize;
    for (i, lang) in langs.iter().enumerate() {
        if already_have(lang) {
            continue;
        }
        if fetch_language(state, &keys, video, lang, i == 0)
            .await
            .is_some()
        {
            saved += 1;
        }
    }
    saved
}

/// Fetches subtitles in `lang` and saves the first file with the dialogue of the video.
/// The episodes next to it are searched too, a double episode shifts the numbers.
async fn fetch_language(
    state: &Arc<AppState>,
    keys: &[String],
    video: Wanted<'_>,
    lang: &str,
    is_default: bool,
) -> Option<crate::models::Subtitle> {
    if let Err(e) = std::fs::create_dir_all(upload_dir(state)) {
        crate::pe!("[subs] auto-fetch mkdir: {e}");
        return None;
    }

    let mut seen = std::collections::HashSet::new();
    for (from, limit) in searched_episodes(video) {
        for pick in best_entries(keys, from, lang, limit).await {
            let Some(bytes) = download_entry(&pick, lang).await else {
                continue;
            };
            // the same file is often listed a few times
            if !seen.insert(bytes.clone()) {
                continue;
            }
            let Some((id, file)) = store_entry(state, &pick, &bytes, lang) else {
                continue;
            };
            let found = place(state, video.owner_id, &file, lang).await;
            crate::pi!(
                "[subs] auto-fetch {lang} for {} from episode {:?}: {found:?}",
                video.owner_id,
                from.episode
            );
            let unproven = found == Dialogue::Unknown && from.episode == video.episode;
            if found == Dialogue::Same || unproven {
                return save_fetched(state, video.owner_id, &pick, id, &file, lang, is_default)
                    .await;
            }
            let _ = std::fs::remove_file(&file);
        }
    }
    crate::pe!(
        "[subs] auto-fetch {lang}: nothing matches {}",
        video.owner_id
    );
    None
}

fn searched_episodes(video: Wanted<'_>) -> Vec<(Wanted<'_>, usize)> {
    let mut all = vec![(video, OWN_CANDIDATES)];
    if let Some(e) = video.episode {
        let next_to = [e - 1, e + 1].into_iter().filter(|e| *e > 0);
        all.extend(next_to.map(|e| {
            let episode = Some(e);
            (Wanted { episode, ..video }, NEIGHBOUR_CANDIDATES)
        }));
    }
    all
}

/// Most downloaded first, the ones for the hard of hearing last.
async fn best_entries(
    keys: &[String],
    video: Wanted<'_>,
    lang: &str,
    limit: usize,
) -> Vec<WyzieEntry> {
    let mut entries = wyzie_search(keys, video.tmdb_id, video.season, video.episode, lang)
        .await
        .unwrap_or_default();
    entries.sort_by_key(|e| (e.hearing_impaired, -e.download_count.unwrap_or(0)));
    entries.truncate(limit);
    entries
}

async fn download_entry(pick: &WyzieEntry, lang: &str) -> Option<Vec<u8>> {
    let url = rewrite_wyzie_encoding(&pick.url, lang);
    let fetched =
        tokio::time::timeout(SUBTITLE_REQUEST_TIMEOUT, fetch_public_subtitle_once(&url)).await;
    let failed = match fetched {
        Ok(Ok(f)) if f.status.is_success() && !f.bytes.is_empty() => return Some(f.bytes),
        Ok(Ok(f)) => format!("HTTP {}, {} bytes", f.status, f.bytes.len()),
        Ok(Err(e)) => e.label().to_string(),
        Err(_) => SubtitleFetchError::TimedOut.label().to_string(),
    };
    crate::pe!("[subs] auto-fetch {lang}: {failed}, trying next");
    None
}

/// Writes a download as WebVTT among the uploads, gives its id and path.
fn store_entry(
    state: &AppState,
    pick: &WyzieEntry,
    bytes: &[u8],
    lang: &str,
) -> Option<(String, std::path::PathBuf)> {
    let format = pick
        .format
        .as_deref()
        .map(|s| s.to_ascii_lowercase())
        .filter(|s| matches!(s.as_str(), "srt" | "vtt" | "ass" | "ssa"))
        .unwrap_or_else(|| "srt".into());
    let dir = upload_dir(state);
    let id = uuid::Uuid::new_v4().to_string();
    let staging = dir.join(format!("{id}.in.{format}"));
    std::fs::write(&staging, bytes).ok()?;
    let file = dir.join(format!("{id}.vtt"));
    let ok = crate::ffmpeg::convert_sub(&staging, &file, lang);
    let _ = std::fs::remove_file(&staging);
    if !ok {
        let _ = std::fs::remove_file(&file);
        return None;
    }
    Some((id, file))
}

async fn save_fetched(
    state: &AppState,
    owner_id: &str,
    pick: &WyzieEntry,
    id: String,
    file: &std::path::Path,
    lang: &str,
    is_default: bool,
) -> Option<crate::models::Subtitle> {
    let sub = crate::models::Subtitle {
        id,
        owner_id: owner_id.to_string(),
        language: lang.into(),
        label: match pick.source.as_deref().and_then(wyzie_source_name) {
            Some(src) => format!("{} (auto, {src})", lang_label(lang)),
            None => format!("{} (auto)", lang_label(lang)),
        },
        format: "vtt".into(),
        file_path: file.to_string_lossy().into_owned(),
        is_default,
        media_id: None,
    };
    if let Err(e) = state.db.lock().await.create_subtitle(&sub) {
        crate::pe!("[subs] auto-fetch db: {e}");
        let _ = std::fs::remove_file(file);
        return None;
    }
    Some(sub)
}

/// Replaces stored files with the lines piled up at the start by an old sync.
/// The damaged ones are removed only after a new file is in place.
/// `only` narrows the run to titles starting with the given text.
pub async fn repair_damaged(state: &Arc<AppState>, only: Option<&str>, dry_run: bool) {
    let stored = state.db.lock().await.list_subtitles();
    let stored = match stored {
        Ok(v) => v,
        Err(e) => {
            crate::pe!("[repair] list: {e}");
            return;
        }
    };
    let mut damaged: std::collections::BTreeMap<(String, String), Vec<crate::models::Subtitle>> =
        Default::default();
    let uploads = upload_dir(state);
    for sub in stored {
        let path = absolutise(&state.media_root, &sub.file_path);
        if path.starts_with(&uploads) && is_damaged(&path) {
            let key = (sub.owner_id.clone(), sub.language.clone());
            damaged.entry(key).or_default().push(sub);
        }
    }

    let keys = state.wyzie_keys_rotated().await;
    let (mut all, mut done) = (0, 0);
    for ((owner_id, lang), old) in damaged {
        let Some((title, video)) = wanted(state, &owner_id).await else {
            crate::pe!("[repair] {owner_id}: no video or no tmdb id");
            continue;
        };
        if only.is_some_and(|t| !title.starts_with(t)) {
            continue;
        }
        all += 1;
        crate::pi!("[repair] {title} {lang}: {} damaged", old.len());
        if dry_run {
            continue;
        }
        let is_default = old.iter().any(|s| s.is_default);
        if fetch_language(state, &keys, video, &lang, is_default)
            .await
            .is_none()
        {
            crate::pe!("[repair] {title} {lang}: nothing new, old file kept");
            continue;
        }
        for sub in &old {
            match state.db.lock().await.delete_subtitle(&sub.id) {
                Ok(_) => {
                    let _ = std::fs::remove_file(absolutise(&state.media_root, &sub.file_path));
                }
                Err(e) => crate::pe!("[repair] delete {}: {e}", sub.id),
            }
        }
        done += 1;
    }
    crate::pi!("[repair] {done} of {all} replaced");
}

async fn wanted<'a>(state: &AppState, owner_id: &'a str) -> Option<(String, Wanted<'a>)> {
    let db = state.db.lock().await;
    let episode = db.find_episode_by_id(owner_id).ok().flatten();
    let media_id = episode.as_ref().map_or(owner_id, |e| &e.media_id);
    let media = db.find_media_by_id(media_id).ok().flatten()?;
    let title = match &episode {
        Some(e) => format!("{} S{:02}E{:02}", media.title, e.season, e.episode),
        None => media.title,
    };
    let video = Wanted {
        owner_id,
        tmdb_id: media.tmdb_id?,
        season: episode.as_ref().map(|e| e.season),
        episode: episode.as_ref().map(|e| e.episode),
    };
    Some((title, video))
}

/// Whether a file has the dialogue of the video.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dialogue {
    Same,
    Other,
    /// nothing to compare with
    Unknown,
}

/// Syncs a downloaded file and compares the result with the video.
async fn place(
    state: &Arc<AppState>,
    owner_id: &str,
    file: &std::path::Path,
    lang: &str,
) -> Dialogue {
    let by_own = sync_to_own(state, owner_id, file, lang).await;
    if by_own != Dialogue::Unknown {
        return by_own;
    }
    sync_to_audio(state, owner_id, file, lang, true).await;
    match heard_times(&whisper_cache(state, owner_id)) {
        Some(heard) if fits_speech(&times_of(file), &heard) => Dialogue::Same,
        Some(_) => Dialogue::Other,
        None => Dialogue::Unknown,
    }
}

async fn sync_fetched(
    state: &Arc<AppState>,
    owner_id: &str,
    fetched: &std::path::Path,
    lang: &str,
    transcribe: bool,
) -> bool {
    sync_to_own(state, owner_id, fetched, lang).await == Dialogue::Same
        || sync_to_audio(state, owner_id, fetched, lang, transcribe).await
}

/// Lines a file up with subtitles that came with the video (or were uploaded).
/// Without a match the file is left as it was.
async fn sync_to_own(
    state: &Arc<AppState>,
    owner_id: &str,
    file: &std::path::Path,
    lang: &str,
) -> Dialogue {
    let references = own_references(state, owner_id, file).await;
    let Ok(original) = std::fs::read(file) else {
        return Dialogue::Unknown;
    };
    if references.is_empty() {
        return Dialogue::Unknown;
    }
    let words = whisper_cache(state, owner_id);
    for reference in references {
        crate::pi!("[sync] {lang} via alass against {}", reference.display());
        if alass_checked(&reference, file, &words).await
            && same_dialogue(&times_of(&reference), &times_of(file))
        {
            return Dialogue::Same;
        }
        crate::pe!("[sync] no match with this reference");
        let _ = std::fs::write(file, &original);
    }
    Dialogue::Other
}

/// Lines a file up with the audio, in the order of what works best.
async fn sync_to_audio(
    state: &Arc<AppState>,
    owner_id: &str,
    fetched: &std::path::Path,
    lang: &str,
    transcribe: bool,
) -> bool {
    let video = match resolve_video(state, owner_id).await {
        Some(v) => v,
        None => {
            crate::pe!("[sync] no video file for owner {owner_id}");
            return false;
        }
    };
    let words = whisper_cache(state, owner_id);

    // 1. subtitles in the spoken language: find each line in a transcript of the audio.
    //    This follows frame rate drift and the jumps a different cut leaves at ad breaks,
    //    which one global shift (ffsubsync) cannot.
    //    Transcribing takes minutes, so a caller someone is waiting on passes
    //    transcribe=false and gets the rest now, then sync_later.
    let outcome = if transcribe || words.exists() {
        crate::pi!("[sync] {lang} via whisper against {}", video.display());
        run_whisper(&video, fetched, lang, &words).await
    } else {
        Whisper::Failed
    };
    match outcome {
        Whisper::Synced | Whisper::AlreadyRight => return true,
        Whisper::OtherLanguage => {
            // 2. other languages: line them up with a spoken-language subtitle,
            //    itself first matched to the transcript (cached, so this is quick)
            if let Some(reference) =
                spoken_reference(state, owner_id, fetched, &video, &words).await
            {
                crate::pi!("[sync] {lang} via alass against the synced spoken-language subtitle");
                let ok = alass_checked(&reference, fetched, &words).await;
                let _ = std::fs::remove_file(&reference);
                if ok {
                    return true;
                }
            }
        }
        Whisper::Failed => {}
    }

    // 3. alass against the audio itself, 4. one global shift
    crate::pi!(
        "[sync] {lang} via alass against the audio of {}",
        video.display()
    );
    if alass_checked(&video, fetched, &words).await {
        return true;
    }
    crate::pi!("[sync] {lang} via ffsubsync against {}", video.display());
    run_ffsubsync(&video, fetched).await
}

/// After a quick sync on a request someone waits for: transcribe the audio in the
/// background and sync the file again, unless a transcript was already there.
fn sync_later(state: &Arc<AppState>, owner_id: &str, file: &std::path::Path, lang: &str) {
    if whisper_cache(state, owner_id).exists() {
        return;
    }
    let (state, owner_id, file, lang) = (
        state.clone(),
        owner_id.to_string(),
        file.to_path_buf(),
        lang.to_string(),
    );
    tokio::spawn(async move {
        if sync_fetched(&state, &owner_id, &file, &lang, true).await {
            crate::pi!(
                "[sync] {lang} re-synced in the background: {}",
                file.display()
            );
        }
    });
}

/// Word timings of an owner's audio, kept so the next language (or a manual
/// re-sync) does not transcribe the video again.
fn whisper_cache(state: &Arc<AppState>, owner_id: &str) -> std::path::PathBuf {
    let dir = std::path::Path::new(&state.media_root).join(WHISPER_CACHE_DIR);
    let _ = std::fs::create_dir_all(&dir);
    let safe: String = owner_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    dir.join(format!("{safe}.json"))
}

enum Whisper {
    Synced,
    /// matching the lines moved nothing for the better: the file was left as it was
    AlreadyRight,
    OtherLanguage,
    Failed,
}

/// Exit codes of pw-whisper-sync: 0 synced, 4 the subtitles are not in the spoken
/// language, 7 the result would put fewer spoken words on screen (nothing written).
async fn run_whisper(
    video: &std::path::Path,
    target: &std::path::Path,
    lang: &str,
    words: &std::path::Path,
) -> Whisper {
    let tmp_in = target.with_extension("whisper.in.srt");
    if !crate::ffmpeg::convert_sub(target, &tmp_in, "und") {
        return Whisper::Failed;
    }
    let tmp_out = target.with_extension("whisper.out.srt");
    let canon = match lang_code_canon(lang) {
        "und" => lang.to_string(),
        c => c.to_string(),
    };
    let (video_owned, in_owned, out_owned, words_owned) = (
        video.to_path_buf(),
        tmp_in.clone(),
        tmp_out.clone(),
        words.to_path_buf(),
    );
    let result = tokio::task::spawn_blocking(move || {
        let mut cmd = std::process::Command::new(WHISPER_SYNC_BIN);
        cmd.stdin(std::process::Stdio::null())
            .arg(&video_owned)
            .arg(&in_owned)
            .arg(&out_owned)
            .arg(&canon)
            .arg(&words_owned);
        crate::ffmpeg::throttled(cmd)
    })
    .await;

    let outcome = match &result {
        Ok(Ok(o)) => {
            for line in String::from_utf8_lossy(&o.stdout)
                .lines()
                .chain(String::from_utf8_lossy(&o.stderr).lines())
            {
                if line.starts_with(WHISPER_LOG_PREFIX) {
                    crate::pi!("{line}");
                }
            }
            match o.status.code() {
                Some(WHISPER_EXIT_SYNCED) => Whisper::Synced,
                Some(WHISPER_EXIT_OTHER_LANGUAGE) => Whisper::OtherLanguage,
                Some(WHISPER_EXIT_ALREADY_RIGHT) => Whisper::AlreadyRight,
                _ => Whisper::Failed,
            }
        }
        Ok(Err(e)) => {
            crate::pe!("[pw-whisper] spawn: {e}");
            Whisper::Failed
        }
        Err(e) => {
            crate::pe!("[pw-whisper] join: {e}");
            Whisper::Failed
        }
    };
    let outcome = match outcome {
        Whisper::Synced
            if !accept_sync(&tmp_in, &tmp_out, None)
                || !crate::ffmpeg::convert_sub(&tmp_out, target, "und") =>
        {
            Whisper::Failed
        }
        o => o,
    };
    let _ = std::fs::remove_file(&tmp_in);
    let _ = std::fs::remove_file(&tmp_out);
    outcome
}

/// A copy of one of the owner's subtitles in the language spoken in the video,
/// matched to the transcript. The caller deletes it.
async fn spoken_reference(
    state: &Arc<AppState>,
    owner_id: &str,
    exclude: &std::path::Path,
    video: &std::path::Path,
    words: &std::path::Path,
) -> Option<std::path::PathBuf> {
    let spoken = transcript_lang(words)?;
    let exclude_str = exclude.to_string_lossy().into_owned();
    let subs = {
        let db = state.db.lock().await;
        db.list_subtitles_for_owner(owner_id).ok()?
    };
    for s in subs {
        if s.file_path == exclude_str || lang_code_canon(&s.language) != spoken {
            continue;
        }
        let abs = absolutise(&state.media_root, &s.file_path);
        if !full_enough(&abs, exclude) {
            continue;
        }
        let ext = abs.extension().and_then(|e| e.to_str()).unwrap_or("vtt");
        let copy = exclude.with_extension(format!("spoken.{ext}"));
        if std::fs::copy(&abs, &copy).is_err() {
            continue;
        }
        if matches!(
            run_whisper(video, &copy, &s.language, words).await,
            Whisper::Synced | Whisper::AlreadyRight
        ) {
            return Some(copy);
        }
        let _ = std::fs::remove_file(&copy);
    }
    None
}

fn transcript_lang(words: &std::path::Path) -> Option<&'static str> {
    #[derive(Deserialize)]
    struct Heard {
        lang: Option<String>,
    }
    let heard: Heard = serde_json::from_slice(&std::fs::read(words).ok()?).ok()?;
    crate::lang::canon_lang_code(&heard.lang?)
}

/// Languages of the audio, the main one first.
async fn audio_langs(state: &Arc<AppState>, owner_id: &str) -> Vec<&'static str> {
    if let Some(lang) = transcript_lang(&whisper_cache(state, owner_id)) {
        return vec![lang];
    }
    let video = resolve_video(state, owner_id).await;
    let probe = tokio::task::spawn_blocking(move || crate::ffmpeg::probe_media(&video?).ok())
        .await
        .ok()
        .flatten();
    let tagged: Vec<_> = probe
        .iter()
        .flat_map(|p| &p.audio_tracks)
        .filter_map(|t| crate::lang::canon_lang_code(&t.language))
        .collect();
    if tagged.is_empty() {
        vec![UNTAGGED_AUDIO_LANG]
    } else {
        tagged
    }
}

/// Place of a subtitle language among the audio languages, all others come last.
fn lang_rank(lang: &str, audio: &[&str]) -> usize {
    audio
        .iter()
        .position(|a| crate::lang::same_lang(a, lang))
        .unwrap_or(audio.len())
}

/// Complete subtitles with the video's own timing: tracks from the file before uploads,
/// spoken languages first, since translated tracks can be a second or more off.
async fn own_references(
    state: &Arc<AppState>,
    owner_id: &str,
    target: &std::path::Path,
) -> Vec<std::path::PathBuf> {
    let subs = {
        let db = state.db.lock().await;
        db.list_subtitles_for_owner(owner_id).unwrap_or_default()
    };
    let uploads = upload_dir(state);
    let audio = audio_langs(state, owner_id).await;
    let mut own: Vec<_> = subs
        .iter()
        .filter(|s| !is_fetched_label(&s.label))
        .map(|s| {
            let path = absolutise(&state.media_root, &s.file_path);
            (
                (path.starts_with(&uploads), lang_rank(&s.language, &audio)),
                path,
            )
        })
        .filter(|(_, p)| p != target && full_enough(p, target) && !is_damaged(p))
        .collect();
    own.sort_by_key(|(rank, _)| *rank);
    own.truncate(MAX_REFERENCES);
    own.into_iter().map(|(_, path)| path).collect()
}

fn full_enough(reference: &std::path::Path, target: &std::path::Path) -> bool {
    let lines = |p| std::fs::read_to_string(p).map_or(0, |t| spoken_lines(&t)) as f64;
    lines(reference) >= (lines(target) * MIN_REFERENCE_SHARE).max(1.0)
}

/// Cues with at least one letter in the text, the rest is lost on conversion.
fn spoken_lines(text: &str) -> usize {
    let mut count = 0;
    let mut waiting = false;
    for line in text.lines() {
        if line.contains("-->") {
            waiting = true;
        } else if waiting && line.chars().any(char::is_alphabetic) {
            waiting = false;
            count += 1;
        }
    }
    count
}

fn upload_dir(state: &AppState) -> std::path::PathBuf {
    std::path::Path::new(&state.media_root).join("uploads")
}

/// "English (auto)", "Polish (auto, OpenSubtitles)" and "Polish (AI)" were fetched
/// or translated here, so their timing is only as good as the sync that ran on them.
fn is_fetched_label(label: &str) -> bool {
    label.contains("(auto") || label.contains("(AI)")
}

/// alass to a subtitle reference, checked against the transcript when there is one.
/// alass sometimes guesses a wrong frame rate ratio (25/24 on a 23.976 video) and
/// shifts whole blocks by a minute to make up for it, so with a transcript both
/// variants run and the one that puts more spoken words on screen is kept, never
/// one worse than the file was.
async fn alass_checked(
    reference: &std::path::Path,
    target: &std::path::Path,
    words: &std::path::Path,
) -> bool {
    let Some(heard) = heard_times(words) else {
        return run_alass_with(reference, target, true).await
            || run_alass_with(reference, target, false).await;
    };
    let ext = target.extension().and_then(|e| e.to_str()).unwrap_or("vtt");
    let before = word_coverage(target, &heard);
    let mut best: Option<(f64, std::path::PathBuf)> = None;
    for (guess, tag) in [(true, "fps"), (false, "nofps")] {
        let cand = target.with_extension(format!("cand.{tag}.{ext}"));
        if std::fs::copy(target, &cand).is_err() || !run_alass_with(reference, &cand, guess).await {
            let _ = std::fs::remove_file(&cand);
            continue;
        }
        let score = word_coverage(&cand, &heard).unwrap_or(0.0);
        crate::pi!(
            "[sync] alass {tag}: {:.1}% of spoken words on screen",
            score * 100.0
        );
        if best.as_ref().map_or(true, |(b, _)| score > *b) {
            if let Some((_, old)) = best.replace((score, cand)) {
                let _ = std::fs::remove_file(old);
            }
        } else {
            let _ = std::fs::remove_file(&cand);
        }
    }
    let Some((score, cand)) = best else {
        return false;
    };
    let keep = score >= before.unwrap_or(0.0);
    if keep {
        let _ = std::fs::rename(&cand, target);
    } else {
        crate::pe!(
            "[sync] alass made it worse ({:.1}% -> {:.1}%), keeping the file as it was",
            before.unwrap_or(0.0) * 100.0,
            score * 100.0
        );
        let _ = std::fs::remove_file(&cand);
    }
    keep
}

/// Start times of the words heard in the audio, from pw-whisper-sync's cache.
fn heard_times(words: &std::path::Path) -> Option<Vec<f64>> {
    #[derive(Deserialize)]
    struct Heard {
        words: Vec<(f64, String)>,
    }
    let heard: Heard = serde_json::from_slice(&std::fs::read(words).ok()?).ok()?;
    let mut t: Vec<f64> = heard.words.into_iter().map(|(t, _)| t).collect();
    t.sort_by(|a, b| a.total_cmp(b));
    (t.len() >= 200).then_some(t)
}

/// Share of spoken words that fall inside a cue (with 150 ms either side).
fn word_coverage(sub: &std::path::Path, heard: &[f64]) -> Option<f64> {
    let text = std::fs::read_to_string(sub).ok()?;
    Some(coverage_of(&cue_times(&text), heard))
}

fn coverage_of(cues: &[(f64, f64)], heard: &[f64]) -> f64 {
    if heard.is_empty() {
        return 0.0;
    }
    let mut cues = cues.to_vec();
    cues.sort_by(|a, b| a.0.total_cmp(&b.0));
    // longest cue end so far, so overlapping cues do not hide each other
    let mut reach = Vec::with_capacity(cues.len());
    let mut r = f64::MIN;
    for c in &cues {
        r = r.max(c.1);
        reach.push(r);
    }
    let pad = ON_SCREEN_PAD;
    let on = heard
        .iter()
        .filter(|&&t| {
            let n = cues.partition_point(|c| c.0 - pad <= t);
            n > 0 && reach[n - 1] + pad >= t
        })
        .count();
    on as f64 / heard.len() as f64
}

/// Refuses a result with misplaced lines, unless the rest matches the reference: a file can
/// have a long part missing in the video. Lines cut off at the start are taken out.
fn accept_sync(
    before: &std::path::Path,
    after: &std::path::Path,
    reference: Option<&[(f64, f64)]>,
) -> bool {
    let (Ok(old), Ok(new)) = (
        std::fs::read_to_string(before),
        std::fs::read_to_string(after),
    ) else {
        return false;
    };
    let matches = |cues: &[(f64, f64)]| {
        reference.is_some_and(|r| {
            cues.len() as f64 >= r.len() as f64 * MIN_REFERENCE_SHARE && same_dialogue(r, cues)
        })
    };
    match checked_sync(&old, &new, matches) {
        Ok(None) => true,
        Ok(Some(trimmed)) => std::fs::write(after, trimmed).is_ok(),
        Err(why) => {
            crate::pe!("[sync] result refused: {why}");
            false
        }
    }
}

/// The new text without the lines cut off at the start, None when nothing was cut.
fn checked_sync(
    old: &str,
    new: &str,
    matches: impl Fn(&[(f64, f64)]) -> bool,
) -> Result<Option<String>, String> {
    let (was, now) = (cue_times(old), cue_times(new));
    if now.is_empty() {
        return Err("no lines".into());
    }
    let kept: Vec<_> = now.iter().copied().filter(|c| c.0 > 0.0).collect();
    let cut = at_start(&now).saturating_sub(at_start(&was));
    if cut as f64 > now.len() as f64 * MAX_CUT_SHARE && !matches(&kept) {
        return Err(format!("{cut}/{} lines before the start", now.len()));
    }
    let starts = |cues: &[(f64, f64)]| {
        let mut t: Vec<f64> = cues.iter().map(|c| c.0).collect();
        t.sort_by(f64::total_cmp);
        t
    };
    let furthest = starts(&was)
        .iter()
        .zip(starts(&now))
        .map(|(a, b)| (b - a).abs())
        .fold(0.0, f64::max);
    if was.len() == now.len() && furthest > MAX_SYNC_SHIFT && !matches(&kept) {
        return Err(format!("lines moved by {furthest:.0}s"));
    }
    // a single line can really start at zero
    if cut < 2 {
        return Ok(None);
    }
    let new = new.replace("\r\n", "\n");
    let kept: Vec<&str> = new
        .split("\n\n")
        .filter(|block| at_start(&cue_times(block)) == 0)
        .collect();
    Ok(Some(kept.join("\n\n")))
}

/// Whether two subtitle files, whatever the languages, belong to the same dialogue.
fn same_dialogue(a: &[(f64, f64)], b: &[(f64, f64)]) -> bool {
    shared_starts(a, b) >= MIN_SHARED_STARTS || overlap(a, b) >= MIN_OVERLAP
}

fn fits_speech(cues: &[(f64, f64)], heard: &[f64]) -> bool {
    let words: Vec<_> = heard.iter().map(|t| (*t, t + SPOKEN_WORD)).collect();
    overlap(cues, &words) >= MIN_SPEECH_OVERLAP
}

/// Share of lines starting together in both, 0 for what chance alone gives, 1 for all.
fn shared_starts(a: &[(f64, f64)], b: &[(f64, f64)]) -> f64 {
    let (few, many) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    if few.is_empty() {
        return 0.0;
    }
    let mut starts: Vec<f64> = many.iter().map(|c| c.0).collect();
    starts.sort_by(f64::total_cmp);
    let share = |shift: f64| {
        let together = few.iter().filter(|c| {
            let at = c.0 + shift;
            let next = starts.partition_point(|s| *s < at - SAME_START);
            starts.get(next).is_some_and(|s| *s <= at + SAME_START)
        });
        together.count() as f64 / few.len() as f64
    };
    let shifts = CHANCE_SHIFTS.iter().flat_map(|s| [-s, *s]);
    let chance = shifts.map(share).sum::<f64>() / (CHANCE_SHIFTS.len() * 2) as f64;
    if chance >= 1.0 {
        return 0.0;
    }
    (share(0.0) - chance) / (1.0 - chance)
}

/// Correlation of the time with a line on screen, from -1 to 1.
fn overlap(a: &[(f64, f64)], b: &[(f64, f64)]) -> f64 {
    let end = a.iter().chain(b).map(|c| c.1).fold(0.0, f64::max);
    let steps = (end * TIMELINE_RATE) as usize + 1;
    let timeline = |cues: &[(f64, f64)]| {
        let mut on = vec![false; steps];
        for (from, to) in cues {
            let from = ((from.max(0.0) * TIMELINE_RATE) as usize).min(steps);
            let to = ((to.max(0.0) * TIMELINE_RATE) as usize + 1).min(steps);
            on[from..to.max(from)].fill(true);
        }
        on
    };
    let (a, b) = (timeline(a), timeline(b));
    let count = |on: &[bool]| on.iter().filter(|x| **x).count() as f64;
    let both = a.iter().zip(&b).filter(|(x, y)| **x && **y).count() as f64;
    let (n, a, b) = (steps as f64, count(&a), count(&b));
    let spread = (a * (n - a) * b * (n - b)).sqrt();
    if spread == 0.0 {
        return 0.0;
    }
    (n * both - a * b) / spread
}

fn times_of(file: &std::path::Path) -> Vec<(f64, f64)> {
    std::fs::read_to_string(file).map_or_else(|_| Vec::new(), |t| cue_times(&t))
}

/// SRT with the times only. ffmpeg ends a conversion at a stray blank line in a cue.
fn srt_of_times(cues: &[(f64, f64)]) -> String {
    let time = |t: f64| {
        let ms = (t.max(0.0) * 1000.0).round() as u64;
        let (s, ms) = (ms / 1000, ms % 1000);
        format!("{:02}:{:02}:{:02},{ms:03}", s / 3600, s / 60 % 60, s % 60)
    };
    cues.iter()
        .enumerate()
        .map(|(i, (from, to))| {
            format!(
                "{0}\n{1} --> {2}\nline {0}\n\n",
                i + 1,
                time(*from),
                time(*to)
            )
        })
        .collect()
}

fn is_damaged(file: &std::path::Path) -> bool {
    at_start(&times_of(file)) > DAMAGED_FROM
}

fn at_start(cues: &[(f64, f64)]) -> usize {
    cues.iter().filter(|c| c.0 == 0.0).count()
}

/// Start and end of every cue in an SRT or WebVTT file.
fn cue_times(text: &str) -> Vec<(f64, f64)> {
    fn secs(s: &str) -> Option<f64> {
        let s = s.trim().split_whitespace().next()?.replace(',', ".");
        let mut total = 0.0;
        for part in s.split(':') {
            total = total * 60.0 + part.parse::<f64>().ok()?;
        }
        Some(total)
    }
    text.lines()
        .filter_map(|l| {
            let (a, b) = l.split_once("-->")?;
            Some((secs(a)?, secs(b)?))
        })
        .collect()
}

async fn run_alass_with(
    reference: &std::path::Path,
    target: &std::path::Path,
    guess_fps: bool,
) -> bool {
    let tmp_in = target.with_extension("alass.in.srt");
    if !crate::ffmpeg::convert_sub(target, &tmp_in, "und") {
        return false;
    }
    // a video goes to alass as it is: it reads the audio and finds the speech
    let is_sub = matches!(
        reference.extension().and_then(|e| e.to_str()),
        Some("srt" | "vtt" | "ass" | "ssa" | "sub")
    );
    let ref_srt = if is_sub {
        target.with_extension("alass.ref.srt")
    } else {
        reference.to_path_buf()
    };
    let ref_times = is_sub
        .then(|| times_of(reference))
        .filter(|t| !t.is_empty());
    let ref_ready = match &ref_times {
        Some(times) => std::fs::write(&ref_srt, srt_of_times(times)).is_ok(),
        None => !is_sub || crate::ffmpeg::convert_sub(reference, &ref_srt, "und"),
    };
    if !ref_ready {
        let _ = std::fs::remove_file(&tmp_in);
        return false;
    }
    let tmp_out = target.with_extension("alass.out.srt");

    let ref_size = std::fs::metadata(&ref_srt).map(|m| m.len()).unwrap_or(0);
    let in_size = std::fs::metadata(&tmp_in).map(|m| m.len()).unwrap_or(0);
    crate::pi!(
        "[alass] ref={} ({} bytes) in={} ({} bytes)",
        ref_srt.display(),
        ref_size,
        tmp_in.display(),
        in_size
    );

    let ref_owned = ref_srt.clone();
    let in_owned = tmp_in.clone();
    let out_owned = tmp_out.clone();
    let result = tokio::task::spawn_blocking(move || {
        let mut cmd = std::process::Command::new(ALASS_BIN);
        cmd.stdin(std::process::Stdio::null());
        if !guess_fps {
            cmd.arg("--disable-fps-guessing");
        }
        cmd.arg(&ref_owned).arg(&in_owned).arg(&out_owned);
        crate::ffmpeg::throttled(cmd)
    })
    .await;

    if is_sub {
        let _ = std::fs::remove_file(&ref_srt);
    }

    if let Ok(Ok(o)) = &result {
        let stderr = String::from_utf8_lossy(&o.stderr);
        for line in stderr.lines() {
            let line = line.trim();
            if line.is_empty() || line.contains("/s ") || line.contains('%') {
                continue;
            }
            crate::pe!("[alass:err] {line}");
        }
        let stdout = String::from_utf8_lossy(&o.stdout);
        for line in stdout.lines() {
            let line = line.trim();
            if !line.is_empty() {
                crate::pi!("[alass:out] {line}");
            }
        }
        if !o.status.success() {
            crate::pe!("[alass] exit {}", o.status);
        }
    } else if let Ok(Err(e)) = &result {
        crate::pe!("[alass] spawn: {e}");
    }

    let ok = matches!(&result, Ok(Ok(o)) if o.status.success())
        && accept_sync(&tmp_in, &tmp_out, ref_times.as_deref())
        && crate::ffmpeg::convert_sub(&tmp_out, target, "und");
    let _ = std::fs::remove_file(&tmp_in);
    let _ = std::fs::remove_file(&tmp_out);
    ok
}

async fn run_ffsubsync(video: &std::path::Path, target: &std::path::Path) -> bool {
    let tmp_in = target.with_extension("ffsubsync.in.srt");
    if !crate::ffmpeg::convert_sub(target, &tmp_in, "und") {
        return false;
    }
    let tmp_out = target.with_extension("ffsubsync.out.srt");

    let video_owned = video.to_path_buf();
    let in_owned = tmp_in.clone();
    let out_owned = tmp_out.clone();
    let result = tokio::task::spawn_blocking(move || {
        let mut cmd = std::process::Command::new(FFSUBSYNC_BIN);
        cmd.arg(&video_owned)
            .arg("-i")
            .arg(&in_owned)
            .arg("-o")
            .arg(&out_owned);
        crate::ffmpeg::throttled(cmd)
    })
    .await;

    if let Ok(Ok(o)) = &result {
        for line in String::from_utf8_lossy(&o.stdout).lines() {
            if !line.trim().is_empty() {
                crate::pi!("[ffsubsync] {line}");
            }
        }
        for line in String::from_utf8_lossy(&o.stderr).lines() {
            if !line.trim().is_empty() {
                crate::pe!("[ffsubsync] {line}");
            }
        }
        if !o.status.success() {
            crate::pe!("[ffsubsync] exit {}", o.status);
        }
    } else if let Ok(Err(e)) = &result {
        crate::pe!("[ffsubsync] spawn: {e}");
    }

    let ok = matches!(&result, Ok(Ok(o)) if o.status.success())
        && accept_sync(&tmp_in, &tmp_out, None)
        && crate::ffmpeg::convert_sub(&tmp_out, target, "und");
    let _ = std::fs::remove_file(&tmp_in);
    let _ = std::fs::remove_file(&tmp_out);
    ok
}

type WyzieCacheKey = (i64, Option<i32>, Option<i32>, String);
struct WyzieCacheEntry {
    entries: Vec<WyzieEntry>,
    at: std::time::Instant,
}
static WYZIE_CACHE: std::sync::OnceLock<
    tokio::sync::Mutex<std::collections::HashMap<WyzieCacheKey, WyzieCacheEntry>>,
> = std::sync::OnceLock::new();
const WYZIE_CACHE_TTL_SECS: u64 = 3600;

fn wyzie_cache(
) -> &'static tokio::sync::Mutex<std::collections::HashMap<WyzieCacheKey, WyzieCacheEntry>> {
    WYZIE_CACHE.get_or_init(|| tokio::sync::Mutex::new(std::collections::HashMap::new()))
}

async fn wyzie_search(
    keys: &[String],
    tmdb_id: i64,
    season: Option<i32>,
    episode: Option<i32>,
    language: &str,
) -> Option<Vec<WyzieEntry>> {
    if keys.is_empty() {
        return None;
    }

    let cache_key: WyzieCacheKey = (tmdb_id, season, episode, language.to_string());
    {
        let mut cache = wyzie_cache().lock().await;
        if let Some(entry) = cache.get(&cache_key) {
            if entry.at.elapsed().as_secs() < WYZIE_CACHE_TTL_SECS && !entry.entries.is_empty() {
                crate::pi!("[wyzie] cache hit tmdb={tmdb_id} s={season:?} e={episode:?} lang={language} ({} entries, age={}s)", entry.entries.len(), entry.at.elapsed().as_secs());
                return Some(entry.entries.clone());
            }
            cache.remove(&cache_key);
        }
    }

    let mut base: Vec<(String, String)> = vec![
        ("id".into(), tmdb_id.to_string()),
        ("source".into(), "all".into()),
    ];
    if !language.is_empty() {
        base.push(("language".into(), language.into()));
    }
    if let (Some(s), Some(e)) = (season, episode) {
        base.push(("season".into(), s.to_string()));
        base.push(("episode".into(), e.to_string()));
    }
    let client = reqwest::Client::builder()
        .user_agent("curl/8.5.0")
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());
    for (idx, k) in keys.iter().enumerate() {
        let mut params = Vec::with_capacity(base.len() + 1);
        params.push(("key".into(), k.clone()));
        params.extend(base.clone());
        let req = client
            .get("https://sub.wyzie.io/search")
            .query(&params)
            .header("Accept", "*/*");
        crate::pi!(
            "[wyzie] search key #{idx} tmdb={tmdb_id} s={season:?} e={episode:?} lang={language}"
        );
        let resp = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                let reason = if e.is_timeout() {
                    "timed out"
                } else {
                    "request failed"
                };
                crate::pe!("[wyzie] key #{idx} search {reason}");
                continue;
            }
        };
        let status = resp.status();
        if status.as_u16() == 401 || status.as_u16() == 403 || status.as_u16() == 429 {
            crate::pe!("[wyzie] key #{idx} {language}: {status}, trying next");
            continue;
        }
        if status.as_u16() == 400 || status.as_u16() == 404 {
            let body = resp.text().await.unwrap_or_default();
            if body.to_lowercase().contains("no subtitles") {
                crate::pi!("[wyzie] {language} tmdb={tmdb_id}: empty result (not cached, will retry on next search)");
                return Some(Vec::new());
            }
            crate::pe!("[wyzie] key #{idx} {language}: {status}");
            continue;
        }
        if !status.is_success() {
            crate::pe!("[wyzie] key #{idx} {language}: {status}");
            continue;
        }
        let body = match resp.text().await {
            Ok(b) => b,
            Err(e) => {
                crate::pe!("[wyzie] key #{idx} body read: {e}");
                continue;
            }
        };
        crate::pi!(
            "[wyzie] key #{idx} {language}: 200 OK, body len={}",
            body.len()
        );
        match serde_json::from_str::<Vec<WyzieEntry>>(&body) {
            Ok(v) => {
                if v.is_empty() {
                    crate::pi!(
                        "[wyzie] {language} tmdb={tmdb_id}: 200 OK but 0 entries (not cached)"
                    );
                } else {
                    let mut cache = wyzie_cache().lock().await;
                    cache.insert(
                        cache_key,
                        WyzieCacheEntry {
                            entries: v.clone(),
                            at: std::time::Instant::now(),
                        },
                    );
                    crate::pi!(
                        "[wyzie] {language} tmdb={tmdb_id}: cached {} entries",
                        v.len()
                    );
                }
                return Some(v);
            }
            Err(e) => {
                crate::pe!("[wyzie] key #{idx} {language} parse: {e}");
                continue;
            }
        }
    }
    crate::pe!("[wyzie] all keys exhausted for {language}");
    None
}

async fn search_wyzie(
    State(state): State<Arc<AppState>>,
    AxPath(owner_id): AxPath<String>,
    Query(q): Query<WyzieQuery>,
) -> Response {
    let keys = state.wyzie_keys_rotated().await;
    if keys.is_empty() {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "wyzie key not configured (set WYZIE_API_KEY, claim at https://sub.wyzie.io/redeem)",
        )
            .into_response();
    }

    let (tmdb_id, season, episode) = match resolve_wyzie_target(&state, &owner_id).await {
        Ok(Some(t)) => t,
        Ok(None) => return (StatusCode::NOT_FOUND, "no tmdb id for owner").into_response(),
        Err(e) => {
            crate::pe!("[subs] wyzie target lookup: {e}");
            return (StatusCode::INTERNAL_SERVER_ERROR, "db error").into_response();
        }
    };

    let lang = q
        .language
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("");
    match wyzie_search(&keys, tmdb_id, season, episode, lang).await {
        Some(entries) => {
            crate::pi!(
                "[subs] wyzie returned {} entries for tmdb_id={tmdb_id}",
                entries.len()
            );
            Json(entries).into_response()
        }
        None => (StatusCode::BAD_GATEWAY, "wyzie keys exhausted").into_response(),
    }
}

#[derive(Deserialize)]
struct AiTranslateReq {
    target: String,
}

/// The stored language code for any spelling, or UNKNOWN_LANG.
fn lang_code_canon(code: &str) -> &'static str {
    crate::lang::canon_lang_code(code).unwrap_or(crate::lang::UNKNOWN_LANG)
}

async fn ai_translate(
    State(state): State<Arc<AppState>>,
    AxPath(owner_id): AxPath<String>,
    Json(req): Json<AiTranslateReq>,
) -> Response {
    let keys = state.wyzie_keys_rotated().await;
    if keys.is_empty() {
        return (StatusCode::SERVICE_UNAVAILABLE, "wyzie key not configured").into_response();
    }

    let (tmdb_id, season, episode) = match resolve_wyzie_target(&state, &owner_id).await {
        Ok(Some(t)) => t,
        Ok(None) => return (StatusCode::NOT_FOUND, "no tmdb id for owner").into_response(),
        Err(e) => {
            crate::pe!("[subs] translate target lookup: {e}");
            return (StatusCode::INTERNAL_SERVER_ERROR, "db error").into_response();
        }
    };

    let target_code = lang_code_canon(&req.target);
    let target_full = crate::lang::lang_name(match target_code {
        crate::lang::UNKNOWN_LANG => AI_TRANSLATE_FALLBACK_LANG,
        known => known,
    });
    crate::pi!("[subs] ai-translate {owner_id} -> {target_full} (tmdb_id={tmdb_id} s={season:?} e={episode:?})");

    let mut base: Vec<(String, String)> = vec![
        ("id".into(), tmdb_id.to_string()),
        ("target".into(), target_full.clone()),
        ("source".into(), "all".into()),
    ];
    if let (Some(s), Some(e)) = (season, episode) {
        base.push(("season".into(), s.to_string()));
        base.push(("episode".into(), e.to_string()));
    }

    let mut bytes: Vec<u8> = Vec::new();
    let mut raw_fmt = String::from("srt");
    let mut last_status: Option<u16> = None;
    let deadline = tokio::time::Instant::now() + SUBTITLE_TRANSLATE_DEADLINE;
    const TRANSLATE_RETRY_MS: u64 = 2_000;
    const TRANSLATE_MAX_ATTEMPTS: usize = 90;

    'outer: for (idx, k) in keys.iter().enumerate() {
        let mut p = vec![("key".into(), k.clone())];
        p.extend(base.clone());
        let mut request_url =
            reqwest::Url::parse("https://sub.wyzie.io/translate").expect("static wyzie url");
        request_url
            .query_pairs_mut()
            .extend_pairs(p.iter().map(|(key, value)| (key.as_str(), value.as_str())));

        for attempt in 0..TRANSLATE_MAX_ATTEMPTS {
            if attempt > 0 {
                if tokio::time::Instant::now() >= deadline {
                    return (StatusCode::GATEWAY_TIMEOUT, "translation timed out").into_response();
                }
                tokio::time::sleep(std::time::Duration::from_millis(TRANSLATE_RETRY_MS)).await;
            }
            let fetched = match tokio::time::timeout_at(
                deadline,
                fetch_public_subtitle_once(request_url.as_str()),
            )
            .await
            {
                Ok(Ok(fetched)) => fetched,
                Ok(Err(
                    SubtitleFetchError::InvalidUrl
                    | SubtitleFetchError::BlockedAddress
                    | SubtitleFetchError::TooManyRedirects,
                )) => {
                    return (StatusCode::BAD_GATEWAY, "translation upstream rejected")
                        .into_response()
                }
                Ok(Err(SubtitleFetchError::TooLarge)) => {
                    return (StatusCode::BAD_GATEWAY, "translation response too large")
                        .into_response()
                }
                Ok(Err(e)) => {
                    crate::pe!(
                        "[subs] translate key #{idx} attempt {attempt}: {}",
                        e.label()
                    );
                    continue;
                }
                Err(_) => {
                    return (StatusCode::GATEWAY_TIMEOUT, "translation timed out").into_response()
                }
            };
            let status = fetched.status;
            last_status = Some(status.as_u16());
            if status.as_u16() == 401 || status.as_u16() == 403 || status.as_u16() == 429 {
                crate::pe!("[subs] translate key #{idx}: {status}, trying next key");
                continue 'outer;
            }
            if status.as_u16() == 404 {
                crate::pe!("[subs] translate {target_code}: wyzie has no source subs");
                return (
                    StatusCode::NOT_FOUND,
                    "wyzie has no source subs to translate",
                )
                    .into_response();
            }
            if (502..=504).contains(&status.as_u16()) {
                if attempt == 0 || attempt % 10 == 9 {
                    crate::pe!(
                        "[subs] translate key #{idx} attempt {}/{}: {} (still waiting)",
                        attempt + 1,
                        TRANSLATE_MAX_ATTEMPTS,
                        status
                    );
                }
                continue;
            }
            if !status.is_success() {
                crate::pe!("[subs] translate key #{idx}: {status}, trying next key");
                continue 'outer;
            }
            let ctype = fetched.content_type;
            let body = fetched.bytes;
            if body.is_empty() {
                crate::pe!("[subs] translate key #{idx}: empty body");
                continue;
            }
            if ctype.contains("application/json") || body.starts_with(b"{") {
                crate::pe!("[subs] translate key #{idx}: got json error response");
                continue 'outer;
            }
            if ctype.contains("vtt") || body.starts_with(b"WEBVTT") {
                raw_fmt = "vtt".into();
            } else if ctype.contains("ass") || body.windows(11).any(|w| w == b"[Script Info") {
                raw_fmt = "ass".into();
            } else {
                raw_fmt = "srt".into();
            }
            bytes = body;
            break 'outer;
        }
    }

    if bytes.is_empty() {
        let msg = format!("wyzie translate failed (last status: {:?})", last_status);
        return (StatusCode::BAD_GATEWAY, msg).into_response();
    }

    let upload_dir = upload_dir(&state);
    let _ = std::fs::create_dir_all(&upload_dir);

    let sub_id = uuid::Uuid::new_v4().to_string();
    let staging = upload_dir.join(format!("{sub_id}.in.{raw_fmt}"));
    if std::fs::write(&staging, &bytes).is_err() {
        return (StatusCode::INTERNAL_SERVER_ERROR, "staging write failed").into_response();
    }
    let dest = upload_dir.join(format!("{sub_id}.vtt"));
    let ok = crate::ffmpeg::convert_sub(&staging, &dest, target_code);
    let _ = std::fs::remove_file(&staging);
    if !ok {
        return (StatusCode::INTERNAL_SERVER_ERROR, "convert failed").into_response();
    }

    let label = format!("{target_full} (AI)");
    let sub = crate::models::Subtitle {
        id: sub_id,
        owner_id: owner_id.clone(),
        language: target_code.into(),
        label,
        format: "vtt".into(),
        file_path: dest.to_string_lossy().into_owned(),
        is_default: false,
        media_id: None,
    };
    {
        let db = state.db.lock().await;
        if let Err(e) = db.create_subtitle(&sub) {
            crate::pe!("[subs] translate db: {e}");
            let _ = std::fs::remove_file(&dest);
            return (StatusCode::INTERNAL_SERVER_ERROR, "db insert failed").into_response();
        }
    }
    crate::pi!("[subs] ai-translated {target_code} saved for owner={owner_id}, syncing...");

    let synced = sync_fetched(&state, &owner_id, &dest, target_code, false).await;
    if synced {
        crate::pi!("[subs] ai-translated {target_code} synced ok");
    } else {
        crate::pe!("[subs] ai-translated {target_code} sync skipped/failed, keeping unsynced");
    }
    sync_later(&state, &owner_id, &dest, target_code);

    (StatusCode::OK, Json(sub)).into_response()
}

async fn resolve_wyzie_target(
    state: &Arc<AppState>,
    owner_id: &str,
) -> Result<Option<(i64, Option<i32>, Option<i32>)>, rusqlite::Error> {
    let db = state.db.lock().await;
    if let Some(ep) = db.find_episode_by_id(owner_id)? {
        if let Some(parent) = db.find_media_by_id(&ep.media_id)? {
            return Ok(parent
                .tmdb_id
                .map(|t| (t, Some(ep.season), Some(ep.episode))));
        }
        return Ok(None);
    }
    if let Some(m) = db.find_media_by_id(owner_id)? {
        return Ok(m.tmdb_id.map(|t| (t, None, None)));
    }
    Ok(None)
}

#[derive(Deserialize)]
struct FetchReq {
    owner_id: String,
    url: String,
    language: Option<String>,
    label: Option<String>,
    format: Option<String>,
}

async fn fetch_from_url(
    State(state): State<Arc<AppState>>,
    Json(body): Json<FetchReq>,
) -> Response {
    if body.owner_id.is_empty() || body.url.is_empty() {
        return (StatusCode::BAD_REQUEST, "owner_id and url required").into_response();
    }

    let language = body
        .language
        .clone()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "und".into());
    let original_url = match parse_subtitle_url(&body.url) {
        Ok(url) => url,
        Err(SubtitleFetchError::BlockedAddress) => {
            return (StatusCode::BAD_REQUEST, "url target is not public").into_response()
        }
        Err(_) => return (StatusCode::BAD_REQUEST, "bad url").into_response(),
    };
    let fetch_url = if is_wyzie_url(&original_url) {
        rewrite_wyzie_encoding(&body.url, &language)
    } else {
        body.url.clone()
    };
    let parsed_url = match parse_subtitle_url(&fetch_url) {
        Ok(url) => url,
        Err(SubtitleFetchError::BlockedAddress) => {
            return (StatusCode::BAD_REQUEST, "url target is not public").into_response()
        }
        Err(_) => return (StatusCode::BAD_REQUEST, "bad url").into_response(),
    };
    crate::pi!(
        "[subs] fetching subtitle from {}",
        parsed_url.host_str().unwrap_or("unknown")
    );

    let is_ai_translate = is_wyzie_translate_url(&parsed_url);
    let (retry_delay_ms, max_attempts) = if is_ai_translate {
        (2_000u64, 90usize)
    } else {
        (1_500u64, 5usize)
    };
    let deadline = tokio::time::Instant::now()
        + if is_ai_translate {
            SUBTITLE_TRANSLATE_DEADLINE
        } else {
            SUBTITLE_FETCH_DEADLINE
        };
    let mut bytes: Vec<u8> = Vec::new();
    let mut last_err = "empty response";
    let mut timed_out = false;
    for attempt in 0..max_attempts {
        if attempt > 0 {
            if tokio::time::Instant::now() >= deadline {
                timed_out = true;
                last_err = "timed out";
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(retry_delay_ms)).await;
        }
        let fetched =
            match tokio::time::timeout_at(deadline, fetch_public_subtitle_once(&fetch_url)).await {
                Ok(Ok(fetched)) => fetched,
                Ok(Err(SubtitleFetchError::InvalidUrl)) => {
                    return (StatusCode::BAD_REQUEST, "bad url").into_response()
                }
                Ok(Err(SubtitleFetchError::BlockedAddress)) => {
                    return (StatusCode::BAD_REQUEST, "url target is not public").into_response()
                }
                Ok(Err(SubtitleFetchError::TooLarge)) => {
                    return (StatusCode::PAYLOAD_TOO_LARGE, "subtitle response too large")
                        .into_response()
                }
                Ok(Err(SubtitleFetchError::TooManyRedirects)) => {
                    return (StatusCode::BAD_GATEWAY, "too many upstream redirects").into_response()
                }
                Ok(Err(e)) => {
                    last_err = e.label();
                    crate::pe!(
                        "[subs] fetch attempt {}/{}: {}",
                        attempt + 1,
                        max_attempts,
                        e.label()
                    );
                    continue;
                }
                Err(_) => {
                    timed_out = true;
                    last_err = "timed out";
                    break;
                }
            };
        let status = fetched.status;
        if (502..=504).contains(&status.as_u16()) {
            last_err = "upstream unavailable";
            if attempt == 0 || attempt % 10 == 9 {
                crate::pe!(
                    "[subs] fetch attempt {}/{}: {} (still waiting)",
                    attempt + 1,
                    max_attempts,
                    status
                );
            }
            continue;
        }
        if !status.is_success() {
            crate::pe!("[subs] fetch: {status}");
            return (StatusCode::BAD_GATEWAY, format!("upstream {status}")).into_response();
        }
        if fetched.bytes.is_empty() {
            last_err = "empty response";
            crate::pe!(
                "[subs] fetch attempt {}/{}: empty response",
                attempt + 1,
                max_attempts
            );
            if !is_ai_translate {
                break;
            }
            continue;
        }
        bytes = fetched.bytes;
        break;
    }
    if bytes.is_empty() {
        let status = if timed_out {
            StatusCode::GATEWAY_TIMEOUT
        } else {
            StatusCode::BAD_GATEWAY
        };
        return (status, format!("fetch failed: {last_err}")).into_response();
    }

    let raw_format = body
        .format
        .as_deref()
        .map(|s| s.to_ascii_lowercase())
        .or_else(|| {
            body.url
                .rsplit('.')
                .next()
                .map(|s| s.split('?').next().unwrap_or(s).to_ascii_lowercase())
        })
        .filter(|s| matches!(s.as_str(), "srt" | "vtt" | "ass" | "ssa"))
        .unwrap_or_else(|| "srt".into());

    let target_ext = match raw_format.as_str() {
        "vtt" | "ass" | "ssa" => raw_format.clone(),
        _ => "vtt".into(),
    };

    let label = pretty_label(&language, body.label.as_deref().unwrap_or(""));

    let sub_id = uuid::Uuid::new_v4().to_string();
    let upload_dir = upload_dir(&state);
    if let Err(e) = std::fs::create_dir_all(&upload_dir) {
        crate::pe!("[subs] fetch mkdir: {e}");
        return (StatusCode::INTERNAL_SERVER_ERROR, "mkdir failed").into_response();
    }
    let staging = upload_dir.join(format!("{sub_id}.in.{raw_format}"));
    if let Err(e) = std::fs::write(&staging, &bytes) {
        crate::pe!("[subs] fetch staging write: {e}");
        return (StatusCode::INTERNAL_SERVER_ERROR, "write failed").into_response();
    }

    let dest = upload_dir.join(format!("{sub_id}.{target_ext}"));
    let ok = crate::ffmpeg::convert_sub(&staging, &dest, &language);
    let _ = std::fs::remove_file(&staging);
    if !ok {
        return (StatusCode::UNPROCESSABLE_ENTITY, "convert failed").into_response();
    }

    if !sync_fetched(&state, &body.owner_id, &dest, &language, false).await {
        crate::pe!("[subs] sync failed for {sub_id}, keeping unsynced");
    }

    let sub = crate::models::Subtitle {
        id: sub_id,
        owner_id: body.owner_id,
        language,
        label,
        format: target_ext,
        file_path: dest.to_string_lossy().into_owned(),
        is_default: false,
        media_id: None,
    };
    let db = state.db.lock().await;
    if let Err(e) = db.create_subtitle(&sub) {
        crate::pe!("[subs] fetch db insert: {e}");
        let _ = std::fs::remove_file(&dest);
        return (StatusCode::INTERNAL_SERVER_ERROR, "db error").into_response();
    }
    drop(db);
    crate::pi!("[subs] fetched wyzie sub {} for {}", sub.id, sub.owner_id);
    sync_later(&state, &sub.owner_id, &dest, &sub.language);
    Json(sub).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtitle_urls_reject_private_and_disguised_loopback_ips() {
        for raw in [
            "http://127.0.0.1/sub.srt",
            "http://169.254.169.254/latest/meta-data",
            "http://10.0.0.5/sub.srt",
            "http://[::1]/sub.srt",
            "http://[fc00::1]/sub.srt",
            "http://2130706433/sub.srt",
            "http://0x7f000001/sub.srt",
        ] {
            assert!(
                matches!(
                    parse_subtitle_url(raw),
                    Err(SubtitleFetchError::BlockedAddress)
                ),
                "{raw} should be blocked"
            );
        }
    }

    #[test]
    fn subtitle_urls_only_accept_plain_http_urls() {
        assert!(parse_subtitle_url("https://example.com/sub.srt").is_ok());
        assert!(matches!(
            parse_subtitle_url("file:///etc/passwd"),
            Err(SubtitleFetchError::InvalidUrl)
        ));
        assert!(matches!(
            parse_subtitle_url("https://user:secret@example.com/sub.srt"),
            Err(SubtitleFetchError::InvalidUrl)
        ));
    }

    #[test]
    fn cue_times_read_srt_and_vtt() {
        let srt = "1
00:00:01,500 --> 00:00:03,000
Hi

2
01:02:03,250 --> 01:02:04,000
Yo
";
        assert_eq!(cue_times(srt), vec![(1.5, 3.0), (3723.25, 3724.0)]);
        let vtt = "WEBVTT

00:12.680 --> 00:15.412 line:90%
Looking
";
        assert_eq!(cue_times(vtt), vec![(12.68, 15.412)]);
    }

    /// SRT with a line every ten seconds, moved by `shift` and cut at zero as alass does.
    fn srt(lines: usize, shift: f64) -> String {
        let times: Vec<_> = (0..lines)
            .map(|i| 5.0 + i as f64 * 10.0 + shift)
            .map(|from| (from, from.max(0.0) + 2.0))
            .collect();
        srt_of_times(&times)
    }

    /// Lines at uneven times, other for every `seed`, like the talk of one episode.
    fn talk(seed: u64, lines: usize) -> Vec<(f64, f64)> {
        let mut x = seed;
        let mut next = || {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (x >> 33) as f64 / (1u64 << 31) as f64
        };
        let mut at = 20.0;
        (0..lines)
            .map(|_| {
                at += 1.0 + next() * 6.0;
                let cue = (at, at + 1.0 + next() * 2.0);
                at = cue.1;
                cue
            })
            .collect()
    }

    #[test]
    fn another_episode_is_told_apart() {
        let english = talk(1, 600);
        // a translation: some lines dropped, starts a little off
        let polish: Vec<_> = english
            .iter()
            .enumerate()
            .filter(|(i, _)| i % 5 != 0)
            .map(|(i, c)| (c.0 + (i % 3) as f64 * 0.1, c.1 + 0.2))
            .collect();
        let other = talk(2, 600);
        assert!(same_dialogue(&english, &polish) && same_dialogue(&polish, &english));
        assert!(!same_dialogue(&english, &other));
        assert!(!same_dialogue(&english, &[]));

        let words = |cues: &[(f64, f64)]| -> Vec<f64> {
            cues.iter()
                .flat_map(|c| [c.0, c.0 + 0.4, c.0 + 0.8])
                .collect()
        };
        assert!(fits_speech(&polish, &words(&english)));
        assert!(!fits_speech(&other, &words(&english)));
    }

    #[test]
    fn a_long_part_missing_in_the_video_is_cut_when_the_rest_matches() {
        let film = talk(3, 300);
        let special = talk(4, 200);
        let long = 1500.0;
        let whole: Vec<_> = special
            .iter()
            .copied()
            .chain(film.iter().map(|c| (c.0 + long, c.1 + long)))
            .collect();
        let moved: Vec<_> = whole
            .iter()
            .map(|c| ((c.0 - long).max(0.0), c.1 - long))
            .collect();
        let (old, new) = (srt_of_times(&whole), srt_of_times(&moved));

        assert!(checked_sync(&old, &new, |_| false).is_err());
        let cut = checked_sync(&old, &new, |c| same_dialogue(&film, c))
            .unwrap()
            .unwrap();
        assert_eq!(cue_times(&cut).len(), film.len());
    }

    #[test]
    fn episodes_next_to_the_wanted_one_are_searched_last() {
        let video = |episode| Wanted {
            owner_id: "v",
            tmdb_id: 1,
            season: episode,
            episode,
        };
        let order = |e| -> Vec<_> {
            searched_episodes(video(e))
                .iter()
                .map(|(w, _)| w.episode)
                .collect()
        };
        assert_eq!(order(Some(5)), [Some(5), Some(4), Some(6)]);
        assert_eq!(order(Some(1)), [Some(1), Some(2)]);
        assert_eq!(order(None), [None]);
    }

    #[test]
    fn sync_results_with_misplaced_lines_are_refused() {
        let old = srt(100, 0.0);
        assert_eq!(checked_sync(&old, &srt(100, -2.0), |_| false), Ok(None));
        assert_eq!(checked_sync(&old, &srt(100, 40.0), |_| false), Ok(None));
        // most of the film before the start, too far, empty
        assert!(checked_sync(&old, &srt(100, -900.0), |_| false).is_err());
        assert!(checked_sync(&old, &srt(100, 2700.0), |_| false).is_err());
        assert!(checked_sync(&old, "", |_| false).is_err());
    }

    #[test]
    fn a_recap_missing_in_the_video_is_cut_off() {
        for end in ["\n", "\r\n"] {
            let new = srt(100, -42.0).replace('\n', end);
            let cut = checked_sync(&srt(100, 0.0), &new, |_| false)
                .unwrap()
                .unwrap();
            assert_eq!(at_start(&cue_times(&cut)), 0);
            assert_eq!(cue_times(&cut).len(), 96);
            assert!(!cut.contains("line 4\n") && cut.contains("line 5\n"));
        }
    }

    #[test]
    fn subtitles_in_a_spoken_language_rank_first() {
        let mut langs = ["dan", "pl", "en", "Arabic", "rus"];
        langs.sort_by_key(|l| lang_rank(l, &["rus", "eng"]));
        assert_eq!(langs, ["rus", "en", "dan", "pl", "Arabic"]);
        assert_eq!(lang_rank("eng", &[UNTAGGED_AUDIO_LANG]), 0);
    }

    #[test]
    fn references_need_enough_readable_lines() {
        let dir = std::env::temp_dir().join(format!("pw-ref-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = |name: &str, text: String| {
            let path = dir.join(name);
            std::fs::write(&path, text).unwrap();
            path
        };
        let target = file("target.srt", srt(100, 0.0));
        let full = file("full.srt", srt(60, 0.0));
        let forced = file("forced.srt", srt(5, 0.0));
        let unreadable = file("unreadable.srt", srt(100, 0.0).replace("line", " , "));
        let japanese = file("japanese.srt", srt(100, 0.0).replace("line", "行"));
        let damaged = file("damaged.srt", srt(100, -300.0));
        let ok = [&full, &forced, &unreadable, &japanese].map(|r| full_enough(r, &target));
        let found = [&full, &damaged].map(|p| is_damaged(p));
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(ok, [true, false, false, true]);
        assert_eq!(found, [false, true]);
    }

    #[test]
    fn coverage_counts_words_inside_cues() {
        let cues = [(10.0, 20.0), (12.0, 13.0), (30.0, 31.0)];
        let heard = [5.0, 11.0, 19.5, 20.1, 25.0, 30.5];
        // 11, 19.5 (inside the long cue past the short one), 20.1 (padding), 30.5
        assert!((coverage_of(&cues, &heard) - 4.0 / 6.0).abs() < 1e-9);
        assert_eq!(coverage_of(&cues, &[]), 0.0);
    }

    #[test]
    fn only_subtitles_with_the_videos_timing_are_references() {
        for fetched in [
            "English (auto)",
            "Polish (auto, OpenSubtitles)",
            "Polish (AI)",
        ] {
            assert!(is_fetched_label(fetched), "{fetched}");
        }
        for own in ["English", "Polish", "English [SDH]"] {
            assert!(!is_fetched_label(own), "{own}");
        }
    }

    #[test]
    fn wyzie_detection_requires_the_exact_host() {
        let real = parse_subtitle_url("https://sub.wyzie.io/translate?target=Polish").unwrap();
        let fake =
            parse_subtitle_url("https://sub.wyzie.io.example.com/translate?target=Polish").unwrap();

        assert!(is_wyzie_translate_url(&real));
        assert!(!is_wyzie_url(&fake));
        assert!(!is_wyzie_translate_url(&fake));
    }

    #[test]
    fn public_ip_filter_covers_internal_and_documentation_ranges() {
        for raw in [
            "0.0.0.0",
            "100.64.0.1",
            "172.16.0.1",
            "192.168.1.1",
            "198.18.0.1",
            "203.0.113.1",
            "::",
            "fe80::1",
            "2001:db8::1",
        ] {
            assert!(
                !is_public_ip(raw.parse().unwrap()),
                "{raw} should be blocked"
            );
        }
        assert!(is_public_ip("1.1.1.1".parse().unwrap()));
        assert!(is_public_ip("2606:4700:4700::1111".parse().unwrap()));
    }

    #[tokio::test]
    async fn resolver_rejects_localhost() {
        let url = parse_subtitle_url("http://localhost/sub.srt").unwrap();
        assert!(matches!(
            resolve_public_addrs(&url).await,
            Err(SubtitleFetchError::BlockedAddress)
        ));
    }
}

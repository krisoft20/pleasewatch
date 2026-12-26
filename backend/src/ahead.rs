//! Automatic download of the episode after the one being watched.
use crate::{
    downloads::{find_releases, start_download, SearchQuery},
    jackett::{parse_title, title_attrs},
    middleware::AuthUser,
    models::{ApiError, Download, DownloadRequest, Episode, TorrentOption},
    AppState,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
    Extension, Json, Router,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    ops::RangeInclusive,
    sync::{Arc, LazyLock, Mutex},
    time::{Duration, Instant},
};

/// Share of an episode after which the next one is needed.
pub const WATCHED_SHARE: f64 = 0.5;
const CHECK_EVERY: Duration = Duration::from_secs(60 * 60);
/// Time for the download services to start after a restart.
const FIRST_CHECK: Duration = Duration::from_secs(3 * 60);
/// Releases of a new episode come out within days, later searches are rarer.
const FRESH_DAYS: i64 = 4;
const RETRY_OLD: Duration = Duration::from_secs(24 * 60 * 60);
const MIN_SEEDS: i32 = 3;
const GB: i64 = 1024 * 1024 * 1024;
const MAX_SIZE: i64 = 20 * GB;
/// The download and the converted file are on the disk at the same time.
const COPIES: i64 = 2;
const DISK_RESERVE: i64 = 30 * GB;
/// Four digits read as a year, a resolution is outside of the range.
const POSSIBLE_YEARS: RangeInclusive<i32> = 1950..=2100;
/// Words of releases dubbed into another language.
const DUB_WORDS: &[&str] = &[
    "dub",
    "dubbed",
    "dubbing",
    "dublado",
    "ita",
    "italian",
    "french",
    "truefrench",
    "vostfr",
    "german",
    "rus",
    "russian",
    "spanish",
    "castellano",
    "latino",
    "hindi",
    "tamil",
    "telugu",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Outcome {
    /// already in the library
    Ready,
    Downloading,
    /// before the premiere
    Waiting,
    NotFound,
    NoSpace,
    /// downloaded before and removed, or cancelled
    Skipped,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
struct Check {
    season: i32,
    episode: i32,
    outcome: Outcome,
    air_date: Option<String>,
    #[serde(skip)]
    at: Instant,
}

#[derive(Debug, Clone, PartialEq)]
struct Slot {
    season: i32,
    episode: i32,
    air_date: Option<String>,
}

type Key = (String, String);

/// Last result per user and series.
static CHECKS: LazyLock<Mutex<HashMap<Key, Check>>> = LazyLock::new(Default::default);
/// Checks running or waiting for a turn.
static RUNNING: LazyLock<Mutex<HashSet<Key>>> = LazyLock::new(Default::default);
/// Episodes past the needed share, checked once while being watched.
static PASSED: LazyLock<Mutex<HashSet<Key>>> = LazyLock::new(Default::default);
/// One check at a time, two people can watch the same series.
static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub fn routes(state: Arc<AppState>) -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/media/{id}/auto-next", get(handle_get).put(handle_set))
        .layer(axum::middleware::from_fn_with_state(
            state,
            crate::middleware::require_auth,
        ))
}

#[derive(Serialize)]
struct AutoNext {
    on: bool,
    checking: bool,
    next: Option<Check>,
}

#[derive(Deserialize)]
struct AutoNextBody {
    on: bool,
}

async fn handle_get(
    Extension(auth): Extension<AuthUser>,
    State(state): State<Arc<AppState>>,
    Path(media_id): Path<String>,
) -> Response {
    let on = state.db.lock().await.auto_next_on(&auth.id, &media_id);
    match on {
        Ok(on) => {
            let key = (auth.id, media_id);
            let checking = on && RUNNING.lock().is_ok_and(|r| r.contains(&key));
            let next = last_check(&key).filter(|_| on);
            Json(AutoNext { on, checking, next }).into_response()
        }
        Err(e) => db_error(e),
    }
}

async fn handle_set(
    Extension(auth): Extension<AuthUser>,
    State(state): State<Arc<AppState>>,
    Path(media_id): Path<String>,
    Json(body): Json<AutoNextBody>,
) -> Response {
    {
        let db = state.db.lock().await;
        match db.find_media_by_id(&media_id) {
            Ok(Some(m)) if m.media_type == "tv" => {}
            Ok(_) => {
                let error = "series not found".into();
                return (StatusCode::NOT_FOUND, Json(ApiError { error })).into_response();
            }
            Err(e) => return db_error(e),
        }
        if let Err(e) = db.set_auto_next(&auth.id, &media_id, body.on) {
            return db_error(e);
        }
    }
    if body.on {
        start_check(state, (auth.id, media_id), true);
    }
    Json(AutoNext {
        on: body.on,
        checking: body.on,
        next: None,
    })
    .into_response()
}

fn db_error(e: rusqlite::Error) -> Response {
    crate::pe!("[ahead] db: {e}");
    let error = "db error".into();
    (StatusCode::INTERNAL_SERVER_ERROR, Json(ApiError { error })).into_response()
}

fn last_check(key: &Key) -> Option<Check> {
    CHECKS.lock().ok()?.get(key).cloned()
}

/// Called with every saved position. The first one past the needed share starts a check.
pub fn on_progress(state: &Arc<AppState>, user: &str, media: &str, episode: &str, share: f64) {
    if share < WATCHED_SHARE {
        return;
    }
    let first = PASSED
        .lock()
        .is_ok_and(|mut seen| seen.insert((user.to_string(), episode.to_string())));
    if first {
        start_check(state.clone(), (user.to_string(), media.to_string()), false);
    }
}

fn start_check(state: Arc<AppState>, key: Key, now: bool) {
    if let Ok(mut all) = RUNNING.lock() {
        all.insert(key.clone());
    }
    tokio::spawn(async move {
        check(&state, &key, now).await;
        if let Ok(mut all) = RUNNING.lock() {
            all.remove(&key);
        }
    });
}

pub fn spawn_checks(state: Arc<AppState>) {
    tokio::spawn(async move {
        tokio::time::sleep(FIRST_CHECK).await;
        let mut tick = tokio::time::interval(CHECK_EVERY);
        loop {
            tick.tick().await;
            let all = state.db.lock().await.list_auto_next().unwrap_or_default();
            for key in &all {
                check(&state, key, false).await;
            }
        }
    });
}

async fn check(state: &Arc<AppState>, key: &Key, now: bool) {
    let _turn = TURN.lock().await;
    let last = last_check(key).filter(|_| !now);
    match next_episode(state, key, last).await {
        Ok(Some(done)) => {
            crate::pi!(
                "[ahead] media={} next=S{:02}E{:02} result={:?}",
                key.1,
                done.season,
                done.episode,
                done.outcome
            );
            if let Ok(mut all) = CHECKS.lock() {
                all.insert(key.clone(), done);
            }
        }
        Ok(None) => {
            if let Ok(mut all) = CHECKS.lock() {
                all.remove(key);
            }
        }
        Err(e) => crate::pe!("[ahead] media={} error={e}", key.1),
    }
}

/// Finds and starts the next episode. None without a watched episode or after the last one.
async fn next_episode(
    state: &Arc<AppState>,
    (user, media_id): &Key,
    last: Option<Check>,
) -> Result<Option<Check>, String> {
    let text = |e: rusqlite::Error| e.to_string();
    let (media, current, episodes, downloads) = {
        let db = state.db.lock().await;
        if !db.auto_next_on(user, media_id).map_err(text)? {
            return Ok(None);
        }
        let Some(media) = db.find_media_by_id(media_id).map_err(text)? else {
            return Ok(None);
        };
        let current = db
            .last_episode_past(user, media_id, WATCHED_SHARE)
            .map_err(text)?;
        let episodes = db.list_episodes_for_media(media_id).map_err(text)?;
        let downloads = db.downloads_for_media(media_id).map_err(text)?;
        (media, current, episodes, downloads)
    };
    let (Some(current), Some(tmdb_id)) = (current, media.tmdb_id) else {
        return Ok(None);
    };
    if current.season < 1 {
        return Ok(None);
    }
    let detail = crate::search::tv_detail(state, tmdb_id, crate::tmdb::DEFAULT_LANG)
        .await
        .map_err(|e| e.without_url().to_string())?;
    let Some(detail) = detail else {
        return Ok(None);
    };
    let split = detail.omdb_seasons.clone();
    let slots = episode_slots(state, tmdb_id, &detail, current.season, split.as_deref()).await?;
    let Some(next) = slot_after(&slots, &current, split.is_some()) else {
        return Ok(None);
    };
    let result = |outcome| {
        Ok(Some(Check {
            season: next.season,
            episode: next.episode,
            outcome,
            air_date: next.air_date.clone(),
            at: Instant::now(),
        }))
    };

    // anime in one long season can be stored under either number
    let long_number = slots.iter().position(|s| s == next).map(|i| i as i32 + 1);
    let is_next = |season: i32, episode: i32| {
        (season, episode) == (next.season, next.episode)
            || (split.is_some() && season == 1 && Some(episode) == long_number)
    };
    let stored = episodes.iter().find(|e| is_next(e.season, e.episode));
    if let Some(known) = already_there(stored, &downloads, next.season) {
        return result(known);
    }
    let today = chrono::Utc::now().date_naive();
    let Some(aired) = days_since(next.air_date.as_deref(), today).filter(|d| *d >= 0) else {
        return result(Outcome::Waiting);
    };
    if let Some(last) = last {
        let same = (last.season, last.episode) == (next.season, next.episode);
        let missing = matches!(last.outcome, Outcome::NotFound | Outcome::Failed);
        if same && missing && aired > FRESH_DAYS && last.at.elapsed() < RETRY_OLD {
            return Ok(Some(last));
        }
    }

    let query = SearchQuery {
        q: format!("{} S{:02}E{:02}", detail.title, next.season, next.episode),
        kind: Some(
            if media.is_anime || detail.is_anime {
                "anime"
            } else {
                "tv"
            }
            .into(),
        ),
        imdb: detail.imdb_id.clone(),
        source: None,
        abs: Some(earlier_episodes(&detail, split.as_deref(), next.season)),
        exact: true,
    };
    let mut found = find_releases(state, user, query)
        .await
        .map_err(|(_, e)| e)?;
    let years = year_of(detail.year.as_deref()).zip(year_of(next.air_date.as_deref()));
    if let Some((first, latest)) = years {
        found.retain(|t| !names_other_year(&t.title, &detail.title, first..=latest));
    }
    let previous = release_name(&current, &downloads);
    let Some(pick) = best_release(found, previous) else {
        return result(Outcome::NotFound);
    };
    crate::pi!(
        "[ahead] media={media_id} pick='{}' size={} seeds={}",
        pick.title,
        pick.size,
        pick.seeds
    );
    if !fits_on_disk(pick.size, free_space(state)) {
        return result(Outcome::NoSpace);
    }

    let request = DownloadRequest {
        magnet: pick.magnet.clone(),
        media_id: Some(media.id.clone()),
        tmdb_id: Some(tmdb_id),
        media_type: Some(media.media_type.clone()),
        episode_id: None,
        season: Some(next.season),
        episode: Some(next.episode),
        title: Some(pick.title.clone()),
        torrent: None,
    };
    match start_download(state, user, request).await {
        Ok(_) => result(Outcome::Downloading),
        Err((_, e)) => {
            crate::pe!("[ahead] media={media_id} download failed: {e}");
            result(Outcome::Failed)
        }
    }
}

/// Episodes of the current season and the one after it, in order. A long anime season is
/// listed whole, split into the seasons used in release names.
async fn episode_slots(
    state: &AppState,
    tmdb_id: i64,
    detail: &crate::models::TmdbDetail,
    season: i32,
    split: Option<&[i32]>,
) -> Result<Vec<Slot>, String> {
    let key = state.tmdb_key().await;
    let numbers: Vec<i32> = match split {
        Some(_) => vec![1],
        None => {
            let listed = detail.seasons.iter().flatten().map(|s| s.season_number);
            let mut near: Vec<i32> = listed.filter(|n| *n >= season).collect();
            near.sort_unstable();
            near.truncate(2);
            near
        }
    };
    let mut slots = Vec::new();
    for number in numbers {
        let found = crate::tmdb::season(&key, tmdb_id, number, crate::tmdb::DEFAULT_LANG)
            .await
            .map_err(|e| e.without_url().to_string())?;
        slots.extend(found.into_iter().flatten().map(|e| Slot {
            season: number,
            episode: e.episode_number,
            air_date: e.air_date,
        }));
    }
    Ok(match split {
        Some(counts) => split_season(slots, counts),
        None => slots,
    })
}

fn split_season(long: Vec<Slot>, counts: &[i32]) -> Vec<Slot> {
    let numbers = counts
        .iter()
        .enumerate()
        .flat_map(|(i, count)| (1..=*count).map(move |e| (i as i32 + 1, e)));
    long.into_iter()
        .zip(numbers)
        .map(|(slot, (season, episode))| Slot {
            season,
            episode,
            ..slot
        })
        .collect()
}

/// The place of a file in a split season is its short number, or the number in the long one.
fn slot_after<'a>(slots: &'a [Slot], current: &Episode, split: bool) -> Option<&'a Slot> {
    let at = slots
        .iter()
        .position(|s| (s.season, s.episode) == (current.season, current.episode))
        .or_else(|| {
            (split && current.season == 1 && current.episode > 0)
                .then_some(current.episode as usize - 1)
        })?;
    slots.get(at + 1)
}

/// Episodes in earlier seasons, for releases numbered without seasons.
fn earlier_episodes(detail: &crate::models::TmdbDetail, split: Option<&[i32]>, season: i32) -> i32 {
    if let Some(counts) = split {
        return counts.iter().take(season as usize - 1).sum();
    }
    let listed = detail.seasons.iter().flatten();
    let earlier = listed.filter(|s| s.season_number < season);
    earlier.map(|s| s.episode_count).sum()
}

fn already_there(stored: Option<&Episode>, downloads: &[Download], season: i32) -> Option<Outcome> {
    let running = |d: &&Download| !matches!(d.status.as_str(), "complete" | "cancelled" | "error");
    if stored.is_some_and(|e| e.file_path.is_some()) {
        return Some(Outcome::Ready);
    }
    let own: Vec<_> = downloads
        .iter()
        .filter(|d| stored.is_some_and(|e| d.episode_id.as_ref() == Some(&e.id)))
        .collect();
    let packs = downloads.iter().filter(|d| {
        let named = d.title.as_deref().map(|t| parse_title(t).season);
        d.episode_id.is_none() && named.is_none_or(|s| s.is_none_or(|s| s == season))
    });
    if own.iter().copied().chain(packs).any(|d| running(&d)) {
        return Some(Outcome::Downloading);
    }
    (!own.is_empty()).then_some(Outcome::Skipped)
}

fn days_since(date: Option<&str>, today: chrono::NaiveDate) -> Option<i64> {
    let date = chrono::NaiveDate::parse_from_str(date?, "%Y-%m-%d").ok()?;
    Some((today - date).num_days())
}

fn release_name<'a>(current: &'a Episode, downloads: &'a [Download]) -> Option<&'a str> {
    downloads
        .iter()
        .filter(|d| d.episode_id.as_ref() == Some(&current.id) && d.status == "complete")
        .max_by_key(|d| &d.created_at)
        .and_then(|d| d.title.as_deref())
        .or(current.source_name.as_deref())
}

/// The release closest to the one of the previous episode. The list is ordered by preference
/// already, so the first of equal ones wins.
fn best_release(found: Vec<TorrentOption>, previous: Option<&str>) -> Option<TorrentOption> {
    let like = previous.map(title_attrs).unwrap_or_default();
    let known_dub = previous.is_some_and(is_dub);
    let closeness = |t: &TorrentOption| {
        let attrs = title_attrs(&t.title);
        let shared = |kind: Option<&str>| {
            let same = |a: &&(String, String)| kind.is_none_or(|k| a.0 == k) && like.contains(a);
            attrs.iter().filter(same).count()
        };
        (shared(Some("resolution")), shared(None))
    };
    let fits = |t: &TorrentOption| {
        t.seeds >= MIN_SEEDS
            && (1..=MAX_SIZE).contains(&t.size)
            && t.pref_score >= 0.0
            && (known_dub || !is_dub(&t.title))
    };
    let mut best: Option<((usize, usize), TorrentOption)> = None;
    for release in found.into_iter().filter(fits) {
        let score = closeness(&release);
        if best.as_ref().is_none_or(|(top, _)| score > *top) {
            best = Some((score, release));
        }
    }
    best.map(|(_, release)| release)
}

fn year_of(date: Option<&str>) -> Option<i32> {
    date?.get(..4)?.parse().ok()
}

/// Two series can have the same title. A release often has the year of the series in the name.
fn names_other_year(release: &str, show: &str, years: RangeInclusive<i32>) -> bool {
    let numbers = |text: &str| -> Vec<i32> {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|word| word.len() == 4)
            .filter_map(|word| word.parse().ok())
            .collect()
    };
    let in_show = numbers(show);
    let near = years.start() - 1..=years.end() + 1;
    numbers(release)
        .iter()
        .any(|n| POSSIBLE_YEARS.contains(n) && !in_show.contains(n) && !near.contains(n))
}

fn is_dub(title: &str) -> bool {
    let cyrillic = |c: char| ('\u{0400}'..='\u{04FF}').contains(&c);
    title.contains(cyrillic)
        || title
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| DUB_WORDS.contains(&word))
}

fn free_space(state: &AppState) -> Option<u64> {
    crate::admin::disk_usage(std::path::Path::new(&state.media_root)).1
}

fn fits_on_disk(size: i64, free: Option<u64>) -> bool {
    // no reading outside of Linux
    free.is_none_or(|free| free as i64 - size * COPIES >= DISK_RESERVE)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(season: i32, episode: i32) -> Slot {
        Slot {
            season,
            episode,
            air_date: None,
        }
    }

    fn episode(season: i32, episode: i32, file: Option<&str>) -> Episode {
        Episode {
            id: format!("{season}-{episode}"),
            media_id: "m".into(),
            season,
            episode,
            title: None,
            file_path: file.map(Into::into),
            duration: None,
            status: "pending".into(),
            source_name: None,
            intro_start: None,
            intro_end: None,
            credits_start: None,
        }
    }

    fn download(episode_id: Option<&str>, status: &str, title: &str) -> Download {
        Download {
            id: "d".into(),
            media_id: "m".into(),
            episode_id: episode_id.map(Into::into),
            magnet: String::new(),
            qbit_hash: None,
            status: status.into(),
            save_path: String::new(),
            title: Some(title.into()),
            requested_by: None,
            created_at: String::new(),
            completed_at: None,
        }
    }

    fn release(title: &str, seeds: i32, gb: i64) -> TorrentOption {
        TorrentOption {
            title: title.into(),
            seeds,
            size: gb * GB,
            ..crate::jackett::option_from_title("")
        }
    }

    #[test]
    fn the_first_episode_of_the_next_season_follows_the_last_one() {
        let slots = [slot(1, 9), slot(1, 10), slot(2, 1)];
        let after = |s, e| slot_after(&slots, &episode(s, e, None), false);
        assert_eq!(after(1, 9), Some(&slots[1]));
        assert_eq!(after(1, 10), Some(&slots[2]));
        assert_eq!(after(2, 1), None);
        assert_eq!(after(4, 2), None);
    }

    #[test]
    fn a_long_anime_season_is_split() {
        let long = (1..=5).map(|e| slot(1, e)).collect();
        let slots = split_season(long, &[3, 2]);
        assert_eq!(slots[3], slot(2, 1));
        let after = |s, e| slot_after(&slots, &episode(s, e, None), true);
        assert_eq!(after(1, 3), Some(&slot(2, 1)));
        assert_eq!(after(2, 1), Some(&slot(2, 2)));
        // stored with the number in the long season
        assert_eq!(after(1, 4), Some(&slot(2, 2)));
    }

    #[test]
    fn nothing_is_downloaded_twice() {
        let there = |e: &Episode, d: &[Download]| already_there(Some(e), d, 1);
        let missing = episode(1, 2, None);
        assert_eq!(there(&missing, &[]), None);
        assert_eq!(already_there(None, &[], 1), None);
        assert_eq!(there(&episode(1, 2, Some("/f")), &[]), Some(Outcome::Ready));

        let own = |status| [download(Some("1-2"), status, "Show S01E02")];
        assert_eq!(there(&missing, &own("queued")), Some(Outcome::Downloading));
        assert_eq!(there(&missing, &own("cancelled")), Some(Outcome::Skipped));
        assert_eq!(there(&missing, &own("complete")), Some(Outcome::Skipped));

        let pack = |title| [download(None, "downloading", title)];
        assert_eq!(
            there(&missing, &pack("Show S01 1080p")),
            Some(Outcome::Downloading)
        );
        assert_eq!(there(&missing, &pack("Show S02 1080p")), None);
    }

    #[test]
    fn the_release_like_the_previous_one_wins() {
        let found = || {
            vec![
                release("Show S01E03 2160p WEB-DL H265-NTb", 900, 9),
                release("Show S01E03 1080p WEB h264-ETHEL", 40, 3),
                release("Show S01E03 1080p WEBRip x265-NeoNoir", 80, 1),
            ]
        };
        let pick = |previous| best_release(found(), previous).unwrap().title;
        assert!(pick(Some("Show S01E02 1080p WEB h264-ETHEL")).ends_with("ETHEL"));
        assert!(pick(None).ends_with("NTb"));
    }

    #[test]
    fn unfit_releases_are_left_out() {
        let none = |r| best_release(vec![r], None).is_none();
        assert!(none(release("Show S01E03 1080p", 1, 3)));
        assert!(none(release("Show S01E03 1080p", 50, 40)));
        assert!(none(release("Show S01E03 1080p ITA ENG", 50, 3)));
        assert!(none(release("Шоу S01E03 1080p", 50, 3)));
        assert!(!none(release("Show S01E03 1080p", 50, 3)));
        let mut av1 = release("Show S01E03 1080p AV1", 50, 3);
        av1.pref_score = -1.0;
        assert!(none(av1));
    }

    #[test]
    fn a_series_with_the_same_title_is_told_apart_by_the_year() {
        let other = |release, show| names_other_year(release, show, 2022..=2022);
        assert!(other("Big Mouth 2017 S01E05 1080p WEB", "Big Mouth"));
        assert!(!other("Big.Mouth.S01E05.(2022).1080p", "Big Mouth"));
        assert!(!other("Big Mouth S01E05 2160p", "Big Mouth"));
        assert!(!other("1984 S01E05 2023 1080p", "1984"));
        assert!(!names_other_year(
            "Show 2026 S05E01 1080p",
            "Show",
            2021..=2026
        ));
    }

    #[test]
    fn premieres_and_disk_space_hold_a_download() {
        let day = |d| chrono::NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
        assert_eq!(days_since(Some("2026-12-24"), day(26)), Some(2));
        assert_eq!(days_since(Some("2026-12-28"), day(26)), Some(-2));
        assert_eq!(days_since(None, day(26)), None);
        assert!(fits_on_disk(5 * GB, Some(41 * GB as u64)));
        assert!(!fits_on_disk(5 * GB, Some(39 * GB as u64)));
        assert!(fits_on_disk(5 * GB, None));
    }
}

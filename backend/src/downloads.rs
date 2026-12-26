use crate::{
    middleware::AuthUser,
    models::{ApiError, Download, DownloadRequest, DownloadStatus, TorrentOption},
    queue::Turns,
    AppState,
};
use axum::{
    extract::{Path as AxPath, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{delete, get, put},
    Extension, Json, Router,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

const QBIT_CATEGORY: &str = "pleasewatch";
const POLL_INTERVAL_SECS: u64 = 5;
const HASH_RESOLVE_BACKOFF_MS: &[u64] = &[200, 400, 700, 1100, 1700, 2400];

pub fn routes(state: Arc<AppState>) -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/torrents/search", get(handle_search))
        .route("/api/torrents/indexers", get(handle_indexers))
        .route("/api/downloads", get(handle_list).post(handle_create))
        .route("/api/downloads/order", put(handle_order))
        .route("/api/downloads/{id}", delete(handle_cancel))
        .route(
            "/api/downloads/{id}/files",
            get(handle_files).post(handle_set_file),
        )
        .layer(axum::middleware::from_fn_with_state(
            state,
            crate::middleware::require_auth,
        ))
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SearchSource {
    Jackett,
    Prowlarr,
    Ext,
    Bits,
}

#[derive(Deserialize)]
pub struct SearchQuery {
    pub q: String,
    pub kind: Option<String>,
    pub imdb: Option<String>,
    pub source: Option<SearchSource>,
    pub abs: Option<i32>,
    /// Only single episodes of this very title, for downloads without a person choosing.
    #[serde(skip)]
    pub exact: bool,
}

/// Status and text of a failed request.
pub type Refusal = (StatusCode, String);

fn refuse<T>(status: StatusCode, msg: &str) -> Result<T, Refusal> {
    Err((status, msg.to_string()))
}

async fn handle_search(
    Extension(auth): Extension<AuthUser>,
    State(state): State<Arc<AppState>>,
    Query(q): Query<SearchQuery>,
) -> impl IntoResponse {
    match find_releases(&state, &auth.id, q).await {
        Ok(found) => Json(found).into_response(),
        Err((status, msg)) => err(status, &msg),
    }
}

pub async fn find_releases(
    state: &Arc<AppState>,
    user_id: &str,
    q: SearchQuery,
) -> Result<Vec<TorrentOption>, Refusal> {
    let mut jackett = state.jackett.lock().await.clone();
    let mut prowlarr = state.prowlarr.lock().await.clone();
    if jackett.is_none() && prowlarr.is_none() {
        return refuse(
            StatusCode::SERVICE_UNAVAILABLE,
            "no torrent indexer configured",
        );
    }

    let ext = matches!(q.source, Some(SearchSource::Ext));
    let bits = matches!(q.source, Some(SearchSource::Bits));
    match q.source {
        Some(SearchSource::Jackett) => prowlarr = None,
        Some(SearchSource::Prowlarr) => jackett = None,
        Some(SearchSource::Ext) | Some(SearchSource::Bits) => {
            jackett = None;
            prowlarr = None;
        }
        None => {}
    }

    if bits {
        if !crate::bitsearch::enabled() || q.q.trim().is_empty() {
            return Ok(Vec::new());
        }
    }

    if ext && !crate::ext::enabled() {
        return Ok(Vec::new());
    }
    if jackett.is_none() && prowlarr.is_none() && !ext && !bits {
        return Ok(Vec::new());
    }

    if q.q.trim().is_empty() {
        return Ok(Vec::new());
    }

    let cats: &[i32] = match q.kind.as_deref() {
        Some("movie") => crate::jackett::MOVIE_CATS,
        Some("anime") => crate::jackett::ANIME_PLUS_TV_CATS,
        Some("tv") => crate::jackett::TV_CATS,
        Some("book") => &[],
        _ => &[],
    };

    let indexers = if jackett.is_some() {
        resolve_indexers(state, q.kind.as_deref()).await
    } else {
        Vec::new()
    };

    let is_book_kind = matches!(q.kind.as_deref(), Some("book"));
    let search_q = if is_book_kind {
        let lower = q.q.to_lowercase();
        if ["epub", "ebook", "mobi", "azw3", "pdf", "kindle"]
            .iter()
            .any(|m| lower.contains(m))
        {
            q.q.clone()
        } else {
            format!("{} epub", q.q)
        }
    } else {
        q.q.clone()
    };

    let parsed_q = crate::jackett::parse_title(&q.q);
    let want_season = parsed_q.season;
    let want_episode = parsed_q.episode;
    let abs = q.abs.unwrap_or(0).max(0);
    let is_anime = q.kind.as_deref() == Some("anime");

    let lang =
        q.q.split_whitespace()
            .last()
            .filter(|w| matches!(*w, "PL" | "GER" | "ENG"));
    let show_text =
        q.q.split_whitespace()
            .filter(|w| Some(*w) != lang)
            .filter(|w| {
                let l = w.to_lowercase();
                let rest = l.strip_prefix('s').unwrap_or("");
                !(rest.chars().next().is_some_and(|c| c.is_ascii_digit())
                    && rest.chars().all(|c| c.is_ascii_digit() || c == 'e'))
            })
            .collect::<Vec<_>>()
            .join(" ");

    let alt_titles = if is_anime && !ext && !bits && !show_text.is_empty() {
        crate::anilist::anime_titles(&show_text).await
    } else {
        Vec::new()
    };

    let mut extra: Vec<String> = Vec::new();
    if is_anime && !ext && !bits {
        let mut names = vec![show_text.clone()];
        for t in &alt_titles {
            if !names.iter().any(|n| n.eq_ignore_ascii_case(t)) {
                names.push(t.clone());
            }
        }
        let tail = lang.map(|l| format!(" {l}")).unwrap_or_default();
        for name in &names {
            match (want_season, want_episode) {
                (Some(s), Some(e)) => {
                    extra.push(format!("{name} {e:02}{tail}"));
                    if s > 1 && abs > 0 {
                        extra.push(format!("{name} {:02}{tail}", abs + e));
                    }
                }
                (Some(_), None) => {
                    extra.push(format!("{name}{tail}"));
                    extra.push(format!("{name} batch{tail}"));
                }
                _ => extra.push(format!("{name}{tail}")),
            }
        }
        extra.retain(|x| !x.eq_ignore_ascii_case(&search_q));
        extra.dedup();
    }
    let extra_count = extra.len();

    let title_search = dual_search(&jackett, &prowlarr, &search_q, &indexers, cats, None);
    let imdb_search = async {
        if let Some(imdb) = q.imdb.as_deref() {
            dual_search(&jackett, &prowlarr, &search_q, &indexers, cats, Some(imdb)).await
        } else {
            Vec::new()
        }
    };
    let extra_search = async {
        let mut set = tokio::task::JoinSet::new();
        for xq in extra {
            let (j, p, idx) = (jackett.clone(), prowlarr.clone(), indexers.clone());
            set.spawn(async move { dual_search(&j, &p, &xq, &idx, cats, None).await });
        }
        let mut out = Vec::new();
        while let Some(r) = set.join_next().await {
            if let Ok(found) = r {
                out.extend(found);
            }
        }
        out
    };
    let (mut title_items, imdb_items) = if bits {
        (crate::bitsearch::search(&search_q).await, Vec::new())
    } else if ext {
        match q.imdb.as_deref() {
            Some(imdb) => (Vec::new(), crate::ext::search(&search_q, Some(imdb)).await),
            None => (crate::ext::search(&search_q, None).await, Vec::new()),
        }
    } else {
        let (t, i, x) = tokio::join!(title_search, imdb_search, extra_search);
        let mut t = t;
        t.extend(x);
        (t, i)
    };
    let found_count = title_items.len() + imdb_items.len();
    let book_q = matches!(q.kind.as_deref(), Some("book"));
    title_items.retain(|t| !is_bait(&t.title, book_q));
    let imdb_items: Vec<_> = imdb_items
        .into_iter()
        .filter(|t| !is_bait(&t.title, book_q))
        .collect();

    if is_book_kind && title_items.is_empty() && imdb_items.is_empty() {
        let tokens: Vec<&str> = q.q.split_whitespace().collect();
        if tokens.len() > 2 {
            let author = tokens[tokens.len() - 2..].join(" ");
            let retry_q = format!("{} epub", author);
            crate::pi!("[downloads] book retry with author-only: {retry_q}");
            title_items = dual_search(&jackett, &prowlarr, &retry_q, &indexers, cats, None).await;
        }
    }

    let expected_show = parsed_q.show.clone();
    let skip_episode_match = matches!(q.kind.as_deref(), Some("movie") | Some("book"));

    let marker_ok =
        |p: &crate::jackett::ParsedTitle| fits_marker(p, want_season, want_episode, abs);
    let show_ok = |p: &crate::jackett::ParsedTitle| -> bool {
        expected_show.is_empty()
            || crate::jackett::show_matches(&p.show, &expected_show)
            || alt_titles
                .iter()
                .any(|t| crate::jackett::show_matches(&p.show, t))
    };

    let mut seen = std::collections::HashSet::new();
    let mut items: Vec<TorrentOption> = Vec::with_capacity(title_items.len() + imdb_items.len());
    let mut fallback: Vec<TorrentOption> = Vec::new();

    for t in imdb_items {
        if !seen.insert(t.magnet.clone()) {
            continue;
        }
        if !skip_episode_match {
            let p = crate::jackett::parse_title(&t.title);
            if !marker_ok(&p) || (q.exact && !show_ok(&p)) {
                continue;
            }
        }
        items.push(t);
    }

    for t in title_items {
        if !seen.insert(t.magnet.clone()) {
            continue;
        }
        if !skip_episode_match {
            let p = crate::jackett::parse_title(&t.title);
            if !marker_ok(&p) {
                continue;
            }
            if !show_ok(&p) {
                fallback.push(t);
                continue;
            }
        }
        items.push(t);
    }

    if q.exact {
        items.retain(|t| !crate::jackett::parse_title(&t.title).is_pack);
    } else if items.len() < 5 {
        items.extend(fallback);
    }
    if is_anime {
        crate::pi!(
            "[downloads] anime '{show_text}' +{extra_count} queries {alt_titles:?} -> {} of {found_count}",
            items.len()
        );
    }

    let is_book = matches!(q.kind.as_deref(), Some("book"));
    if is_book {
        items.retain(|t| {
            let lower = t.title.to_lowercase();
            let audio = [
                "audiobook",
                "audio book",
                "graphic audio",
                "[audio]",
                "(audio)",
                ".m4b",
                ".mp3",
                ".m4a",
                "narrated by",
                "narrated",
                "unabridged",
            ];
            if audio.iter().any(|m| lower.contains(m)) {
                return false;
            }
            let book_marker = [
                "epub", "ebook", "e-book", "e book", ".mobi", "mobi8", ".azw3", "azw3", ".pdf",
                "pdf]", "pdf)", " pdf ", "kindle", "calibre", "(book", "[book",
            ];
            if !book_marker.iter().any(|m| lower.contains(m)) {
                return false;
            }
            if t.size > 200 * 1024 * 1024 {
                return false;
            }
            true
        });
    }

    struct Score {
        exact: bool,
        pack: bool,
        seeds: i32,
    }
    let mut scored: Vec<(TorrentOption, Score)> = items
        .into_iter()
        .map(|t| {
            let p = crate::jackett::parse_title(&t.title);
            let exact = match want_episode {
                Some(e) => {
                    p.episode == Some(e)
                        || (abs > 0 && p.episode == Some(abs + e))
                        || crate::jackett::episode_match(&t.title, e)
                }
                None => false,
            };
            let pack = p.is_pack || crate::jackett::pack_match(&t.title);
            let seeds = t.seeds;
            (t, Score { exact, pack, seeds })
        })
        .collect();

    if want_episode.is_some() {
        scored.sort_by(|(_, a), (_, b)| {
            match (a.exact, b.exact) {
                (true, false) => return std::cmp::Ordering::Less,
                (false, true) => return std::cmp::Ordering::Greater,
                _ => {}
            }
            match (a.pack, b.pack) {
                (false, true) => std::cmp::Ordering::Less,
                (true, false) => std::cmp::Ordering::Greater,
                _ => b.seeds.cmp(&a.seeds),
            }
        });
    } else if want_season.is_some() {
        scored.sort_by(|(_, a), (_, b)| match (a.pack, b.pack) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => b.seeds.cmp(&a.seeds),
        });
    } else {
        scored.sort_by(|(_, a), (_, b)| b.seeds.cmp(&a.seeds));
    }

    let mut items: Vec<TorrentOption> = scored.into_iter().map(|(t, _)| t).collect();

    if is_book {
        items.truncate(120);
        return Ok(items);
    }

    let mut pref_map = std::collections::HashMap::<(String, String), f64>::new();
    {
        let db = state.db.lock().await;
        let admin_ids = db.list_admin_ids().unwrap_or_default();
        let is_admin = admin_ids.iter().any(|a| a == user_id);
        let mut who = vec![user_id.to_string()];
        if !is_admin {
            for a in &admin_ids {
                if a != user_id {
                    who.push(a.clone());
                }
            }
        }
        match db.get_torrent_prefs(&who) {
            Ok(rows) => {
                for (uid, kind, value, weighted) in rows {
                    let w = if uid == user_id { 1.5 } else { 1.0 };
                    *pref_map.entry((kind, value)).or_insert(0.0) += weighted * w;
                }
                crate::pi!(
                    "[downloads] loaded {} pref entries for user={}",
                    pref_map.len(),
                    user_id
                );
            }
            Err(e) => eprintln!("[downloads] pref load: {e}"),
        }
    }

    for it in items.iter_mut() {
        it.pref_score = pref_score(it, &pref_map);
    }

    items.sort_by(by_preference);
    items.truncate(120);

    Ok(items)
}

/// Codecs without playback on every device, older Apple ones for example.
const LAST_RESORT_CODECS: &[&str] = &[crate::jackett::CODEC_AV1];
const LAST_RESORT_SCORE: f64 = -1.0;
const MIN_PREFERRED_SEEDS: i32 = 2;

fn pref_score(
    release: &TorrentOption,
    prefs: &std::collections::HashMap<(String, String), f64>,
) -> f64 {
    let codec = release.video_codec.as_deref().unwrap_or_default();
    if LAST_RESORT_CODECS.contains(&codec) {
        return LAST_RESORT_SCORE;
    }
    if release.seeds < MIN_PREFERRED_SEEDS {
        return 0.0;
    }
    crate::jackett::torrent_attrs(release)
        .iter()
        .filter_map(|attr| prefs.get(attr))
        .sum()
}

/// Releases like the earlier downloads first, last resort codecs at the end.
fn by_preference(a: &TorrentOption, b: &TorrentOption) -> std::cmp::Ordering {
    let place = |t: &TorrentOption| match t.pref_score {
        s if s > 0.0 => 0,
        s if s < 0.0 => 2,
        _ => 1,
    };
    place(a).cmp(&place(b)).then(b.seeds.cmp(&a.seeds))
}

fn fits_marker(
    p: &crate::jackett::ParsedTitle,
    want_season: Option<i32>,
    want_episode: Option<i32>,
    abs: i32,
) -> bool {
    let covers = |n: i32| p.range.is_some_and(|(a, b)| a <= n && n <= b);
    match (want_season, want_episode) {
        (Some(s), Some(e)) => {
            let target = if s == 1 { e } else { abs + e };
            (p.season == Some(s) && p.episode == Some(e))
                || (p.season == Some(s) && p.is_pack)
                || (p.season.is_none() && s == 1 && p.episode == Some(e))
                || (p.season.is_none() && abs > 0 && p.episode == Some(abs + e))
                || (p.season.is_none() && (s == 1 || abs > 0) && covers(target))
        }
        (Some(s), None) => {
            (p.season == Some(s) && p.is_pack)
                || (p.season.is_none()
                    && p.is_pack
                    && match p.range {
                        Some((a, _)) => (s == 1 && a <= 1) || (abs > 0 && a == abs + 1),
                        None => s == 1,
                    })
        }
        _ => true,
    }
}

async fn dual_search(
    jackett: &Option<crate::jackett::Jackett>,
    prowlarr: &Option<crate::prowlarr::Prowlarr>,
    query: &str,
    indexers: &[String],
    cats: &[i32],
    imdb_id: Option<&str>,
) -> Vec<TorrentOption> {
    let (jr, pr) = tokio::join!(
        async {
            match jackett {
                Some(j) => j.search(query, indexers, cats, imdb_id).await,
                None => Vec::new(),
            }
        },
        async {
            match prowlarr {
                Some(p) => p.search(query, cats, imdb_id).await,
                None => Vec::new(),
            }
        },
    );
    let mut out = jr;
    out.extend(pr);
    out
}

pub async fn resolve_indexers(state: &Arc<AppState>, kind: Option<&str>) -> Vec<String> {
    let key = match kind {
        Some("movie") => "jackett_indexers_movie",
        Some("anime") => "jackett_indexers_anime",
        Some("tv") => "jackett_indexers_tv",
        Some("book") => "jackett_indexers_book",
        _ => "jackett_indexers",
    };

    let from_db = {
        let db = state.db.lock().await;
        db.get_setting(key).ok().flatten()
    };

    let raw = from_db
        .or_else(|| std::env::var(key.to_uppercase()).ok())
        .or_else(|| std::env::var("JACKETT_INDEXERS").ok())
        .unwrap_or_default();

    let configured: Vec<String> = raw
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    if !configured.is_empty() {
        return configured;
    }

    let jackett = state.jackett.lock().await.clone();
    if let Some(j) = jackett {
        if let Ok(found) = j.list_indexers().await {
            if !found.is_empty() {
                crate::pi!(
                    "[downloads] auto-discovered {} indexers from jackett",
                    found.len()
                );
                return found;
            }
        }
    }

    Vec::new()
}

async fn handle_indexers(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let jackett = state.jackett.lock().await.clone();
    let Some(jackett) = jackett else {
        return err(StatusCode::SERVICE_UNAVAILABLE, "jackett not configured");
    };
    match jackett.list_indexers().await {
        Ok(ids) => Json::<Vec<String>>(ids).into_response(),
        Err(_) => Json::<Vec<String>>(Vec::new()).into_response(),
    }
}

async fn handle_list(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let db = state.db.lock().await;
    let rows = match db.list_downloads() {
        Ok(r) => r,
        Err(e) => {
            crate::pe!("[downloads] list failed: {e}");
            return err(StatusCode::INTERNAL_SERVER_ERROR, "db error");
        }
    };
    drop(db);

    let qbit = state.qbit.lock().await.clone();

    let mut out: Vec<DownloadStatus> = Vec::with_capacity(rows.len());
    for d in rows {
        let (progress, qstate) = match (&qbit, d.qbit_hash.as_deref()) {
            (Some(q), Some(h)) => match q.get(h).await {
                Ok(Some(t)) => (t.progress, Some(t.state)),
                _ => (if d.status == "complete" { 1.0 } else { 0.0 }, None),
            },
            _ => (if d.status == "complete" { 1.0 } else { 0.0 }, None),
        };
        out.push(DownloadStatus {
            download: d,
            progress,
            state: qstate,
        });
    }

    Json(out).into_response()
}

async fn handle_create(
    Extension(auth): Extension<AuthUser>,
    State(state): State<Arc<AppState>>,
    Json(body): Json<DownloadRequest>,
) -> impl IntoResponse {
    match start_download(&state, &auth.id, body).await {
        Ok(row) => (StatusCode::CREATED, Json(row)).into_response(),
        Err((status, msg)) => err(status, &msg),
    }
}

pub async fn start_download(
    state: &Arc<AppState>,
    user_id: &str,
    mut body: DownloadRequest,
) -> Result<Download, Refusal> {
    let qbit = state.qbit.lock().await.clone();
    let Some(qbit) = qbit else {
        return refuse(StatusCode::SERVICE_UNAVAILABLE, "qbit not configured");
    };
    if body.magnet.starts_with("ext:") {
        match crate::ext::resolve(&body.magnet).await {
            Ok(m) => body.magnet = m,
            Err(e) => {
                crate::pe!("[ext] resolve {} failed: {e}", body.magnet);
                return refuse(StatusCode::BAD_GATEWAY, &format!("ext.to: {e}"));
            }
        }
    }
    if !body.magnet.starts_with("magnet:") && !body.magnet.starts_with("http") {
        return refuse(StatusCode::BAD_REQUEST, "invalid magnet or torrent url");
    }

    let want = btih(&body.magnet);
    let busy = {
        let db = state.db.lock().await;
        db.list_active_downloads().unwrap_or_default()
    };
    if let Some(d) = busy
        .iter()
        .find(|d| d.magnet == body.magnet || (want.is_some() && btih(&d.magnet) == want))
    {
        crate::pi!("[downloads] skipped duplicate of {}", d.id);
        return refuse(StatusCode::CONFLICT, "already downloading");
    }

    let media_id = match resolve_media_id(state, &body, user_id).await {
        Ok(id) => id,
        Err(msg) => return refuse(StatusCode::BAD_REQUEST, &msg),
    };

    let episode_id = match (body.episode_id.clone(), body.season, body.episode) {
        (Some(eid), _, _) => Some(eid),
        (None, Some(s), Some(e)) => {
            let looks_like_pack = body
                .title
                .as_deref()
                .map(|t| {
                    let p = crate::jackett::parse_title(t);
                    p.is_pack && p.episode.is_none()
                })
                .unwrap_or(false);
            if looks_like_pack {
                None
            } else {
                let db = state.db.lock().await;
                match db.find_or_create_episode(&media_id, s, e) {
                    Ok(ep) => Some(ep.id),
                    Err(err) => {
                        crate::pe!("[downloads] episode upsert failed: {err}");
                        None
                    }
                }
            }
        }
        _ => None,
    };

    let id = uuid::Uuid::new_v4().to_string();
    let save_path = format!("{}/_dl/{}", state.media_root, id);
    let now = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();

    let row = Download {
        id: id.clone(),
        media_id: media_id.clone(),
        episode_id,
        magnet: body.magnet.clone(),
        qbit_hash: extract_hash(&body.magnet),
        status: "queued".into(),
        save_path: save_path.clone(),
        title: body.title.clone(),
        requested_by: Some(user_id.to_string()),
        created_at: now,
        completed_at: None,
    };

    {
        let db = state.db.lock().await;
        if let Err(e) = db.create_download(&row) {
            crate::pe!("[downloads] db insert failed: {e}");
            return refuse(StatusCode::INTERNAL_SERVER_ERROR, "db error");
        }
    }

    if let Err(e) = qbit
        .add_magnet(&body.magnet, QBIT_CATEGORY, &save_path)
        .await
    {
        crate::pe!("[downloads] qbit add failed: {e}");
        let db = state.db.lock().await;
        let _ = db.delete_download(&id);
        return refuse(StatusCode::BAD_GATEWAY, &format!("qbit: {e}"));
    }

    {
        let db = state.db.lock().await;
        let _ = db.set_download_status(&id, "downloading");
        if let Some(t) = &body.torrent {
            let attrs = crate::jackett::torrent_attrs(t);
            if !attrs.is_empty() {
                let _ = db.bump_torrent_prefs(user_id, &attrs);
            }
        }
    }

    if row.qbit_hash.is_none() {
        let qbit_bg = qbit.clone();
        let state_bg = state.clone();
        let id_bg = id.clone();
        let save_path_bg = save_path.clone();
        tokio::spawn(async move {
            for delay in HASH_RESOLVE_BACKOFF_MS {
                tokio::time::sleep(std::time::Duration::from_millis(*delay)).await;
                if let Some(h) = lookup_hash_by_path(&qbit_bg, &save_path_bg).await {
                    let db = state_bg.db.lock().await;
                    let _ = db.set_download_hash(&id_bg, &h);
                    crate::pi!("[downloads] resolved hash for {id_bg} (+{delay}ms)");
                    return;
                }
            }
            crate::pe!("[downloads] could not resolve hash for {id_bg} within backoff window");
        });
    }

    crate::pi!(
        "[downloads] queued '{}' for media {}",
        row.title.as_deref().unwrap_or("?"),
        media_id
    );

    Ok(row)
}

async fn resolve_media_id(
    state: &Arc<AppState>,
    body: &DownloadRequest,
    user_id: &str,
) -> Result<String, String> {
    if let Some(id) = body.media_id.as_deref() {
        let db = state.db.lock().await;
        if db.find_media_by_id(id).ok().flatten().is_some() {
            return Ok(id.to_string());
        }
        return Err("media not found".into());
    }

    let tmdb_id = body
        .tmdb_id
        .ok_or_else(|| "tmdb_id or media_id required".to_string())?;
    let kind = body
        .media_type
        .as_deref()
        .ok_or_else(|| "media_type required".to_string())?;
    if kind != "movie" && kind != "tv" {
        return Err("media_type must be 'movie' or 'tv'".into());
    }

    {
        let db = state.db.lock().await;
        if let Ok(Some(existing)) = db.find_media_by_tmdb(tmdb_id, kind) {
            return Ok(existing.id);
        }
    }

    let key = state.tmdb_key().await;
    if key.is_empty() {
        return Err("tmdb not configured, cannot auto-create media".into());
    }
    let detail = match kind {
        "movie" => crate::tmdb::movie(&key, tmdb_id, crate::tmdb::DEFAULT_LANG).await,
        _ => crate::tmdb::tv(&key, tmdb_id, crate::tmdb::DEFAULT_LANG).await,
    };
    let detail = match detail {
        Ok(Some(d)) => d,
        Ok(None) => return Err("not found on tmdb".into()),
        Err(e) => {
            crate::pe!("[downloads] tmdb fetch: {e}");
            return Err("tmdb fetch failed".into());
        }
    };

    let new_id = uuid::Uuid::new_v4().to_string();
    let now = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let is_anime = kind == "tv"
        && detail
            .genres
            .iter()
            .any(|g| g.eq_ignore_ascii_case("animation"));
    let media = crate::models::Media {
        id: new_id.clone(),
        tmdb_id: Some(detail.tmdb_id),
        media_type: kind.to_string(),
        title: detail.title.clone(),
        year: detail.year.as_ref().and_then(|y| y.parse::<i32>().ok()),
        overview: detail.overview.clone(),
        poster_url: detail.poster_url.clone(),
        backdrop_url: detail.backdrop_url.clone(),
        file_path: None,
        duration: None,
        status: "pending".into(),
        added_by: Some(user_id.to_string()),
        added_at: now,
        activity_at: None,
        activity_label: None,
        is_anime,
        source_name: None,
    };

    {
        let db = state.db.lock().await;
        if let Err(e) = db.create_media(&media) {
            crate::pe!("[downloads] create_media failed: {e}");
            return Err("could not create media row".into());
        }
    }

    crate::pi!("[downloads] auto-created media for tmdb {tmdb_id}");
    Ok(new_id)
}

async fn handle_cancel(
    Extension(auth): Extension<AuthUser>,
    State(state): State<Arc<AppState>>,
    AxPath(id): AxPath<String>,
) -> impl IntoResponse {
    let row = {
        let db = state.db.lock().await;
        match db.find_download(&id) {
            Ok(Some(d)) => d,
            Ok(None) => return err(StatusCode::NOT_FOUND, "not found"),
            Err(e) => {
                crate::pe!("[downloads] cancel lookup failed: {e}");
                return err(StatusCode::INTERNAL_SERVER_ERROR, "db error");
            }
        }
    };

    let is_owner = row.requested_by.as_deref() == Some(auth.id.as_str());
    if !auth.is_admin() && !is_owner {
        return err(StatusCode::FORBIDDEN, "not yours");
    }

    if let Some(hash) = &row.qbit_hash {
        if let Some(qbit) = state.qbit.lock().await.clone() {
            let _ = qbit.delete(hash, true).await;
        }
    }

    {
        let db = state.db.lock().await;
        let _ = db.set_download_status(&id, "cancelled");
    }

    StatusCode::NO_CONTENT.into_response()
}

#[derive(Deserialize)]
struct QueueOrder {
    /// Download ids, the first one goes first.
    ids: Vec<String>,
}

/// Two reorders at the same time would mix their steps in qBittorrent.
static QUEUE_TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The order is shared, so every signed-in user can change it.
async fn handle_order(
    State(state): State<Arc<AppState>>,
    Json(body): Json<QueueOrder>,
) -> impl IntoResponse {
    let Some(qbit) = state.qbit.lock().await.clone() else {
        return err(StatusCode::SERVICE_UNAVAILABLE, "qbit not configured");
    };

    let _turn = QUEUE_TURN.lock().await;
    let current = match state.db.lock().await.list_downloads() {
        Ok(rows) => crate::queue::sorted(rows),
        Err(e) => {
            crate::pe!("[downloads] order lookup failed: {e}");
            return err(StatusCode::INTERNAL_SERVER_ERROR, "db error");
        }
    };
    let order = crate::queue::reordered(&body.ids, current);

    let hashes: Vec<String> = order.iter().filter_map(|d| d.qbit_hash.clone()).collect();
    if let Err(e) = qbit.queue_first(&hashes).await {
        crate::pe!("[downloads] reorder failed: {e}");
        return err(StatusCode::BAD_GATEWAY, "qbit rejected the change");
    }

    let places: Vec<(String, usize)> = order
        .into_iter()
        .enumerate()
        .map(|(place, d)| (d.id, place))
        .collect();
    if let Err(e) = state.db.lock().await.save_download_places(&places) {
        crate::pe!("[downloads] saving the order failed: {e}");
        return err(StatusCode::INTERNAL_SERVER_ERROR, "db error");
    }
    crate::queue::set_places(places);

    StatusCode::NO_CONTENT.into_response()
}

/// Order saved before the last restart.
pub async fn load_order(state: &Arc<AppState>) {
    match state.db.lock().await.download_places() {
        Ok(places) => crate::queue::set_places(places),
        Err(e) => crate::pe!("[downloads] loading the order failed: {e}"),
    }
}

#[derive(Serialize)]
struct PackFile {
    index: i64,
    season: i32,
    episode: i32,
    name: String,
    size: i64,
    progress: f64,
    wanted: bool,
}

async fn handle_files(
    Extension(auth): Extension<AuthUser>,
    State(state): State<Arc<AppState>>,
    AxPath(id): AxPath<String>,
) -> impl IntoResponse {
    let row = {
        let db = state.db.lock().await;
        match db.find_download(&id) {
            Ok(Some(d)) => d,
            Ok(None) => return err(StatusCode::NOT_FOUND, "not found"),
            Err(e) => {
                crate::pe!("[downloads] files lookup failed: {e}");
                return err(StatusCode::INTERNAL_SERVER_ERROR, "db error");
            }
        }
    };

    let is_owner = row.requested_by.as_deref() == Some(auth.id.as_str());
    if !auth.is_admin() && !is_owner {
        return err(StatusCode::FORBIDDEN, "not yours");
    }

    let Some(hash) = row.qbit_hash else {
        return Json::<Vec<PackFile>>(Vec::new()).into_response();
    };
    let Some(qbit) = state.qbit.lock().await.clone() else {
        return err(StatusCode::SERVICE_UNAVAILABLE, "qbit not configured");
    };

    let files = match qbit.files(&hash).await {
        Ok(f) => f,
        Err(e) => {
            crate::pe!("[downloads] files fetch failed: {e}");
            return err(StatusCode::BAD_GATEWAY, "qbit files failed");
        }
    };

    let mut out: Vec<PackFile> = files
        .into_iter()
        .filter_map(|f| {
            let (season, episode) = pack_episode_from_name(&f.name)?;
            Some(PackFile {
                index: f.index,
                season,
                episode,
                name: f.name,
                size: f.size,
                progress: f.progress,
                wanted: f.priority != 0,
            })
        })
        .collect();
    out.sort_by_key(|f| (f.season, f.episode));

    Json(out).into_response()
}

#[derive(Deserialize)]
struct FileWanted {
    index: i64,
    wanted: bool,
}

async fn handle_set_file(
    Extension(auth): Extension<AuthUser>,
    State(state): State<Arc<AppState>>,
    AxPath(id): AxPath<String>,
    Json(body): Json<FileWanted>,
) -> impl IntoResponse {
    let row = {
        let db = state.db.lock().await;
        match db.find_download(&id) {
            Ok(Some(d)) => d,
            Ok(None) => return err(StatusCode::NOT_FOUND, "not found"),
            Err(e) => {
                crate::pe!("[downloads] file toggle lookup failed: {e}");
                return err(StatusCode::INTERNAL_SERVER_ERROR, "db error");
            }
        }
    };

    let is_owner = row.requested_by.as_deref() == Some(auth.id.as_str());
    if !auth.is_admin() && !is_owner {
        return err(StatusCode::FORBIDDEN, "not yours");
    }

    let Some(hash) = row.qbit_hash else {
        return err(StatusCode::NOT_FOUND, "no torrent yet");
    };
    let Some(qbit) = state.qbit.lock().await.clone() else {
        return err(StatusCode::SERVICE_UNAVAILABLE, "qbit not configured");
    };

    let prio = if body.wanted { 1 } else { 0 };
    if let Err(e) = qbit.set_file_prio(&hash, &[body.index], prio).await {
        crate::pe!("[downloads] set file prio {prio} failed: {e}");
        return err(StatusCode::BAD_GATEWAY, "qbit rejected the change");
    }

    StatusCode::NO_CONTENT.into_response()
}

fn err(status: StatusCode, msg: &str) -> axum::response::Response {
    (status, Json(ApiError { error: msg.into() })).into_response()
}

pub fn extract_hash(magnet: &str) -> Option<String> {
    let xt = magnet.split('&').find(|p| p.starts_with("xt=urn:btih:"))?;
    let raw = xt.trim_start_matches("xt=urn:btih:");
    let h = raw.split('&').next()?.to_lowercase();
    if h.len() == 40 || h.len() == 32 {
        Some(h)
    } else {
        None
    }
}

fn btih(magnet: &str) -> Option<String> {
    magnet
        .split(['?', '&'])
        .find_map(|p| p.strip_prefix("xt=urn:btih:"))
        .map(|h| h.to_lowercase())
}

pub fn spawn_poller(state: Arc<AppState>) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(POLL_INTERVAL_SECS));
        tick.tick().await;
        loop {
            tick.tick().await;
            if let Err(e) = poll_once(&state).await {
                crate::pe!("[downloads] poll error: {e}");
            }
        }
    });
}

async fn poll_once(state: &Arc<AppState>) -> Result<(), String> {
    let qbit = match state.qbit.lock().await.clone() {
        Some(q) => q,
        None => return Ok(()),
    };

    // The list is read again for each download, because landing one can take minutes
    // and the order can change in the meantime.
    let mut handled = std::collections::HashSet::new();
    loop {
        let active = {
            let db = state.db.lock().await;
            db.list_active_downloads().map_err(|e| e.to_string())?
        };
        let next = crate::queue::sorted(active)
            .into_iter()
            .find(|d| !handled.contains(&d.id));
        let Some(mut row) = next else {
            break;
        };
        handled.insert(row.id.clone());

        if row.qbit_hash.is_none() {
            if let Some(h) = lookup_hash_by_path(&qbit, &row.save_path).await {
                let db = state.db.lock().await;
                let _ = db.set_download_hash(&row.id, &h);
                row.qbit_hash = Some(h);
            } else {
                continue;
            }
        }

        let hash = row.qbit_hash.as_ref().unwrap();
        let info = match qbit.get(hash).await {
            Ok(Some(t)) => t,
            Ok(None) => continue,
            Err(e) => {
                crate::pe!("[downloads] qbit get failed: {e}");
                continue;
            }
        };

        let pack_complete = crate::qbit::Qbit::is_complete(&info);

        let media = {
            let db = state.db.lock().await;
            match db.find_media_by_id(&row.media_id).ok().flatten() {
                Some(m) => m,
                None => {
                    crate::pe!("[downloads] media {} vanished", row.media_id);
                    continue;
                }
            }
        };

        let type_dir = if media.media_type == "movie" {
            "movies"
        } else if media.is_anime {
            "anime"
        } else {
            "series"
        };
        let show_dir = format!("{}/{}/{}", state.media_root, type_dir, &row.media_id);
        let _ = std::fs::create_dir_all(&show_dir);

        let is_series = media.media_type == "tv";
        let is_pack = is_series && row.episode_id.is_none();

        if !pack_complete {
            trim_files(state, &qbit, &row.id, hash, &row.media_id, is_pack).await;
        }

        if !is_pack && !pack_complete {
            continue;
        }

        let landing = crate::landing::Landing::new(&row.id);
        let mut landed_any = false;
        let mut land_failed = false;
        let mut gave_way = false;

        let pack_file_progress: std::collections::HashMap<String, f64> = if is_pack {
            qbit.files(hash)
                .await
                .ok()
                .map(|fs| {
                    fs.into_iter()
                        .filter(|f| f.priority != 0)
                        .map(|f| {
                            let bn = std::path::Path::new(&f.name)
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("")
                                .to_string();
                            (bn, f.progress)
                        })
                        .collect()
                })
                .unwrap_or_default()
        } else {
            std::collections::HashMap::new()
        };

        if is_pack {
            let videos = find_episode_files(Path::new(&info.content_path));

            for (src, season, episode) in videos {
                let basename = src
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_string();
                let file_done = pack_file_progress.get(&basename).copied().unwrap_or(0.0) >= 1.0;
                if !file_done {
                    continue;
                }
                let (ep_id, already_ready) = {
                    let db = state.db.lock().await;
                    match db.find_or_create_episode(&row.media_id, season, episode) {
                        Ok(ep) => {
                            let ready = ep.status == "ready"
                                && ep
                                    .file_path
                                    .as_deref()
                                    .map(|p| Path::new(p).exists())
                                    .unwrap_or(false);
                            (ep.id, ready)
                        }
                        Err(e) => {
                            crate::pe!("[downloads] episode upsert failed: {e}");
                            continue;
                        }
                    }
                };
                if already_ready {
                    landed_any = true;
                    continue;
                }
                crate::pi!("[downloads] S{season:02}E{episode:02} landing from {basename}");
                {
                    let db = state.db.lock().await;
                    let _ = db.update_episode_status(&ep_id, "processing");
                }

                let ep_dir = format!("{}/S{:02}E{:02}", show_dir, season, episode);
                let dest = format!("{ep_dir}/video.mp4");
                let part = Some((season, episode));
                if let Err(e) = land_part(&landing, part, &src, Path::new(&dest)) {
                    crate::pe!("[downloads] land S{season:02}E{episode:02} failed: {e}");
                    let db = state.db.lock().await;
                    let _ = db.update_episode_status(&ep_id, "pending");
                    land_failed = true;
                    continue;
                }

                let src_probe = crate::ffmpeg::probe_media(&src).ok();
                let probe = crate::ffmpeg::probe_media(Path::new(&dest)).ok();

                if let Some((s, e)) = crate::intro::detect_from_chapters(&src).await {
                    let db = state.db.lock().await;
                    if db.update_episode_intro(&ep_id, s, e).is_ok() {
                        crate::pi!(
                            "[intro] S{season:02}E{episode:02} from chapter at land: {s}s-{e}s"
                        );
                    }
                }

                if let Some(cs) = crate::intro::detect_credits_from_chapters(&src).await {
                    let db = state.db.lock().await;
                    if db.update_episode_credits(&ep_id, cs).is_ok() {
                        crate::pi!(
                            "[credits] S{season:02}E{episode:02} from chapter at land: {cs}s"
                        );
                    }
                }

                let source_name = src
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|s| strip_ext(s).to_string());

                {
                    let db = state.db.lock().await;
                    let _ = db.update_episode_ready(&ep_id, &dest);
                    if let Some(p) = probe {
                        let _ = db.update_episode_duration(&ep_id, p.duration_secs);
                    }
                    if let Some(sn) = &source_name {
                        let _ = db.update_episode_source(&ep_id, sn);
                    }
                }
                landed_any = true;
                crate::pi!("[downloads] S{season:02}E{episode:02} ready -> {dest}, subs continue in background");
                spawn_audio_pregen(dest.clone(), Some(row.id.clone()));

                take_subtitles(
                    state,
                    Landed {
                        owner_id: &ep_id,
                        src: &src,
                        probe: src_probe.as_ref(),
                        dest_dir: Path::new(&ep_dir),
                        se: Some((season, episode)),
                        tmdb_id: media.tmdb_id,
                        download: Some(&row.id),
                    },
                )
                .await;

                let s_intro = state.clone();
                let mid_intro = row.media_id.clone();
                let season_intro = season;
                let download = row.id.clone();
                tokio::spawn(async move {
                    let _turn = INTRO_TURNS.take(Some(&download)).await;
                    let saved =
                        crate::intro::detect_for_season(&s_intro, &mid_intro, season_intro).await;
                    if saved > 0 {
                        crate::pi!(
                            "[intro] S{season_intro:02} per-ep refresh: {saved} intro markers"
                        );
                    }
                });

                if earlier_is_complete(state, &qbit, &row.id).await {
                    crate::pi!("[downloads] {} gives way to an earlier download", row.id);
                    gave_way = true;
                    break;
                }
            }
        } else {
            let Some(src) = pick_video_file(Path::new(&info.content_path)) else {
                crate::pe!("[downloads] no video file in {}", info.content_path);
                continue;
            };

            let (ep_id_opt, dest_dir, ep_se) = if let Some(eid) = &row.episode_id {
                let ep = {
                    let db = state.db.lock().await;
                    db.find_episode_by_id(eid).ok().flatten()
                };
                let Some(ep) = ep else {
                    crate::pe!("[downloads] episode {eid} missing");
                    continue;
                };
                {
                    let db = state.db.lock().await;
                    let _ = db.update_episode_status(eid, "processing");
                }
                (
                    Some(eid.clone()),
                    format!("{}/S{:02}E{:02}", show_dir, ep.season, ep.episode),
                    Some((ep.season, ep.episode)),
                )
            } else {
                (None, show_dir.clone(), None)
            };

            let dest = format!("{dest_dir}/video.mp4");
            if let Err(e) = land_part(&landing, ep_se, &src, Path::new(&dest)) {
                crate::pe!("[downloads] land '{}' failed: {e}", info.name);
                if let Some(eid) = &ep_id_opt {
                    let _ = state.db.lock().await.update_episode_status(eid, "pending");
                }
                continue;
            }

            let src_probe = crate::ffmpeg::probe_media(&src).ok();
            let probe = crate::ffmpeg::probe_media(Path::new(&dest)).ok();
            let owner_id = ep_id_opt.clone().unwrap_or_else(|| row.media_id.clone());

            if let Some(eid) = &ep_id_opt {
                if let Some((s, e)) = crate::intro::detect_from_chapters(&src).await {
                    let db = state.db.lock().await;
                    if db.update_episode_intro(eid, s, e).is_ok() {
                        crate::pi!("[intro] {eid} from chapter at land: {s}s-{e}s");
                    }
                }
                if let Some(cs) = crate::intro::detect_credits_from_chapters(&src).await {
                    let db = state.db.lock().await;
                    if db.update_episode_credits(eid, cs).is_ok() {
                        crate::pi!("[credits] {eid} from chapter at land: {cs}s");
                    }
                }
            }

            let source_name = src
                .file_name()
                .and_then(|n| n.to_str())
                .map(|s| strip_ext(s).to_string());

            {
                let db = state.db.lock().await;
                match &ep_id_opt {
                    Some(eid) => {
                        let _ = db.update_episode_ready(eid, &dest);
                        if let Some(p) = &probe {
                            let _ = db.update_episode_duration(eid, p.duration_secs);
                        }
                        if let Some(sn) = &source_name {
                            let _ = db.update_episode_source(eid, sn);
                        }
                    }
                    None => {
                        let _ = db.update_media_ready(&row.media_id, &dest);
                        if let Some(p) = &probe {
                            let _ = db.update_media_duration(&row.media_id, p.duration_secs);
                        }
                        if let Some(sn) = &source_name {
                            let _ = db.update_media_source(&row.media_id, sn);
                        }
                    }
                }
            }
            landed_any = true;
            crate::pi!(
                "[downloads] '{}' ready -> {dest}, subs continue in background",
                info.name
            );
            spawn_audio_pregen(dest.clone(), Some(row.id.clone()));

            take_subtitles(
                state,
                Landed {
                    owner_id: &owner_id,
                    src: &src,
                    probe: src_probe.as_ref(),
                    dest_dir: Path::new(&dest_dir),
                    se: ep_se,
                    tmdb_id: media.tmdb_id,
                    download: Some(&row.id),
                },
            )
            .await;
        }

        if !landed_any && pack_complete {
            crate::pe!("[downloads] no video files matched for download {}", row.id);
            continue;
        }

        if landed_any && is_series {
            let db = state.db.lock().await;
            let _ = db.update_media_status(&row.media_id, "ready");
        }

        // The next poll goes on with the episodes left in the pack.
        if gave_way {
            continue;
        }

        let videos_done = if is_pack {
            let video_progress: Vec<f64> = pack_file_progress
                .iter()
                .filter(|(bn, _)| is_video_basename(bn))
                .map(|(_, p)| *p)
                .collect();
            !video_progress.is_empty() && video_progress.iter().all(|p| *p >= 1.0)
        } else {
            pack_complete
        };

        if !videos_done {
            continue;
        }

        if is_series {
            let s = state.clone();
            let mid = row.media_id.clone();
            tokio::spawn(async move {
                let saved = crate::intro::detect_for_media(&s, &mid).await;
                if saved > 0 {
                    crate::pi!("[intro] auto-detected {saved} intro markers for {mid}");
                }
            });
        }

        {
            let db = state.db.lock().await;
            let _ = db.set_download_status(&row.id, "complete");
        }

        if land_failed {
            crate::pe!("[downloads] keeping torrent {hash}, some episodes didn't land");
            continue;
        }

        let _ = qbit.set_upload_limit(hash, 1).await;

        if let Err(e) = qbit.delete(hash, true).await {
            crate::pe!("[downloads] qbit cleanup failed: {e}");
        } else {
            crate::pi!("[downloads] purged torrent {hash} (videos all landed)");
        }
    }

    Ok(())
}

/// Whether a download with a better place has finished and waits to be landed.
async fn earlier_is_complete(
    state: &Arc<AppState>,
    qbit: &crate::qbit::Qbit,
    download_id: &str,
) -> bool {
    let active = {
        let db = state.db.lock().await;
        db.list_active_downloads().unwrap_or_default()
    };
    for d in crate::queue::sorted(active) {
        if d.id == download_id {
            break;
        }
        let Some(hash) = &d.qbit_hash else {
            continue;
        };
        if let Ok(Some(t)) = qbit.get(hash).await {
            if crate::qbit::Qbit::is_complete(&t) {
                return true;
            }
        }
    }
    false
}

fn is_video_basename(name: &str) -> bool {
    let lower = name.to_lowercase();
    matches!(
        lower.rsplit_once('.').map(|(_, e)| e),
        Some("mkv")
            | Some("mp4")
            | Some("avi")
            | Some("webm")
            | Some("mov")
            | Some("m4v")
            | Some("ts")
            | Some("flv")
            | Some("wmv")
    )
}

fn is_sub_basename(name: &str) -> bool {
    let lower = name.to_lowercase();
    matches!(
        lower.rsplit_once('.').map(|(_, e)| e),
        Some("srt" | "ass" | "ssa" | "vtt" | "sub" | "idx" | "sup")
    )
}

static TRIMMED: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<String>>> =
    std::sync::OnceLock::new();

async fn trim_files(
    state: &Arc<AppState>,
    qbit: &crate::qbit::Qbit,
    dl_id: &str,
    hash: &str,
    media_id: &str,
    is_pack: bool,
) {
    let seen = TRIMMED.get_or_init(Default::default);
    if seen.lock().unwrap().contains(dl_id) {
        return;
    }
    let files = match qbit.files(hash).await {
        Ok(f) if !f.is_empty() => f,
        _ => return,
    };

    let have: std::collections::HashSet<(i32, i32)> = if is_pack {
        let db = state.db.lock().await;
        db.list_episodes_for_media(media_id)
            .unwrap_or_default()
            .into_iter()
            .filter(|e| {
                e.status == "ready"
                    && e.file_path
                        .as_deref()
                        .is_some_and(|p| Path::new(p).exists())
            })
            .map(|e| (e.season, e.episode))
            .collect()
    } else {
        Default::default()
    };

    let mut junk = Vec::new();
    let mut owned = Vec::new();
    for f in files.iter().filter(|f| f.priority != 0) {
        let name = Path::new(&f.name)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        if is_video_basename(name) {
            if parse_episode_from_path(Path::new(name)).is_some_and(|se| have.contains(&se)) {
                owned.push(f.index);
            }
        } else if !is_sub_basename(name) {
            junk.push(f.index);
        }
    }

    if !junk.is_empty() || !owned.is_empty() {
        crate::pi!(
            "[downloads] {dl_id}: skipping {} junk files, {} episodes we already have",
            junk.len(),
            owned.len()
        );
        junk.extend(owned);
        if let Err(e) = qbit.set_file_prio(hash, &junk, 0).await {
            crate::pe!("[downloads] file prio failed for {dl_id}: {e}");
            return;
        }
    }
    seen.lock().unwrap().insert(dl_id.to_string());
}

pub fn pack_episode_from_name(name: &str) -> Option<(i32, i32)> {
    if !is_video_basename(name) {
        return None;
    }
    if name
        .to_lowercase()
        .split(['/', '\\'])
        .any(|part| SKIP_DIRS.contains(&part.trim()))
    {
        return None;
    }
    parse_episode_from_path(Path::new(name))
}

fn strip_ext(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if name.len() - i <= 5 => &name[..i],
        _ => name,
    }
}

fn walk_sidecars(root: &Path) -> Vec<PathBuf> {
    let exts = ["srt", "vtt", "ass", "ssa", "sub", "txt"];
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let ext = p
                .extension()
                .and_then(|x| x.to_str())
                .map(|s| s.to_lowercase())
                .unwrap_or_default();
            if !exts.contains(&ext.as_str()) {
                continue;
            }
            if ext == "txt" || ext == "sub" {
                let head = std::fs::read(&p).unwrap_or_default();
                if !crate::ffmpeg::looks_like_microdvd(&head) {
                    continue;
                }
            }
            found.push(p);
        }
    }
    found
}

/// Lands one video of a download, with the share done reported to `landing`.
fn land_part(
    landing: &crate::landing::Landing,
    part: crate::landing::Part,
    src: &Path,
    dest_mp4: &Path,
) -> Result<(), String> {
    landing.report(part, 0.0);
    let landed = land_video(src, dest_mp4, &mut |share| landing.report(part, share));
    match &landed {
        Ok(()) => landing.report(part, 1.0),
        Err(_) => landing.forget(part),
    }
    landed
}

fn land_video(src: &Path, dest_mp4: &Path, on_share: &mut dyn FnMut(f64)) -> Result<(), String> {
    if let Some(parent) = dest_mp4.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    if ext == "mp4" {
        if std::fs::hard_link(src, dest_mp4).is_err() {
            if let Err(e) = std::fs::copy(src, dest_mp4) {
                let _ = std::fs::remove_file(dest_mp4);
                return Err(format!("copy mp4: {e}"));
            }
        }
    } else {
        if let Err(e) = crate::ffmpeg::remux_to_mp4(src, dest_mp4, on_share) {
            let _ = std::fs::remove_file(dest_mp4);
            return Err(e);
        }
    }

    let size = std::fs::metadata(dest_mp4).map(|m| m.len()).unwrap_or(0);
    if size < 1_000_000 {
        let _ = std::fs::remove_file(dest_mp4);
        return Err(format!("output too small ({size} bytes)"));
    }
    drop_audio_cache(dest_mp4);
    Ok(())
}

fn drop_audio_cache(video: &Path) {
    let Some(parent) = video.parent() else { return };
    let Some(stem) = video.file_stem().and_then(|s| s.to_str()) else {
        return;
    };
    let prefix = format!("{stem}_audio");
    let Ok(entries) = std::fs::read_dir(parent) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with(&prefix) && (name.ends_with(".mp4") || name.ends_with(".m4a")) {
            let _ = std::fs::remove_file(p);
        }
    }
}

async fn import_sidecar_subs(
    state: &Arc<AppState>,
    owner_id: &str,
    src_root: &Path,
    dest_dir: &Path,
    se: Option<(i32, i32)>,
) {
    let dest_subs = dest_dir.join("subs");
    let _ = std::fs::create_dir_all(&dest_subs);

    let mut found = walk_sidecars(src_root);
    if found.is_empty() {
        if let Some(up) = src_root.parent() {
            found = walk_sidecars(up);
        }
    }

    let mut sidecar_idx = 0usize;
    for src in found {
        let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("sub");
        let lower = stem.to_lowercase();

        if let Some((s, e)) = se {
            let needle = format!("s{:02}e{:02}", s, e);
            if !lower.contains(&needle) {
                continue;
            }
        }

        let (lang, label) = sub_lang_from_stem(stem, sidecar_idx);
        sidecar_idx += 1;
        let src_ext = src
            .extension()
            .and_then(|x| x.to_str())
            .map(|s| s.to_lowercase())
            .unwrap_or_else(|| "vtt".into());
        let target_ext = match src_ext.as_str() {
            "vtt" | "ass" | "ssa" => src_ext.clone(),
            _ => "vtt".to_string(),
        };
        let dest = dest_subs.join(format!("{}_sidecar_{}.{}", lang, stem, target_ext));

        {
            let db = state.db.lock().await;
            if db.subtitle_exists(owner_id, &lang, &label).unwrap_or(false) {
                continue;
            }
        }

        let ok = crate::ffmpeg::convert_sub(&src, &dest, &lang);
        if !ok {
            crate::pe!("[downloads] sidecar copy failed: {}", src.display());
            continue;
        }

        let sub = crate::models::Subtitle {
            id: uuid::Uuid::new_v4().to_string(),
            owner_id: owner_id.to_string(),
            language: lang,
            label,
            format: target_ext,
            file_path: dest.to_string_lossy().into_owned(),
            is_default: false,
            media_id: None,
        };
        let db = state.db.lock().await;
        if let Err(e) = db.create_subtitle(&sub) {
            crate::pe!("[downloads] sidecar db insert failed: {e}");
        }
    }
}

fn sub_lang_from_stem(stem: &str, n: usize) -> (String, String) {
    let last = stem.rsplit('.').next().unwrap_or("").to_lowercase();
    match last.as_str() {
        "en" | "eng" | "english" => ("eng".into(), "English".into()),
        "pl" | "pol" | "polish" => ("pol".into(), "Polish".into()),
        "es" | "spa" | "spanish" => ("spa".into(), "Spanish".into()),
        "fr" | "fre" | "fra" | "french" => ("fre".into(), "French".into()),
        "de" | "ger" | "deu" | "german" => ("ger".into(), "German".into()),
        "it" | "ita" | "italian" => ("ita".into(), "Italian".into()),
        "pt" | "por" | "portuguese" => ("por".into(), "Portuguese".into()),
        "ru" | "rus" | "russian" => ("rus".into(), "Russian".into()),
        "ja" | "jpn" | "japanese" => ("jpn".into(), "Japanese".into()),
        "ko" | "kor" | "korean" => ("kor".into(), "Korean".into()),
        "zh" | "chi" | "zho" | "chinese" => ("chi".into(), "Chinese".into()),
        "ar" | "ara" | "arabic" => ("ara".into(), "Arabic".into()),
        "tr" | "tur" | "turkish" => ("tur".into(), "Turkish".into()),
        "nl" | "dut" | "nld" | "dutch" => ("dut".into(), "Dutch".into()),
        "sv" | "swe" | "swedish" => ("swe".into(), "Swedish".into()),
        _ => ("und".into(), format!("subtitle {}", n + 1)),
    }
}

fn saved_sub_label(track: &crate::ffmpeg::SubtitleTrack, n: usize) -> String {
    let raw = crate::ffmpeg::fmt_sub_label(track);
    let trimmed = raw.trim();
    let lower = trimmed.to_lowercase();

    if !trimmed.is_empty()
        && !lower.starts_with("unknown")
        && !crate::lang::looks_like_raw_code(trimmed)
    {
        return trimmed
            .replace("(Forced)", "(forced)")
            .replace("(SDH)", "(sdh)");
    }

    let lang = crate::lang::lang_name(&track.language);
    let base = if lang == "Unknown" {
        format!("subtitle {}", n + 1)
    } else {
        lang
    };
    if track.forced {
        format!("{base} (forced)")
    } else if track.hearing_impaired {
        format!("{base} (sdh)")
    } else {
        base
    }
}

/// Languages fetched from subtitle sites when a video brings none of its own in them.
const WANTED_SUB_LANGS: &[&str] = &["en", "pl"];
/// Videos whose subtitles are worked on at the same time after landing. The work
/// is mostly OCR and whisper, already capped by the job slots in ffmpeg.rs; one at
/// a time keeps the order set by users, and episodes of a pack in arrival order.
const SUBS_WIDTH: usize = 1;
static SUBS_TURNS: Turns = Turns::new(SUBS_WIDTH);
/// Seasons compared for intros at the same time, the same number as in intro.rs.
static INTRO_TURNS: Turns = Turns::new(crate::intro::WIDTH);
/// Audio conversion uses all job slots in ffmpeg.rs.
static AUDIO_TURNS: LazyLock<Turns> =
    LazyLock::new(|| Turns::new(crate::ffmpeg::slot_count() as usize));

/// An image subtitle track copied out of the source, waiting for OCR.
struct ImageTrack {
    track: crate::ffmpeg::SubtitleTrack,
    sup: PathBuf,
    label: String,
    is_default: bool,
}

/// A video moved to its place in the library.
struct Landed<'a> {
    /// Episode id, or media id for a movie.
    owner_id: &'a str,
    /// File in the torrent or upload folder.
    src: &'a Path,
    probe: Option<&'a crate::ffmpeg::MediaProbe>,
    dest_dir: &'a Path,
    se: Option<(i32, i32)>,
    tmdb_id: Option<i64>,
    /// Download the video comes from, sets the place of its jobs.
    download: Option<&'a str>,
}

/// Subtitles for a video just landed in `dest_dir`. Tracks are read out of the
/// source now, while the torrent's files are still on disk. OCR of image tracks
/// and fetching and syncing missing languages need only the landed files, so they
/// are queued and the poller goes on to the next download.
async fn take_subtitles(state: &Arc<AppState>, video: Landed<'_>) {
    let Landed {
        owner_id,
        src,
        probe,
        dest_dir,
        se,
        tmdb_id,
        download,
    } = video;
    state.subs_busy.lock().await.insert(owner_id.to_string());
    let tracks = probe.map_or(&[][..], |p| p.subtitle_tracks.as_slice());
    let images = copy_subtitle_tracks(state, owner_id, tracks, src, &dest_dir.join("subs")).await;
    if let Some(parent) = src.parent() {
        import_sidecar_subs(state, owner_id, parent, dest_dir, se).await;
    }

    let state = state.clone();
    let owner_id = owner_id.to_string();
    let download = download.map(str::to_string);
    tokio::spawn(async move {
        let _turn = SUBS_TURNS.take(download.as_deref()).await;
        ocr_image_tracks(&state, &owner_id, images).await;
        if let Some(tmdb_id) = tmdb_id {
            fetch_missing_subs(&state, &owner_id, tmdb_id, se).await;
        }
        state.subs_busy.lock().await.remove(&owner_id);
    });
}

/// Saves the text subtitle tracks of `video` and copies out the image tracks worth
/// reading with OCR: those in a language tesseract has data for and with no text
/// track of their own. All image tracks come out in one pass over the file.
async fn copy_subtitle_tracks(
    state: &Arc<AppState>,
    owner_id: &str,
    tracks: &[crate::ffmpeg::SubtitleTrack],
    video: &Path,
    subs_dir: &Path,
) -> Vec<ImageTrack> {
    if tracks.is_empty() {
        return vec![];
    }
    let _ = std::fs::create_dir_all(subs_dir);

    let text_tracks: Vec<crate::ffmpeg::SubtitleTrack> = tracks
        .iter()
        .filter(|t| crate::ffmpeg::is_text_sub(&t.codec))
        .cloned()
        .collect();

    let extracted = crate::ffmpeg::extract_all_subtitles(video, &text_tracks, subs_dir);
    for (i, sub_path) in extracted {
        let track = &text_tracks[i];
        let mut t = track.clone();
        if track.language.is_empty() || track.language == crate::lang::UNKNOWN_LANG {
            match crate::subs::detect_lang_from_file(&sub_path) {
                Some(code) => {
                    crate::pi!(
                        "[subs] track {} und -> detected {code} from content",
                        track.index
                    );
                    t.language = code.to_string();
                }
                None => {
                    crate::pi!(
                        "[subs] track {} und, content detection inconclusive",
                        track.index
                    );
                }
            }
        }
        let label = saved_sub_label(&t, i);
        save_track_sub(state, owner_id, &t.language, &label, &sub_path, i == 0).await;
    }

    let stem = video
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("video");
    let mut images = Vec::new();
    for track in image_tracks_to_read(tracks, crate::ffmpeg::can_ocr) {
        let n = images.len();
        let lang = ocr_lang(track);
        images.push(ImageTrack {
            sup: subs_dir.join(format!("{stem}.t{}.{lang}.sup", track.index)),
            label: format!("{} (ocr)", saved_sub_label(track, text_tracks.len() + n)),
            is_default: n == 0 && text_tracks.is_empty(),
            track: track.clone(),
        });
    }
    let wanted: Vec<(u32, PathBuf)> = images
        .iter()
        .map(|i| (i.track.index, i.sup.clone()))
        .collect();
    if let Err(e) = crate::ffmpeg::extract_pgs_tracks(video, &wanted) {
        crate::pe!("[ocr] extracting {} image tracks failed: {e}", wanted.len());
        for i in &images {
            let _ = std::fs::remove_file(&i.sup);
        }
        return vec![];
    }
    images
}

/// Image subtitle tracks worth reading with OCR: in a language `can_ocr` accepts,
/// and with no text track in the same language (text is exact, OCR is not).
fn image_tracks_to_read(
    tracks: &[crate::ffmpeg::SubtitleTrack],
    can_ocr: impl Fn(&str) -> bool,
) -> Vec<&crate::ffmpeg::SubtitleTrack> {
    let has_text = |lang: &str| {
        tracks.iter().any(|t| {
            crate::ffmpeg::is_text_sub(&t.codec) && crate::lang::same_lang(&t.language, lang)
        })
    };
    tracks
        .iter()
        .filter(|t| crate::ffmpeg::is_pgs_sub(&t.codec))
        .filter(|t| {
            let skip = if has_text(&t.language) {
                Some("a text track has it")
            } else if !can_ocr(&t.language) {
                Some("no OCR data for it")
            } else {
                None
            };
            if let Some(why) = skip {
                crate::pi!("[ocr] skip image track {} ({}): {why}", t.index, t.language);
            }
            skip.is_none()
        })
        .collect()
}

/// The language code pgsrip takes (ISO 639-1 where there is one).
fn ocr_lang(track: &crate::ffmpeg::SubtitleTrack) -> &str {
    crate::lang::iso1_code(&track.language).unwrap_or(&track.language)
}

async fn ocr_image_tracks(state: &Arc<AppState>, owner_id: &str, images: Vec<ImageTrack>) {
    for image in images {
        let lang = ocr_lang(&image.track);
        let srt = match crate::ffmpeg::ocr_pgs_to_srt(&image.sup, lang) {
            Ok(p) => p,
            Err(e) => {
                crate::pe!(
                    "[ocr] pgsrip {lang} track {} failed: {e}",
                    image.track.index
                );
                let _ = std::fs::remove_file(&image.sup);
                continue;
            }
        };
        let vtt = image
            .sup
            .with_file_name(format!("{lang}_{}.vtt", image.track.index));
        let converted = crate::ffmpeg::convert_sub(&srt, &vtt, lang);
        let _ = std::fs::remove_file(&image.sup);
        let _ = std::fs::remove_file(&srt);
        if !converted {
            crate::pe!(
                "[ocr] srt->vtt convert failed for track {}",
                image.track.index
            );
            continue;
        }
        if let Ok(raw) = std::fs::read_to_string(&vtt) {
            let _ = std::fs::write(&vtt, flatten_vtt_cues(&raw));
        }
        save_track_sub(
            state,
            owner_id,
            &image.track.language,
            &image.label,
            &vtt,
            image.is_default,
        )
        .await;
        crate::pi!("[ocr] {lang} track {} ready", image.track.index);
    }
}

/// Fetches and syncs WANTED_SUB_LANGS the video has no subtitles in yet.
async fn fetch_missing_subs(
    state: &Arc<AppState>,
    owner_id: &str,
    tmdb_id: i64,
    se: Option<(i32, i32)>,
) {
    let existing = {
        let db = state.db.lock().await;
        db.list_subtitles_for_owner(owner_id).unwrap_or_default()
    };
    let missing: Vec<&str> = WANTED_SUB_LANGS
        .iter()
        .copied()
        .filter(|l| {
            !existing
                .iter()
                .any(|s| crate::lang::same_lang(&s.language, l))
        })
        .collect();
    if missing.is_empty() {
        crate::pi!("[downloads] {owner_id} already has {WANTED_SUB_LANGS:?}, nothing to fetch");
        return;
    }
    crate::pi!(
        "[downloads] {owner_id} fetching {missing:?} (has {} other tracks)",
        existing.len()
    );
    let (season, episode) = se.unzip();
    crate::subs::auto_fetch_for_owner(state, owner_id, tmdb_id, season, episode, &missing).await;
}

const SUB_LINE_TARGET: usize = 42;

fn wrap_cue(line: &str) -> String {
    let s = line.trim();
    let len = s.chars().count();
    if len <= SUB_LINE_TARGET {
        return s.to_string();
    }

    let mid = len / 2;
    let mut best_byte: Option<usize> = None;
    let mut best_cost = i64::MAX;

    let mut char_idx = 0usize;
    for (byte_idx, ch) in s.char_indices() {
        if ch == ' ' {
            let dist = if char_idx > mid {
                char_idx - mid
            } else {
                mid - char_idx
            } as i64;
            let prev = s[..byte_idx].chars().next_back().unwrap_or(' ');
            let bonus = match prev {
                '.' | '!' | '?' => -30,
                ',' | ';' | ':' => -15,
                _ => 0,
            };
            let cost = dist + bonus;
            if cost < best_cost {
                best_cost = cost;
                best_byte = Some(byte_idx);
            }
        }
        char_idx += 1;
    }

    match best_byte {
        Some(i) => {
            let left = s[..i].trim_end();
            let right = s[i + 1..].trim_start();
            let lc = left.chars().count();
            let rc = right.chars().count();
            if lc > SUB_LINE_TARGET || rc > SUB_LINE_TARGET {
                let left_w = wrap_cue(left);
                let right_w = wrap_cue(right);
                return format!("{left_w}\n{right_w}");
            }
            format!("{left}\n{right}")
        }
        None => s.to_string(),
    }
}

fn split_dialog(line: &str) -> Vec<String> {
    if !line.starts_with('-') {
        return vec![line.to_string()];
    }
    let mut out = Vec::new();
    let mut rest = line;
    loop {
        let word = |s: &str| {
            s.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        };
        let cut = rest.match_indices(" - ").find(|(i, _)| {
            let after = &rest[i + 3..];
            let starts_turn = after
                .chars()
                .next()
                .is_some_and(|c| c.is_uppercase() || c == '"' || c == '¿' || c == '¡');
            let before = rest[..*i].split_whitespace().last().map(word);
            let stutter = before.is_some() && before == after.split_whitespace().next().map(word);
            starts_turn && !stutter
        });
        match cut {
            Some((i, _)) if i > 1 => {
                out.push(rest[..i].trim_end().to_string());
                rest = &rest[i + 1..];
            }
            _ => {
                out.push(rest.to_string());
                return out;
            }
        }
    }
}

fn flatten_vtt_cues(vtt: &str) -> String {
    let mut out = String::with_capacity(vtt.len());
    let mut buf: Vec<&str> = Vec::new();
    let mut in_cue = false;

    let flush = |out: &mut String, buf: &mut Vec<&str>| {
        if buf.is_empty() {
            return;
        }
        let mut turns: Vec<String> = Vec::new();
        for l in buf.iter().map(|s| s.trim()) {
            match turns.last_mut() {
                Some(last) if !l.starts_with('-') => {
                    last.push(' ');
                    last.push_str(l);
                }
                _ => turns.push(l.to_string()),
            }
        }
        let turns: Vec<String> = turns.iter().flat_map(|t| split_dialog(t)).collect();
        if turns.len() > 1 {
            out.push_str(&turns.join("\n"));
        } else {
            out.push_str(&wrap_cue(turns[0].trim()));
        }
        out.push('\n');
        buf.clear();
    };

    for line in vtt.lines() {
        if line.contains("-->") {
            flush(&mut out, &mut buf);
            out.push_str(line);
            out.push('\n');
            in_cue = true;
            continue;
        }
        if line.trim().is_empty() {
            flush(&mut out, &mut buf);
            out.push('\n');
            in_cue = false;
            continue;
        }
        if in_cue {
            buf.push(line);
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    flush(&mut out, &mut buf);
    out
}

async fn save_track_sub(
    state: &Arc<AppState>,
    owner_id: &str,
    lang: &str,
    label: &str,
    file: &Path,
    is_default: bool,
) {
    let db = state.db.lock().await;
    if db.subtitle_exists(owner_id, lang, label).unwrap_or(false) {
        return;
    }
    let sub = crate::models::Subtitle {
        id: uuid::Uuid::new_v4().to_string(),
        owner_id: owner_id.to_string(),
        language: lang.to_string(),
        label: label.to_string(),
        format: "vtt".into(),
        file_path: file.to_string_lossy().into_owned(),
        is_default,
        media_id: None,
    };
    if let Err(e) = db.create_subtitle(&sub) {
        crate::pe!("[downloads] save subtitle failed: {e}");
    }
}

const SKIP_DIRS: &[&str] = &[
    "featurettes",
    "featurette",
    "extras",
    "extra",
    "bonus",
    "specials",
    "special",
    "behind the scenes",
    "deleted scenes",
    "interviews",
    "samples",
    "sample",
];

fn is_video_ext(ext: &str) -> bool {
    matches!(ext, "mkv" | "mp4" | "avi" | "mov" | "webm" | "m4v")
}

fn find_episode_files(start: &Path) -> Vec<(PathBuf, i32, i32)> {
    let mut out: Vec<(PathBuf, i32, i32)> = Vec::new();

    if start.is_file() {
        if let Some((s, e)) = parse_episode_from_path(start) {
            out.push((start.to_path_buf(), s, e));
        }
        return out;
    }

    let mut stack = vec![start.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                let name = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                if SKIP_DIRS.iter().any(|s| name == *s) {
                    continue;
                }
                stack.push(p);
                continue;
            }
            let ext = p
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_lowercase())
                .unwrap_or_default();
            if !is_video_ext(&ext) {
                continue;
            }
            if let Some((s, e)) = parse_episode_from_path(&p) {
                out.push((p, s, e));
            }
        }
    }
    out.sort_by_key(|(_, s, e)| (*s, *e));
    out
}

pub fn parse_episode_from_path(p: &Path) -> Option<(i32, i32)> {
    let filename = p.file_name()?.to_str()?.to_lowercase();
    let bytes = filename.as_bytes();
    let n = bytes.len();

    let mut i = 0;
    while i < n {
        if bytes[i] == b's' && i + 1 < n && bytes[i + 1].is_ascii_digit() {
            let mut j = i + 1;
            while j < n && bytes[j].is_ascii_digit() && j - i <= 3 {
                j += 1;
            }
            if j < n && bytes[j] == b'e' && j + 1 < n && bytes[j + 1].is_ascii_digit() {
                let mut k = j + 1;
                while k < n && bytes[k].is_ascii_digit() && k - j <= 3 {
                    k += 1;
                }
                let s: i32 = filename[i + 1..j].parse().ok()?;
                let e: i32 = filename[j + 1..k].parse().ok()?;
                if s > 0 && e > 0 {
                    return Some((s, e));
                }
            }
        }
        i += 1;
    }

    let mut i = 0;
    while i < n {
        if bytes[i].is_ascii_digit() {
            let mut j = i;
            while j < n && bytes[j].is_ascii_digit() && j - i < 2 {
                j += 1;
            }
            if j < n && bytes[j] == b'x' && j + 1 < n && bytes[j + 1].is_ascii_digit() {
                let mut k = j + 1;
                while k < n && bytes[k].is_ascii_digit() && k - j <= 3 {
                    k += 1;
                }
                if k - j >= 2 && k - j <= 3 {
                    let prev_ok =
                        i == 0 || matches!(bytes[i - 1], b'.' | b' ' | b'_' | b'-' | b'/' | b'\\');
                    let next_ok =
                        k >= n || matches!(bytes[k], b'.' | b' ' | b'_' | b'-' | b'/' | b'\\');
                    if prev_ok && next_ok {
                        let s: i32 = filename[i..j].parse().ok()?;
                        let e: i32 = filename[j + 1..k].parse().ok()?;
                        if s > 0 && e > 0 && s <= 50 && e <= 99 {
                            return Some((s, e));
                        }
                    }
                }
            }
            i = j.max(i + 1);
        } else {
            i += 1;
        }
    }

    if filename.starts_with('[') || filename.contains("] ") {
        if let Some(ep) = parse_anime_episode(&filename) {
            let season = parent_season_hint(p).unwrap_or(1);
            return Some((season, ep));
        }
    }

    None
}

fn parse_anime_episode(filename: &str) -> Option<i32> {
    let bytes = filename.as_bytes();
    let n = bytes.len();
    let mut i = 0;
    while i < n {
        if matches!(bytes[i], b' ' | b'-' | b'_') {
            let mut j = i;
            while j < n && matches!(bytes[j], b' ' | b'-' | b'_') {
                j += 1;
            }
            let mut k = j;
            while k < n && bytes[k].is_ascii_digit() && k - j <= 3 {
                k += 1;
            }
            if k > j && k - j >= 2 && k < n {
                let after = bytes[k];
                if matches!(after, b' ' | b'.' | b'(' | b'[' | b'v') {
                    let ep: i32 = filename[j..k].parse().ok()?;
                    if ep > 0 && ep < 999 {
                        return Some(ep);
                    }
                }
            }
            i = j + 1;
        } else {
            i += 1;
        }
    }
    None
}

fn parent_season_hint(p: &Path) -> Option<i32> {
    let parent = p.parent()?;
    let name = parent.file_name()?.to_str()?.to_lowercase();
    let bytes = name.as_bytes();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b's' && bytes[i + 1].is_ascii_digit() {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_digit() && j - i <= 3 {
                j += 1;
            }
            return name[i + 1..j].parse().ok();
        }
        i += 1;
    }
    None
}

async fn lookup_hash_by_path(qbit: &crate::qbit::Qbit, save_path: &str) -> Option<String> {
    let list = qbit.list(Some(QBIT_CATEGORY)).await.ok()?;
    list.into_iter()
        .find(|t| t.save_path.starts_with(save_path) || save_path.starts_with(&t.save_path))
        .map(|t| t.hash)
}

fn pick_video_file(start: &Path) -> Option<PathBuf> {
    if start.is_file() {
        let ext = start
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_lowercase())
            .unwrap_or_default();
        if is_video_ext(&ext) {
            return Some(start.to_path_buf());
        }
    }

    let mut best: Option<(PathBuf, u64)> = None;
    let mut stack = vec![start.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                let name = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                if SKIP_DIRS.iter().any(|s| name == *s) {
                    continue;
                }
                stack.push(p);
                continue;
            }
            let ext = p
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_lowercase())
                .unwrap_or_default();
            if !is_video_ext(&ext) {
                continue;
            }
            let size = e.metadata().map(|m| m.len()).unwrap_or(0);
            if best.as_ref().map(|b| size > b.1).unwrap_or(true) {
                best = Some((p, size));
            }
        }
    }
    best.map(|(p, _)| p)
}

pub async fn ingest_local(
    state: &Arc<AppState>,
    media: &crate::models::Media,
    src: &Path,
    se: Option<(i32, i32)>,
) -> Result<String, String> {
    let type_dir = if media.media_type == "movie" {
        "movies"
    } else if media.is_anime {
        "anime"
    } else {
        "series"
    };
    let show_dir = format!("{}/{}/{}", state.media_root, type_dir, &media.id);
    let _ = std::fs::create_dir_all(&show_dir);

    let is_tv = media.media_type == "tv";

    let (owner_id, dest_dir, ep_se) = if is_tv {
        let (season, episode) = se.ok_or_else(|| "could not detect season/episode".to_string())?;
        let ep_id = {
            let db = state.db.lock().await;
            db.find_or_create_episode(&media.id, season, episode)
                .map(|ep| ep.id)
                .map_err(|e| format!("episode upsert: {e}"))?
        };
        {
            let db = state.db.lock().await;
            let _ = db.update_episode_status(&ep_id, "processing");
        }
        (
            ep_id,
            format!("{show_dir}/S{season:02}E{episode:02}"),
            Some((season, episode)),
        )
    } else {
        (media.id.clone(), show_dir.clone(), None)
    };

    let dest = format!("{dest_dir}/video.mp4");
    if let Err(e) = land_video(src, Path::new(&dest), &mut |_| {}) {
        return Err(format!("land: {e}"));
    }

    let src_probe = crate::ffmpeg::probe_media(src).ok();
    let probe = crate::ffmpeg::probe_media(Path::new(&dest)).ok();

    if is_tv {
        if let Some((a, b)) = crate::intro::detect_from_chapters(src).await {
            let db = state.db.lock().await;
            let _ = db.update_episode_intro(&owner_id, a, b);
        }
        if let Some(cs) = crate::intro::detect_credits_from_chapters(src).await {
            let db = state.db.lock().await;
            let _ = db.update_episode_credits(&owner_id, cs);
        }
    }

    let source_name = src
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| strip_ext(s).to_string());

    {
        let db = state.db.lock().await;
        if is_tv {
            let _ = db.update_episode_ready(&owner_id, &dest);
            if let Some(p) = &probe {
                let _ = db.update_episode_duration(&owner_id, p.duration_secs);
            }
            if let Some(sn) = &source_name {
                let _ = db.update_episode_source(&owner_id, sn);
            }
        } else {
            let _ = db.update_media_ready(&media.id, &dest);
            if let Some(p) = &probe {
                let _ = db.update_media_duration(&media.id, p.duration_secs);
            }
            if let Some(sn) = &source_name {
                let _ = db.update_media_source(&media.id, sn);
            }
        }
    }

    if is_tv {
        let db = state.db.lock().await;
        let _ = db.update_media_status(&media.id, "ready");
    }

    spawn_audio_pregen(dest, None);

    take_subtitles(
        state,
        Landed {
            owner_id: &owner_id,
            src,
            probe: src_probe.as_ref(),
            dest_dir: Path::new(&dest_dir),
            se: ep_se,
            tmdb_id: media.tmdb_id,
            download: None,
        },
    )
    .await;

    Ok(owner_id)
}

fn spawn_audio_pregen(dest: String, download: Option<String>) {
    tokio::spawn(async move {
        let _turn = AUDIO_TURNS.take(download.as_deref()).await;
        let path = std::path::Path::new(&dest);
        let count = crate::stream::audio_track_count(path).await;
        if count == 0 {
            return;
        }

        if !crate::stream::default_audio_browser_safe(path).await {
            match crate::stream::ensure_audio_remux(path, 0).await {
                Ok(p) => crate::pi!("[downloads] default audio remuxed -> {}", p.display()),
                Err(e) => crate::pe!("[downloads] default audio remux failed: {e}"),
            }
        }

        if count <= 1 {
            return;
        }
        let idxs: Vec<u32> = (1..count).collect();
        match crate::stream::extract_audio_tracks(path, &idxs).await {
            Ok(()) => crate::pi!("[downloads] {} alt audio tracks for {dest}", idxs.len()),
            Err(e) => crate::pe!("[downloads] alt audio for {dest} failed: {e}"),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{
        by_preference, fits_marker, flatten_vtt_cues, image_tracks_to_read, pref_score,
        split_dialog, TorrentOption,
    };

    fn release(title: &str, seeds: i32) -> TorrentOption {
        let meta = crate::jackett::parse_title_metadata(title);
        TorrentOption {
            provider: String::new(),
            provider_id: String::new(),
            title: title.into(),
            magnet: String::new(),
            quality: crate::jackett::extract_quality(title),
            size: 0,
            seeds,
            peers: 0,
            audio: meta.audio,
            video_codec: meta.video_codec,
            subtitle_info: None,
            release_group: None,
            tags: meta.tags,
            pref_score: 0.0,
            aggregator: String::new(),
        }
    }

    #[test]
    fn av1_is_offered_last() {
        let prefs = std::collections::HashMap::from([
            (("codec".to_string(), "av1".to_string()), 9.0),
            (("codec".to_string(), "x264".to_string()), 1.0),
        ]);
        let mut found = [
            release("Heweliusz S01 1080p NF WEB DL Multi AAC5 1 AV1 HdHub", 500),
            release("Heweliusz S01 1080p WEB", 1),
            release("Heweliusz S01E01 1080p WEB h264-EDITH", 3),
        ];
        for r in &mut found {
            r.pref_score = pref_score(r, &prefs);
        }
        found.sort_by(by_preference);
        let seeds: Vec<i32> = found.iter().map(|r| r.seeds).collect();
        assert_eq!(seeds, vec![3, 1, 500]);
        assert!(found[2].pref_score < 0.0);
    }

    fn track(index: u32, language: &str, codec: &str) -> crate::ffmpeg::SubtitleTrack {
        crate::ffmpeg::SubtitleTrack {
            index,
            language: language.into(),
            label: String::new(),
            codec: codec.into(),
            forced: false,
            hearing_impaired: false,
        }
    }

    #[test]
    fn ocr_only_for_languages_with_data_and_no_text_track() {
        // the Iron Man 2 case: English as text and image, image tracks in other languages
        let tracks = [
            track(12, "eng", "subrip"),
            track(14, "eng", "hdmv_pgs_subtitle"),
            track(16, "fre", "hdmv_pgs_subtitle"),
            track(18, "pol", "hdmv_pgs_subtitle"),
            track(22, "jpn", "hdmv_pgs_subtitle"),
        ];
        let installed =
            |lang: &str| ["eng", "pol"].contains(&crate::lang::ocr_code(lang).unwrap_or(""));
        let picked: Vec<u32> = image_tracks_to_read(&tracks, installed)
            .iter()
            .map(|t| t.index)
            .collect();
        assert_eq!(picked, vec![18]);
    }
    use crate::jackett::parse_title;

    fn cue(text: &str) -> String {
        let vtt = format!("WEBVTT\n\n00:00:01.000 --> 00:00:02.000\n{text}\n");
        let out = flatten_vtt_cues(&vtt);
        out.lines()
            .skip_while(|l| !l.contains("-->"))
            .skip(1)
            .take_while(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join("|")
    }

    #[test]
    fn ocr_dialog_lines_stay_apart() {
        assert_eq!(cue("- You're here.\n- Next."), "- You're here.|- Next.");
        assert_eq!(cue("- You're here. - Next."), "- You're here.|- Next.");
        assert_eq!(
            cue("I don't know\nwhat you mean."),
            "I don't know what you mean."
        );
        assert_eq!(cue("- Well - maybe not."), "- Well - maybe not.");
        assert_eq!(split_dialog("-Where? -Here."), vec!["-Where? -Here."]);
        assert_eq!(
            split_dialog("- ¿Dónde? - ¡Aquí!"),
            vec!["- ¿Dónde?", "- ¡Aquí!"]
        );
        assert_eq!(cue("- I - I don't know."), "- I - I don't know.");
        assert_eq!(cue("- My - My, look at you."), "- My - My, look at you.");
        assert_eq!(cue("- My-my. - Stop it."), "- My-my.|- Stop it.");
    }

    fn fits(t: &str, s: Option<i32>, e: Option<i32>, abs: i32) -> bool {
        fits_marker(&parse_title(t), s, e, abs)
    }

    #[test]
    fn episode_search_takes_fansub_numbering() {
        assert!(fits(
            "[SubsPlease] Mashle - 05 (1080p)",
            Some(1),
            Some(5),
            0
        ));
        assert!(fits("Mashle S01E05 1080p WEB H264", Some(1), Some(5), 0));
        assert!(fits("[Judas] Mashle (01-12) [Batch]", Some(1), Some(5), 0));
        assert!(!fits(
            "[SubsPlease] Mashle - 06 (1080p)",
            Some(1),
            Some(5),
            0
        ));
        assert!(!fits(
            "[SubsPlease] Mashle - 05 (1080p)",
            Some(2),
            Some(5),
            0
        ));
    }

    #[test]
    fn later_seasons_use_season_tag_or_absolute_number() {
        assert!(fits(
            "[SubsPlease] Mashle S2 - 05 (1080p)",
            Some(2),
            Some(5),
            12
        ));
        assert!(fits("[EMBER] Mashle 2nd Season - 05", Some(2), Some(5), 12));
        assert!(fits(
            "[Erai-raws] Mashle - 17 [1080p]",
            Some(2),
            Some(5),
            12
        ));
        assert!(fits(
            "[SubsPlease] Mashle (13-24) [Batch]",
            Some(2),
            Some(5),
            12
        ));
        assert!(!fits(
            "[Judas] Mashle (01-12) [Batch]",
            Some(2),
            Some(5),
            12
        ));
        assert!(!fits(
            "[Erai-raws] Mashle - 17 [1080p]",
            Some(2),
            Some(5),
            0
        ));
    }

    #[test]
    fn season_search_takes_batches() {
        assert!(fits(
            "[Judas] Mashle (01-12) [BD 1080p][Batch]",
            Some(1),
            None,
            0
        ));
        assert!(fits("[Judas] Mashle [Batch]", Some(1), None, 0));
        assert!(fits("Mashle S01 1080p BluRay x264", Some(1), None, 0));
        assert!(fits(
            "[SubsPlease] Mashle (13-24) [Batch]",
            Some(2),
            None,
            12
        ));
        assert!(!fits(
            "[SubsPlease] Mashle (13-24) [Batch]",
            Some(1),
            None,
            0
        ));
        assert!(!fits("[SubsPlease] Mashle - 05 (1080p)", Some(1), None, 0));
    }

    #[tokio::test]
    #[ignore]
    async fn live_anime_search() {
        let j = crate::jackett::Jackett::new(
            &std::env::var("JACKETT_URL").unwrap(),
            &std::env::var("JACKETT_API_KEY").unwrap(),
        );
        let idx: Vec<String> = std::env::var("JACKETT_INDEXERS")
            .unwrap()
            .split(',')
            .map(String::from)
            .collect();
        let cats = crate::jackett::ANIME_PLUS_TV_CATS;
        for (show, s, e, abs) in [
            ("Mashle: Magic and Muscles", 1, Some(5), 0),
            ("Mashle: Magic and Muscles", 1, None, 0),
            (
                "From Old Country Bumpkin to Master Swordsman",
                2,
                Some(6),
                12,
            ),
        ] {
            let marker = match e {
                Some(e) => format!("S{s:02}E{e:02}"),
                None => format!("S{s:02}"),
            };
            let old_q = format!("{show} {marker}");
            let old_hits = j.search(&old_q, &idx, cats, None).await;
            let old_kept = old_hits
                .iter()
                .filter(|t| {
                    let p = parse_title(&t.title);
                    let m = match e {
                        Some(e) => p.season == Some(s) && (p.episode == Some(e) || p.is_pack),
                        None => p.season == Some(s) && p.is_pack,
                    };
                    m && crate::jackett::show_matches(&p.show, show)
                })
                .count();

            let alts = crate::anilist::anime_titles(show).await;
            let mut names = vec![show.to_string()];
            names.extend(alts.iter().cloned());
            let mut hits = old_hits.clone();
            for n in &names {
                let qs: Vec<String> = match e {
                    Some(e) if s > 1 => vec![format!("{n} {e:02}"), format!("{n} {:02}", abs + e)],
                    Some(e) => vec![format!("{n} {e:02}")],
                    None => vec![n.clone(), format!("{n} batch")],
                };
                for q in qs {
                    hits.extend(j.search(&q, &idx, cats, None).await);
                }
            }
            let mut seen = std::collections::HashSet::new();
            let kept: Vec<_> = hits
                .into_iter()
                .filter(|t| seen.insert(t.magnet.clone()))
                .filter(|t| {
                    let p = parse_title(&t.title);
                    fits_marker(&p, Some(s), e, abs)
                        && names
                            .iter()
                            .any(|n| crate::jackett::show_matches(&p.show, n))
                })
                .collect();
            println!(
                "\n{old_q}: before {old_kept}, after {} (titles {alts:?})",
                kept.len()
            );
            for t in kept.iter().take(6) {
                println!("   S:{:<4} {}", t.seeds, t.title);
            }
        }
    }
}

fn is_bait(title: &str, book: bool) -> bool {
    let t = title.trim().to_lowercase();
    let exe = [
        ".exe", ".scr", ".msi", ".bat", ".cmd", ".lnk", ".com", ".vbs", ".apk",
    ];
    if exe.iter().any(|e| t.ends_with(e)) {
        return true;
    }
    !book && [".zip", ".rar", ".7z"].iter().any(|e| t.ends_with(e))
}

pub fn files_are_bait(names: &[String]) -> bool {
    names.iter().any(|n| is_bait(n, true)) && !names.iter().any(|n| is_video_basename(n))
}

#[test]
fn bait_titles_get_dropped() {
    assert!(is_bait(
        "Nocturne S01E05 Solitude [1080p] [WEB-DL] [ETHEL].exe",
        false
    ));
    assert!(is_bait(
        "Nocturne S01E05 1080p WEB H264-MeGusta.EXE ",
        false
    ));
    assert!(is_bait("Show S01E01 1080p.rar", false));
    assert!(!is_bait("Some Book epub.zip", true));
    assert!(!is_bait("Nocturne S01E05 1080p WEB H264-MeGusta", false));
    assert!(!is_bait("Show.S01E01.1080p.WEB.h264-EXE", false));
}

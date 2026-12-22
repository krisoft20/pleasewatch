use crate::edit_export::edits_markdown;
use crate::epub_edit::{self as ee, Chapter, Package, Seg};
use crate::models::{ApiError, BookRevision, RevisionChange};
use crate::{middleware::AuthUser, AppState};
use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::IntoResponse,
    routing::{delete, get, post},
    Extension, Json, Router,
};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path as FsPath, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// Saves by the same person in the same chapter within this window share a revision.
const GROUP_WINDOW_SECS: i64 = 600;

static LOCKS: OnceLock<Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>> = OnceLock::new();

pub fn routes(state: Arc<AppState>) -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/books/{ol_key}/edit", get(handle_outline))
        .route(
            "/api/books/{ol_key}/edit/chapter",
            get(handle_chapter).post(handle_save),
        )
        .route("/api/books/{ol_key}/revisions", get(handle_revisions))
        .route("/api/books/{ol_key}/revisions/{id}", get(handle_revision))
        .route(
            "/api/books/{ol_key}/revisions/{id}/restore",
            post(handle_restore),
        )
        .route(
            "/api/books/{ol_key}/revisions/{id}/epub",
            get(handle_snapshot),
        )
        .route("/api/books/{ol_key}/edits", get(handle_export))
        .route("/api/books/{ol_key}/edits/merged", post(handle_mark_merged))
        .route(
            "/api/books/{ol_key}/editors",
            get(handle_editors).post(handle_grant),
        )
        .route(
            "/api/books/{ol_key}/editors/{user_id}",
            delete(handle_revoke),
        )
        .layer(axum::middleware::from_fn_with_state(
            state,
            crate::middleware::require_auth,
        ))
}

pub fn book_lock(key: &str) -> Arc<tokio::sync::Mutex<()>> {
    let map = LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut map = map.lock().unwrap_or_else(|e| e.into_inner());
    map.entry(key.to_string()).or_default().clone()
}

pub async fn can_edit(state: &AppState, auth: &AuthUser, key: &str) -> bool {
    if auth.is_admin() {
        return true;
    }
    let db = state.db.lock().await;
    db.is_book_editor(key, &auth.id).unwrap_or(false)
}

/// 409 when the book has edits that were not merged into the master copy yet.
pub async fn unmerged_guard(
    state: &AppState,
    key: &str,
    force: bool,
) -> Option<axum::response::Response> {
    if force {
        return None;
    }
    let n = {
        let db = state.db.lock().await;
        db.count_unmerged_book_edits(key).unwrap_or(0)
    };
    (n > 0).then(|| {
        (
            StatusCode::CONFLICT,
            Json(serde_json::json!({
                "error": format!("{n} edit(s) not merged into the master copy yet"),
                "unmerged": n,
            })),
        )
            .into_response()
    })
}

fn err(status: StatusCode, msg: &str) -> axum::response::Response {
    (status, Json(ApiError { error: msg.into() })).into_response()
}

fn forbidden() -> axum::response::Response {
    err(StatusCode::FORBIDDEN, "no edit access to this book")
}

fn now() -> String {
    chrono::Utc::now()
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string()
}

fn normalize_key(k: &str) -> String {
    k.trim_start_matches('/')
        .trim_start_matches("works/")
        .to_string()
}

enum Fail {
    Bad(String),
    Conflict(String),
    Server(String),
}

impl Fail {
    fn into_response(self) -> axum::response::Response {
        match self {
            Fail::Bad(m) => err(StatusCode::UNPROCESSABLE_ENTITY, &m),
            Fail::Conflict(m) => err(StatusCode::CONFLICT, &m),
            Fail::Server(m) => {
                crate::pe!("[book-edit] {m}");
                err(StatusCode::INTERNAL_SERVER_ERROR, "edit failed")
            }
        }
    }
}

struct BookFile {
    title: String,
    abs: PathBuf,
}

async fn book_file(state: &AppState, key: &str) -> Result<BookFile, axum::response::Response> {
    let book = {
        let db = state.db.lock().await;
        db.find_book_by_key(key).ok().flatten()
    };
    let Some(book) = book else {
        return Err(err(StatusCode::NOT_FOUND, "not in library"));
    };
    match (book.file_path.as_deref(), book.ext.as_deref()) {
        (Some(rel), Some(ext)) if ext.eq_ignore_ascii_case("epub") && book.status == "ready" => {
            Ok(BookFile {
                title: book.title,
                abs: FsPath::new(&state.media_root).join(rel),
            })
        }
        (None, _) => Err(err(StatusCode::NOT_FOUND, "no file yet")),
        _ => Err(err(
            StatusCode::UNPROCESSABLE_ENTITY,
            "only epub files can be edited",
        )),
    }
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, Fail> + Send + 'static,
) -> Result<T, Fail> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| Fail::Server(format!("worker: {e}")))?
}

fn readonly_reason(pkg: &Package, href: &str) -> Option<&'static str> {
    if pkg.signed {
        Some("this book is signed, editing would break the signature")
    } else if pkg.encrypted.contains(href) {
        Some("this chapter is encrypted")
    } else {
        None
    }
}

struct Loaded {
    pkg: Package,
    xhtml: String,
    chapter: Chapter,
    title: String,
}

fn load_chapter(bytes: &[u8], href: &str) -> Result<Loaded, Fail> {
    let pkg = ee::package(bytes).map_err(Fail::Bad)?;
    let Some(item) = pkg.spine.iter().find(|s| s.href == href) else {
        return Err(Fail::Bad("chapter not in the book".into()));
    };
    let title = item.title.clone();
    if let Some(r) = readonly_reason(&pkg, href) {
        return Err(Fail::Bad(r.into()));
    }
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|e| Fail::Bad(format!("zip: {e}")))?;
    let raw = {
        use std::io::Read;
        let mut f = zip
            .by_name(href)
            .map_err(|_| Fail::Bad("chapter file missing".into()))?;
        let mut v = Vec::new();
        f.read_to_end(&mut v)
            .map_err(|e| Fail::Bad(format!("read: {e}")))?;
        v
    };
    let xhtml = String::from_utf8(raw).map_err(|_| Fail::Bad("chapter is not utf-8".into()))?;
    if !ee::xml_encoding_ok(&xhtml) {
        return Err(Fail::Bad("chapter is not utf-8".into()));
    }
    let styles = ee::chapter_styles(&mut zip, href, &xhtml);
    let chapter = ee::parse_chapter(&xhtml, &styles).map_err(Fail::Bad)?;
    let title = if title.is_empty() {
        ee::first_heading(&chapter).unwrap_or_else(|| file_stem(href))
    } else {
        title
    };
    Ok(Loaded {
        pkg,
        xhtml,
        chapter,
        title,
    })
}

fn file_stem(href: &str) -> String {
    let name = href.rsplit('/').next().unwrap_or(href);
    name.rsplit_once('.').map_or(name, |(a, _)| a).to_string()
}

fn chapter_hash(xhtml: &str) -> String {
    ee::sha256_hex(xhtml.as_bytes())
}

pub fn file_version(meta: &std::fs::Metadata) -> String {
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{:x}-{:x}", meta.len(), mtime)
}

// ---------------------------------------------------------------- reading

async fn handle_outline(
    Extension(auth): Extension<AuthUser>,
    State(state): State<Arc<AppState>>,
    Path(ol_key): Path<String>,
) -> impl IntoResponse {
    let key = normalize_key(&ol_key);
    if !can_edit(&state, &auth, &key).await {
        return forbidden();
    }
    let bf = match book_file(&state, &key).await {
        Ok(b) => b,
        Err(r) => return r,
    };
    let abs = bf.abs.clone();
    let res = blocking(move || {
        let bytes = std::fs::read(&abs).map_err(|e| Fail::Server(format!("read: {e}")))?;
        let version = std::fs::metadata(&abs)
            .map(|m| file_version(&m))
            .unwrap_or_default();
        let pkg = ee::package(&bytes).map_err(Fail::Bad)?;
        let mut chapters = Vec::new();
        for item in &pkg.spine {
            let row = match load_chapter(&bytes, &item.href) {
                Ok(l) => {
                    let words: usize = l.chapter.blocks.iter().map(|b| ee::words(&b.segs)).sum();
                    serde_json::json!({
                        "href": item.href,
                        "title": l.title,
                        "words": words,
                        "paragraphs": l.chapter.blocks.len(),
                        "editable": !l.chapter.blocks.is_empty(),
                    })
                }
                Err(Fail::Bad(reason)) | Err(Fail::Conflict(reason)) => serde_json::json!({
                    "href": item.href,
                    "title": if item.title.is_empty() { file_stem(&item.href) } else { item.title.clone() },
                    "words": 0,
                    "paragraphs": 0,
                    "editable": false,
                    "reason": reason,
                }),
                Err(e) => return Err(e),
            };
            chapters.push(row);
        }
        Ok((chapters, version))
    })
    .await;
    let (chapters, version) = match res {
        Ok(v) => v,
        Err(f) => return f.into_response(),
    };
    let unmerged = if auth.is_admin() {
        let db = state.db.lock().await;
        db.count_unmerged_book_edits(&key).ok()
    } else {
        None
    };
    Json(serde_json::json!({
        "ol_key": key,
        "title": bf.title,
        "file_version": version,
        "is_admin": auth.is_admin(),
        "unmerged": unmerged,
        "chapters": chapters,
    }))
    .into_response()
}

#[derive(Deserialize)]
struct ChapterQuery {
    href: String,
}

async fn handle_chapter(
    Extension(auth): Extension<AuthUser>,
    State(state): State<Arc<AppState>>,
    Path(ol_key): Path<String>,
    Query(q): Query<ChapterQuery>,
) -> impl IntoResponse {
    let key = normalize_key(&ol_key);
    if !can_edit(&state, &auth, &key).await {
        return forbidden();
    }
    let bf = match book_file(&state, &key).await {
        Ok(b) => b,
        Err(r) => return r,
    };
    let abs = bf.abs;
    let href = q.href;
    let res = blocking(move || {
        let bytes = std::fs::read(&abs).map_err(|e| Fail::Server(format!("read: {e}")))?;
        let l = load_chapter(&bytes, &href)?;
        let words: usize = l.chapter.blocks.iter().map(|b| ee::words(&b.segs)).sum();
        Ok(serde_json::json!({
            "href": href,
            "title": l.title,
            "hash": chapter_hash(&l.xhtml),
            "words": words,
            "blocks": l.chapter.blocks,
        }))
    })
    .await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(f) => f.into_response(),
    }
}

// ---------------------------------------------------------------- saving

#[derive(Deserialize)]
struct SaveBody {
    href: String,
    base: String,
    #[serde(default)]
    paras: Vec<ParaEdit>,
    /// The whole paragraph list, sent when paragraphs were split, merged,
    /// added or removed, or a scene break was.
    #[serde(default)]
    doc: Option<Vec<ee::DocItem>>,
}

#[derive(Deserialize)]
struct ParaEdit {
    i: usize,
    segs: Vec<Seg>,
}

struct Prepared {
    tmp: PathBuf,
    before_sha: String,
    after_sha: String,
    hash: String,
    words: usize,
    title: String,
    changes: Vec<RevisionChange>,
    structural: bool,
    blocks: Vec<ee::Block>,
}

fn to_change(href: &str, title: &str, c: &ee::Change) -> RevisionChange {
    RevisionChange {
        chapter_href: href.to_string(),
        chapter_title: Some(title.to_string()),
        para_index: c.index as i64,
        block: Some(c.tag.clone()),
        old_text: ee::markdown(&c.old_segs),
        new_text: ee::markdown(&c.new_segs),
        old_plain: ee::plain(&c.old_segs),
        new_plain: ee::plain(&c.new_segs),
        old_xml: c.old_xml.clone(),
        new_xml: c.new_xml.clone(),
    }
}

fn temp_path(abs: &FsPath) -> PathBuf {
    let name = abs
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("book.epub");
    abs.with_file_name(format!(".{name}.{}.tmp", uuid::Uuid::new_v4()))
}

fn write_synced(path: &FsPath, bytes: &[u8]) -> Result<(), Fail> {
    use std::io::Write;
    let mut f = std::fs::File::create(path).map_err(|e| Fail::Server(format!("create: {e}")))?;
    f.write_all(bytes)
        .and_then(|_| f.sync_all())
        .map_err(|e| Fail::Server(format!("write: {e}")))
}

/// What the open revision started from, so a paragraph typed back to its old
/// text gets its exact old bytes back.
struct Prior {
    after_sha: String,
    old: HashMap<usize, (String, String, String)>,
}

fn prepare_save(
    abs: &FsPath,
    body: &SaveBody,
    prior: Option<&Prior>,
) -> Result<Option<Prepared>, Fail> {
    let bytes = std::fs::read(abs).map_err(|e| Fail::Server(format!("read: {e}")))?;
    let l = load_chapter(&bytes, &body.href)?;
    if chapter_hash(&l.xhtml) != body.base {
        return Err(Fail::Conflict(
            "this chapter changed since you opened it, reload to continue".into(),
        ));
    }
    let before_sha = ee::sha256_hex(&bytes);
    let prior = prior.filter(|p| p.after_sha == before_sha);

    let (new_x, changes, structural) = match &body.doc {
        Some(doc) => {
            let (new_x, sc) = ee::restructure(&l.xhtml, &l.chapter, doc).map_err(Fail::Bad)?;
            if sc.is_empty() {
                return Ok(None);
            }
            let rc: Vec<RevisionChange> = sc
                .into_iter()
                .map(|c| RevisionChange {
                    chapter_href: body.href.clone(),
                    chapter_title: Some(l.title.clone()),
                    para_index: c.index as i64,
                    block: Some(c.tag),
                    old_text: c.old_md,
                    new_text: c.new_md,
                    old_plain: c.old_plain,
                    new_plain: c.new_plain,
                    old_xml: c.old_xml,
                    new_xml: c.new_xml,
                })
                .collect();
            (new_x, rc, true)
        }
        None => {
            let mut changes = Vec::new();
            let mut seen = std::collections::HashSet::new();
            for p in &body.paras {
                if !seen.insert(p.i) {
                    return Err(Fail::Bad(format!("paragraph {} sent twice", p.i)));
                }
                let blk = l
                    .chapter
                    .blocks
                    .get(p.i)
                    .ok_or_else(|| Fail::Bad(format!("no paragraph {}", p.i)))?;
                if let Some(mut c) =
                    ee::rewrite_block(&l.xhtml, &l.chapter, blk, &p.segs).map_err(Fail::Bad)?
                {
                    if let Some((xml, md, plain)) = prior.and_then(|p| p.old.get(&c.index)) {
                        if *md == ee::markdown(&c.new_segs) && *plain == ee::plain(&c.new_segs) {
                            c.new_xml = xml.clone();
                        }
                    }
                    if c.new_xml != c.old_xml {
                        changes.push(c);
                    }
                }
            }
            if changes.is_empty() {
                return Ok(None);
            }
            let inners: Vec<(usize, String)> = changes
                .iter()
                .map(|c| (c.index, c.new_xml.clone()))
                .collect();
            let new_x = ee::apply_inners(&l.xhtml, &l.chapter, &inners).map_err(Fail::Bad)?;
            let rc = changes
                .iter()
                .map(|c| to_change(&body.href, &l.title, c))
                .collect();
            (new_x, rc, false)
        }
    };
    ee::check_xml(&new_x).map_err(|e| Fail::Bad(format!("edit would break the chapter: {e}")))?;

    let styles = {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&bytes[..]))
            .map_err(|e| Fail::Server(format!("zip: {e}")))?;
        ee::chapter_styles(&mut zip, &body.href, &new_x)
    };
    let reparsed = ee::parse_chapter(&new_x, &styles).map_err(Fail::Bad)?;
    match &body.doc {
        Some(doc) => {
            if reparsed.blocks.len() != doc.len() {
                return Err(Fail::Bad(
                    "the new paragraph layout did not come out as sent".into(),
                ));
            }
            for (p, (b, it)) in reparsed.blocks.iter().zip(doc).enumerate() {
                if ee::block_plain(b) != ee::expected_plain(&it.segs, b.fx.pre) {
                    return Err(Fail::Bad(format!("paragraph {} did not round trip", p + 1)));
                }
                if it.sep.is_some_and(|s| s != b.sep) {
                    return Err(Fail::Bad(format!(
                        "the scene break before paragraph {} did not come out as sent",
                        p + 1
                    )));
                }
            }
        }
        None => {
            if reparsed.blocks.len() != l.chapter.blocks.len() {
                return Err(Fail::Bad("edit changed the paragraph layout".into()));
            }
            for c in &changes {
                let b = &reparsed.blocks[c.para_index as usize];
                if new_x[b.inner.0..b.inner.1] != c.new_xml {
                    return Err(Fail::Bad(format!(
                        "paragraph {} did not round trip",
                        c.para_index
                    )));
                }
            }
        }
    }

    let entries = zip::ZipArchive::new(std::io::Cursor::new(&bytes[..]))
        .map_err(|e| Fail::Server(format!("zip: {e}")))?
        .len();
    let mut repl = HashMap::new();
    repl.insert(body.href.clone(), new_x.clone().into_bytes());
    let out = ee::splice_zip(&bytes, &repl).map_err(Fail::Bad)?;
    ee::validate(&out, &repl, entries)
        .map_err(|e| Fail::Server(format!("rebuilt epub invalid: {e}")))?;
    let _ = l.pkg;

    let tmp = temp_path(abs);
    write_synced(&tmp, &out)?;

    let words = reparsed.blocks.iter().map(|b| ee::words(&b.segs)).sum();
    Ok(Some(Prepared {
        tmp,
        before_sha,
        after_sha: ee::sha256_hex(&out),
        hash: chapter_hash(&new_x),
        words,
        title: l.title,
        changes,
        structural,
        blocks: if structural {
            reparsed.blocks
        } else {
            Vec::new()
        },
    }))
}

fn snapshot_dir(state: &AppState, key: &str) -> PathBuf {
    FsPath::new(&state.media_root)
        .join("book-revisions")
        .join(key)
}

fn secs_since(ts: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(ts)
        .map(|t| (chrono::Utc::now() - t.with_timezone(&chrono::Utc)).num_seconds())
        .unwrap_or(i64::MAX)
}

async fn refresh_counts(state: &AppState, key: &str, abs: PathBuf) {
    let counts = tokio::task::spawn_blocking(move || crate::books::epub_counts(&abs))
        .await
        .ok()
        .flatten();
    if let Some((chapters, _)) = counts {
        let db = state.db.lock().await;
        let _ = db.set_book_counts(key, chapters, None);
    }
}

async fn handle_save(
    Extension(auth): Extension<AuthUser>,
    State(state): State<Arc<AppState>>,
    Path(ol_key): Path<String>,
    Json(body): Json<SaveBody>,
) -> impl IntoResponse {
    let key = normalize_key(&ol_key);
    if !can_edit(&state, &auth, &key).await {
        return forbidden();
    }
    let bf = match book_file(&state, &key).await {
        Ok(b) => b,
        Err(r) => return r,
    };
    let lock = book_lock(&key);
    let _guard = lock.lock().await;

    let (open, prior) = {
        let db = state.db.lock().await;
        let open = db.latest_book_revision(&key).ok().flatten().filter(|r| {
            r.kind == "edit"
                && r.user_id.as_deref() == Some(auth.id.as_str())
                && r.chapter_href.as_deref() == Some(body.href.as_str())
                && r.merged_at.is_none()
                && secs_since(&r.updated_at) < GROUP_WINDOW_SECS
        });
        let prior = open.as_ref().map(|r| Prior {
            after_sha: r.after_sha.clone(),
            old: db
                .book_revision_changes(r.id)
                .unwrap_or_default()
                .into_iter()
                .filter(|c| c.chapter_href == body.href)
                .map(|c| (c.para_index as usize, (c.old_xml, c.old_text, c.old_plain)))
                .collect(),
        });
        (open, prior)
    };

    let abs = bf.abs.clone();
    let body = Arc::new(body);
    let b2 = body.clone();
    let prep = match blocking(move || prepare_save(&abs, &b2, prior.as_ref())).await {
        Ok(Some(p)) => p,
        Ok(None) => {
            return Json(serde_json::json!({
                "hash": body.base,
                "revision": null,
                "changed": 0,
                "saved_at": now(),
            }))
            .into_response()
        }
        Err(f) => return f.into_response(),
    };

    let ts = now();
    // a paragraph split or merge renumbers the chapter, so it never shares a revision
    let open = open.filter(|r| r.after_sha == prep.before_sha && !prep.structural);

    let result = match open {
        Some(rev) => extend_revision(&state, &bf.abs, rev, &prep, &ts).await,
        None => new_revision(&state, &key, &auth, &bf.abs, &prep, &body.href, &ts).await,
    };
    let _ = std::fs::remove_file(&prep.tmp);
    let (revision, hash) = match result {
        Ok(v) => v,
        Err(f) => return f.into_response(),
    };
    refresh_counts(&state, &key, bf.abs.clone()).await;
    crate::pi!(
        "[book-edit] {} saved {} paragraph(s) in '{}' / {}",
        auth.username,
        prep.changes.len(),
        bf.title,
        prep.title
    );
    Json(serde_json::json!({
        "hash": hash,
        "revision": revision,
        "changed": prep.changes.len(),
        "words": prep.words,
        "saved_at": ts,
        "blocks": if prep.structural { Some(&prep.blocks) } else { None },
    }))
    .into_response()
}

async fn new_revision(
    state: &AppState,
    key: &str,
    auth: &AuthUser,
    abs: &FsPath,
    prep: &Prepared,
    href: &str,
    ts: &str,
) -> Result<(Option<i64>, String), Fail> {
    let dir = snapshot_dir(state, key);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| Fail::Server(format!("snapshot dir: {e}")))?;
    let snap = dir.join(format!("{}.epub", uuid::Uuid::new_v4()));
    tokio::fs::copy(abs, &snap)
        .await
        .map_err(|e| Fail::Server(format!("snapshot: {e}")))?;
    let snap_rel = snap
        .strip_prefix(&state.media_root)
        .unwrap_or(&snap)
        .to_string_lossy()
        .replace('\\', "/");

    let id = {
        let db = state.db.lock().await;
        db.insert_book_revision(
            key,
            &auth.id,
            if prep.structural {
                "restructure"
            } else {
                "edit"
            },
            Some((href, &prep.title)),
            &snap_rel,
            &prep.before_sha,
            &prep.after_sha,
            None,
            ts,
            &prep.changes,
        )
        .map_err(|e| Fail::Server(format!("revision insert: {e}")))?
    };
    if let Err(e) = tokio::fs::rename(&prep.tmp, abs).await {
        let db = state.db.lock().await;
        let _ = db.delete_book_revision(id);
        let _ = std::fs::remove_file(&snap);
        return Err(Fail::Server(format!("replace: {e}")));
    }
    Ok((Some(id), prep.hash.clone()))
}

async fn extend_revision(
    state: &AppState,
    abs: &FsPath,
    rev: BookRevision,
    prep: &Prepared,
    ts: &str,
) -> Result<(Option<i64>, String), Fail> {
    tokio::fs::rename(&prep.tmp, abs)
        .await
        .map_err(|e| Fail::Server(format!("replace: {e}")))?;
    let left = {
        let db = state.db.lock().await;
        db.extend_book_revision(rev.id, &prep.after_sha, ts, &prep.changes)
    };
    let left = match left {
        Ok(n) => n,
        Err(e) => {
            return Err(Fail::Server(format!(
                "revision {} update failed after the file was replaced: {e}",
                rev.id
            )))
        }
    };
    if left > 0 {
        return Ok((Some(rev.id), prep.hash.clone()));
    }

    // Every paragraph is back to how it was: put the original file back so the
    // book is byte-identical again, and drop the empty revision.
    let Some(snap_rel) = rev.snapshot_path.clone() else {
        return Ok((Some(rev.id), prep.hash.clone()));
    };
    let snap = FsPath::new(&state.media_root).join(&snap_rel);
    let tmp = temp_path(abs);
    tokio::fs::copy(&snap, &tmp)
        .await
        .map_err(|e| Fail::Server(format!("restore copy: {e}")))?;
    tokio::fs::rename(&tmp, abs)
        .await
        .map_err(|e| Fail::Server(format!("restore: {e}")))?;
    {
        let db = state.db.lock().await;
        let _ = db.delete_book_revision(rev.id);
    }
    let _ = tokio::fs::remove_file(&snap).await;
    let href = rev.chapter_href.clone().unwrap_or_default();
    let abs = abs.to_path_buf();
    let hash = blocking(move || {
        let bytes = std::fs::read(&abs).map_err(|e| Fail::Server(format!("read: {e}")))?;
        Ok(chapter_hash(&load_chapter(&bytes, &href)?.xhtml))
    })
    .await?;
    Ok((None, hash))
}

// ---------------------------------------------------------------- history

fn chain_flags(revs: &[BookRevision], current_sha: &str) -> Vec<(bool, bool)> {
    // (state after this revision reachable, state before it reachable), newest first
    let mut out = Vec::with_capacity(revs.len());
    let mut ok = revs.first().is_some_and(|r| r.after_sha == current_sha);
    for (k, r) in revs.iter().enumerate() {
        if k > 0 {
            ok = ok && revs[k - 1].before_sha == r.after_sha;
        }
        out.push((ok, ok && r.snapshot_path.is_some()));
    }
    out
}

async fn current_sha(abs: &FsPath) -> Option<String> {
    let bytes = tokio::fs::read(abs).await.ok()?;
    Some(ee::sha256_hex(&bytes))
}

async fn handle_revisions(
    Extension(auth): Extension<AuthUser>,
    State(state): State<Arc<AppState>>,
    Path(ol_key): Path<String>,
) -> impl IntoResponse {
    let key = normalize_key(&ol_key);
    if !can_edit(&state, &auth, &key).await {
        return forbidden();
    }
    let revs = {
        let db = state.db.lock().await;
        db.list_book_revisions(&key).unwrap_or_default()
    };
    let sha = match book_file(&state, &key).await {
        Ok(bf) => current_sha(&bf.abs).await.unwrap_or_default(),
        Err(_) => String::new(),
    };
    let flags = chain_flags(&revs, &sha);
    let rows: Vec<_> = revs
        .iter()
        .zip(flags)
        .enumerate()
        .map(|(k, (r, (after, before)))| {
            serde_json::json!({
                "revision": r,
                "current": k == 0 && after,
                "restorable": after && k > 0,
                "restorable_before": before,
            })
        })
        .collect();
    Json(rows).into_response()
}

async fn handle_revision(
    Extension(auth): Extension<AuthUser>,
    State(state): State<Arc<AppState>>,
    Path((ol_key, id)): Path<(String, i64)>,
) -> impl IntoResponse {
    let key = normalize_key(&ol_key);
    if !can_edit(&state, &auth, &key).await {
        return forbidden();
    }
    let db = state.db.lock().await;
    let Some(rev) = db.find_book_revision(&key, id).ok().flatten() else {
        return err(StatusCode::NOT_FOUND, "no such revision");
    };
    let changes = db.book_revision_changes(id).unwrap_or_default();
    Json(serde_json::json!({ "revision": rev, "changes": changes })).into_response()
}

#[derive(Deserialize, Default)]
struct RestoreBody {
    #[serde(default)]
    before: bool,
}

async fn handle_restore(
    Extension(auth): Extension<AuthUser>,
    State(state): State<Arc<AppState>>,
    Path((ol_key, id)): Path<(String, i64)>,
    body: Option<Json<RestoreBody>>,
) -> impl IntoResponse {
    let key = normalize_key(&ol_key);
    if !can_edit(&state, &auth, &key).await {
        return forbidden();
    }
    let before = body.map(|b| b.0.before).unwrap_or(false);
    let bf = match book_file(&state, &key).await {
        Ok(b) => b,
        Err(r) => return r,
    };
    let lock = book_lock(&key);
    let _guard = lock.lock().await;
    match restore(&state, &key, &auth, &bf.abs, id, before).await {
        Ok(rid) => {
            refresh_counts(&state, &key, bf.abs.clone()).await;
            crate::pi!(
                "[book-edit] {} restored '{}' to revision {id}",
                auth.username,
                bf.title
            );
            Json(serde_json::json!({ "revision": rid })).into_response()
        }
        Err(f) => f.into_response(),
    }
}

async fn restore(
    state: &AppState,
    key: &str,
    auth: &AuthUser,
    abs: &FsPath,
    id: i64,
    before: bool,
) -> Result<i64, Fail> {
    let revs = {
        let db = state.db.lock().await;
        db.list_book_revisions(key)
            .map_err(|e| Fail::Server(e.to_string()))?
    };
    let Some(pos) = revs.iter().position(|r| r.id == id) else {
        return Err(Fail::Bad("no such revision".into()));
    };
    let undo = &revs[..if before { pos + 1 } else { pos }];
    if undo.is_empty() {
        return Err(Fail::Bad("the book is already at this version".into()));
    }
    let sha = current_sha(abs)
        .await
        .ok_or_else(|| Fail::Server("book file unreadable".into()))?;
    let flags = chain_flags(&revs, &sha);
    let reachable = if before { flags[pos].1 } else { flags[pos].0 };
    if !reachable {
        return Err(Fail::Conflict(
            "the book file was replaced after this version, it can't be restored here".into(),
        ));
    }
    let oldest = undo.last().expect("non-empty");
    let snap_rel = oldest
        .snapshot_path
        .clone()
        .ok_or_else(|| Fail::Conflict("snapshot missing".into()))?;
    let snap = FsPath::new(&state.media_root).join(&snap_rel);
    let target = tokio::fs::read(&snap)
        .await
        .map_err(|e| Fail::Conflict(format!("snapshot missing: {e}")))?;
    if ee::sha256_hex(&target) != oldest.before_sha {
        return Err(Fail::Conflict(
            "snapshot does not match its revision".into(),
        ));
    }
    ee::package(&target).map_err(|e| Fail::Server(format!("snapshot unreadable: {e}")))?;

    // net change per paragraph: what it is now -> what it was then
    let mut net: Vec<((String, usize, i64), RevisionChange)> = Vec::new();
    {
        let db = state.db.lock().await;
        let mut rows = Vec::new();
        for r in undo.iter().rev() {
            for c in db.book_revision_changes(r.id).unwrap_or_default() {
                rows.push((r.id, r.kind.clone(), c));
            }
        }
        let ep = crate::edit_export::epochs(
            rows.iter()
                .map(|(id, kind, c)| (*id, kind.as_str(), c.chapter_href.as_str())),
        );
        for ((_, _, c), epoch) in rows.into_iter().zip(ep) {
            {
                let k = (c.chapter_href.clone(), epoch, c.para_index);
                match net.iter_mut().find(|(nk, _)| *nk == k) {
                    Some((_, n)) => {
                        n.new_text = c.new_text;
                        n.new_plain = c.new_plain;
                        n.new_xml = c.new_xml;
                    }
                    None => net.push((k, c)),
                }
            }
        }
    }
    let changes: Vec<RevisionChange> = net
        .into_iter()
        .map(|(_, c)| RevisionChange {
            old_text: c.new_text,
            new_text: c.old_text,
            old_plain: c.new_plain,
            new_plain: c.old_plain,
            old_xml: c.new_xml,
            new_xml: c.old_xml,
            ..c
        })
        .filter(|c| c.old_xml != c.new_xml)
        .collect();
    let chapter = {
        let first = changes.first();
        first
            .filter(|f| changes.iter().all(|c| c.chapter_href == f.chapter_href))
            .map(|f| {
                (
                    f.chapter_href.clone(),
                    f.chapter_title.clone().unwrap_or_default(),
                )
            })
    };

    let dir = snapshot_dir(state, key);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| Fail::Server(format!("snapshot dir: {e}")))?;
    let new_snap = dir.join(format!("{}.epub", uuid::Uuid::new_v4()));
    tokio::fs::copy(abs, &new_snap)
        .await
        .map_err(|e| Fail::Server(format!("snapshot: {e}")))?;
    let new_snap_rel = new_snap
        .strip_prefix(&state.media_root)
        .unwrap_or(&new_snap)
        .to_string_lossy()
        .replace('\\', "/");

    let tmp = temp_path(abs);
    let t2 = tmp.clone();
    let tb = target.clone();
    blocking(move || write_synced(&t2, &tb)).await?;

    let ts = now();
    let kind = if before { "restore_before" } else { "restore" };
    let rid = {
        let db = state.db.lock().await;
        db.insert_book_revision(
            key,
            &auth.id,
            kind,
            chapter.as_ref().map(|(h, t)| (h.as_str(), t.as_str())),
            &new_snap_rel,
            &sha,
            &oldest.before_sha,
            Some(id),
            &ts,
            &changes,
        )
        .map_err(|e| Fail::Server(format!("revision insert: {e}")))?
    };
    if let Err(e) = tokio::fs::rename(&tmp, abs).await {
        let db = state.db.lock().await;
        let _ = db.delete_book_revision(rid);
        let _ = std::fs::remove_file(&new_snap);
        let _ = std::fs::remove_file(&tmp);
        return Err(Fail::Server(format!("replace: {e}")));
    }
    Ok(rid)
}

async fn handle_snapshot(
    Extension(auth): Extension<AuthUser>,
    State(state): State<Arc<AppState>>,
    Path((ol_key, id)): Path<(String, i64)>,
) -> impl IntoResponse {
    let key = normalize_key(&ol_key);
    if !auth.is_admin() {
        return err(StatusCode::FORBIDDEN, "admin only");
    }
    let rev = {
        let db = state.db.lock().await;
        db.find_book_revision(&key, id).ok().flatten()
    };
    let Some(rel) = rev.and_then(|r| r.snapshot_path) else {
        return err(StatusCode::NOT_FOUND, "no snapshot");
    };
    match tokio::fs::read(FsPath::new(&state.media_root).join(rel)).await {
        Ok(bytes) => (
            [
                (header::CONTENT_TYPE, "application/epub+zip".to_string()),
                (
                    header::CONTENT_DISPOSITION,
                    format!("attachment; filename=\"{key}-before-{id}.epub\""),
                ),
            ],
            Body::from(bytes),
        )
            .into_response(),
        Err(_) => err(StatusCode::NOT_FOUND, "snapshot file missing"),
    }
}

// ---------------------------------------------------------------- export

#[derive(Deserialize)]
struct ExportQuery {
    since: Option<String>,
    unmerged: Option<String>,
    format: Option<String>,
    dl: Option<String>,
}

pub fn parse_since(s: &str) -> Option<String> {
    let s = s.trim();
    let utc = if let Ok(t) = chrono::DateTime::parse_from_rfc3339(s) {
        t.with_timezone(&chrono::Utc)
    } else if let Ok(t) = chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S") {
        t.and_utc()
    } else if let Ok(t) = chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S") {
        t.and_utc()
    } else if let Ok(d) = chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        d.and_hms_opt(0, 0, 0)?.and_utc()
    } else if let Ok(n) = s.parse::<i64>() {
        chrono::DateTime::from_timestamp(n, 0)?
    } else {
        return None;
    };
    Some(utc.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string())
}

async fn handle_export(
    Extension(auth): Extension<AuthUser>,
    State(state): State<Arc<AppState>>,
    Path(ol_key): Path<String>,
    Query(q): Query<ExportQuery>,
) -> impl IntoResponse {
    if !auth.is_admin() {
        return err(StatusCode::FORBIDDEN, "admin only");
    }
    let key = normalize_key(&ol_key);
    let since = match q.since.as_deref().filter(|s| !s.is_empty()) {
        Some(s) => match parse_since(s) {
            Some(v) => Some(v),
            None => {
                return err(
                    StatusCode::BAD_REQUEST,
                    "since must be an ISO 8601 time or unix seconds",
                )
            }
        },
        None => None,
    };
    let unmerged = matches!(q.unmerged.as_deref(), Some("1") | Some("true"));
    let db = state.db.lock().await;
    let Some(book) = db.find_book_by_key(&key).ok().flatten() else {
        return err(StatusCode::NOT_FOUND, "not in library");
    };
    let rows = match db.list_book_edits(&key, since.as_deref(), unmerged) {
        Ok(r) => r,
        Err(e) => {
            crate::pe!("[book-edit] export failed: {e}");
            return err(StatusCode::INTERNAL_SERVER_ERROR, "db error");
        }
    };
    let until = rows.iter().map(|(r, _)| r.updated_at.clone()).max();
    if q.format.as_deref() == Some("md") {
        let md = edits_markdown(
            &book.title,
            &key,
            since.as_deref(),
            until.as_deref(),
            unmerged,
            &now(),
            &rows,
        );
        let mut headers = axum::http::HeaderMap::new();
        headers.insert(
            header::CONTENT_TYPE,
            "text/markdown; charset=utf-8".parse().unwrap(),
        );
        if matches!(q.dl.as_deref(), Some("1") | Some("true")) {
            if let Ok(v) = format!("attachment; filename=\"{key}-edits.md\"").parse() {
                headers.insert(header::CONTENT_DISPOSITION, v);
            }
        }
        return (headers, md).into_response();
    }
    let edits: Vec<_> = rows
        .into_iter()
        .map(|(r, c)| {
            serde_json::json!({
                "revision": r.id,
                "kind": r.kind,
                "chapter_href": c.chapter_href,
                "chapter_title": c.chapter_title,
                "paragraph_index": c.para_index,
                "block": c.block,
                "old_text": c.old_text,
                "new_text": c.new_text,
                "old_plain": c.old_plain,
                "new_plain": c.new_plain,
                "old_xhtml": c.old_xml,
                "new_xhtml": c.new_xml,
                "author": r.username,
                "author_id": r.user_id,
                "created_at": r.created_at,
                "updated_at": r.updated_at,
                "merged_at": r.merged_at,
            })
        })
        .collect();
    Json(serde_json::json!({
        "ol_key": key,
        "title": book.title,
        "since": since,
        "until": until,
        "generated_at": now(),
        "edits": edits,
    }))
    .into_response()
}

#[derive(Deserialize)]
struct MergedBody {
    #[serde(default)]
    ids: Vec<i64>,
    until: Option<String>,
}

async fn handle_mark_merged(
    Extension(auth): Extension<AuthUser>,
    State(state): State<Arc<AppState>>,
    Path(ol_key): Path<String>,
    Json(body): Json<MergedBody>,
) -> impl IntoResponse {
    if !auth.is_admin() {
        return err(StatusCode::FORBIDDEN, "admin only");
    }
    let key = normalize_key(&ol_key);
    let until = match body.until.as_deref() {
        Some(s) => match parse_since(s) {
            Some(v) => Some(v),
            None => return err(StatusCode::BAD_REQUEST, "bad until"),
        },
        None => None,
    };
    if body.ids.is_empty() && until.is_none() {
        return err(StatusCode::BAD_REQUEST, "pass ids or until");
    }
    let db = state.db.lock().await;
    match db.mark_book_edits_merged(&key, &body.ids, until.as_deref(), &auth.id, &now()) {
        Ok(n) => {
            let left = db.count_unmerged_book_edits(&key).unwrap_or(0);
            Json(serde_json::json!({ "marked": n, "unmerged": left })).into_response()
        }
        Err(e) => {
            crate::pe!("[book-edit] mark merged failed: {e}");
            err(StatusCode::INTERNAL_SERVER_ERROR, "db error")
        }
    }
}

// ---------------------------------------------------------------- access

async fn handle_editors(
    Extension(auth): Extension<AuthUser>,
    State(state): State<Arc<AppState>>,
    Path(ol_key): Path<String>,
) -> impl IntoResponse {
    if !auth.is_admin() {
        return err(StatusCode::FORBIDDEN, "admin only");
    }
    let key = normalize_key(&ol_key);
    let db = state.db.lock().await;
    Json(db.list_book_editors(Some(&key)).unwrap_or_default()).into_response()
}

#[derive(Deserialize)]
struct GrantBody {
    user_id: String,
}

async fn handle_grant(
    Extension(auth): Extension<AuthUser>,
    State(state): State<Arc<AppState>>,
    Path(ol_key): Path<String>,
    Json(body): Json<GrantBody>,
) -> impl IntoResponse {
    if !auth.is_admin() {
        return err(StatusCode::FORBIDDEN, "admin only");
    }
    let key = normalize_key(&ol_key);
    let db = state.db.lock().await;
    if db.find_book_by_key(&key).ok().flatten().is_none() {
        return err(StatusCode::NOT_FOUND, "not in library");
    }
    let Some(user) = db.find_user_by_id(&body.user_id).ok().flatten() else {
        return err(StatusCode::NOT_FOUND, "user not found");
    };
    match user.role.as_str() {
        "admin" => {
            return err(
                StatusCode::BAD_REQUEST,
                "admins can already edit every book",
            )
        }
        "user" => {}
        _ => return err(StatusCode::BAD_REQUEST, "approve the account first"),
    }
    match db.grant_book_editor(&key, &user.id, &auth.id) {
        Ok(_) => {
            crate::pi!(
                "[book-edit] {} gave {} edit access to {key}",
                auth.username,
                user.username
            );
            Json(db.list_book_editors(Some(&key)).unwrap_or_default()).into_response()
        }
        Err(e) => {
            crate::pe!("[book-edit] grant failed: {e}");
            err(StatusCode::INTERNAL_SERVER_ERROR, "db error")
        }
    }
}

async fn handle_revoke(
    Extension(auth): Extension<AuthUser>,
    State(state): State<Arc<AppState>>,
    Path((ol_key, user_id)): Path<(String, String)>,
) -> impl IntoResponse {
    if !auth.is_admin() {
        return err(StatusCode::FORBIDDEN, "admin only");
    }
    let key = normalize_key(&ol_key);
    let db = state.db.lock().await;
    match db.revoke_book_editor(&key, &user_id) {
        Ok(true) => {
            crate::pi!(
                "[book-edit] {} removed edit access to {key} from {user_id}",
                auth.username
            );
            Json(db.list_book_editors(Some(&key)).unwrap_or_default()).into_response()
        }
        Ok(false) => err(StatusCode::NOT_FOUND, "no such grant"),
        Err(e) => {
            crate::pe!("[book-edit] revoke failed: {e}");
            err(StatusCode::INTERNAL_SERVER_ERROR, "db error")
        }
    }
}

/// `pleasewatch book-edit-check book.epub`: show what the editor makes of a
/// book and rewrite every paragraph in memory to prove the round trip.
/// Nothing is written to disk.
pub fn check_file(path: &FsPath) -> i32 {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("can't read {}: {e}", path.display());
            return 2;
        }
    };
    let pkg = match ee::package(&bytes) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("not a readable epub: {e}");
            return 2;
        }
    };
    if pkg.signed {
        println!("signed book: editing is turned off");
    }
    let entries = zip::ZipArchive::new(std::io::Cursor::new(&bytes[..]))
        .map(|z| z.len())
        .unwrap_or(0);
    let mut problems = 0;
    let mut repl = HashMap::new();
    for item in &pkg.spine {
        let l = match load_chapter(&bytes, &item.href) {
            Ok(l) => l,
            Err(Fail::Bad(r)) | Err(Fail::Conflict(r)) | Err(Fail::Server(r)) => {
                println!("{}  not editable: {r}", item.href);
                continue;
            }
        };
        let blocks = &l.chapter.blocks;
        let rich = blocks.iter().filter(|b| b.kind == "rich").count();
        let mono = blocks.iter().filter(|b| b.fx.m).count();
        let italic = blocks
            .iter()
            .filter(|b| b.fx.i || b.segs.iter().any(|s| s.i))
            .count();
        let words: usize = blocks.iter().map(|b| ee::words(&b.segs)).sum();
        println!(
            "{:<40} {:>4} paragraphs ({} plain, {} with fixed markup), {} monospace, {} with italics, {} words",
            l.title,
            blocks.len(),
            rich,
            blocks.len() - rich,
            mono,
            italic,
            words
        );

        let mut inners = Vec::new();
        let mut expect = Vec::new();
        for b in blocks {
            let mut segs = b.segs.clone();
            let Some(last) = segs
                .iter_mut()
                .rev()
                .find(|s| !s.br && s.x.is_none() && !s.ro)
            else {
                continue;
            };
            last.t.push('Z');
            match ee::rewrite_block(&l.xhtml, &l.chapter, b, &segs) {
                Ok(Some(c)) => {
                    expect.push((b.i, ee::plain(&c.new_segs)));
                    inners.push((b.i, c.new_xml));
                }
                Ok(None) => {}
                Err(e) => {
                    problems += 1;
                    println!("  paragraph {}: {e}", b.i);
                }
            }
        }
        let new_x = match ee::apply_inners(&l.xhtml, &l.chapter, &inners) {
            Ok(x) => x,
            Err(e) => {
                problems += 1;
                println!("  rewrite failed: {e}");
                continue;
            }
        };
        if let Err(e) = ee::check_xml(&new_x) {
            problems += 1;
            println!("  rewritten chapter is not well-formed: {e}");
            continue;
        }
        let styles = {
            let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&bytes[..])).expect("zip");
            ee::chapter_styles(&mut zip, &item.href, &new_x)
        };
        match ee::parse_chapter(&new_x, &styles) {
            Ok(re) if re.blocks.len() == blocks.len() => {
                for (i, want) in &expect {
                    let got = ee::plain(&re.blocks[*i].segs);
                    if &got != want {
                        problems += 1;
                        println!("  paragraph {i} reads back as {got:?}, wanted {want:?}");
                    }
                }
            }
            Ok(re) => {
                problems += 1;
                println!(
                    "  paragraph count changed {} -> {}",
                    blocks.len(),
                    re.blocks.len()
                );
            }
            Err(e) => {
                problems += 1;
                println!("  rewritten chapter does not parse: {e}");
            }
        }
        repl.insert(item.href.clone(), new_x.into_bytes());
    }
    match ee::splice_zip(&bytes, &repl).and_then(|out| ee::validate(&out, &repl, entries)) {
        Ok(()) => println!("repack with every paragraph changed: ok"),
        Err(e) => {
            problems += 1;
            println!("repack failed: {e}");
        }
    }
    match ee::splice_zip(&bytes, &HashMap::new()) {
        Ok(out) if out == bytes => println!("repack with no changes: byte-identical"),
        Ok(_) => println!(
            "repack with no changes: mimetype entry was rewritten (it was not first or not stored)"
        ),
        Err(e) => {
            problems += 1;
            println!("repack failed: {e}");
        }
    }
    if problems == 0 {
        println!("no problems");
        0
    } else {
        println!("{problems} problem(s)");
        1
    }
}

#[cfg(test)]
#[path = "book_edit_tests.rs"]
mod tests;

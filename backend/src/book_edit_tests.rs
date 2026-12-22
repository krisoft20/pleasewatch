use super::*;
use crate::epub_edit::tests::build;
use crate::models::Book;
use axum::response::Response;

const KEY: &str = "TESTBOOK1";
const CH1: &str = "OEBPS/text/ch1.xhtml";

struct Fixture {
    state: Arc<AppState>,
    root: PathBuf,
    original: Vec<u8>,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Fixture {
    fn book_path(&self) -> PathBuf {
        self.root.join("books").join(format!("{KEY}.epub"))
    }

    fn book(&self) -> Vec<u8> {
        std::fs::read(self.book_path()).unwrap()
    }
}

fn user(id: &str, role: &str) -> AuthUser {
    AuthUser {
        id: id.into(),
        username: format!("{id}-name"),
        role: role.into(),
    }
}

fn admin() -> AuthUser {
    user("admin", "admin")
}

fn editor() -> AuthUser {
    user("editor", "user")
}

fn other() -> AuthUser {
    user("other", "user")
}

fn fixture() -> Fixture {
    let root = std::env::temp_dir().join(format!("pw-edit-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(root.join("books")).unwrap();
    let original = build(true);
    std::fs::write(root.join("books").join(format!("{KEY}.epub")), &original).unwrap();

    let db = crate::db::Database::open(":memory:").unwrap();
    db.migrate().unwrap();
    for (id, role) in [
        ("admin", "admin"),
        ("editor", "user"),
        ("other", "user"),
        ("waiting", "pending"),
    ] {
        db.create_user(
            id,
            &format!("{id}-name"),
            &format!("{id}@example.com"),
            "x",
            role,
        )
        .unwrap();
    }
    db.create_book(&Book {
        id: "b1".into(),
        ol_key: KEY.into(),
        title: "Test Book".into(),
        authors: None,
        description: None,
        cover_url: None,
        year: None,
        language: None,
        file_path: None,
        ext: None,
        status: "pending".into(),
        added_by: Some("admin".into()),
        added_at: "2026-01-01 00:00:00".into(),
        pages: None,
        subjects: None,
        isbn: None,
        publisher: None,
        rating: None,
        rating_count: None,
        enriched_at: None,
        series: None,
        chapters: None,
    })
    .unwrap();
    db.update_book_file(KEY, &format!("books/{KEY}.epub"), "epub")
        .unwrap();

    let state = Arc::new(AppState {
        db: tokio::sync::Mutex::new(db),
        media_root: root.to_string_lossy().into_owned(),
        trust_proxy: false,
        tmdb_api_key: tokio::sync::Mutex::new(String::new()),
        wyzie_api_key: tokio::sync::Mutex::new(String::new()),
        omdb_api_key: tokio::sync::Mutex::new(String::new()),
        login_limiter: tokio::sync::Mutex::new(crate::rate_limit::RateLimiter::new(5, 300)),
        qbit: tokio::sync::Mutex::new(None),
        jackett: tokio::sync::Mutex::new(None),
        prowlarr: tokio::sync::Mutex::new(None),
        party: crate::party::PartyManager::new(),
        subs_busy: tokio::sync::Mutex::new(std::collections::HashSet::new()),
    });
    Fixture {
        state,
        root,
        original,
    }
}

async fn json(resp: Response) -> (StatusCode, serde_json::Value) {
    let status = resp.status();
    let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let v = serde_json::from_slice(&body).unwrap_or(serde_json::Value::Null);
    (status, v)
}

async fn outline(f: &Fixture, who: AuthUser) -> (StatusCode, serde_json::Value) {
    json(
        handle_outline(Extension(who), State(f.state.clone()), Path(KEY.into()))
            .await
            .into_response(),
    )
    .await
}

async fn chapter(f: &Fixture, who: AuthUser) -> (StatusCode, serde_json::Value) {
    json(
        handle_chapter(
            Extension(who),
            State(f.state.clone()),
            Path(KEY.into()),
            Query(ChapterQuery { href: CH1.into() }),
        )
        .await
        .into_response(),
    )
    .await
}

async fn save(
    f: &Fixture,
    who: AuthUser,
    base: &str,
    i: usize,
    segs: serde_json::Value,
) -> (StatusCode, serde_json::Value) {
    let body: SaveBody = serde_json::from_value(serde_json::json!({
        "href": CH1,
        "base": base,
        "paras": [{ "i": i, "segs": segs }],
    }))
    .unwrap();
    json(
        handle_save(
            Extension(who),
            State(f.state.clone()),
            Path(KEY.into()),
            Json(body),
        )
        .await
        .into_response(),
    )
    .await
}

async fn restore_to(
    f: &Fixture,
    who: AuthUser,
    id: i64,
    before: bool,
) -> (StatusCode, serde_json::Value) {
    json(
        handle_restore(
            Extension(who),
            State(f.state.clone()),
            Path((KEY.into(), id)),
            Some(Json(RestoreBody { before })),
        )
        .await
        .into_response(),
    )
    .await
}

async fn export(
    f: &Fixture,
    who: AuthUser,
    since: Option<&str>,
) -> (StatusCode, serde_json::Value) {
    json(
        handle_export(
            Extension(who),
            State(f.state.clone()),
            Path(KEY.into()),
            Query(ExportQuery {
                since: since.map(str::to_string),
                unmerged: None,
                format: None,
                dl: None,
            }),
        )
        .await
        .into_response(),
    )
    .await
}

async fn grant(f: &Fixture, by: AuthUser, user_id: &str) -> StatusCode {
    handle_grant(
        Extension(by),
        State(f.state.clone()),
        Path(KEY.into()),
        Json(GrantBody {
            user_id: user_id.into(),
        }),
    )
    .await
    .into_response()
    .status()
}

fn fixed_para(ch: &serde_json::Value) -> serde_json::Value {
    let mut segs = ch["blocks"][1]["segs"].clone();
    let t = segs[0]["t"].as_str().unwrap().replace("teh", "the");
    segs[0]["t"] = t.into();
    segs
}

#[tokio::test]
async fn edit_endpoints_need_admin_or_a_grant() {
    let f = fixture();
    assert_eq!(outline(&f, other()).await.0, StatusCode::FORBIDDEN);
    assert_eq!(chapter(&f, editor()).await.0, StatusCode::FORBIDDEN);
    assert_eq!(
        save(&f, other(), "x", 1, serde_json::json!([])).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        restore_to(&f, other(), 1, false).await.0,
        StatusCode::FORBIDDEN
    );
    let revs = handle_revisions(Extension(other()), State(f.state.clone()), Path(KEY.into()))
        .await
        .into_response();
    assert_eq!(revs.status(), StatusCode::FORBIDDEN);

    assert_eq!(outline(&f, admin()).await.0, StatusCode::OK);

    assert_eq!(grant(&f, editor(), "editor").await, StatusCode::FORBIDDEN);
    assert_eq!(grant(&f, admin(), "waiting").await, StatusCode::BAD_REQUEST);
    assert_eq!(grant(&f, admin(), "admin").await, StatusCode::BAD_REQUEST);
    assert_eq!(grant(&f, admin(), "editor").await, StatusCode::OK);
    assert_eq!(outline(&f, editor()).await.0, StatusCode::OK);
    assert_eq!(chapter(&f, editor()).await.0, StatusCode::OK);
    assert_eq!(outline(&f, other()).await.0, StatusCode::FORBIDDEN);

    // a grant is for one book only
    {
        let db = f.state.db.lock().await;
        assert!(!db.is_book_editor("OTHERBOOK", "editor").unwrap());
    }

    // editors can't export, merge or manage access
    assert_eq!(export(&f, editor(), None).await.0, StatusCode::FORBIDDEN);
    let merged = handle_mark_merged(
        Extension(editor()),
        State(f.state.clone()),
        Path(KEY.into()),
        Json(MergedBody {
            ids: vec![1],
            until: None,
        }),
    )
    .await
    .into_response();
    assert_eq!(merged.status(), StatusCode::FORBIDDEN);
    let list = handle_editors(
        Extension(editor()),
        State(f.state.clone()),
        Path(KEY.into()),
    )
    .await
    .into_response();
    assert_eq!(list.status(), StatusCode::FORBIDDEN);
    let snap = handle_snapshot(
        Extension(editor()),
        State(f.state.clone()),
        Path((KEY.into(), 1)),
    )
    .await
    .into_response();
    assert_eq!(snap.status(), StatusCode::FORBIDDEN);

    let revoke = handle_revoke(
        Extension(editor()),
        State(f.state.clone()),
        Path((KEY.into(), "editor".into())),
    )
    .await
    .into_response();
    assert_eq!(revoke.status(), StatusCode::FORBIDDEN);
    let revoke = handle_revoke(
        Extension(admin()),
        State(f.state.clone()),
        Path((KEY.into(), "editor".into())),
    )
    .await
    .into_response();
    assert_eq!(revoke.status(), StatusCode::OK);
    assert_eq!(outline(&f, editor()).await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn save_rewrites_only_the_chapter_and_records_a_revision() {
    let f = fixture();
    assert_eq!(grant(&f, admin(), "editor").await, StatusCode::OK);
    let (_, ch) = chapter(&f, editor()).await;
    let base = ch["hash"].as_str().unwrap().to_string();

    let (st, saved) = save(&f, editor(), &base, 1, fixed_para(&ch)).await;
    assert_eq!(st, StatusCode::OK, "{saved}");
    assert_eq!(saved["changed"], 1);
    let rev = saved["revision"].as_i64().unwrap();

    let now = f.book();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(&now[..])).unwrap();
    let text = ee::read_text(&mut z, CH1).unwrap();
    assert!(text.contains("She said the words <em>very</em> quietly, and left."));
    assert!(text.contains("<p class=\"feed\">&gt; SYS: unit CR-7 online</p>"));
    drop(z);
    let mut z0 = zip::ZipArchive::new(std::io::Cursor::new(&f.original[..])).unwrap();
    let mut z1 = zip::ZipArchive::new(std::io::Cursor::new(&now[..])).unwrap();
    for i in 0..z0.len() {
        let (name, raw0) = {
            use std::io::Read;
            let mut e = z0.by_index_raw(i).unwrap();
            let mut v = Vec::new();
            e.read_to_end(&mut v).unwrap();
            (e.name().to_string(), v)
        };
        if name == CH1 {
            continue;
        }
        use std::io::Read;
        let e = z1.by_name(&name).unwrap();
        assert_eq!(e.compression(), z0.by_name(&name).unwrap().compression());
        drop(e);
        let mut e = z1.by_index_raw(z1.index_for_name(&name).unwrap()).unwrap();
        let mut v = Vec::new();
        e.read_to_end(&mut v).unwrap();
        assert_eq!(v, raw0, "{name} bytes changed");
    }

    // previous file kept as the revision snapshot
    let db = f.state.db.lock().await;
    let r = db.find_book_revision(KEY, rev).unwrap().unwrap();
    let snap = std::fs::read(f.root.join(r.snapshot_path.as_deref().unwrap())).unwrap();
    assert_eq!(snap, f.original);
    let changes = db.book_revision_changes(rev).unwrap();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].para_index, 1);
    assert_eq!(
        changes[0].old_text,
        "She said teh words *very* quietly, and left."
    );
    assert_eq!(
        changes[0].new_text,
        "She said the words *very* quietly, and left."
    );
    assert_eq!(changes[0].chapter_title.as_deref(), Some("Chapter One"));
    assert_eq!(r.user_id.as_deref(), Some("editor"));
}

#[tokio::test]
async fn stale_base_is_a_conflict() {
    let f = fixture();
    let (_, ch) = chapter(&f, admin()).await;
    let (st, _) = save(&f, admin(), "not-the-hash", 1, fixed_para(&ch)).await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(f.book(), f.original);
}

#[tokio::test]
async fn saves_group_and_undoing_everything_restores_the_original_bytes() {
    let f = fixture();
    let (_, ch) = chapter(&f, admin()).await;
    let base = ch["hash"].as_str().unwrap().to_string();
    let original_segs = ch["blocks"][1]["segs"].clone();

    let (_, s1) = save(&f, admin(), &base, 1, fixed_para(&ch)).await;
    let (_, ch2) = chapter(&f, admin()).await;
    let mut segs = ch2["blocks"][4]["segs"].clone();
    segs[0]["t"] = "Plain & simpler.".into();
    let (_, s2) = save(&f, admin(), s1["hash"].as_str().unwrap(), 4, segs).await;
    assert_eq!(
        s1["revision"], s2["revision"],
        "same person, same chapter, same revision"
    );
    {
        let db = f.state.db.lock().await;
        let id = s1["revision"].as_i64().unwrap();
        assert_eq!(db.book_revision_changes(id).unwrap().len(), 2);
        assert_eq!(db.list_book_revisions(KEY).unwrap().len(), 1);
    }

    let (_, s3) = save(&f, admin(), s2["hash"].as_str().unwrap(), 1, original_segs).await;
    let (_, ch3) = chapter(&f, admin()).await;
    let (st, s4) = save(
        &f,
        admin(),
        s3["hash"].as_str().unwrap(),
        4,
        ch["blocks"][4]["segs"].clone(),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{s4}");
    let _ = ch3;
    assert!(s4["revision"].is_null());
    assert_eq!(f.book(), f.original, "back to the exact original file");
    let db = f.state.db.lock().await;
    assert!(db.list_book_revisions(KEY).unwrap().is_empty());
}

#[tokio::test]
async fn restore_brings_back_an_earlier_version() {
    let f = fixture();
    assert_eq!(grant(&f, admin(), "editor").await, StatusCode::OK);
    let (_, ch) = chapter(&f, editor()).await;
    let (_, s1) = save(
        &f,
        editor(),
        ch["hash"].as_str().unwrap(),
        1,
        fixed_para(&ch),
    )
    .await;
    let after_first = f.book();

    // a different person starts a second revision
    let (_, ch2) = chapter(&f, admin()).await;
    let mut segs = ch2["blocks"][4]["segs"].clone();
    segs[0]["t"] = "Plain & simpler.".into();
    let (_, s2) = save(&f, admin(), ch2["hash"].as_str().unwrap(), 4, segs).await;
    let first = s1["revision"].as_i64().unwrap();
    assert_ne!(s2["revision"].as_i64().unwrap(), first);

    let (st, r) = restore_to(&f, editor(), first, false).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(f.book(), after_first);

    let (st, r) = restore_to(&f, editor(), first, true).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(f.book(), f.original);

    let db = f.state.db.lock().await;
    let revs = db.list_book_revisions(KEY).unwrap();
    assert_eq!(revs.len(), 4, "restores are revisions too");
    assert_eq!(revs[0].kind, "restore_before");
    let undo = db.book_revision_changes(revs[0].id).unwrap();
    assert_eq!(undo.len(), 1);
    assert_eq!(
        undo[0].new_text,
        "She said teh words *very* quietly, and left."
    );
}

#[tokio::test]
async fn restore_refuses_across_a_replaced_file() {
    let f = fixture();
    let (_, ch) = chapter(&f, admin()).await;
    let (_, s1) = save(
        &f,
        admin(),
        ch["hash"].as_str().unwrap(),
        1,
        fixed_para(&ch),
    )
    .await;
    std::fs::write(f.book_path(), build(false)).unwrap();
    let (st, _) = restore_to(&f, admin(), s1["revision"].as_i64().unwrap(), true).await;
    assert_eq!(st, StatusCode::CONFLICT);
}

#[tokio::test]
async fn export_since_and_mark_merged() {
    let f = fixture();
    assert_eq!(grant(&f, admin(), "editor").await, StatusCode::OK);
    let (_, ch) = chapter(&f, editor()).await;
    let before = now();
    let (_, s1) = save(
        &f,
        editor(),
        ch["hash"].as_str().unwrap(),
        1,
        fixed_para(&ch),
    )
    .await;

    let (st, all) = export(&f, admin(), None).await;
    assert_eq!(st, StatusCode::OK);
    let e = &all["edits"][0];
    assert_eq!(all["edits"].as_array().unwrap().len(), 1);
    assert_eq!(e["chapter_title"], "Chapter One");
    assert_eq!(e["paragraph_index"], 1);
    assert_eq!(
        e["old_text"],
        "She said teh words *very* quietly, and left."
    );
    assert_eq!(
        e["new_text"],
        "She said the words *very* quietly, and left."
    );
    assert_eq!(e["author"], "editor-name");
    assert!(e["merged_at"].is_null());

    let (_, later) = export(&f, admin(), Some(all["until"].as_str().unwrap())).await;
    assert!(later["edits"].as_array().unwrap().is_empty());
    let (_, since) = export(&f, admin(), Some(&before)).await;
    assert_eq!(since["edits"].as_array().unwrap().len(), 1);
    let (st, _) = export(&f, admin(), Some("yesterday-ish")).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // unmerged edits block a silent re-upload
    let guard = unmerged_guard(&f.state, KEY, false).await.expect("409");
    let (st, v) = json(guard).await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(v["unmerged"], 1);
    assert!(unmerged_guard(&f.state, KEY, true).await.is_none());

    let (st, m) = json(
        handle_mark_merged(
            Extension(admin()),
            State(f.state.clone()),
            Path(KEY.into()),
            Json(MergedBody {
                ids: vec![s1["revision"].as_i64().unwrap()],
                until: None,
            }),
        )
        .await
        .into_response(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(m["marked"], 1);
    assert_eq!(m["unmerged"], 0);
    assert!(unmerged_guard(&f.state, KEY, false).await.is_none());

    // a merged revision is closed: the next save starts a new one
    let (_, ch2) = chapter(&f, editor()).await;
    let mut segs = ch2["blocks"][4]["segs"].clone();
    segs[0]["t"] = "Plain & simpler.".into();
    let (_, s2) = save(&f, editor(), ch2["hash"].as_str().unwrap(), 4, segs).await;
    assert_ne!(s2["revision"], s1["revision"]);
    let (_, un) = json(
        handle_export(
            Extension(admin()),
            State(f.state.clone()),
            Path(KEY.into()),
            Query(ExportQuery {
                since: None,
                unmerged: Some("1".into()),
                format: None,
                dl: None,
            }),
        )
        .await
        .into_response(),
    )
    .await;
    assert_eq!(un["edits"].as_array().unwrap().len(), 1);
    assert_eq!(un["edits"][0]["new_text"], "Plain & simpler.");
}

#[test]
fn since_accepts_common_formats() {
    assert_eq!(
        parse_since("2026-11-24T10:00:00Z").as_deref(),
        Some("2026-11-24T10:00:00.000Z")
    );
    assert_eq!(
        parse_since("2026-11-24T12:00:00+02:00").as_deref(),
        Some("2026-11-24T10:00:00.000Z")
    );
    assert_eq!(
        parse_since("2026-11-24 10:00:00").as_deref(),
        Some("2026-11-24T10:00:00.000Z")
    );
    assert_eq!(
        parse_since("2026-11-24").as_deref(),
        Some("2026-11-24T00:00:00.000Z")
    );
    assert!(parse_since("soon").is_none());
}

#[tokio::test]
async fn markdown_export_for_merging() {
    let f = fixture();
    let (_, ch) = chapter(&f, admin()).await;
    let (st, _) = save(
        &f,
        admin(),
        ch["hash"].as_str().unwrap(),
        1,
        fixed_para(&ch),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let resp = handle_export(
        Extension(admin()),
        State(f.state.clone()),
        Path(KEY.into()),
        Query(ExportQuery {
            since: None,
            unmerged: Some("1".into()),
            format: Some("md".into()),
            dl: Some("1".into()),
        }),
    )
    .await
    .into_response();
    assert_eq!(resp.status(), StatusCode::OK);
    assert!(resp.headers()[header::CONTENT_TYPE]
        .to_str()
        .unwrap()
        .starts_with("text/markdown"));
    assert!(resp.headers()[header::CONTENT_DISPOSITION]
        .to_str()
        .unwrap()
        .contains("TESTBOOK1-edits.md"));
    let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let md = String::from_utf8(body.to_vec()).unwrap();
    assert!(md.contains("## Chapter One"));
    assert!(md.contains("### Paragraph 2"));
    assert!(md.contains("She said teh words *very* quietly, and left."));
    assert!(md.contains("She said the words *very* quietly, and left."));
    assert!(md.contains("Edited by admin-name"));
}

#[tokio::test]
async fn split_through_the_endpoint() {
    let f = fixture();
    let (_, ch) = chapter(&f, admin()).await;
    let blocks = ch["blocks"].as_array().unwrap();
    let mut doc: Vec<serde_json::Value> = blocks
        .iter()
        .map(|b| serde_json::json!({ "src": b["i"], "segs": b["segs"] }))
        .collect();
    doc[4]["segs"] = serde_json::json!([{ "t": "Plain &" }]);
    doc.insert(
        5,
        serde_json::json!({ "src": null, "tpl": 4, "segs": [{ "t": "simple." }] }),
    );
    let body: SaveBody = serde_json::from_value(serde_json::json!({
        "href": CH1,
        "base": ch["hash"],
        "doc": doc,
    }))
    .unwrap();
    let (st, saved) = json(
        handle_save(
            Extension(admin()),
            State(f.state.clone()),
            Path(KEY.into()),
            Json(body),
        )
        .await
        .into_response(),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{saved}");
    assert_eq!(saved["blocks"].as_array().unwrap().len(), 6);
    let rev = saved["revision"].as_i64().unwrap();

    let (_, ch2) = chapter(&f, admin()).await;
    assert_eq!(ch2["hash"], saved["hash"]);
    let (_, s2) = save(
        &f,
        admin(),
        ch2["hash"].as_str().unwrap(),
        1,
        fixed_para(&ch2),
    )
    .await;
    assert_ne!(
        s2["revision"].as_i64().unwrap(),
        rev,
        "a split never shares a revision"
    );

    let db = f.state.db.lock().await;
    let r = db.find_book_revision(KEY, rev).unwrap().unwrap();
    assert_eq!(r.kind, "restructure");
    let c = db.book_revision_changes(rev).unwrap();
    assert_eq!(c[0].new_text, "Plain &\n\nsimple.");
}

async fn save_break(f: &Fixture, ch: &serde_json::Value, on: bool) -> serde_json::Value {
    let mut doc: Vec<serde_json::Value> = ch["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| {
            let sep = b["sep"].as_bool().unwrap_or(false);
            serde_json::json!({ "src": b["i"], "segs": b["segs"], "sep": sep })
        })
        .collect();
    doc[4]["sep"] = on.into();
    let body: SaveBody = serde_json::from_value(serde_json::json!({
        "href": CH1,
        "base": ch["hash"],
        "doc": doc,
    }))
    .unwrap();
    let (st, saved) = json(
        handle_save(
            Extension(admin()),
            State(f.state.clone()),
            Path(KEY.into()),
            Json(body),
        )
        .await
        .into_response(),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{saved}");
    saved
}

#[tokio::test]
async fn scene_break_through_the_endpoint() {
    let f = fixture();
    let (_, ch) = chapter(&f, admin()).await;
    let saved = save_break(&f, &ch, true).await;
    assert_eq!(saved["changed"], 1);
    assert_eq!(saved["blocks"][4]["sep"], true);

    let (_, with) = chapter(&f, admin()).await;
    assert_eq!(with["blocks"][4]["sep"], true);
    let saved = save_break(&f, &with, false).await;
    assert_eq!(saved["changed"], 1, "a break on its own is a change");

    let (_, without) = chapter(&f, admin()).await;
    assert_eq!(without["hash"], ch["hash"], "back to the same bytes");
    let db = f.state.db.lock().await;
    let c = db
        .book_revision_changes(saved["revision"].as_i64().unwrap())
        .unwrap();
    assert_eq!(c[0].old_text, "* * *\n\nPlain & simple.");
    assert_eq!(c[0].new_text, "Plain & simple.");
}

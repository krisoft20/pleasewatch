use crate::middleware::AuthUser;
use crate::models::{ApiError, Clip};
use crate::subs::absolutise;
use crate::AppState;
use axum::{
    body::Body,
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{delete, get, post},
    Extension, Json, Router,
};
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::Arc;

const MAX_CLIP_SECS: f64 = 120.0;
const MAX_CLIP_SIZE: (u32, u32) = (1920, 1080);
const HDR_TRANSFERS: [&str; 2] = ["smpte2084", "arib-std-b67"];
/// HDR to ordinary colours, plain HDR looks grey in most chats and phones.
const TO_SDR: &str = "zscale=pin=bt2020:min=bt2020nc:t=linear:npl=100,format=gbrpf32le,\
    zscale=p=bt709,tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv";
/// Close to the player's medium white subtitles, sizes on a picture 288 high.
const BURNED_STYLE: &str = "FontName=Arial,Fontsize=16.5,Bold=1,PrimaryColour=&H00FFFFFF&,\
    OutlineColour=&H00000000&,BorderStyle=1,Outline=0.9,Shadow=0.4,Alignment=2,MarginV=15";

pub fn routes(state: Arc<AppState>) -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/clips", post(handle_create).get(handle_list))
        .route("/api/clips/{id}", delete(handle_delete))
        .layer(axum::middleware::from_fn_with_state(
            state,
            crate::middleware::require_auth,
        ))
}

pub fn public_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/clips/{id}", get(handle_serve))
        .route("/clip/{id}", get(handle_embed))
}

#[derive(Deserialize)]
pub struct CreateClipBody {
    pub media_id: String,
    pub episode_id: Option<String>,
    pub start: f64,
    pub end: f64,
    pub subtitle_id: Option<String>,
    /// Seconds the lines were moved by hand in the player, later is positive.
    #[serde(default)]
    pub subtitle_shift: f64,
    #[serde(default)]
    pub audio_track: u32,
}

async fn handle_create(
    State(state): State<Arc<AppState>>,
    Extension(auth): Extension<AuthUser>,
    Json(body): Json<CreateClipBody>,
) -> Response {
    let duration = body.end - body.start;
    if duration <= 0.0 || duration > MAX_CLIP_SECS {
        return err_resp(StatusCode::BAD_REQUEST, "clip must be 0-120 seconds");
    }

    let stream_id = body.episode_id.as_deref().unwrap_or(&body.media_id);
    let full = match video_file(&state, stream_id).await {
        Ok(p) => p,
        Err(why) => return err_resp(StatusCode::NOT_FOUND, why),
    };

    let burned = match body.subtitle_id.as_deref() {
        None => None,
        Some(id) => {
            let path = state.db.lock().await.find_subtitle_path(id).ok().flatten();
            let Some(path) = path.map(|p| absolutise(&state.media_root, &p)) else {
                return err_resp(StatusCode::NOT_FOUND, "subtitles not found");
            };
            Some(BurnedSubs {
                path,
                shift: body.subtitle_shift,
            })
        }
    };

    let clip_id = uuid::Uuid::new_v4().to_string();
    let clips_dir = PathBuf::from(&state.media_root).join("clips");
    if let Err(e) = std::fs::create_dir_all(&clips_dir) {
        eprintln!("[clips] mkdir: {e}");
        return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "mkdir failed");
    }
    let clip_path = clips_dir.join(format!("{clip_id}.mp4"));

    if let Err(e) = encode_clip(
        &full,
        &clip_path,
        body.start,
        duration,
        body.audio_track,
        burned.as_ref(),
    )
    .await
    {
        eprintln!("[clips] encode failed: {e}");
        return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "encode failed");
    }

    let size = std::fs::metadata(&clip_path)
        .map(|m| m.len() as i64)
        .unwrap_or(0);
    let rel = format!("clips/{clip_id}.mp4");

    let clip = Clip {
        id: clip_id.clone(),
        media_id: body.media_id,
        episode_id: body.episode_id,
        start_sec: body.start,
        end_sec: body.end,
        subtitle_id: body.subtitle_id,
        file_path: rel,
        file_size: Some(size),
        created_by: auth.id.clone(),
        created_at: String::new(),
    };
    {
        let db = state.db.lock().await;
        if let Err(e) = db.create_clip(&clip) {
            eprintln!("[clips] db insert: {e}");
            let _ = std::fs::remove_file(&clip_path);
            return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "db error");
        }
    }
    println!("[clips] created {clip_id} ({duration:.1}s, {size} bytes)");

    let resp = serde_json::json!({
        "id": clip_id,
        "url": format!("/api/clips/{clip_id}"),
        "share_url": format!("/clip/{clip_id}"),
        "start": body.start,
        "end": body.end,
        "duration": duration,
        "file_size": size,
    });
    Json(resp).into_response()
}

struct BurnedSubs {
    path: PathBuf,
    shift: f64,
}

/// Draws the lines into the picture, `ahead` = subtitle time at the first filtered frame.
fn burn_filter(file: &std::path::Path, ahead: f64) -> String {
    let file = file
        .to_string_lossy()
        .replace('\\', "/")
        .replace(':', "\\:");
    format!(
        "setpts=PTS+({ahead:.3})/TB,subtitles='{file}':force_style='{BURNED_STYLE}',setpts=PTS-({ahead:.3})/TB"
    )
}

async fn is_hdr(src: &std::path::Path) -> bool {
    let out = tokio::process::Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "v:0"])
        .args(["-show_entries", "stream=color_transfer", "-of", "csv=p=0"])
        .arg(src)
        .output()
        .await;
    out.is_ok_and(|o| {
        let transfer = String::from_utf8_lossy(&o.stdout);
        HDR_TRANSFERS.contains(&transfer.trim().trim_end_matches(','))
    })
}

async fn encode_clip(
    src: &std::path::Path,
    dest: &std::path::Path,
    start: f64,
    duration: f64,
    audio_track: u32,
    burned: Option<&BurnedSubs>,
) -> Result<(), String> {
    let mut cmd = tokio::process::Command::new("ffmpeg");
    let opened_at = crate::ffmpeg::seek_args(cmd.as_std_mut(), src, start);
    cmd.args(["-t", &format!("{duration:.3}")]);

    let (width, height) = MAX_CLIP_SIZE;
    let mut filters = vec![format!(
        "scale=w='min({width},iw)':h='min({height},ih)':force_original_aspect_ratio=decrease:force_divisible_by=2"
    )];
    if is_hdr(src).await {
        filters.push(TO_SDR.into());
    }

    // own copy, any character in the original name would need escaping in the filter
    let lines = dest.with_extension("vtt");
    if let Some(subs) = burned {
        tokio::fs::copy(&subs.path, &lines)
            .await
            .map_err(|e| format!("subtitles: {e}"))?;
        filters.push(burn_filter(&lines, opened_at - subs.shift));
    }
    cmd.args(["-vf", &filters.join(",")]);

    cmd.args([
        "-map",
        "0:v:0",
        "-map",
        // optional, silent videos have no audio track
        &format!("{}?", crate::ffmpeg::audio_map(audio_track)),
        "-map_chapters",
        "-1",
        "-c:v",
        "libx264",
        "-preset",
        "fast",
        "-crf",
        "20",
        "-profile:v",
        "high",
        "-level",
        "4.1",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        "-b:a",
        "192k",
        "-movflags",
        "+faststart",
    ])
    .arg(dest);

    let out = cmd.output().await;
    if burned.is_some() {
        let _ = tokio::fs::remove_file(&lines).await;
    }
    let out = out.map_err(|e| format!("ffmpeg spawn: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let tail = stderr.lines().rev().take(8).collect::<Vec<_>>().join(" | ");
        return Err(tail);
    }
    Ok(())
}

async fn handle_list(
    State(state): State<Arc<AppState>>,
    Extension(auth): Extension<AuthUser>,
) -> Response {
    if !auth.is_admin() {
        return err_resp(StatusCode::FORBIDDEN, "admin only");
    }
    let db = state.db.lock().await;
    match db.list_clips(200) {
        Ok(rows) => Json(rows).into_response(),
        Err(e) => {
            eprintln!("[clips] list: {e}");
            err_resp(StatusCode::INTERNAL_SERVER_ERROR, "db error")
        }
    }
}

async fn handle_delete(
    State(state): State<Arc<AppState>>,
    Extension(auth): Extension<AuthUser>,
    Path(id): Path<String>,
) -> Response {
    if !auth.is_admin() {
        return err_resp(StatusCode::FORBIDDEN, "admin only");
    }
    let db = state.db.lock().await;
    match db.delete_clip(&id) {
        Ok(Some(rel)) => {
            let abs = absolutise(&state.media_root, &rel);
            let _ = std::fs::remove_file(&abs);
            (StatusCode::NO_CONTENT).into_response()
        }
        Ok(None) => err_resp(StatusCode::NOT_FOUND, "not found"),
        Err(e) => {
            eprintln!("[clips] delete: {e}");
            err_resp(StatusCode::INTERNAL_SERVER_ERROR, "db error")
        }
    }
}

async fn handle_serve(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let clean = id.strip_suffix(".mp4").unwrap_or(&id);
    let rel = {
        let db = state.db.lock().await;
        match db.find_clip_by_id(clean) {
            Ok(Some(c)) => c.file_path,
            _ => return err_resp(StatusCode::NOT_FOUND, "not found"),
        }
    };
    let abs = absolutise(&state.media_root, &rel);
    if !abs.exists() {
        return err_resp(StatusCode::NOT_FOUND, "file missing");
    }
    serve_with_range(&abs, &headers).await
}

async fn handle_embed(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let ua = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let bot_markers = [
        "Discordbot",
        "Twitterbot",
        "Slackbot",
        "facebookexternalhit",
        "LinkedInBot",
        "WhatsApp",
        "TelegramBot",
    ];
    let is_bot = bot_markers.iter().any(|m| ua.contains(m));

    if !is_bot {
        let static_dir = std::env::var("STATIC_DIR").unwrap_or_else(|_| "static".into());
        let index = std::path::Path::new(&static_dir).join("index.html");
        return match std::fs::read_to_string(&index) {
            Ok(html) => Html(html).into_response(),
            Err(_) => err_resp(StatusCode::INTERNAL_SERVER_ERROR, "no index.html"),
        };
    }

    let clip = {
        let db = state.db.lock().await;
        db.find_clip_by_id(&id).ok().flatten()
    };
    let Some(c) = clip else {
        return err_resp(StatusCode::NOT_FOUND, "clip not found");
    };

    let base = public_base(&headers);
    let video_url = format!("{base}/api/clips/{}", c.id);
    let dur = (c.end_sec - c.start_sec).round() as i64;

    let html = format!(
        r#"<!DOCTYPE html>
<html>
<head>
<meta charset="utf-8">
<meta property="og:type" content="video.other" />
<meta property="og:title" content="pleasewatch - {dur}s clip" />
<meta property="og:video" content="{video_url}" />
<meta property="og:video:secure_url" content="{video_url}" />
<meta property="og:video:type" content="video/mp4" />
<meta property="og:video:width" content="1280" />
<meta property="og:video:height" content="720" />
<meta name="twitter:card" content="player" />
<meta name="twitter:player" content="{video_url}" />
<meta name="twitter:player:width" content="1280" />
<meta name="twitter:player:height" content="720" />
</head>
<body></body>
</html>"#
    );
    Html(html).into_response()
}

/// The video file on disk for a movie or episode id.
pub(crate) async fn video_file(state: &AppState, stream_id: &str) -> Result<PathBuf, &'static str> {
    let file_rel = {
        let db = state.db.lock().await;
        if let Ok(Some(m)) = db.find_media_by_id(stream_id) {
            m.file_path
        } else if let Ok(Some(ep)) = db.find_episode_by_id(stream_id) {
            ep.file_path
        } else {
            None
        }
    };
    let full = absolutise(&state.media_root, &file_rel.ok_or("media not found")?);
    if !full.exists() {
        return Err("video file missing on disk");
    }
    Ok(full)
}

fn public_base(headers: &HeaderMap) -> String {
    match std::env::var("PUBLIC_BASE_URL") {
        Ok(v) if !v.trim().is_empty() => return v.trim_end_matches('/').to_string(),
        _ => {}
    }
    let host = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("localhost:3000");
    let scheme = if host.contains("localhost") || host.contains("127.0.0.1") {
        "http"
    } else {
        "https"
    };
    format!("{scheme}://{host}")
}

async fn serve_with_range(path: &std::path::Path, headers: &HeaderMap) -> Response {
    serve_file(path, headers, "video/mp4").await
}

/// Serves a file with byte-range support, so media elements can seek in it.
pub(crate) async fn serve_file(
    path: &std::path::Path,
    headers: &HeaderMap,
    ctype: &str,
) -> Response {
    use axum::http::HeaderValue;
    use tokio::io::AsyncSeekExt;

    let meta = match tokio::fs::metadata(path).await {
        Ok(m) => m,
        Err(_) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "stat failed"),
    };
    let size = meta.len();

    if let Some(rh) = headers.get(header::RANGE).and_then(|h| h.to_str().ok()) {
        if let Some((start, end)) = parse_range(rh, size) {
            let chunk = end - start + 1;
            let mut file = match tokio::fs::File::open(path).await {
                Ok(f) => f,
                Err(_) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "open"),
            };
            if file.seek(std::io::SeekFrom::Start(start)).await.is_err() {
                return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "seek");
            }
            use tokio::io::AsyncReadExt;
            let stream = tokio_util::io::ReaderStream::new(file.take(chunk));
            let body = Body::from_stream(stream);
            let cr = HeaderValue::from_str(&format!("bytes {start}-{end}/{size}"))
                .unwrap_or_else(|_| HeaderValue::from_static(""));
            return Response::builder()
                .status(StatusCode::PARTIAL_CONTENT)
                .header(header::CONTENT_TYPE, ctype)
                .header(header::CONTENT_LENGTH, chunk)
                .header(header::CONTENT_RANGE, cr)
                .header(header::ACCEPT_RANGES, "bytes")
                .header(header::CACHE_CONTROL, "public, max-age=86400, immutable")
                .body(body)
                .unwrap();
        }
    }

    let file = match tokio::fs::File::open(path).await {
        Ok(f) => f,
        Err(_) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "open"),
    };
    let stream = tokio_util::io::ReaderStream::new(file);
    let body = Body::from_stream(stream);
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, ctype)
        .header(header::CONTENT_LENGTH, size)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CACHE_CONTROL, "public, max-age=86400, immutable")
        .body(body)
        .unwrap()
}

fn parse_range(s: &str, total: u64) -> Option<(u64, u64)> {
    let rest = s.strip_prefix("bytes=")?;
    let (a, b) = rest.split_once('-')?;
    let start: u64 = if a.is_empty() {
        let n: u64 = b.parse().ok()?;
        total.saturating_sub(n)
    } else {
        a.parse().ok()?
    };
    let end: u64 = if b.is_empty() {
        total - 1
    } else {
        let parsed: u64 = b.parse().ok()?;
        parsed.min(total - 1)
    };
    if start > end || end >= total {
        return None;
    }
    Some((start, end))
}

fn err_resp(status: StatusCode, msg: &str) -> Response {
    (status, Json(ApiError { error: msg.into() })).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffmpeg::{cut_audio, probe_media};

    const LANGUAGES: [&str; 3] = ["rus", "ukr", "eng"];

    const PICTURE: &str = "testsrc2=s=320x180:d=6";
    const DARK: &str = "color=black:s=320x180:r=25:d=8";

    fn sample(dir: &std::path::Path, picture: &str, languages: &[&str]) -> PathBuf {
        let src = dir.join(format!("sample{}.mp4", languages.len()));
        let mut cmd = std::process::Command::new("ffmpeg");
        cmd.args(["-v", "error", "-f", "lavfi", "-i", picture]);
        for _ in languages {
            cmd.args(["-f", "lavfi", "-i", "sine=d=6"]);
        }
        cmd.args(["-map", "0:v"]);
        for (i, language) in languages.iter().enumerate() {
            cmd.args(["-map", &(i + 1).to_string()])
                .arg(format!("-metadata:s:a:{i}"))
                .arg(format!("language={language}"));
        }
        assert!(cmd.arg(&src).status().unwrap().success());
        src
    }

    fn languages_of(path: &std::path::Path) -> Vec<String> {
        let tracks = probe_media(path).unwrap().audio_tracks;
        tracks.into_iter().map(|t| t.language).collect()
    }

    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn cuts_keep_the_selected_audio_track() {
        let dir = std::env::temp_dir().join(format!("pw-clip-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let (clip, card) = (dir.join("clip.mp4"), dir.join("card.m4a"));
        let src = sample(&dir, PICTURE, &LANGUAGES);
        let mut heard = Vec::new();
        for track in 0..LANGUAGES.len() as u32 {
            encode_clip(&src, &clip, 4.0, 1.0, track, None)
                .await
                .unwrap();
            cut_audio(&src, track, 4.0, 1.0, "96k", &card).unwrap();
            heard.push((languages_of(&clip), languages_of(&card)));
        }
        let silent = encode_clip(&sample(&dir, PICTURE, &[]), &clip, 4.0, 1.0, 0, None).await;
        let silent_tracks = languages_of(&clip);
        std::fs::remove_dir_all(&dir).unwrap();

        silent.unwrap();
        assert!(silent_tracks.is_empty());
        for (i, (clip, card)) in heard.iter().enumerate() {
            assert_eq!(clip, card);
            assert_eq!(clip.len(), 1);
            assert_eq!(clip[0], languages_of_tag(LANGUAGES[i]));
        }
    }

    /// First and last second with something bright in the picture.
    fn lit_span(clip: &std::path::Path) -> Option<(f64, f64)> {
        const FPS: f64 = 10.0;
        const SIZE: (usize, usize) = (160, 90);
        let out = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-i"])
            .arg(clip)
            .args(["-vf", &format!("fps={FPS},scale={}:{}", SIZE.0, SIZE.1)])
            .args(["-f", "rawvideo", "-pix_fmt", "gray", "-"])
            .output()
            .unwrap();
        let lit: Vec<usize> = out
            .stdout
            .chunks(SIZE.0 * SIZE.1)
            .enumerate()
            .filter(|(_, frame)| frame.iter().any(|&p| p > 128))
            .map(|(i, _)| i)
            .collect();
        Some((*lit.first()? as f64 / FPS, *lit.last()? as f64 / FPS))
    }

    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn burned_lines_keep_their_time() {
        let dir = std::env::temp_dir().join(format!("pw-burn-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let (clip, path) = (dir.join("clip.mp4"), dir.join("it's [pl], 1.vtt"));
        let cue = "WEBVTT\n\n00:00:05.000 --> 00:00:06.000\n<i>Zażółć gęślą jaźń</i>\n";
        std::fs::write(&path, cue).unwrap();
        let src = sample(&dir, DARK, &[]);
        // clip start, shift by hand, expected second of the line in the clip
        let cases = [
            (4.0, 0.0, 1.0),
            (4.0, 0.5, 1.5),
            (4.5, -0.3, 0.2),
            (1.0, 0.0, 4.0),
        ];
        let mut seen = Vec::new();
        for (start, shift, _) in cases {
            let subs = BurnedSubs {
                path: path.clone(),
                shift,
            };
            encode_clip(&src, &clip, start, 6.0, 0, Some(&subs))
                .await
                .unwrap();
            seen.push(lit_span(&clip));
        }
        encode_clip(&src, &clip, 4.0, 2.0, 0, None).await.unwrap();
        let plain = lit_span(&clip);
        let left = std::fs::read_dir(&dir).unwrap().count();
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(plain, None);
        assert_eq!(left, 3, "sample, subtitles and clip");
        for ((_, _, from), span) in cases.iter().zip(&seen) {
            let (first, last) = span.expect("no line in the clip");
            assert!((first - from).abs() < 0.15, "{seen:?}");
            assert!((last - from - 0.9).abs() < 0.15, "{seen:?}");
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn hdr_becomes_ordinary_full_hd() {
        let dir = std::env::temp_dir().join(format!("pw-hdr-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let (src, clip) = (dir.join("hdr.mp4"), dir.join("clip.mp4"));
        let made = std::process::Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=3840x1744:d=1",
            ])
            .args(["-pix_fmt", "yuv420p", "-preset", "ultrafast"])
            .args([
                "-x264-params",
                "colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc",
            ])
            .arg(&src)
            .status()
            .unwrap();
        assert!(made.success());
        let source_is_hdr = is_hdr(&src).await;
        let done = encode_clip(&src, &clip, 0.0, 1.0, 0, None).await;
        let clip_is_hdr = is_hdr(&clip).await;
        let size = std::process::Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-show_entries",
                "stream=width,height",
                "-of",
                "csv=p=0",
            ])
            .arg(&clip)
            .output()
            .unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        done.unwrap();
        assert!(source_is_hdr);
        assert!(!clip_is_hdr);
        assert_eq!(String::from_utf8_lossy(&size.stdout).trim(), "1920,872");
    }

    fn languages_of_tag(tag: &str) -> String {
        crate::lang::canon_lang_code(tag).unwrap_or(tag).to_string()
    }
}

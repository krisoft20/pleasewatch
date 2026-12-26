use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::{Condvar, Mutex, Once, OnceLock};
use std::thread::available_parallelism;
use std::time::{Duration, Instant};

pub const PGSRIP_BIN: &str = "pgsrip";
pub const TESSERACT_BIN: &str = "tesseract";

/// Longest one run of these programs may take before its whole process group
/// (pgsrip's tesseract children included) is killed. A tesseract run once hung
/// on a single subtitle frame for 47 minutes and held up every download behind
/// it. Programs not listed, such as remux and transcode, run without a limit:
/// a 4K remux can take hours.
const JOB_LIMITS: &[(&str, Duration)] = &[
    (PGSRIP_BIN, Duration::from_secs(20 * 60)),
    (crate::subs::ALASS_BIN, Duration::from_secs(15 * 60)),
    (crate::subs::FFSUBSYNC_BIN, Duration::from_secs(15 * 60)),
    (crate::subs::WHISPER_SYNC_BIN, Duration::from_secs(45 * 60)),
];
/// How often a limited job is checked for having finished.
const JOB_LIMIT_POLL: Duration = Duration::from_millis(500);

/// Makes ffmpeg write its position to stdout as `key=value` lines.
const POSITION_ARGS: [&str; 3] = ["-progress", "pipe:1", "-nostats"];
const POSITION_KEY: &str = "out_time_us=";
/// The most reported before ffmpeg has ended: `+faststart` moves the whole file once more.
const RUNNING_SHARE_MAX: f64 = 0.99;

static FFMPEG_FREE: Mutex<u32> = Mutex::new(0);
static FFMPEG_CV: Condvar = Condvar::new();
static FFMPEG_INIT: Once = Once::new();

#[derive(Debug, Clone, Serialize)]
pub struct ProcessingJob {
    pub id: String,
    pub operation: String,
    pub source: String,
    pub started_at: String,
    pub state: String,
}

static PROCESSING_JOBS: Mutex<Vec<ProcessingJob>> = Mutex::new(Vec::new());

pub fn list_processing_jobs() -> Vec<ProcessingJob> {
    PROCESSING_JOBS
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}

pub fn register_job(job: ProcessingJob) {
    if let Ok(mut g) = PROCESSING_JOBS.lock() {
        g.push(job);
    }
}

pub fn update_job_state(id: &str, state: &str) {
    if let Ok(mut g) = PROCESSING_JOBS.lock() {
        if let Some(j) = g.iter_mut().find(|j| j.id == id) {
            j.state = state.to_string();
        }
    }
}

pub fn unregister_job(id: &str) {
    if let Ok(mut g) = PROCESSING_JOBS.lock() {
        g.retain(|j| j.id != id);
    }
}

/// Jobs that run at the same time.
pub fn slot_count() -> u32 {
    std::env::var("FFMPEG_SLOTS")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(2)
        .max(1)
}

fn ffmpeg_slots() {
    FFMPEG_INIT.call_once(|| {
        let cpus = available_parallelism().map(|n| n.get()).unwrap_or(2);
        let slots = slot_count();
        *FFMPEG_FREE.lock().unwrap_or_else(|e| e.into_inner()) = slots;
        crate::pi!("[ffmpeg] throttle: {slots} slots ({cpus} cpus, 2 reserved for streaming)");
    });
}

fn load_avg_1m() -> f64 {
    #[cfg(unix)]
    unsafe {
        let mut avg = [0.0f64; 3];
        if libc::getloadavg(avg.as_mut_ptr(), 3) == 3 {
            return avg[0];
        }
    }
    0.0
}

pub fn smart_threads() -> u32 {
    let total = available_parallelism()
        .map(|n| n.get() as i32)
        .unwrap_or(4)
        .max(2);
    let reserve = 2;
    let usable = (total - reserve).max(1);
    let busy = load_avg_1m().ceil() as i32;
    let idle = (usable - busy).max(0);
    let polite_cap = (usable / 2).max(1);
    let budget = idle.min(polite_cap).max(1);
    budget.min(usable).max(1) as u32
}

pub fn throttled(cmd: Command) -> std::io::Result<Output> {
    let op = cmd.get_program().to_string_lossy().into_owned();
    let src = cmd
        .get_args()
        .filter_map(|a| a.to_str())
        .find(|a| !a.starts_with('-') && std::path::Path::new(a).exists())
        .unwrap_or("?")
        .to_string();
    throttled_tracked(cmd, Some((&op, &src)))
}

fn job_limit(cmd: &Command) -> Option<Duration> {
    let program = Path::new(cmd.get_program())
        .file_name()?
        .to_string_lossy()
        .into_owned();
    JOB_LIMITS
        .iter()
        .find(|(name, _)| *name == program)
        .map(|(_, limit)| *limit)
}

/// Reads a pipe to its end in the background, so a full pipe cannot stall the program.
fn drain(mut pipe: impl Read + Send + 'static) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = pipe.read_to_end(&mut buf);
        buf
    })
}

fn drained(pipe: Option<std::thread::JoinHandle<Vec<u8>>>) -> Vec<u8> {
    pipe.and_then(|p| p.join().ok()).unwrap_or_default()
}

/// Like Command::output, but hands over each line of stdout as it comes instead of keeping it.
fn output_by_line(cmd: &mut Command, on_line: &mut dyn FnMut(&str)) -> std::io::Result<Output> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stderr = child.stderr.take().map(drain);
    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            on_line(&line);
        }
    }
    Ok(Output {
        status: child.wait()?,
        stdout: Vec::new(),
        stderr: drained(stderr),
    })
}

/// Like Command::output, but kills the program and everything it started once
/// it runs past `limit`.
fn output_within(cmd: &mut Command, limit: Duration) -> std::io::Result<Output> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn()?;
    let stdout = child.stdout.take().map(drain);
    let stderr = child.stderr.take().map(drain);
    let deadline = Instant::now() + limit;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            #[cfg(unix)]
            unsafe {
                libc::kill(-(child.id() as i32), libc::SIGKILL);
            }
            let _ = child.kill();
            let _ = child.wait();
            let _ = (drained(stdout), drained(stderr));
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                format!("stopped after its {}s limit", limit.as_secs()),
            ));
        }
        std::thread::sleep(JOB_LIMIT_POLL);
    };
    Ok(Output {
        status,
        stdout: drained(stdout),
        stderr: drained(stderr),
    })
}

pub fn throttled_tracked(cmd: Command, info: Option<(&str, &str)>) -> std::io::Result<Output> {
    throttled_by_line(cmd, info, None)
}

/// Runs ffmpeg on `source` and reports the share of its `duration_secs` already done.
/// `cmd` has to contain POSITION_ARGS.
fn throttled_shared(
    cmd: Command,
    operation: &str,
    source: &Path,
    duration_secs: i64,
    on_share: &mut dyn FnMut(f64),
) -> std::io::Result<Output> {
    let mut on_line = |line: &str| {
        if let Some(share) = share_done(line, duration_secs) {
            on_share(share);
        }
    };
    let source = source.display().to_string();
    throttled_by_line(cmd, Some((operation, &source)), Some(&mut on_line))
}

/// Share from one line written with POSITION_ARGS. None for other lines, for a position
/// not known yet and for a video of unknown length.
fn share_done(line: &str, duration_secs: i64) -> Option<f64> {
    let micros: f64 = line.strip_prefix(POSITION_KEY)?.trim().parse().ok()?;
    (duration_secs > 0).then(|| (micros / 1e6 / duration_secs as f64).clamp(0.0, RUNNING_SHARE_MAX))
}

fn throttled_by_line(
    mut cmd: Command,
    info: Option<(&str, &str)>,
    mut on_line: Option<&mut dyn FnMut(&str)>,
) -> std::io::Result<Output> {
    ffmpeg_slots();
    let limit = job_limit(&cmd);
    #[cfg(unix)]
    unsafe {
        use std::os::unix::process::CommandExt;
        let total = available_parallelism().map(|n| n.get()).unwrap_or(2);
        let stream_reserved = 2usize.min(total.saturating_sub(1));
        let ffmpeg_cores = total.saturating_sub(stream_reserved).max(1);
        cmd.pre_exec(move || {
            libc::setpriority(libc::PRIO_PROCESS, 0, 15);
            let mut set: libc::cpu_set_t = std::mem::zeroed();
            libc::CPU_ZERO(&mut set);
            for cpu in 0..ffmpeg_cores {
                libc::CPU_SET(cpu, &mut set);
            }
            libc::sched_setaffinity(0, std::mem::size_of_val(&set), &set);
            Ok(())
        });
    }

    let job_id = info.map(|(operation, source)| {
        let id = uuid::Uuid::new_v4().to_string();
        register_job(ProcessingJob {
            id: id.clone(),
            operation: operation.to_string(),
            source: source.to_string(),
            started_at: chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            state: "queued".to_string(),
        });
        let src_basename = std::path::Path::new(source)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(source);
        crate::pi!("[ffmpeg] job+ {operation} {src_basename}");
        id
    });

    let job_id_ref = job_id.clone();
    let mut run = move || -> std::io::Result<Output> {
        {
            let mut g = FFMPEG_FREE.lock().unwrap_or_else(|e| e.into_inner());
            while *g == 0 {
                g = FFMPEG_CV.wait(g).unwrap_or_else(|e| e.into_inner());
            }
            *g -= 1;
        }
        if let Some(ref id) = job_id_ref {
            update_job_state(id, "running");
        }
        let out = match (limit, on_line.take()) {
            (Some(limit), _) => output_within(&mut cmd, limit),
            (None, Some(on_line)) => output_by_line(&mut cmd, on_line),
            (None, None) => cmd.output(),
        };
        if let Err(e) = &out {
            if e.kind() == std::io::ErrorKind::TimedOut {
                crate::pe!("[ffmpeg] {} {e}", cmd.get_program().to_string_lossy());
            }
        }
        {
            let mut g = FFMPEG_FREE.lock().unwrap_or_else(|e| e.into_inner());
            *g += 1;
            FFMPEG_CV.notify_one();
        }
        out
    };

    let out = if tokio::runtime::Handle::try_current().is_ok() {
        tokio::task::block_in_place(run)
    } else {
        run()
    };

    if let Some(id) = job_id {
        unregister_job(&id);
        crate::pi!(
            "[ffmpeg] job- {} active={}",
            id.chars().take(8).collect::<String>(),
            list_processing_jobs().len()
        );
    }
    out
}

#[derive(Debug)]
pub struct MediaProbe {
    pub duration_secs: i64,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub audio_tracks: Vec<AudioProbeTrack>,
    pub subtitle_tracks: Vec<SubtitleTrack>,
}

#[derive(Debug, Clone)]
pub struct AudioProbeTrack {
    pub language: String,
    pub title: String,
}

#[derive(Debug, Clone)]
pub struct SubtitleTrack {
    pub index: u32,
    pub language: String,
    pub label: String,
    pub codec: String,
    pub forced: bool,
    pub hearing_impaired: bool,
}

pub fn probe_media(path: &Path) -> Result<MediaProbe, String> {
    let mut cmd = Command::new("ffprobe");
    cmd.args([
        "-v",
        "quiet",
        "-print_format",
        "json",
        "-show_format",
        "-show_streams",
    ])
    .arg(path);
    let out = throttled(cmd).map_err(|e| format!("ffprobe spawn: {e}"))?;

    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }

    let parsed: FfprobeOut =
        serde_json::from_slice(&out.stdout).map_err(|e| format!("parse ffprobe: {e}"))?;

    let duration_secs = parsed
        .format
        .duration
        .and_then(|d| d.parse::<f64>().ok())
        .map(|d| d as i64)
        .unwrap_or(0);

    let video_codec = parsed
        .streams
        .iter()
        .find(|s| s.codec_type == "video")
        .and_then(|s| s.codec_name.clone());

    let audio_codec = parsed
        .streams
        .iter()
        .find(|s| s.codec_type == "audio")
        .and_then(|s| s.codec_name.clone());

    let mkv = mkv_track_meta(path);
    let audio_tracks: Vec<AudioProbeTrack> = parsed
        .streams
        .iter()
        .filter(|s| s.codec_type == "audio")
        .map(|s| {
            let meta = mkv.get(&s.index);
            let title = stream_title(s, meta);
            let language = stream_lang(s, meta, title.as_deref()).unwrap_or_else(|| "und".into());
            if stream_tag_lang(s).is_none() && language != "und" {
                crate::pi!(
                    "[ffmpeg] audio track {} lang {language} from mkv/title",
                    s.index
                );
            }
            AudioProbeTrack {
                language,
                title: title.unwrap_or_default(),
            }
        })
        .collect();

    let subtitle_tracks: Vec<SubtitleTrack> = parsed
        .streams
        .iter()
        .filter(|s| s.codec_type == "subtitle")
        .filter(|s| {
            let codec = s.codec_name.as_deref().unwrap_or("");
            is_text_sub(codec) || is_pgs_sub(codec)
        })
        .map(|s| {
            let meta = mkv.get(&s.index);
            let title = stream_title(s, meta);
            let lang = stream_lang(s, meta, title.as_deref()).unwrap_or_else(|| "und".into());
            if stream_tag_lang(s).is_none() && lang != "und" {
                crate::pi!(
                    "[ffmpeg] subtitle track {} lang {lang} from mkv/title",
                    s.index
                );
            }
            let label = title.unwrap_or_else(|| lang_name(&lang).to_string());
            SubtitleTrack {
                index: s.index,
                language: lang,
                label,
                codec: s.codec_name.clone().unwrap_or_default(),
                forced: s.disposition.forced > 0 || meta.and_then(|m| m.forced).unwrap_or(false),
                hearing_impaired: s.disposition.hearing_impaired > 0
                    || meta.and_then(|m| m.hearing_impaired).unwrap_or(false),
            }
        })
        .collect();

    Ok(MediaProbe {
        duration_secs,
        video_codec,
        audio_codec,
        audio_tracks,
        subtitle_tracks,
    })
}

pub fn fmt_sub_label(track: &SubtitleTrack) -> String {
    let base = if track.label.is_empty() || crate::lang::looks_like_raw_code(&track.label) {
        lang_name(&track.language).to_string()
    } else {
        track.label.clone()
    };

    if track.forced {
        return format!("{base} (Forced)");
    }
    if track.hearing_impaired {
        return format!("{base} (SDH)");
    }
    base
}

fn is_browser_safe_audio(codec: &str) -> bool {
    matches!(codec, "aac" | "mp3" | "opus" | "flac" | "vorbis")
}

fn is_browser_safe_video(codec: &str) -> bool {
    matches!(codec, "h264" | "hevc" | "h265" | "av1")
}

pub fn extract_all_subtitles(
    input: &Path,
    tracks: &[SubtitleTrack],
    subs_dir: &Path,
) -> Vec<(usize, std::path::PathBuf)> {
    if tracks.is_empty() {
        return vec![];
    }
    let _ = std::fs::create_dir_all(subs_dir);

    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-y",
        "-analyzeduration",
        "1000000",
        "-probesize",
        "1000000",
        "-i",
    ])
    .arg(input);

    let mut outputs = Vec::new();
    for (i, track) in tracks.iter().enumerate() {
        let out_path = subs_dir.join(format!("{}_{}.vtt", track.language, track.index));
        cmd.args(["-map", &format!("0:{}", track.index)]);
        cmd.args(["-c:s", "webvtt"]);
        cmd.arg(&out_path);
        outputs.push((i, out_path));
    }

    if let Err(e) = throttled(cmd) {
        crate::pe!("[ffmpeg] sub extract spawn failed: {e}");
        return vec![];
    }

    outputs
        .into_iter()
        .filter(|(_, p)| std::fs::metadata(p).map(|m| m.len() > 100).unwrap_or(false))
        .inspect(|(_, p)| {
            clean_pipe_breaks(p);
            strip_bidi_marks(p);
        })
        .collect()
}

/// `on_share` gets the share done, 0 to 1.
pub fn remux_to_mp4(
    input: &Path,
    output: &Path,
    on_share: &mut dyn FnMut(f64),
) -> Result<(), String> {
    if let Some(parent) = output.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let probe = probe_media(input).ok();
    let vcodec = probe
        .as_ref()
        .and_then(|p| p.video_codec.clone())
        .unwrap_or_default();
    let acodec = probe
        .as_ref()
        .and_then(|p| p.audio_codec.clone())
        .unwrap_or_default();

    if !is_browser_safe_video(&vcodec) {
        crate::pe!("[ffmpeg] video '{vcodec}' not browser-safe, going full transcode");
        return transcode_to_mp4(input, output, on_share);
    }

    let threads = smart_threads().to_string();
    let duration_secs = probe.as_ref().map_or(0, |p| p.duration_secs);
    let mut cmd = Command::new("ffmpeg");
    cmd.args(POSITION_ARGS);
    cmd.args([
        "-y",
        "-threads",
        &threads,
        "-analyzeduration",
        "1000000",
        "-probesize",
        "1000000",
        "-i",
    ])
    .arg(input)
    .args(["-map", "0:v:0", "-map", "0:a", "-c:v", "copy"]);
    if matches!(vcodec.as_str(), "hevc" | "h265") {
        cmd.args(["-tag:v", "hvc1"]);
    }
    if is_browser_safe_audio(&acodec) {
        crate::pe!("[ffmpeg] audio '{acodec}' is browser-safe, copying");
        cmd.args(["-c:a", "copy"]);
    } else {
        crate::pe!(
            "[ffmpeg] audio '{acodec}' not browser-safe, transcoding to aac (threads={threads})"
        );
        cmd.args([
            "-c:a", "aac", "-b:a", "192k", "-ac", "2", "-threads", &threads,
        ]);
    }
    add_audio_metadata(&mut cmd, probe.as_ref());
    cmd.args([
        "-max_muxing_queue_size",
        "1024",
        "-sn",
        "-movflags",
        "+faststart",
    ])
    .arg(output);

    let out = throttled_shared(cmd, "remux", input, duration_secs, on_share)
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    if stderr.contains("could not find tag")
        || stderr.contains("codec not currently supported")
        || stderr.contains("muxer does not support")
    {
        crate::pe!("[ffmpeg] copy failed, falling back to transcode");
        return transcode_to_mp4(input, output, on_share);
    }
    Err(format!("remux failed: {stderr}"))
}

fn transcode_to_mp4(
    input: &Path,
    output: &Path,
    on_share: &mut dyn FnMut(f64),
) -> Result<(), String> {
    if let Some(parent) = output.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let threads = smart_threads().to_string();
    let probe = probe_media(input).ok();
    crate::pe!(
        "[ffmpeg] transcode with -threads {threads} (load_avg_1m={:.2})",
        load_avg_1m()
    );
    let duration_secs = probe.as_ref().map_or(0, |p| p.duration_secs);
    let mut cmd = Command::new("ffmpeg");
    cmd.args(POSITION_ARGS)
        .args(["-y", "-threads", &threads, "-i"])
        .arg(input)
        .args([
            "-map",
            "0:v:0",
            "-map",
            "0:a",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "20",
            "-threads",
            &threads,
            "-c:a",
            "aac",
            "-b:a",
            "192k",
            "-ac",
            "2",
            "-sn",
            "-movflags",
            "+faststart",
        ]);
    add_audio_metadata(&mut cmd, probe.as_ref());
    cmd.arg(output);
    let out = throttled_shared(cmd, "transcode", input, duration_secs, on_share)
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).into_owned())
    }
}

pub fn is_text_sub(codec: &str) -> bool {
    matches!(
        codec,
        "subrip" | "srt" | "ass" | "ssa" | "webvtt" | "vtt" | "mov_text" | "text" | "microdvd"
    )
}

/// Languages tesseract has data for, from `tesseract --list-langs`, read once.
fn ocr_languages() -> &'static std::collections::HashSet<String> {
    static LANGS: OnceLock<std::collections::HashSet<String>> = OnceLock::new();
    LANGS.get_or_init(|| {
        let listed = Command::new(TESSERACT_BIN)
            .arg("--list-langs")
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        let langs: std::collections::HashSet<String> = listed
            .lines()
            .skip(1)
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty() && !l.contains(' '))
            .collect();
        crate::pi!("[ocr] tesseract languages: {langs:?}");
        langs
    })
}

/// Whether image subtitles in this language can be read with OCR here.
pub fn can_ocr(lang: &str) -> bool {
    crate::lang::ocr_code(lang).is_some_and(|code| ocr_languages().contains(code))
}

pub fn is_pgs_sub(codec: &str) -> bool {
    matches!(codec, "hdmv_pgs_subtitle" | "pgs" | "pgssub")
}

/// Copies image subtitle tracks into .sup files, reading the video once however
/// many tracks there are (a 4K film can be 60 GB).
pub fn extract_pgs_tracks(
    video: &Path,
    tracks: &[(u32, std::path::PathBuf)],
) -> Result<(), String> {
    if tracks.is_empty() {
        return Ok(());
    }
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-y", "-i"]).arg(video);
    for (track_index, dest_sup) in tracks {
        if let Some(parent) = dest_sup.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        cmd.args([
            "-map",
            &format!("0:{track_index}"),
            "-c:s",
            "copy",
            "-f",
            "sup",
        ])
        .arg(dest_sup);
    }
    let out = throttled(cmd).map_err(|e| format!("ffmpeg spawn: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    Ok(())
}

/// Seconds read before a seek point with the fast input seek, so the exact
/// seek that follows lands on a decoded frame.
const PRESEEK_SECS: f64 = 3.0;

fn run_cut(cmd: Command, what: &str) -> Result<(), String> {
    let out = throttled(cmd).map_err(|e| format!("{what}: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    Err(format!(
        "{what}: {}",
        stderr.lines().rev().take(4).collect::<Vec<_>>().join(" | ")
    ))
}

/// Opens `src` at `at` seconds. Returns the source time at which the filters start.
pub fn seek_args(cmd: &mut Command, src: &Path, at: f64) -> f64 {
    let fast = (at - PRESEEK_SECS).max(0.0);
    cmd.args(["-y", "-ss", &format!("{fast:.3}"), "-i"])
        .arg(src)
        .args(["-ss", &format!("{:.3}", at - fast)]);
    fast
}

/// Stream specifier of an audio track, numbered as in the player.
pub fn audio_map(track: u32) -> String {
    format!("0:a:{track}")
}

/// Cuts an audio track of `src` from `start` for `duration` seconds into an AAC file.
pub fn cut_audio(
    src: &Path,
    track: u32,
    start: f64,
    duration: f64,
    bitrate: &str,
    dest: &Path,
) -> Result<(), String> {
    let mut cmd = Command::new("ffmpeg");
    seek_args(&mut cmd, src, start);
    cmd.args([
        "-t",
        &format!("{duration:.3}"),
        "-map",
        &audio_map(track),
        "-vn",
        "-c:a",
        "aac",
        "-b:a",
        bitrate,
    ])
    .arg(dest);
    run_cut(cmd, "cut audio")
}

/// Saves the video frame at `at` seconds as a JPEG `height` pixels tall.
pub fn grab_frame(src: &Path, at: f64, height: u32, dest: &Path) -> Result<(), String> {
    let mut cmd = Command::new("ffmpeg");
    seek_args(&mut cmd, src, at);
    cmd.args([
        "-frames:v",
        "1",
        "-vf",
        &format!("scale=-2:{height}"),
        "-q:v",
        "4",
    ])
    .arg(dest);
    run_cut(cmd, "grab frame")
}

pub fn ocr_pgs_to_srt(sup: &Path, lang: &str) -> Result<std::path::PathBuf, String> {
    let mut cmd = Command::new(PGSRIP_BIN);
    cmd.args(["--language", lang, "--force"]).arg(sup);
    let out = throttled(cmd).map_err(|e| format!("pgsrip spawn: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !stdout.trim().is_empty() {
        crate::pe!("[pgsrip] stdout: {}", stdout.trim());
    }
    if !stderr.trim().is_empty() {
        crate::pe!("[pgsrip] stderr: {}", stderr.trim());
    }
    if !out.status.success() {
        return Err(format!("exit {}: {}", out.status, stderr.trim()));
    }
    let stem = sup.file_stem().and_then(|s| s.to_str()).unwrap_or("out");
    let parent = sup.parent().unwrap_or(Path::new("."));
    for name in [format!("{stem}.{lang}.srt"), format!("{stem}.srt")] {
        let p = parent.join(&name);
        if p.exists() {
            return Ok(p);
        }
    }
    if let Ok(rd) = std::fs::read_dir(parent) {
        let listing: Vec<String> = rd
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        return Err(format!("no srt; dir contents: {}", listing.join(", ")));
    }
    Err("no srt and dir unreadable".into())
}

pub fn convert_sub(src: &Path, dest: &Path, lang: &str) -> bool {
    let bytes = match std::fs::read(src) {
        Ok(b) => b,
        Err(_) => return false,
    };
    let utf8 = std::str::from_utf8(&bytes).is_ok();
    let microdvd = looks_like_microdvd(&bytes);
    let mpl2 = !microdvd && looks_like_mpl2(&bytes);
    let same_ext =
        src.extension().and_then(|e| e.to_str()) == dest.extension().and_then(|e| e.to_str());

    if utf8 && same_ext && !microdvd && !mpl2 {
        if std::fs::write(dest, &bytes).is_err() {
            return false;
        }
        clean_pipe_breaks(dest);
        strip_bidi_marks(dest);
        return true;
    }

    let charenc = if !utf8 {
        Some(charenc_for_lang(lang))
    } else {
        None
    };
    crate::pi!(
        "[ffmpeg] convert_sub lang={lang} utf8={utf8} microdvd={microdvd} mpl2={mpl2} charenc={charenc:?}"
    );

    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-y"]);
    if let Some(enc) = charenc {
        cmd.args(["-sub_charenc", enc]);
    }
    if microdvd {
        cmd.args(["-f", "microdvd"]);
    } else if mpl2 {
        cmd.args(["-f", "mpl2"]);
    }
    cmd.args(["-i"]).arg(src).arg(dest);
    let ok = throttled(cmd).map(|o| o.status.success()).unwrap_or(false);
    if !ok {
        crate::pe!(
            "[ffmpeg] convert_sub failed: {} -> {}",
            src.display(),
            dest.display()
        );
        return false;
    }
    clean_pipe_breaks(dest);
    strip_bidi_marks(dest);
    true
}

fn strip_bidi_marks(dest: &Path) {
    let Ok(content) = std::fs::read_to_string(dest) else {
        return;
    };
    if !content.contains("&lrm;") && !content.contains("&rlm;") {
        return;
    }
    let cleaned = content.replace("&lrm;", "").replace("&rlm;", "");
    let _ = std::fs::write(dest, cleaned);
}

fn clean_pipe_breaks(dest: &Path) {
    let Ok(content) = std::fs::read_to_string(dest) else {
        return;
    };
    if !content.contains('|') {
        return;
    }
    let chars: Vec<char> = content.chars().collect();
    let mut out = String::with_capacity(content.len());
    let n = chars.len();
    for i in 0..n {
        let c = chars[i];
        if c == '|' {
            let prev_nl = i > 0 && chars[i - 1] == '\n';
            let next_nl = i + 1 < n && chars[i + 1] == '\n';
            if !prev_nl && !next_nl {
                out.push('\n');
            }
        } else {
            out.push(c);
        }
    }
    let _ = std::fs::write(dest, out);
}

pub fn looks_like_microdvd(bytes: &[u8]) -> bool {
    let mut checked = 0;
    let mut start = 0usize;
    for i in 0..bytes.len() {
        if bytes[i] == b'\n' || i + 1 == bytes.len() {
            let end = if bytes[i] == b'\n' { i } else { i + 1 };
            let line = trim_ascii(&bytes[start..end]);
            if !line.is_empty() {
                if line_is_microdvd(line) {
                    return true;
                }
                checked += 1;
                if checked >= 6 {
                    return false;
                }
            }
            start = i + 1;
        }
    }
    false
}

pub fn looks_like_mpl2(bytes: &[u8]) -> bool {
    let mut checked = 0;
    let mut start = 0usize;
    for i in 0..bytes.len() {
        if bytes[i] == b'\n' || i + 1 == bytes.len() {
            let end = if bytes[i] == b'\n' { i } else { i + 1 };
            let line = trim_ascii(&bytes[start..end]);
            if !line.is_empty() {
                if line_is_mpl2(line) {
                    return true;
                }
                checked += 1;
                if checked >= 6 {
                    return false;
                }
            }
            start = i + 1;
        }
    }
    false
}

fn line_is_mpl2(line: &[u8]) -> bool {
    if line.first() != Some(&b'[') {
        return false;
    }
    let mut i = 1;
    while i < line.len() && line[i].is_ascii_digit() {
        i += 1;
    }
    if i == 1 || line.get(i) != Some(&b']') {
        return false;
    }
    i += 1;
    if line.get(i) != Some(&b'[') {
        return false;
    }
    let s2 = i + 1;
    let mut j = s2;
    while j < line.len() && line[j].is_ascii_digit() {
        j += 1;
    }
    j != s2 && line.get(j) == Some(&b']')
}

fn trim_ascii(s: &[u8]) -> &[u8] {
    let lead = s
        .iter()
        .position(|&b| b != b' ' && b != b'\t' && b != b'\r')
        .unwrap_or(s.len());
    let tail_off = s[lead..]
        .iter()
        .rposition(|&b| b != b' ' && b != b'\t' && b != b'\r')
        .map(|n| n + 1)
        .unwrap_or(0);
    &s[lead..lead + tail_off]
}

fn line_is_microdvd(line: &[u8]) -> bool {
    if line.first() != Some(&b'{') {
        return false;
    }
    let mut i = 1;
    while i < line.len() && line[i].is_ascii_digit() {
        i += 1;
    }
    if i == 1 || line.get(i) != Some(&b'}') {
        return false;
    }
    i += 1;
    if line.get(i) != Some(&b'{') {
        return false;
    }
    let s2 = i + 1;
    let mut j = s2;
    while j < line.len() && line[j].is_ascii_digit() {
        j += 1;
    }
    j != s2 && line.get(j) == Some(&b'}')
}

pub fn charenc_for_lang(lang: &str) -> &'static str {
    match lang {
        "pol" | "pl" | "ces" | "cze" | "cs" | "slk" | "slo" | "sk" | "hun" | "hu" | "hrv"
        | "hr" | "scc" | "ron" | "rum" | "ro" => "cp1250",
        "rus" | "ru" | "ukr" | "uk" | "bul" | "bg" | "srp" | "sr" | "bel" | "be" => "cp1251",
        "ell" | "gre" | "el" => "cp1253",
        "tur" | "tr" => "cp1254",
        "heb" | "he" | "iw" => "cp1255",
        "ara" | "ar" => "cp1256",
        "tha" | "th" => "cp874",
        "vie" | "vi" => "cp1258",
        "jpn" | "ja" => "shift_jis",
        "kor" | "ko" => "euc-kr",
        "chi" | "zho" | "zh" => "gb18030",
        _ => "cp1252",
    }
}

fn lang_name(code: &str) -> String {
    crate::lang::lang_name(code)
}

#[derive(Deserialize)]
struct FfprobeOut {
    streams: Vec<FfprobeStream>,
    format: FfprobeFormat,
}

#[derive(Deserialize)]
struct FfprobeStream {
    index: u32,
    codec_type: String,
    codec_name: Option<String>,
    #[serde(default)]
    tags: HashMap<String, String>,
    #[serde(default)]
    disposition: StreamDisposition,
}

#[derive(Deserialize, Default)]
struct StreamDisposition {
    #[serde(default)]
    forced: i32,
    #[serde(default)]
    hearing_impaired: i32,
}

#[derive(Deserialize)]
struct FfprobeFormat {
    duration: Option<String>,
}

#[derive(Default)]
struct MkvTrackMeta {
    language: Option<String>,
    title: Option<String>,
    forced: Option<bool>,
    hearing_impaired: Option<bool>,
}

fn add_audio_metadata(cmd: &mut Command, probe: Option<&MediaProbe>) {
    let Some(probe) = probe else { return };
    for (i, track) in probe.audio_tracks.iter().enumerate() {
        if track.language != "und" && !track.language.is_empty() {
            cmd.arg(format!("-metadata:s:a:{i}"))
                .arg(format!("language={}", track.language));
        }
        if !track.title.is_empty() && !crate::lang::looks_like_raw_code(&track.title) {
            cmd.arg(format!("-metadata:s:a:{i}"))
                .arg(format!("title={}", track.title));
        }
    }
}

fn stream_title(s: &FfprobeStream, meta: Option<&MkvTrackMeta>) -> Option<String> {
    tag_value(&s.tags, "title")
        .or_else(|| tag_value(&s.tags, "track_name"))
        .or_else(|| meta.and_then(|m| m.title.clone()))
        .filter(|v| !v.eq_ignore_ascii_case("unknown"))
}

fn stream_lang(
    s: &FfprobeStream,
    meta: Option<&MkvTrackMeta>,
    title: Option<&str>,
) -> Option<String> {
    stream_tag_lang(s)
        .or_else(|| meta.and_then(|m| m.language.clone()))
        .or_else(|| {
            title
                .and_then(crate::lang::lang_code_from_label)
                .map(str::to_string)
        })
}

fn stream_tag_lang(s: &FfprobeStream) -> Option<String> {
    tag_value(&s.tags, "language")
        .and_then(|v| clean_lang(&v))
        .or_else(|| tag_value(&s.tags, "language_ietf").and_then(|v| clean_lang(&v)))
        .or_else(|| tag_value(&s.tags, "language-ietf").and_then(|v| clean_lang(&v)))
}

fn tag_value(tags: &HashMap<String, String>, key: &str) -> Option<String> {
    tags.iter()
        .find(|(k, v)| k.eq_ignore_ascii_case(key) && !v.trim().is_empty())
        .map(|(_, v)| v.trim().to_string())
}

fn clean_lang(raw: &str) -> Option<String> {
    crate::lang::canon_lang_code(raw)
        .map(str::to_string)
        .or_else(|| {
            let v = raw.trim();
            if v.is_empty() || v.eq_ignore_ascii_case("und") || v.eq_ignore_ascii_case("unknown") {
                None
            } else {
                Some(v.to_lowercase())
            }
        })
}

fn mkv_track_meta(path: &Path) -> HashMap<u32, MkvTrackMeta> {
    if path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| !e.eq_ignore_ascii_case("mkv"))
        .unwrap_or(true)
    {
        return HashMap::new();
    }

    let out = match Command::new("mkvmerge").args(["-J"]).arg(path).output() {
        Ok(o) if o.status.success() => o,
        _ => return HashMap::new(),
    };
    let v: serde_json::Value = match serde_json::from_slice(&out.stdout) {
        Ok(v) => v,
        Err(_) => return HashMap::new(),
    };

    let mut out = HashMap::new();
    let Some(tracks) = v.get("tracks").and_then(|x| x.as_array()) else {
        return out;
    };
    for t in tracks {
        let Some(id) = t.get("id").and_then(|x| x.as_u64()).map(|x| x as u32) else {
            continue;
        };
        let props = t.get("properties").unwrap_or(&serde_json::Value::Null);
        let title = json_str(props, "track_name");
        let language = json_str(props, "language_ietf")
            .and_then(|v| clean_lang(&v))
            .or_else(|| json_str(props, "language").and_then(|v| clean_lang(&v)))
            .or_else(|| {
                title
                    .as_deref()
                    .and_then(crate::lang::lang_code_from_label)
                    .map(str::to_string)
            });
        let forced = json_bool(props, "forced_track");
        let hearing_impaired = json_bool(props, "hearing_impaired");
        out.insert(
            id,
            MkvTrackMeta {
                language,
                title,
                forced,
                hearing_impaired,
            },
        );
    }
    out
}

fn json_str(v: &serde_json::Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(|x| x.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn json_bool(v: &serde_json::Value, key: &str) -> Option<bool> {
    v.get(key).and_then(|x| x.as_bool())
}

#[cfg(test)]
mod job_limit_tests {
    use super::*;

    /// A shell that starts a child which outlives the limit, like pgsrip's tesseract.
    fn sleeper(secs: u32) -> Command {
        if cfg!(windows) {
            let mut c = Command::new("powershell");
            c.args(["-NoProfile", "-Command", &format!("Start-Sleep {secs}")]);
            c
        } else {
            let mut c = Command::new("sh");
            c.args(["-c", &format!("sleep {secs} & wait")]);
            c
        }
    }

    #[test]
    fn av1_is_copied_and_old_codecs_are_not() {
        for codec in ["h264", "hevc", "av1"] {
            assert!(is_browser_safe_video(codec), "{codec}");
        }
        for codec in ["mpeg2video", "mpeg4", "vc1", ""] {
            assert!(!is_browser_safe_video(codec), "{codec}");
        }
    }

    #[test]
    fn a_job_past_its_limit_is_stopped() {
        let started = Instant::now();
        let err = output_within(&mut sleeper(30), Duration::from_secs(1)).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::TimedOut);
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{:?}",
            started.elapsed()
        );
    }

    #[test]
    fn a_job_within_its_limit_returns_its_output() {
        let mut cmd = if cfg!(windows) {
            let mut c = Command::new("cmd");
            c.args(["/C", "echo hi"]);
            c
        } else {
            let mut c = Command::new("sh");
            c.args(["-c", "echo hi"]);
            c
        };
        let out = output_within(&mut cmd, Duration::from_secs(20)).unwrap();
        assert!(out.status.success());
        assert!(String::from_utf8_lossy(&out.stdout).contains("hi"));
    }

    #[test]
    fn only_listed_programs_have_a_limit() {
        assert!(job_limit(&Command::new(PGSRIP_BIN)).is_some());
        assert!(job_limit(&Command::new("/usr/local/bin/alass")).is_some());
        assert!(job_limit(&Command::new("ffmpeg")).is_none());
    }
}

#[cfg(test)]
mod share_tests {
    use super::*;

    #[test]
    fn share_comes_from_the_position_line() {
        assert_eq!(share_done("out_time_us=30000000", 120), Some(0.25));
        assert_eq!(share_done("out_time_us=-40000", 120), Some(0.0));
        assert_eq!(
            share_done("out_time_us=130000000", 120),
            Some(RUNNING_SHARE_MAX)
        );
        assert_eq!(share_done("out_time_us=N/A", 120), None);
        assert_eq!(share_done("out_time_us=30000000", 0), None);
        assert_eq!(share_done("speed=1.2x", 120), None);
    }

    /// Needs ffmpeg. An old codec, so the whole video is encoded again.
    #[test]
    #[ignore]
    fn conversion_reports_growing_shares() {
        let dir = std::env::temp_dir().join(format!("pw-share-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let (src, dest) = (dir.join("old.mkv"), dir.join("new.mp4"));
        let made = Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=1280x720:r=25:d=60",
            ])
            .args([
                "-f",
                "lavfi",
                "-i",
                "sine=d=60",
                "-c:v",
                "mpeg4",
                "-c:a",
                "ac3",
            ])
            .arg(&src)
            .status()
            .unwrap();
        assert!(made.success());

        let mut shares = Vec::new();
        let done = remux_to_mp4(&src, &dest, &mut |share| shares.push(share));
        let probe = probe_media(&dest);
        std::fs::remove_dir_all(&dir).unwrap();

        done.unwrap();
        println!("{shares:.2?}");
        assert_eq!(probe.unwrap().video_codec.as_deref(), Some("h264"));
        assert!(shares.len() > 2, "{shares:?}");
        assert!(shares.is_sorted(), "{shares:?}");
        assert_eq!(shares.last(), Some(&RUNNING_SHARE_MAX));
    }
}

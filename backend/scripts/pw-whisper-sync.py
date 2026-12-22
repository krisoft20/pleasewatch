#!/usr/bin/env python3
"""Line up a subtitle file with the speech in a video.

Transcribes the whole audio with faster-whisper (word timestamps), finds each
cue's word trigrams in it, keeps the longest chain of matches that moves forward
in both the subtitles and the audio, and moves every cue by the median offset of
the anchors around it. That follows any constant offset (a missing recap), frame
rate drift and the jumps a different cut leaves at ad breaks.

Exit codes: 0 written, 4 the subtitles are not in the spoken language,
6 too few lines found, 7 the result would put fewer spoken words on screen
than the input (nothing written). The caller falls back on anything but 0.

usage: pw-whisper-sync <video> <in.srt> <out.srt> [lang] [transcript-cache.json]
"""
import sys, re, json, os, bisect, statistics, unicodedata

MODEL = os.environ.get("PW_WHISPER_MODEL", "tiny")
THREADS = int(os.environ.get("PW_WHISPER_THREADS", "2"))
MAX_SHIFT = 900.0  # seconds a cue may be off; a missing recap or a different cut
MAX_REPEATS = 4  # a trigram heard more often than this says nothing about where
NEIGHBOURS = 4  # anchors on each side used for the local median
OUTLIER = 1.5  # seconds an anchor may differ from its neighbours' median
MIN_FOUND = 0.15  # share of cues that must be found in the audio
PAD = 0.15  # seconds around a cue that still count as on screen
CACHE_VERSION = 1
# exit codes, read by subs.rs (WHISPER_EXIT_*)
EXIT_OTHER_LANGUAGE = 4
EXIT_TOO_FEW = 6
EXIT_ALREADY_RIGHT = 7

try:
    import srt
except ImportError as e:
    print(f"[pw-whisper] missing dep: {e}", file=sys.stderr)
    sys.exit(127)

if len(sys.argv) < 4:
    print(__doc__, file=sys.stderr)
    sys.exit(2)

video, in_path, out_path = sys.argv[1:4]
lang = sys.argv[4] if len(sys.argv) > 4 and sys.argv[4] not in ("", "und") else None
cache = sys.argv[5] if len(sys.argv) > 5 else None

with open(in_path, encoding="utf-8", errors="replace") as f:
    subs = list(srt.parse(f.read(), ignore_errors=True))
if len(subs) < 20:
    print("[pw-whisper] too few cues", file=sys.stderr)
    sys.exit(3)


def norm_words(text):
    text = re.sub(r"<[^>]+>|\{[^}]*\}", " ", text)
    text = unicodedata.normalize("NFKD", text.lower())
    text = "".join(c for c in text if not unicodedata.combining(c))
    return re.findall(r"[^\W_]+", text.replace("'", "").replace("’", ""))


def transcribe():
    if cache and os.path.exists(cache):
        with open(cache, encoding="utf-8") as f:
            data = json.load(f)
        if data.get("v") == CACHE_VERSION and data.get("size") == os.path.getsize(video):
            return data
    from faster_whisper import WhisperModel

    model = WhisperModel(MODEL, compute_type="int8", cpu_threads=THREADS)
    segs, info = model.transcribe(
        video,
        vad_filter=True,
        beam_size=1,
        word_timestamps=True,
        condition_on_previous_text=False,
    )
    words = []
    for s in segs:
        for w in s.words or []:
            for piece in norm_words(w.word):
                words.append([round(w.start, 3), piece])
    data = {"v": CACHE_VERSION, "size": os.path.getsize(video), "lang": info.language, "words": words}
    if cache:
        try:
            tmp = cache + ".tmp"
            with open(tmp, "w", encoding="utf-8") as f:
                json.dump(data, f)
            os.replace(tmp, cache)
        except OSError as e:
            print(f"[pw-whisper] cache write failed: {e}", file=sys.stderr)
    return data


data = transcribe()
heard = data["words"]
print(f"[pw-whisper] audio language {data['lang']}, {len(heard)} words heard")
ISO1 = {"eng": "en", "pol": "pl", "ger": "de", "deu": "de", "spa": "es", "fre": "fr",
        "fra": "fr", "ita": "it", "por": "pt", "rus": "ru", "jpn": "ja", "dut": "nl",
        "nld": "nl", "swe": "sv"}
if lang and data["lang"] and ISO1.get(lang.lower(), lang.lower()[:2]) != data["lang"].lower():
    print(f"[pw-whisper] subtitles are {lang}, audio is {data['lang']}", file=sys.stderr)
    sys.exit(EXIT_OTHER_LANGUAGE)
if len(heard) < 200:
    print("[pw-whisper] too little speech heard", file=sys.stderr)
    sys.exit(5)

# index of word trigrams heard -> times
tri = {}
for i in range(len(heard) - 2):
    tri.setdefault((heard[i][1], heard[i + 1][1], heard[i + 2][1]), []).append(heard[i][0])
heard_times = sorted(w[0] for w in heard)


def on_screen(cues):
    """Share of spoken words that fall inside a cue."""
    spans = sorted((c.start.total_seconds(), c.end.total_seconds()) for c in cues)
    starts = [a for a, _ in spans]
    reach, r = [], float("-inf")
    for _, b in spans:
        r = max(r, b)
        reach.append(r)
    on = 0
    for t in heard_times:
        n = bisect.bisect_right(starts, t + PAD)
        if n and reach[n - 1] + PAD >= t:
            on += 1
    return on / len(heard_times)


# 1. every match of a cue trigram in the audio: (cue, shown time, heard time)
hits = []
for k, c in enumerate(subs):
    ws = norm_words(c.content)
    a, b = c.start.total_seconds(), c.end.total_seconds()
    for i in range(len(ws) - 2):
        times = tri.get((ws[i], ws[i + 1], ws[i + 2]))
        if not times or len(times) > MAX_REPEATS:
            continue
        shown = a + (b - a) * i / len(ws)
        for t in times:
            if abs(t - shown) <= MAX_SHIFT:
                hits.append((k, shown, t))

# 2. the longest chain that moves forward in cue order and in the audio: real
#    matches line up that way whatever the offset, chance matches do not
hits.sort(key=lambda h: (h[0], h[1], -h[2]))
tails, tail_at, prev = [], [], [-1] * len(hits)
for n, (_, _, t) in enumerate(hits):
    j = bisect.bisect_left(tails, t)
    if j == len(tails):
        tails.append(t)
        tail_at.append(n)
    else:
        tails[j] = t
        tail_at[j] = n
    prev[n] = tail_at[j - 1] if j else -1
chain, n = [], tail_at[-1] if tail_at else -1
while n >= 0:
    chain.append(hits[n])
    n = prev[n]
chain.reverse()

per_cue = {}
for k, shown, t in chain:
    per_cue.setdefault(k, []).append(t - shown)
anchors = sorted((k, statistics.median(v)) for k, v in per_cue.items())
if len(anchors) < max(20, len(subs) * MIN_FOUND):
    print(f"[pw-whisper] only {len(anchors)}/{len(subs)} lines found in the audio", file=sys.stderr)
    sys.exit(EXIT_TOO_FEW)

# 3. drop anchors that disagree with their neighbours
offs = [o for _, o in anchors]
anchors = [
    (k, o)
    for j, (k, o) in enumerate(anchors)
    if abs(o - statistics.median(offs[max(0, j - NEIGHBOURS): j + NEIGHBOURS + 1])) <= OUTLIER
]
offs = [o for _, o in anchors]
idx = [k for k, _ in anchors]

# 4. each anchor gets the median of the anchors around it; a jump at an ad break
#    then moves at the right cue, since each side holds the majority there
smooth = [statistics.median(offs[max(0, j - NEIGHBOURS): j + NEIGHBOURS + 1]) for j in range(len(offs))]


def offset_for(k):
    j = bisect.bisect_left(idx, k)
    if j < len(idx) and idx[j] == k:
        return smooth[j]
    if j == 0:
        return smooth[0]
    if j >= len(idx):
        return smooth[-1]
    # between two anchors: the nearer one in cue order, never a blend across a break
    return smooth[j - 1] if k - idx[j - 1] <= idx[j] - k else smooth[j]


from datetime import timedelta

before = on_screen(subs)
for k, c in enumerate(subs):
    d = timedelta(seconds=offset_for(k))
    c.start = max(timedelta(0), c.start + d)
    c.end = max(c.start + timedelta(milliseconds=200), c.end + d)
after = on_screen(subs)

summary = (
    f"{len(anchors)}/{len(subs)} lines found in the audio, offsets {min(smooth):+.2f}..{max(smooth):+.2f}s, "
    f"spoken words on screen {before:.1%} -> {after:.1%}"
)
if after < before:
    print(f"[pw-whisper] {summary}: worse, nothing written", file=sys.stderr)
    sys.exit(EXIT_ALREADY_RIGHT)

with open(out_path, "w", encoding="utf-8") as f:
    f.write(srt.compose(sorted(subs, key=lambda c: c.start), reindex=True))
print(f"[pw-whisper] {summary}")

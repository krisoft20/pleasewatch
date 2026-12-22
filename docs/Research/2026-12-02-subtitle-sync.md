# subtitle sync: why fetched subtitles drifted, and what lines them up

Measured on 2026-12-02 on Smallville S03E10 (1080p BluRay x265, 23.976 fps, 41 min). The English and Polish subtitles had been fetched from Wyzie/OpenSubtitles and synced with ffsubsync.

## What was wrong

The fetched subtitles came from a different release, probably a DVD rip. Against this video:

- They run at a slightly different speed, 24 vs 23.976 fps (0.1%), which adds up to about 2.5 s over an episode.
- At ad breaks they jump by another 1-2 s, because the two cuts differ there.

ffsubsync applies one shift (and at best one speed ratio) to the whole file, so it can't follow the jumps. The result started about 2 s early and ended almost 4 s late. Polish was synced the same way and had the same drift.

## How the methods compared

How each candidate was checked:

- Error against a whisper transcript: each subtitle's words matched to the words heard.
- How much screen time falls on non-silence: ffmpeg `silencedetect`, independent of whisper.
- For alass between two subtitle files, the answer was known, so it was checked cue by cue.

| method | median error | notes |
|---|---|---|
| ffsubsync against the video (old default) | 0.9-1.1 s | ends 3.9 s off |
| alass against the video audio | 0.4-0.6 s | follows the jumps but is off by up to 1.2 s in places |
| alass against a whisper segment transcript | worse | guessed a 25/23.976 frame rate and shifted blocks by up to 86 s |
| old pw-whisper-sync (3 anchors, linear) | not run | linear between 3 points, so it can't follow ad-break jumps |
| new pw-whisper-sync (every line matched to word timings, local median) | 0.2-0.5 s, every 5-min window within 0.3 s on the silence check | 357/474 lines found in the audio |
| alass, one subtitle against a correct one in another language | 0.09-0.11 s | 3-24 of 474 lines off by more than 0.5 s |

## Speed

Measured on the VPS, 41-minute episode, whisper tiny int8:

| run | time |
|---|---|
| whole audio, VAD on, 2 threads | 147-168 s |
| whole audio, 4 threads | 472 s while the box was busy (Chromium in the sniffer container, Gitea), so more threads don't help here |
| 45 s windows every 2 min, audio decoded once and sliced, 2 threads | 92 s, of which 20 s is decoding |
| the same windows through `clip_timestamps` | 403 s: faster-whisper turns VAD off when clips are given, so music gets transcribed and retried |

A simulation of windows against the full transcript (E10, E11) put most lines within 0.1 s. With 45 s every 2 min, 4-9 lines of ~450 were 0.7-2.4 s off, all next to an ad break that fell between two windows. We kept the whole transcript: it runs once per episode, in the background, and later syncs reuse it.

## Checking a result: share of spoken words on screen

The whisper cache holds the start time of every word heard. The share of those words that fall inside a cue (±150 ms) works as a score for any language. It is never 100%, because whisper also transcribes song lyrics (the opening theme) that subtitles leave out. After the re-sync, Smallville S3 English went from 75-98% to 89-99.7%, and Polish to 97-99.7% except E1/E2. Those two Polish files were made for another cut of the episodes, so no sync can fully fix them.

alass guessed a wrong frame rate ratio on 4 of 22 Polish files (25/24, 24/25, 23.976/24 on a 23.976 video). On E2 it made up for it by shifting blocks by up to 2 minutes. With `--disable-fps-guessing` it did better on some episodes and worse on others, so the code now runs both and keeps the one with more spoken words on screen. It never keeps one worse than the input.

## Season 5 (2026-12-05): offsets of a minute or more

On Smallville S05 the downloaded English was 4-150 s off, probably a missing "previously on" recap or a different cut. Within one episode the offset varied by another 20-30 s. The first matcher took one global offset (the most common one) and only accepted matches within ±15 s of it. In 16 of 22 episodes it found 15-30% of the lines and stretched the nearest one over the rest. Spoken words on screen ended up at 64-76%. Its log said "median error 0.12 s" because it only measured the lines it had found.

Now every trigram match within ±15 min counts, and the matcher keeps the longest chain that goes forward in both cue order and audio time (longest increasing subsequence). Chance matches don't form such a chain. Result on S05:

| | before | after |
|---|---|---|
| English, 16 broken episodes | 64-76% | 94-99.9% |
| Polish (alass to it) | 69-91% | 94.5-99.4% |

The 6 episodes that were already right stayed as they were. On S03 the results were the same or better: E2 went from 89% to 96%. The script now scores its own result (spoken words on screen, before and after) and writes nothing if it would be worse (exit 7, "already right").

Silero VAD was not the cause. Stretches with few words in the transcript turned out to have few lines in the subtitles too. Lowering the VAD threshold from 0.5 to 0.1 added little (3→31 words in a 6-minute action scene). Turning VAD off made it 5x slower.

The S05E02 Polish file stays at 84%. It has 420 lines against 522 in the English and ends 2 minutes later, so it was made for another cut. Only a different file fixes that.

## Rules for our use

- Subtitles that came with the video (extracted from it, or uploaded) are the reference whenever there are any.
- Subtitles in the language spoken in the video: transcribe the audio once with faster-whisper tiny (word timestamps, cached in `media/whisper/<owner>.json`), find each line's word trigrams in it (up to 15 min away), keep the longest forward chain of matches, and move each line by the median offset of the 9 anchors around it. Never assume one global offset.
- Every sync step that has a transcript is scored by spoken words on screen and never keeps a result worse than its input.
- Other languages: alass against a spoken-language subtitle that has just been matched to the transcript, with and without frame rate guessing, keeping the result with the higher word score. Never against a whisper transcript directly.
- Only then alass against the audio, and ffsubsync last.
- Labels with `(auto` or `(AI)` are never a reference. They used to slip through because only `(auto)` was checked, so `(auto, OpenSubtitles)` counted as a reference.
- If the subtitles aren't in the spoken language (anime with Japanese audio), the script exits 4 and the next step runs.

## Sources

- alass README, splits and frame rate guessing: https://github.com/kaegi/alass
- ffsubsync README: it finds one offset (and optionally a frame rate ratio) and doesn't handle splits: https://github.com/smacke/ffsubsync
- faster-whisper word timestamps and VAD filter: https://github.com/SYSTRAN/faster-whisper
- Measurement scripts and the numbers above came from this session. The scripts were not kept in the repo.

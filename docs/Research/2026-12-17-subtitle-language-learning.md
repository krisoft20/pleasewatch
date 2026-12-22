# Learning EN, PL and DE from films with two subtitle tracks

Researched 2026-12-17, because the dual-subtitle mode (hover a word, highlight its match in the other track, click to hear it) was useless for learning.

## What the studies say

- Captions in the language being learned help more than subtitles in the learner's own language. A 2022 meta-analysis of 20 studies found d≈1.73 for same-language captions and d≈0.43 for own-language subtitles. The studies vary a lot, so treat the numbers as rough. (MDPI 2022)
- Same-language captions help learners pick up the written form of a word. Captions and own-language subtitles help equally with meaning. Words that came up more often in the clip were learned better. (Peters, Heynen & Puimège 2016)
- Own-language subtitles slowed adaptation to an unfamiliar accent, and same-language ones helped it. (Mitterer & McQueen 2009)
- In an eye-tracking study, bilingual subtitles beat captions for meaning, but viewers spent their time reading the translation. Only time spent on the foreign word predicted learning. (Wang & Pellicer-Sánchez 2022)
- Learning is predicted by how often a word comes up, the learner's existing vocabulary and whether the word is a cognate. (Peters & Webb 2018)
- Knowing 3,000 word families covers about 95% of TV speech, and 7,000 cover about 98%. (Webb & Rodgers 2009)
- Highlighted words in captions showed no clear gain over plain captions. (Montero Perez 2022 review, only read through citing papers)
- Slowed audio: learners like it, but comprehension did not improve. (Interspeech 2019)
- Pausing and repeating a line has not been tested on its own. Every serious tool has it anyway.

## What existing tools do

- Language Reactor:
  - hover dictionary
  - auto-pause after each line
  - `a` for the previous line, `s` to repeat the line
  - colours for words you probably don't know
  - Anki export with the word blanked out
- Migaku:
  - a status per word (unknown, learning, known, ignored) with matching colours
  - one key makes a card with the word, sentence, screenshot and audio clip
- asbplayer (AGPL):
  - auto-pause at the start or end of a line, repeat a line N times
  - word colours
  - card fields: Sentence, Word, Definition, Image, Audio, Source
  - audio padding set in ms
- LingQ:
  - blue for new words, yellow for words being learned (levels 1 to 4), white for known
  - a count of known words, which users say runs high
- Lingopie:
  - every clicked word becomes a card linked to its scene
  - spaced repetition and line loop

## Flashcards

- FSRS beats SM-2 on 97–99% of collections in the open-spaced-repetition benchmark. Anki uses FSRS.
- Libraries:
  - `fsrs` (Rust, BSD-3, 7.0.0, Nov 2026, scheduler plus optimizer, needs ndarray and rayon)
  - `rs-fsrs` (Rust, scheduler only, 16 KiB, last release Oct 2024)
  - `ts-fsrs` (MIT, needs Node 24+)
- A card is built from the sentence, the word or lemma, a translation, an audio clip of the line with some padding, a screenshot, and the source and time.

## Dictionaries, word forms and translation

- wiktextract data from kaikki.org, extracted 2026-10-30. Each entry has glosses, translations, inflected forms with tags, `form_of` links to the lemma, and IPA.
  - Licence: CC BY-SA 4.0 plus GFDL, so the app has to show attribution.
  - Raw dumps, gzipped: pl.wiktionary 131 MB, de.wiktionary 296 MB, en.wiktionary 2.9 GB.
  - kaikki's per-language files (English-Wiktionary entries for Polish 856 MB, for German 1.0 GB) are deprecated.
- There is no direct PL↔DE dictionary. Go through English, or use pl.wiktionary's German entries, which carry Polish definitions. FreeDict pol-deu has 23.5k headwords.
- Mapping word forms to the dictionary form:
  - Rust has nothing for Polish or German.
  - Morfeusz 2 and PoliMorf (BSD-2, about 4M Polish forms) and simplemma (Python, mixed data licences) exist.
  - Wiktionary's own form tables are enough for a lookup table.
- Translating whole sentences on our own machines: Bergamot WASM in the browser (about 17–40 MB per pair) or Argos (en↔pl, en↔de). Not needed, because the second subtitle track is already a human translation.
- Word frequency: wordfreq (data CC BY-SA 4.0, frozen in 2021) has Zipf values for EN, DE and PL. SUBTLEX-DE is non-commercial.

## Rules for us

- The language being learned is the main line. The own-language line is blurred until the learner hovers, taps or presses a key, so recall comes first.
- Clicking a word gives its meaning, dictionary form, case or tense, IPA and pronunciation, plus a button to save it. Highlighting the match in the other line is at most a side effect.
- Each word has a status (new, learning, known, ignored). Subtitles are coloured by status, and saved words are coloured in every episode.
- Line keys: previous line, repeat line, next line, and optional auto-pause after each line.
- One action saves a card: the word, the sentence, the matching line from the second track as the translation, an audio clip and a still frame cut on the server with ffmpeg.
- Reviews run on FSRS in one place, the backend, with state in SQLite.
- Dictionary data is imported offline into SQLite tables (lemma, glosses, translations, IPA, form→lemma). Lookups at runtime are plain table reads. The CC BY-SA attribution is shown.
- No machine translation of whole lines by default.
- Use wordfreq Zipf values to mark common and rare words, and to estimate how much of an episode the learner knows against the 95% and 98% coverage thresholds.

## What the real data looked like (measured 2026-12-17)

- The German edition extract (de-extract.jsonl.gz, 1.34M lines) and the Polish one (1.02M lines) build a German dictionary in about 4 minutes on this PC.
- Storing every translation, every form page and one row per form and tag set gave 1.18 GB. Most of that came from:
  - translations into about 100 languages (1.2M rows, of which 174k are Polish or English)
  - 816k form pages that repeat the inflection tables
  - German adjectives with 400+ form rows each
- After keeping only PL/EN/DE translations, turning form pages into form rows, one row per form and lemma, and dropping the tags positive, strong, weak, mixed, active and indicative, the file is 200 MB.
- The Polish edition has pages for inflected German forms (for example Häuser = "lm od: Haus") that are not tagged as form pages. Lemmas from the inflection tables have to rank above them.
- Word case matters in German (Hast / hast), so words are looked up as written first.

## Words with no entry of their own (measured 2026-12-17)

On two real German subtitle files (a Spider-Man film and an anime episode), the first 300 distinct words of each:

| | Film | Anime |
|---|---|---|
| Polish meaning, plain lookup | 257 | 291 |
| With short forms and compounds | 272 | 295 |

- What is still missing is names (Parker, York, Lonnie) and English words (Okay, Standby, HUD).
- Short forms: "geht's" is "geht es", "wär" is "wäre", "hab" is "habe". Wiktionary has its own entry for "gehts" (an abbreviation explained only in German), so a word with an apostrophe is expanded before it is looked up as written.
- Compounds: split with the longest known last part first. The last part carries the meaning, the gender and the plural ("Superkräfte" is the plural of "Superkraft").
- First parts: try the part as written, then without joining letters (es, en, er, s, n, e: "Kriminalitäts" is "Kriminalität"), then with a verb ending put back ("Fress" is "fressen"), then a noun ending ("Hilf" is "Hilfe").
- Parts must be nouns, verbs, adjectives, adverbs or numbers. Otherwise names get split ("Manfredi" turned into "man" + "Alfred", because Wiktionary lists Fredi as a form of Alfred).
- In a compound written with a capital, the last part is looked up as a noun first. Otherwise "Kriminalitätsrate" ends in the verb "raten" and "Raubüberfall" in "überfallen".
- Compounds that have a German entry but no Polish meaning ("Kriminalitätsrate", "Superkraft") are split too.
- Some names still split, for example "Diendran" into "Die" + "dran", because "Die" is a rare neuter noun in Wiktionary. The popup labels the split as a compound, so this is visible.
- The plural query ran over the whole form table (about 200 ms per noun) because SQLite picked the primary key over the lemma index. It is now forced to the lemma index and a lookup takes 10 to 30 ms.

## Sources

- https://www.mdpi.com/2079-8954/10/5/133/htm
- https://pmc.ncbi.nlm.nih.gov/articles/PMC2775720
- https://discovery.ucl.ac.uk/10144681/
- https://www.cambridge.org/core/journals/studies-in-second-language-acquisition/article/examining-the-effectiveness-of-bilingual-subtitles-for-comprehension-an-eyetracking-study/D3E6D4CDE5C5023CE085E95CA4D18ACE
- https://www.frontiersin.org/articles/10.3389/fpsyg.2022.831684
- https://cambridge.org/core/journals/language-teaching/article/second-or-foreign-language-learning-through-watching-audiovisual-input-and-the-role-of-onscreen-text/7CBDDEC3187825A0776C521C6842A75B
- https://www.isca-archive.org/interspeech_2019/novak19_interspeech.html
- https://languagereactor.com/help/export, https://languagereactor.com/pro-mode
- https://github.com/killergerbah/asbplayer, https://docs.asbplayer.dev/docs/reference/settings
- https://lingq-support.groovehq.com/help/can-you-explain-a-lingqs-status
- https://expertium.github.io/Benchmark.html
- https://github.com/open-spaced-repetition/fsrs-rs, https://github.com/open-spaced-repetition/rs-fsrs
- https://kaikki.org/dictionary/rawdata.html, https://github.com/tatuylonen/wiktextract
- https://en.wiktionary.org/wiki/Wiktionary:Copyrights
- https://zil.ipipan.waw.pl/PoliMorf, https://github.com/adbar/simplemma
- https://hacks.mozilla.org/2022/06/training-efficient-neural-network-models-for-firefox-translations/
- https://github.com/rspeer/wordfreq

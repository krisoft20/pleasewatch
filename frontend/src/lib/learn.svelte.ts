import { api, type LearnLookup, type LearnStatus, type WordStatus } from '#lib/api.ts';
import { iso1Of } from '#lib/langs.ts';

/** Most written words sent in one lemma request (the server caps it too). */
const ANALYZE_BATCH = 200;
/** Lookups kept in memory before the cache is cleared. */
const LOOKUP_CACHE_MAX = 500;

/** Shared state of the learning mode: dictionary status, word statuses and lemma cache. */
class LearnState {
    status = $state<LearnStatus | null>(null);
    /** bumped whenever statuses or lemmas change, so painted words refresh */
    version = $state(0);
    private statuses = new Map<string, Map<string, WordStatus>>();
    private lemmas = new Map<string, Map<string, string>>();
    private lookups = new Map<string, Promise<LearnLookup>>();
    private loading: Promise<void> | null = null;
    private loadedLangs = new Set<string>();

    async ensureStatus(): Promise<LearnStatus | null> {
        if (this.status?.dictionary === 'ready') return this.status;
        try {
            this.status = await api.learnStatus();
        } catch {
            this.status = null;
        }
        return this.status;
    }

    /** The language to learn for a subtitle language code, if it can be learned. */
    learnable(code: string | null | undefined): string | null {
        const iso = iso1Of(code);
        return iso && this.status?.langs.includes(iso) ? iso : null;
    }

    async loadWords(lang: string) {
        if (this.loadedLangs.has(lang)) return;
        this.loading ??= api
            .learnWords(lang)
            .then((rows) => {
                const m = new Map<string, WordStatus>();
                for (const r of rows) m.set(r.lemma, r.status);
                this.statuses.set(lang, m);
                this.loadedLangs.add(lang);
                this.version++;
            })
            .catch(() => {})
            .finally(() => {
                this.loading = null;
            });
        await this.loading;
    }

    lemmaOf(lang: string, word: string): string | undefined {
        return this.lemmas.get(lang)?.get(word);
    }

    /** Fetches lemmas for written words not seen yet. */
    async resolve(lang: string, words: string[]) {
        let known = this.lemmas.get(lang);
        if (!known) this.lemmas.set(lang, (known = new Map()));
        const missing = [...new Set(words)].filter((w) => !known.has(w));
        for (let i = 0; i < missing.length; i += ANALYZE_BATCH) {
            try {
                const { lemmas } = await api.learnAnalyze(lang, missing.slice(i, i + ANALYZE_BATCH));
                for (const [w, l] of Object.entries(lemmas)) known.set(w, l);
            } catch {
                return;
            }
        }
        if (missing.length > 0) this.version++;
    }

    statusOf(lang: string, word: string): WordStatus {
        const lemma = this.lemmaOf(lang, word);
        return (lemma && this.statuses.get(lang)?.get(lemma)) || 'new';
    }

    statusOfLemma(lang: string, lemma: string): WordStatus {
        return this.statuses.get(lang)?.get(lemma) ?? 'new';
    }

    /** Records a status locally; `save` false when the server already stored it. */
    async setStatus(lang: string, lemma: string, status: WordStatus, save = true) {
        let m = this.statuses.get(lang);
        if (!m) this.statuses.set(lang, (m = new Map()));
        if (status === 'new') m.delete(lemma);
        else m.set(lemma, status);
        this.version++;
        if (save) await api.learnSetWord(lang, lemma, status);
    }

    lookup(lang: string, word: string, gloss: string): Promise<LearnLookup> {
        const key = `${lang}|${gloss}|${word}`;
        let hit = this.lookups.get(key);
        if (!hit) {
            if (this.lookups.size > LOOKUP_CACHE_MAX) this.lookups.clear();
            hit = api.learnLookup(lang, word, gloss);
            hit.catch(() => this.lookups.delete(key));
            this.lookups.set(key, hit);
        }
        return hit;
    }
}

export const learn = new LearnState();

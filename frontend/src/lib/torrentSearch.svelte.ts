import { api, type TorrentOption, type TorrentSource } from '#lib/api.ts';
import { sourcesFor, type TitleKind } from '#lib/torrents.ts';

const MAX_RESULTS = 120;

/** One search over several sources. Results are added as each source answers. */
export class TorrentSearch {
    results = $state.raw<TorrentOption[]>([]);
    waiting = $state<TorrentSource[]>([]);
    error = $state<unknown>(null);
    /** No source is set up on the server. */
    unset = $state(false);
    private abort: AbortController | undefined;

    get loading() {
        return this.results.length === 0 && this.waiting.length > 0;
    }

    async run(query: string, options: { kind?: TitleKind; imdb?: string; abs?: number }) {
        this.stop();
        const abort = new AbortController();
        this.abort = abort;
        const sources = sourcesFor(options.kind);
        const errors: unknown[] = [];
        this.results = [];
        this.error = null;
        this.unset = false;
        this.waiting = sources;

        await Promise.all(
            sources.map(async (source) => {
                try {
                    const found = await api.torrentSearch(query, { ...options, source, signal: abort.signal });
                    if (!abort.signal.aborted) this.add(found);
                } catch (e) {
                    errors.push(e);
                } finally {
                    if (!abort.signal.aborted) this.waiting = this.waiting.filter((name) => name !== source);
                }
            })
        );
        if (abort.signal.aborted || this.results.length > 0 || errors.length === 0) return;
        this.unset = errors.every((e) => e instanceof Error && e.message.includes('not configured'));
        if (!this.unset) this.error = errors[0];
    }

    stop() {
        this.abort?.abort();
    }

    private add(found: TorrentOption[]) {
        const merged = new Map(this.results.map((release) => [release.magnet, release]));
        const score = (release?: TorrentOption) => release?.pref_score ?? 0;
        for (const release of found) {
            const old = merged.get(release.magnet);
            const gain = score(release) - score(old);
            if (!old || gain > 0 || (gain === 0 && release.seeds > old.seeds)) merged.set(release.magnet, release);
        }
        this.results = [...merged.values()]
            .sort((a, b) => score(b) - score(a) || b.seeds - a.seeds)
            .slice(0, MAX_RESULTS);
    }
}

import { api, type TorrentOption, type TorrentSource } from '#lib/api.ts';
import { episodeCode } from '#lib/episodeCode.ts';

export type TitleKind = 'movie' | 'tv' | 'anime' | 'book';

const GB = 1024 ** 3;
/** Sizes above these are marked in the list. */
const HUGE = { episode: 20 * GB, other: 80 * GB };

/** Trackers with games, films and series only are left out for books. */
const SOURCES: { id: TorrentSource; books: boolean }[] = [
    { id: 'jackett', books: true },
    { id: 'prowlarr', books: true },
    { id: 'ext', books: false },
    { id: 'bits', books: false }
];
/** Sources with separate results for each episode. */
const EPISODE_SOURCES: TorrentSource[] = ['jackett', 'prowlarr'];

/** Language of the interface code to the word used in release names. */
export const RELEASE_LANGS: Record<string, string> = { pl: 'PL', de: 'GER', en: 'ENG' };

/** The next episodes offered after a download starts. */
const AHEAD = { offered: 6, checked: 12 };

const QUALITIES = ['2160p', '1080p', '720p', '480p'];
export const NO_QUALITY = 'other';

/** Colours of the quality tags, the best one is the warmest. */
const QUALITY_TONES: Record<string, string> = {
    '2160p': 'var(--pw-star)',
    '1080p': 'var(--pw-ok)',
    '720p': 'var(--pw-active-fg)'
};
export const qualityTone = (quality: string | null) => QUALITY_TONES[quality ?? ''] ?? 'var(--pw-fg-dim)';

/** Below this number of seeds a download is likely to be slow. */
const FEW_SEEDS = 10;
export function seedsTone(seeds: number): string {
    if (seeds === 0) return 'var(--pw-danger)';
    return seeds < FEW_SEEDS ? 'var(--pw-star)' : 'var(--pw-ok)';
}

export const releaseKey = (release: TorrentOption) => release.provider_id || release.magnet;
export const qualityOf = (release: TorrentOption) => release.quality ?? NO_QUALITY;
export const isHuge = (release: TorrentOption, oneEpisode: boolean) =>
    release.size > (oneEpisode ? HUGE.episode : HUGE.other);
export const isPreferred = (release: TorrentOption) => (release.pref_score ?? 0) > 0;

export const sourcesFor = (kind?: TitleKind) =>
    SOURCES.filter((source) => kind !== 'book' || source.books).map((source) => source.id);

export function countBy(list: TorrentOption[], key: (release: TorrentOption) => string | null | undefined) {
    const counts = new Map<string, number>();
    for (const release of list) {
        const name = key(release);
        if (name) counts.set(name, (counts.get(name) ?? 0) + 1);
    }
    return [...counts];
}

const rank = (quality: string) => (QUALITIES.includes(quality) ? QUALITIES.indexOf(quality) : QUALITIES.length);
export const byQuality = (a: [string, number], b: [string, number]) => rank(a[0]) - rank(b[0]);

function sameRelease(a: TorrentOption, b: TorrentOption) {
    if (a.quality !== b.quality) return false;
    if (a.video_codec && b.video_codec && a.video_codec !== b.video_codec) return false;
    if (a.release_group && b.release_group) return a.release_group.toLowerCase() === b.release_group.toLowerCase();
    const shape = (title: string) =>
        title
            .toLowerCase()
            .replace(/s\d{1,2}e\d{1,4}/g, '#')
            .replace(/ - \d{1,4}(v\d)?/g, ' - #');
    return shape(a.title) === shape(b.title);
}

function isEpisode(title: string, episode: number) {
    const text = title.toLowerCase();
    if (/\b(batch|complete)\b/.test(text)) return false;
    return (
        text.includes(`e${String(episode).padStart(2, '0')}`) ||
        new RegExp(` - 0*${episode}(v[0-9])?([ .[(]|$)`).test(text)
    );
}

export type NextRelease = { episode: number; release: TorrentOption; on: boolean };

/** Later episodes in the same release as the one just picked. */
export async function nextReleases(
    picked: TorrentOption,
    options: {
        query: string;
        episode: number;
        last?: number;
        have: number[];
        kind?: TitleKind;
        imdb?: string;
        abs?: number;
    }
): Promise<NextRelease[]> {
    const { query, episode, last = Infinity, have, kind, imdb, abs } = options;
    const code = /S(\d{1,2})E\d{1,4}/i;
    const season = code.exec(query)?.[1];
    if (!season) return [];
    const episodes = Array.from({ length: AHEAD.checked }, (_, i) => episode + 1 + i)
        .filter((n) => n <= last && !have.includes(n))
        .slice(0, AHEAD.offered);
    const found = await Promise.all(
        episodes.map(async (n) => {
            const search = query.replace(code, episodeCode(Number(season), n));
            const lists = await Promise.all(
                EPISODE_SOURCES.map((source) => api.torrentSearch(search, { kind, imdb, abs, source }).catch(() => []))
            );
            const best = lists
                .flat()
                .filter((release) => sameRelease(picked, release) && isEpisode(release.title, n))
                .sort((a, b) => b.seeds - a.seeds)[0];
            return best ? { episode: n, release: best, on: true } : null;
        })
    );
    return found.filter((next) => next !== null);
}

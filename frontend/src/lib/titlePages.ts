import type { TmdbDetail } from '#lib/api.ts';
import type { Fact } from '#lib/components/TitleHero.svelte';
import { t } from '#lib/i18n.svelte.ts';

type Kind = 'movie' | 'tv';

const GENRES_MAX = 4;

/** Rows next to the title: the year, what the page adds, the genre and the score. */
export function titleFacts(year: string | null, detail: TmdbDetail | null, extra: Fact[]): Fact[] {
    return [
        { label: t('media.year'), value: year },
        ...extra,
        { label: t('media.genre'), value: detail?.genres.slice(0, GENRES_MAX).join(', ') },
        {
            label: t('media.user_score'),
            value: detail?.vote_average ? `${Math.round(detail.vote_average * 10)}%` : null
        }
    ];
}

/** Pages about the same title on other sites. */
export function titlePages(kind: Kind, tmdbId: number, title: string, imdbId?: string | null) {
    const filmwebKind = kind === 'movie' ? 'film' : 'serial';
    return [
        { name: 'TMDB', href: `https://www.themoviedb.org/${kind}/${tmdbId}` },
        ...(imdbId ? [{ name: 'IMDb', href: `https://www.imdb.com/title/${imdbId}/` }] : []),
        { name: 'Filmweb', href: `https://www.filmweb.pl/search#/${filmwebKind}?query=${encodeURIComponent(title)}` }
    ];
}

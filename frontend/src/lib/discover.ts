import type { CollectionKind, DiscoverGenresResponse, TmdbSearchItem } from '#lib/api.ts';
import type { ShelfItem } from '#lib/components/CoverShelf.svelte';
import { t } from '#lib/i18n.svelte.ts';
import { library } from '#lib/library.svelte.ts';
import { titleHref } from '#lib/mediaKind.ts';

export type MediaType = 'movie' | 'tv';

/** TMDB number of the animation genre, the same for movies and shows. */
const ANIMATION = 16;
/** Angle between the colours of neighbouring genre numbers, so tiles next to each other differ. */
const HUE_STEP = 47;

export const itemKey = (item: TmdbSearchItem) => `${item.media_type}-${item.tmdb_id}`;
export const itemHref = (item: TmdbSearchItem) => titleHref(item.media_type, item.tmdb_id);
export const itemKind = (item: TmdbSearchItem) => t(`collection.kind.${item.media_type === 'tv' ? 'tv' : 'movie'}`);
export const inLibrary = (item: TmdbSearchItem) => library.has(item.media_type, item.tmdb_id);
export const genreHue = (id: number) => (id * HUE_STEP) % 360;

export function uniqueItems(items: TmdbSearchItem[]): TmdbSearchItem[] {
    return [...new Map(items.map((item) => [itemKey(item), item])).values()];
}

/** a1, b1, a2, b2: movies and shows mixed evenly. */
export function interleave<T>(...lists: T[][]): T[] {
    const longest = Math.max(0, ...lists.map((list) => list.length));
    return Array.from({ length: longest }, (_, i) => lists.flatMap((list) => list.slice(i, i + 1))).flat();
}

export function toCover(item: TmdbSearchItem): ShelfItem {
    return {
        key: itemKey(item),
        href: itemHref(item),
        title: item.title,
        sub: item.year ?? itemKind(item),
        score: item.vote_average,
        cover: item.poster_url,
        badge: inLibrary(item) ? t('media.in_library') : undefined
    };
}

export type Genre = { id: number; name: string };

/** Genres that make sense for the kind. Anime is all animation, so that genre is left out there. */
export function genresFor(all: DiscoverGenresResponse | null, kind: CollectionKind | null): Genre[] {
    if (!all) return [];
    const lists = { movie: all.movie, tv: all.tv, anime: all.tv.filter((genre) => genre.id !== ANIMATION) };
    const list = kind ? lists[kind] : [...all.movie, ...all.tv];
    return [...new Map(list.map((genre) => [genre.id, genre])).values()];
}

/** Lists to request: a genre can exist for movies, for shows or for both. */
export function typesFor(
    all: DiscoverGenresResponse | null,
    kind: CollectionKind | null,
    genre: number | null
): MediaType[] {
    const types: MediaType[] = kind === null ? ['movie', 'tv'] : [kind === 'movie' ? 'movie' : 'tv'];
    if (genre === null || !all) return types;
    return types.filter((type) => all[type].some((entry) => entry.id === genre));
}

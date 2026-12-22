import type { CollectionKind } from '#lib/api.ts';
import type { IconName } from '#lib/components/Icon.svelte';

export const KINDS: CollectionKind[] = ['movie', 'tv', 'anime'];

export const KIND_ICON: Record<CollectionKind | 'all', IconName> = {
    all: 'popcorn',
    movie: 'film',
    tv: 'series',
    anime: 'anime'
};

export const KIND_LABEL: Record<CollectionKind | 'all', string> = {
    all: 'collection.filter.all',
    movie: 'collection.filter.movies',
    tv: 'collection.filter.series',
    anime: 'collection.filter.anime'
};

export function kindOf(item: { media_type: string; is_anime?: boolean }): CollectionKind {
    if (item.is_anime) return 'anime';
    return item.media_type === 'tv' ? 'tv' : 'movie';
}

export function titleHref(mediaType: string, id: number | string): string {
    return `/${mediaType === 'movie' ? 'movie' : 'tv'}/${id}`;
}

export function countKinds(kinds: CollectionKind[]): Record<CollectionKind | 'all', number> {
    const counts = { all: kinds.length, movie: 0, tv: 0, anime: 0 };
    for (const kind of kinds) counts[kind]++;
    return counts;
}

/** Shelf covers are drawn small, so the smaller TMDB file is enough. */
export function shelfPoster(url: string | null | undefined): string {
    return url?.replace('/w500/', '/w342/') ?? '';
}

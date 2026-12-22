<script lang="ts">
    import type { TmdbSearchItem } from '#lib/api.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { titleHref } from '#lib/mediaKind.ts';
    import CoverShelf, { type ShelfItem } from './CoverShelf.svelte';

    let { title, items, width }: { title: string; items: TmdbSearchItem[]; width?: number } = $props();

    function toCover(item: TmdbSearchItem): ShelfItem {
        const score = item.vote_average
            ? `★ ${item.vote_average.toFixed(1)}`
            : t(`collection.kind.${item.media_type === 'tv' ? 'tv' : 'movie'}`);
        return {
            key: item.media_type + item.tmdb_id,
            href: titleHref(item.media_type, item.tmdb_id),
            title: item.title,
            sub: [item.year, score].filter(Boolean).join(' · '),
            cover: item.poster_url
        };
    }
</script>

<CoverShelf {title} items={items.map(toCover)} layout="row" {width} />

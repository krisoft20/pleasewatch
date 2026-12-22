<script lang="ts">
    import type { TmdbCollectionPart } from '#lib/api.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { library, LIBRARY_MAX_AGE_MS } from '#lib/library.svelte.ts';
    import { titleHref } from '#lib/mediaKind.ts';
    import CoverShelf from './CoverShelf.svelte';

    let {
        parts,
        collectionName,
        currentTmdbId
    }: {
        parts: TmdbCollectionPart[];
        collectionName: string;
        currentTmdbId: number;
    } = $props();

    $effect(() => void library.refresh(LIBRARY_MAX_AGE_MS));

    const onDisk = $derived(new Set(library.items.filter((item) => item.file_path).map((item) => item.tmdb_id)));
</script>

<CoverShelf
    title={collectionName}
    layout="row"
    items={parts.map((part) => ({
        key: String(part.tmdb_id),
        href: titleHref('movie', part.tmdb_id),
        title: part.title,
        sub: part.year,
        mark: onDisk.has(part.tmdb_id) ? t('media.on_disk') : '',
        cover: part.poster_url,
        current: part.tmdb_id === currentTmdbId
    }))}
/>

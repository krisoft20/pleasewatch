<script lang="ts">
    import { onMount } from 'svelte';
    import { api, type CollectionKind, type DiscoverGenresResponse, type TmdbSearchItem } from '#lib/api.ts';
    import CoverShelf from '#lib/components/CoverShelf.svelte';
    import EmptyState from '#lib/components/EmptyState.svelte';
    import { interleave, toCover, typesFor, uniqueItems } from '#lib/discover.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import type { DiscoverSort } from '#lib/nav.ts';

    /** Titles of one kind or genre. More are added near the end of the page. */
    let {
        title,
        kind,
        genre,
        sort,
        genres
    }: {
        title: string;
        kind: CollectionKind | null;
        genre: number | null;
        sort: DiscoverSort;
        genres: DiscoverGenresResponse | null;
    } = $props();

    const PAGES_MAX = 20;
    /** Distance from the end of the list at which the next page is requested. */
    const AHEAD = '900px';
    const COVER_W = 148;

    let items = $state.raw<TmdbSearchItem[]>([]);
    let page = 0;
    let busy = false;
    let failed = $state(false);
    let ended = $state(false);
    let end = $state<HTMLElement>();

    async function more() {
        if (busy || ended) return;
        busy = true;
        failed = false;
        try {
            const next = page + 1;
            const lists = await Promise.all(
                typesFor(genres, kind, genre).map((type) =>
                    api.discoverBrowse(type, { genre, sort, anime: kind === 'anime', page: next })
                )
            );
            const all = uniqueItems([...items, ...interleave(...lists)]);
            ended = all.length === items.length || next >= PAGES_MAX;
            items = all;
            page = next;
        } catch (e) {
            console.error('[discover] browse failed', e);
            failed = true;
        } finally {
            busy = false;
        }
    }

    onMount(more);
    $effect(() => {
        if (!end) return;
        const near = new IntersectionObserver(([entry]) => entry.isIntersecting && more(), { rootMargin: AHEAD });
        near.observe(end);
        return () => near.disconnect();
    });
</script>

<CoverShelf {title} items={items.map(toCover)} width={COVER_W} />
{#if failed}
    <EmptyState icon="compass" title={t('common.load_failed')}>
        <button class="pw-btn" onclick={more}>{t('common.retry')}</button>
    </EmptyState>
{:else if ended && items.length === 0}
    <EmptyState icon="compass" title={t('discover.nothing')} body={t('collection.filter.empty_body')} />
{:else if !ended}
    <!-- A new element after each page: the observer reports again when the end is still near -->
    {#key items}<div bind:this={end}><EmptyState loading /></div>{/key}
{/if}

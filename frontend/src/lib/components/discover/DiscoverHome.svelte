<script lang="ts">
    import { onMount } from 'svelte';
    import { goto } from '$app/navigation';
    import { page } from '$app/state';
    import {
        api,
        type ContinueItem,
        type DiscoverGenresResponse,
        type DiscoverResponse,
        type TmdbSearchItem
    } from '#lib/api.ts';
    import EmptyState from '#lib/components/EmptyState.svelte';
    import KindChips from '#lib/components/KindChips.svelte';
    import SelectMenu from '#lib/components/SelectMenu.svelte';
    import TmdbShelf from '#lib/components/TmdbShelf.svelte';
    import { genresFor, inLibrary, interleave, uniqueItems } from '#lib/discover.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { KIND_LABEL } from '#lib/mediaKind.ts';
    import { currentGenre, currentKind, currentSort, discoverHref, SORTS } from '#lib/nav.ts';
    import BrowseGrid from './BrowseGrid.svelte';
    import GenreTiles from './GenreTiles.svelte';
    import Spotlight from './Spotlight.svelte';
    import TopTen from './TopTen.svelte';
    import WideShelf from './WideShelf.svelte';

    /** Titles started lately, used for the "because you watched" rows. */
    let { recent }: { recent: ContinueItem[] } = $props();

    const SIMILAR_ROWS = 2;

    let lists = $state.raw<DiscoverResponse | null>(null);
    let genres = $state.raw<DiscoverGenresResponse | null>(null);
    let loaded = $state(false);
    let similar = $state.raw<{ title: string; items: TmdbSearchItem[] }[]>([]);

    const kind = $derived(currentKind(page.url));
    const genre = $derived(currentGenre(page.url));
    const sort = $derived(currentSort(page.url));
    const names = $derived(genresFor(genres, kind));
    const browsing = $derived(kind !== null || genre !== null);
    const heading = $derived(names.find((one) => one.id === genre)?.name ?? t(KIND_LABEL[kind ?? 'all']));

    const topRated = $derived(lists ? interleave(lists.top_rated_movies, lists.top_rated_tv) : []);
    const pool = $derived(
        lists ? uniqueItems([...lists.trending, ...lists.popular_movies, ...lists.popular_tv, ...topRated]) : []
    );

    onMount(async () => {
        const [first, second] = await Promise.allSettled([api.discover(), api.discoverGenres()]);
        if (first.status === 'fulfilled') lists = first.value;
        else console.error('[discover] failed', first.reason);
        if (second.status === 'fulfilled') genres = second.value;
        else console.error('[discover] genres failed', second.reason);
        loaded = true;
    });

    const sources = $derived(recent.filter((item) => item.tmdb_id != null).slice(0, SIMILAR_ROWS));
    $effect(() => {
        let stale = false;
        const rows = sources.map(async (item) => ({
            title: `${t('discover.because_you_watched')} ${item.media_title}`,
            items: await api.tmdbSimilar(item.media_type === 'tv' ? 'tv' : 'movie', item.tmdb_id!).catch(() => [])
        }));
        Promise.all(rows).then((done) => {
            if (!stale) similar = done;
        });
        return () => (stale = true);
    });
</script>

<div class="pw-section page">
    <div class="bar">
        <KindChips />
        {#if browsing}
            <SelectMenu
                bind:value={() => sort, (next) => goto(discoverHref({ kind, genre, sort: next }), { reset: false })}
                options={SORTS.map((value) => ({ value, label: t(`discover.sort.${value}`) }))}
                label={t('discover.sort')}
            />
        {/if}
    </div>

    {#if !loaded}
        <EmptyState loading />
    {:else if browsing}
        <nav class="genres" aria-label={t('discover.genres')}>
            {#each names as one (one.id)}
                {@const on = one.id === genre}
                <a
                    class="pw-chip"
                    class:is-active={on}
                    aria-current={on ? 'true' : undefined}
                    href={discoverHref({ kind, genre: on ? null : one.id, sort })}
                    data-sveltekit-noscroll
                >
                    {one.name}
                </a>
            {/each}
        </nav>
        {#key `${kind}:${genre}:${sort}`}
            <BrowseGrid title={heading} {kind} {genre} {sort} {genres} />
        {/key}
    {:else if lists}
        <Spotlight items={lists.trending} pool={pool.filter((item) => !inLibrary(item))} />
        <div class="rows">
            <TopTen items={lists.trending} />
            {#if similar[0]}<TmdbShelf title={similar[0].title} items={similar[0].items} />{/if}
            <GenreTiles genres={names} {pool} />
            <TmdbShelf title={t('discover.popular_movies')} items={lists.popular_movies} />
            <TmdbShelf title={t('discover.popular_tv')} items={lists.popular_tv} />
            <WideShelf title={t('discover.top_rated')} items={topRated} />
            {#if similar[1]}<TmdbShelf title={similar[1].title} items={similar[1].items} />{/if}
        </div>
    {:else}
        <EmptyState icon="compass" title={t('common.load_failed')} body={t('common.try_again')} />
    {/if}
</div>

<style>
    .page {
        padding-top: 4px;
    }
    .bar {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
        margin-bottom: 14px;
    }
    .bar :global(.pw-kinds) {
        margin-bottom: 0;
    }
    .genres {
        display: flex;
        flex-wrap: wrap;
        gap: 4px;
        margin: 0 0 22px;
    }
    .genres a {
        text-decoration: none;
    }
    .rows {
        display: grid;
        grid-template-columns: minmax(0, 1fr);
        gap: 20px;
        margin-top: 34px;
    }

    /* Phone layout, see viewport.svelte.ts */
    :global(.pw-app:not(.has-side)) {
        .bar {
            flex-wrap: wrap;
        }
        .genres {
            flex-wrap: nowrap;
            margin-inline: calc(-1 * var(--pw-gutter));
            padding-inline: var(--pw-gutter);
            overflow-x: auto;
            scrollbar-width: none;
        }
    }
</style>

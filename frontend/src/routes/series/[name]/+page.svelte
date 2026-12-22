<script lang="ts">
    import { onMount } from 'svelte';
    import { goto } from '$app/navigation';
    import { page } from '$app/state';
    import { api, type SeriesDetail, type User } from '#lib/api.ts';
    import { siblingCover, yearSpan } from '#lib/books.ts';
    import CoverShelf from '#lib/components/CoverShelf.svelte';
    import EmptyState from '#lib/components/EmptyState.svelte';
    import TitleHero from '#lib/components/TitleHero.svelte';
    import TopBar from '#lib/components/TopBar.svelte';
    import { plural, t } from '#lib/i18n.svelte.ts';
    import { refresher } from '#lib/refresher.svelte.ts';

    const name = $derived(decodeURIComponent(page.params.name ?? ''));

    let user = $state<User | null>(null);
    let detail = $state<SeriesDetail | null>(null);
    let loading = $state(true);

    onMount(async () => {
        try {
            user = await api.me();
        } catch {
            goto('/login', { replace: true });
            return;
        }
        await load();
        loading = false;
    });

    async function load() {
        try {
            detail = await api.bookSeriesDetail(name);
        } catch (e) {
            console.error('[series] detail failed', e);
        }
    }

    $effect(() => refresher.onRefresh(load));

    const owned = $derived(detail?.books.filter((book) => book.in_library).length ?? 0);
</script>

<svelte:head><title>{detail?.name ?? name} - pleasewatch</title></svelte:head>

{#if user}
    <div class="pw-page">
        <TopBar back />

        {#if loading}
            <EmptyState loading />
        {:else if !detail}
            <EmptyState icon="book" title={t('media.error.load')} />
        {:else}
            <TitleHero
                title={detail.name}
                icon="book"
                poster={detail.cover_url ?? detail.books[0]?.cover_url}
                facts={[
                    { label: t('media.author'), value: detail.author },
                    { label: t('media.year'), value: yearSpan(detail.year_min, detail.year_max) },
                    { label: t('media.length'), value: plural('books.yir.n_books', detail.books.length) },
                    {
                        label: t('media.in_library'),
                        value: t('books.goal.of', { n: owned, goal: detail.books.length })
                    }
                ]}
            />
            <div class="pw-v1-body pw-title-rows">
                <CoverShelf
                    title={t('books.series_order')}
                    icon="book"
                    items={detail.books.map((book, i) => ({ ...siblingCover(book), badge: String(i + 1) }))}
                />
            </div>
        {/if}
    </div>
{/if}

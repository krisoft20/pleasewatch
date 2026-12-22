<script lang="ts">
    import { onMount, untrack } from 'svelte';
    import { fade } from 'svelte/transition';
    import { goto, afterNavigate } from '$app/navigation';
    import { page } from '$app/state';
    import {
        api,
        type ContinueItem,
        type DiscoverResponse,
        type Media,
        type TmdbSearchItem,
        type User
    } from '#lib/api.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { category } from '#lib/category.svelte.ts';
    import { downloads } from '#lib/downloads.svelte.ts';
    import { library, LIBRARY_MAX_AGE_MS } from '#lib/library.svelte.ts';
    import { titleHref } from '#lib/mediaKind.ts';
    import { currentTab } from '#lib/nav.ts';
    import { refresher } from '#lib/refresher.svelte.ts';
    import { percent } from '#lib/resume.ts';
    import TopBar from '#lib/components/TopBar.svelte';
    import LibraryBrowser from '#lib/components/LibraryBrowser.svelte';
    import ContinueShelf from '#lib/components/ContinueShelf.svelte';
    import DownloadShelf from '#lib/components/DownloadShelf.svelte';
    import DiscoverHero from '#lib/components/DiscoverHero.svelte';
    import DiscoverBrowsePanel from '#lib/components/DiscoverBrowsePanel.svelte';
    import TmdbShelf from '#lib/components/TmdbShelf.svelte';
    import BooksHome from '#lib/components/BooksHome.svelte';
    import EmptyState from '#lib/components/EmptyState.svelte';
    import MangaHome from '#lib/components/MangaHome.svelte';
    import LiveShelf from '#lib/components/LiveShelf.svelte';
    import TvShelf from '#lib/components/TvShelf.svelte';
    import WhatsNew from '#lib/components/WhatsNew.svelte';
    import { askRemoveTitle } from '#lib/questions.ts';
    import MediaCollection from '#lib/components/MediaCollection.svelte';

    let user = $state<User | null>(null);
    /** Time after which this list is loaded again when the window gets focus. */
    const CONTINUE_MAX_AGE_MS = 15_000;

    let continueItems = $state<ContinueItem[]>([]);
    let progress = $state<Record<string, number>>({});
    let discover = $state<DiscoverResponse | null>(null);
    let discoverLoading = $state(false);
    let similarShelves = $state<{ title: string; items: TmdbSearchItem[] }[]>([]);

    const cat = $derived(category.current);
    const tab = $derived(currentTab(cat, page.url));

    $effect(() => {
        if (category.current !== 'video') return;
        if (tab === 'discover' && !discover && !discoverLoading) {
            discoverLoading = true;
            api.discover()
                .then((d) => {
                    discover = d;
                })
                .catch((e) => {
                    console.error('[discover] failed', e);
                })
                .finally(() => {
                    discoverLoading = false;
                });

            loadSimilarShelves();
        }
    });

    async function loadSimilarShelves() {
        try {
            const cw = continueItems.length > 0 ? continueItems : await api.continueWatching().catch(() => []);
            const candidates = cw.filter((c) => c.tmdb_id != null).slice(0, 2);
            const prefix = t('discover.because_you_watched');
            const shelves: { title: string; items: TmdbSearchItem[] }[] = [];
            for (const it of candidates) {
                const kind = it.media_type === 'tv' ? 'tv' : 'movie';
                try {
                    const sim = await api.tmdbSimilar(kind, it.tmdb_id!);
                    if (sim.length > 0) {
                        shelves.push({ title: `${prefix} ${it.media_title}`, items: sim });
                    }
                } catch {}
            }
            similarShelves = shelves;
        } catch {}
    }

    function openDiscoverItem(item: TmdbSearchItem) {
        goto(titleHref(item.media_type, item.tmdb_id));
    }

    onMount(async () => {
        try {
            user = await api.me();
        } catch {
            goto('/login', { replace: true });
            return;
        }
        if (user.role === 'admin') {
            try {
                const s = await api.getSettings();
                if (!s.tmdb_ready) {
                    goto('/onboarding', { replace: true });
                    return;
                }
            } catch {}
        }
        const cwP = api.continueWatching().catch(() => [] as ContinueItem[]);
        loadProgress();
        library.refresh(LIBRARY_MAX_AGE_MS);

        cwP.then((cw) => {
            continueItems = cw;
            lastContinueSync = Date.now();
        });
    });

    async function loadProgress() {
        const summary = await api.watchSummary().catch(() => []);
        for (const p of summary) progress[p.media_id] = percent(p.position, p.duration);
    }

    function reloadAll() {
        discover = null;
        return Promise.all([refreshContinue(true), loadProgress()]);
    }

    $effect(() => refresher.onRefresh(reloadAll));
    $effect(() => downloads.listen());
    /** A finished download changes what can be played. */
    $effect(() => {
        if (downloads.ended > 0) untrack(() => library.refresh());
    });

    let lastContinueSync = 0;
    let continueRefreshing = false;

    async function refreshContinue(force = false) {
        if (continueRefreshing) return;
        if (!force && Date.now() - lastContinueSync < CONTINUE_MAX_AGE_MS) return;
        continueRefreshing = true;
        try {
            continueItems = await api.continueWatching();
            lastContinueSync = Date.now();
        } catch {
        } finally {
            continueRefreshing = false;
        }
    }

    onMount(() => {
        const onVis = () => {
            if (document.visibilityState !== 'visible') return;
            refreshContinue();
            if (category.current === 'video') library.refresh(LIBRARY_MAX_AGE_MS);
        };
        document.addEventListener('visibilitychange', onVis);
        window.addEventListener('focus', onVis);
        return () => {
            document.removeEventListener('visibilitychange', onVis);
            window.removeEventListener('focus', onVis);
        };
    });

    afterNavigate(({ from, to }) => {
        const toPath = to?.url?.pathname;
        const fromPath = from?.url?.pathname;
        if (toPath !== '/' || !fromPath || fromPath === toPath) return;
        refreshContinue(true);
        if (category.current === 'video') library.refresh();
    });

    async function removeFromLibrary(m: Media) {
        if (!(await askRemoveTitle(m.title))) return;
        try {
            await library.remove(m.id);
        } catch (e) {
            console.error('[lib] delete failed', e);
        }
    }

    const isAdmin = $derived(user?.role === 'admin');
    const onRemove = $derived(isAdmin ? removeFromLibrary : undefined);
</script>

<svelte:head>
    <title
        >{tab === 'personal' ? t('tab.personal') : cat === 'video' ? t(`tab.${tab}`) : t(`cat.${cat}`)} - pleasewatch</title
    >
</svelte:head>

{#if user}
    <div class="pw-page">
        <TopBar />
        <WhatsNew />

        {#key `${cat}:${tab}`}
            <div in:fade={{ duration: 180, delay: 60 }} out:fade={{ duration: 100 }}>
                {#if cat === 'books'}
                    <BooksHome {user} {tab} />
                {:else if cat === 'live'}
                    <LiveShelf {tab} />
                {:else if cat === 'tv'}
                    <TvShelf />
                {:else if cat === 'manga'}
                    <MangaHome {user} {tab} />
                {:else if tab === 'library'}
                    {#if !library.loaded}
                        <EmptyState loading />
                    {:else if library.items.length === 0}
                        <EmptyState icon="film" title={t('lib.empty.title')} body={t('lib.empty.body')} />
                    {:else}
                        <LibraryBrowser {progress} startWith={continueItems[0]?.media_id} {onRemove}>
                            <DownloadShelf {user} />
                            <ContinueShelf bind:items={continueItems} />
                        </LibraryBrowser>
                    {/if}
                {:else if tab === 'personal'}
                    {#key refresher.count}<MediaCollection />{/key}
                {:else if tab === 'discover'}
                    {#if discoverLoading && !discover}
                        <EmptyState loading />
                    {:else if discover}
                        <DiscoverHero items={discover.trending} />
                        <DiscoverBrowsePanel onOpen={openDiscoverItem} />
                        <div class="pw-section pw-section-tight">
                            <TmdbShelf title={t('discover.trending')} items={discover.trending} />
                            <TmdbShelf title={t('discover.popular_movies')} items={discover.popular_movies} />
                            <TmdbShelf title={t('discover.popular_tv')} items={discover.popular_tv} />
                            <TmdbShelf title={t('discover.top_rated_movies')} items={discover.top_rated_movies} />
                            <TmdbShelf title={t('discover.top_rated_tv')} items={discover.top_rated_tv} />
                            {#each similarShelves as shelf (shelf.title)}
                                <TmdbShelf title={shelf.title} items={shelf.items} />
                            {/each}
                        </div>
                    {:else}
                        <EmptyState icon="compass" title={t('common.load_failed')} body={t('common.try_again')} />
                    {/if}
                {/if}
            </div>
        {/key}
    </div>
{/if}

<script lang="ts">
    import { goto, preloadData } from '$app/navigation';
    import { page } from '$app/state';
    import { api, type BookHit, type LiveGame, type MangaHit, type TmdbSearchItem } from '#lib/api.ts';
    import { bookCoverSrc, retryBookCover, validateBookCover } from '#lib/bookCover.ts';
    import { plural, t } from '#lib/i18n.svelte.ts';
    import { category } from '#lib/category.svelte.ts';
    import { livePick } from '#lib/live.svelte.ts';
    import { byStart, gameState, gameTeams } from '#lib/games.ts';
    import { clickOutside } from '#lib/dismiss.ts';
    import { library, LIBRARY_MAX_AGE_MS } from '#lib/library.svelte.ts';
    import { titleHref } from '#lib/mediaKind.ts';
    import { currentKind, currentTab, homeHref, TABS } from '#lib/nav.ts';
    import { desk } from '#lib/viewport.svelte.ts';
    import ActiveMark from '#lib/components/ActiveMark.svelte';
    import Crest from '#lib/components/Crest.svelte';
    import Icon from '#lib/components/Icon.svelte';
    import InboxList from '#lib/components/InboxList.svelte';
    import Ring from '#lib/components/Ring.svelte';
    import Wordmark from '#lib/components/Wordmark.svelte';
    import { inbox } from '#lib/inbox.svelte.ts';

    let { back = false }: { back?: boolean } = $props();

    const tabs = $derived(TABS[category.current]);
    const activeTab = $derived(page.url.pathname === '/' ? currentTab(category.current, page.url) : '');

    /** Time after which the schedule is loaded again for a search. */
    const LIVE_MAX_AGE_MS = 120_000;
    const LIVE_HITS_MAX = 5;

    let q = $state('');
    let searchResults = $state<TmdbSearchItem[]>([]);
    let liveHits = $state<LiveGame[]>([]);
    let liveCache: { at: number; games: LiveGame[] } | null = null;
    let mangaHits = $state<MangaHit[]>([]);
    let bookHits = $state<BookHit[]>([]);
    let searchOpen = $state(false);
    let searchBusy = $state(false);
    let opening = $state<number | null>(null);
    let searchPillRef = $state<HTMLDivElement>();
    let searchInputRef = $state<HTMLInputElement>();
    let timer: ReturnType<typeof setTimeout> | undefined;

    $effect(() => {
        if (searchOpen) library.refresh(LIBRARY_MAX_AGE_MS);
    });

    function onSearchInput() {
        clearTimeout(timer);
        const trimmed = q.trim();
        if (trimmed.length < 2) {
            searchResults = [];
            searchOpen = trimmed.length > 0;
            return;
        }
        searchOpen = true;
        timer = setTimeout(runSearch, 250);
    }

    async function liveSearch(query: string): Promise<LiveGame[]> {
        const now = Date.now();
        if (!liveCache || now - liveCache.at > LIVE_MAX_AGE_MS) {
            try {
                liveCache = { at: now, games: (await api.liveSchedule()).games };
            } catch {
                return [];
            }
        }
        const needle = query.trim().toLowerCase();
        if (needle.length < 2) return [];
        return liveCache.games
            .filter((g) =>
                [g.label, g.away, g.home, g.league, g.espn?.away.name, g.espn?.home.name]
                    .filter(Boolean)
                    .some((f) => f!.toLowerCase().includes(needle))
            )
            .sort(byStart)
            .slice(0, LIVE_HITS_MAX);
    }

    function pickLive(g: LiveGame) {
        closeSearch();
        livePick.id = g.id;
        category.set('live');
        goto('/');
    }

    async function runSearch() {
        searchBusy = true;
        try {
            liveSearch(q).then((hits) => (liveHits = hits));
            if (category.current === 'manga') {
                mangaHits = await api.mangaSearch(q);
                searchResults = [];
                bookHits = [];
            } else if (category.current === 'books') {
                bookHits = await api.bookSearch(q);
                searchResults = [];
                mangaHits = [];
            } else {
                searchResults = await api.search(q);
                mangaHits = [];
                bookHits = [];
            }
        } catch {
            searchResults = [];
            mangaHits = [];
            bookHits = [];
        } finally {
            searchBusy = false;
        }
    }

    function pickResult(item: TmdbSearchItem) {
        closeSearch();
        goto(titleHref(item.media_type, item.tmdb_id));
    }

    function pickManga(hit: MangaHit) {
        closeSearch();
        goto(`/manga/${hit.md_id}`);
    }

    function pickBook(hit: BookHit) {
        closeSearch();
        if (hit.kind === 'series') {
            goto(`/series/${encodeURIComponent(hit.ol_key)}`);
        } else {
            goto(`/book/${hit.ol_key}`);
        }
    }

    function bookHref(hit: BookHit): string {
        return hit.kind === 'series' ? `/series/${encodeURIComponent(hit.ol_key)}` : `/book/${hit.ol_key}`;
    }

    function clearQuery() {
        q = '';
        searchResults = [];
        mangaHits = [];
        bookHits = [];
        liveHits = [];
        searchOpen = false;
    }

    function closeSearch() {
        searchOpen = false;
        liveHits = [];
        q = '';
        searchResults = [];
        mangaHits = [];
        bookHits = [];
        searchInputRef?.blur();
    }

    $effect(() => {
        if (!searchOpen) return;
        const onDoc = (ev: MouseEvent) => {
            if (searchPillRef && !searchPillRef.contains(ev.target as Node)) {
                searchOpen = false;
            }
        };
        const onKey = (ev: KeyboardEvent) => {
            if (ev.key === 'Escape') closeSearch();
        };
        document.addEventListener('mousedown', onDoc);
        document.addEventListener('keydown', onKey);
        return () => {
            document.removeEventListener('mousedown', onDoc);
            document.removeEventListener('keydown', onKey);
        };
    });

    function goBack() {
        if (typeof history !== 'undefined' && history.length > 1) {
            history.back();
        } else {
            goto('/');
        }
    }

    let bellOpen = $state(false);

    $effect(() => inbox.start());

    function toggleBell() {
        bellOpen = !bellOpen;
        if (bellOpen) inbox.markSeen();
    }
</script>

<div class="pw-topbar">
    <div class="pw-topbar-inner">
        {#if back}
            <button class="pw-sq pw-back" onclick={goBack} aria-label={t('nav.back')} title={t('nav.back')}>
                <Icon name="chevron-left" class="w-4 h-4" strokeWidth={2.2} />
            </button>
        {/if}

        {#if desk.current}
            <div class="pw-search-wrap" bind:this={searchPillRef}>
                <label class="pw-search-pill">
                    <Icon name="search" class="pw-search-icon" strokeWidth={2} />
                    <input
                        bind:this={searchInputRef}
                        class="pw-search-input"
                        bind:value={q}
                        oninput={onSearchInput}
                        onfocus={() => (searchOpen = true)}
                        placeholder={t(`search.placeholder.${category.current}`)}
                        aria-label={t('nav.search')}
                        spellcheck="false"
                        autocomplete="off"
                        data-search
                    />
                    {#if q}
                        <button class="pw-search-clear" onclick={clearQuery} aria-label={t('nav.clear')}>
                            <Icon name="close" class="w-3.5 h-3.5" strokeWidth={2.2} />
                        </button>
                    {:else}
                        <kbd class="pw-key">/</kbd>
                    {/if}
                </label>

                {#if searchOpen && q.trim().length >= 2}
                    <div class="pw-search-results">
                        {#if liveHits.length > 0}
                            <div class="pw-live-hits">
                                {#each liveHits as g (g.id)}
                                    {@const isLive = gameState(g) === 'live'}
                                    {@const meta = [g.espn?.detail, g.espn?.network].filter(Boolean).join(' · ')}
                                    <button class="pw-search-result" onclick={() => pickLive(g)}>
                                        <span class="pw-live-crest"><Crest team={gameTeams(g)[0]} size={34} /></span>
                                        <div class="pw-search-result-info">
                                            <p class="pw-search-result-title">{g.label}</p>
                                            {#if meta}<p class="pw-search-result-desc">{meta}</p>{/if}
                                            <div class="pw-search-result-tags">
                                                <span class="pw-search-result-kind" class:pw-live-kind={isLive}>
                                                    {t(isLive ? 'live.status.live' : 'live.status.soon')}
                                                </span>
                                                <span class="pw-search-result-year">{g.league}</span>
                                            </div>
                                        </div>
                                    </button>
                                {/each}
                            </div>
                        {/if}
                        {#if searchBusy && searchResults.length === 0 && mangaHits.length === 0 && bookHits.length === 0}
                            <div class="pw-search-empty">
                                <Ring />
                            </div>
                        {:else if searchResults.length === 0 && mangaHits.length === 0 && bookHits.length === 0}
                            {#if liveHits.length === 0}
                                <div class="pw-search-empty">{t('search.none', { q })}</div>
                            {/if}
                        {:else if mangaHits.length > 0}
                            {#each mangaHits.slice(0, 8) as r (r.md_id)}
                                <button
                                    class="pw-search-result"
                                    onclick={() => pickManga(r)}
                                    onpointerenter={() => preloadData(`/manga/${r.md_id}`)}
                                >
                                    {#if r.cover_url}
                                        <img class="pw-search-poster" src={r.cover_url} alt="" loading="lazy" />
                                    {:else}
                                        <div class="pw-search-poster pw-search-poster-empty">?</div>
                                    {/if}
                                    <div class="pw-search-result-info">
                                        <p class="pw-search-result-title">{r.title}</p>
                                        {#if r.description}
                                            <p class="pw-search-result-desc">{r.description}</p>
                                        {/if}
                                        <div class="pw-search-result-tags">
                                            <span class="pw-search-result-kind">manga</span>
                                            {#if r.year}<span class="pw-search-result-year">{r.year}</span>{/if}
                                            {#if r.status}<span class="pw-search-result-year">{r.status}</span>{/if}
                                        </div>
                                    </div>
                                </button>
                            {/each}
                        {:else if bookHits.length > 0}
                            {#each bookHits.slice(0, 8) as r (r.ol_key + ':' + (r.kind ?? 'book'))}
                                <button
                                    class="pw-search-result"
                                    class:pw-search-result-owned={r.in_library}
                                    class:pw-search-result-series={r.kind === 'series'}
                                    onclick={() => pickBook(r)}
                                    onpointerenter={() => preloadData(bookHref(r))}
                                >
                                    {#if r.kind === 'series' && r.series_covers && r.series_covers.length > 0}
                                        <div class="pw-search-poster pw-search-stack">
                                            {#each r.series_covers.slice(0, 3) as c, i (i)}
                                                <img
                                                    src={bookCoverSrc(c)}
                                                    alt=""
                                                    loading="lazy"
                                                    style="z-index: {3 - i};"
                                                    onload={(event) => validateBookCover(event, c)}
                                                    onerror={(event) => retryBookCover(event, c)}
                                                />
                                            {/each}
                                        </div>
                                    {:else if r.cover_url}
                                        <img
                                            class="pw-search-poster"
                                            src={bookCoverSrc(r.cover_url)}
                                            alt=""
                                            loading="lazy"
                                            onload={(event) => validateBookCover(event, r.cover_url!)}
                                            onerror={(event) => retryBookCover(event, r.cover_url!)}
                                        />
                                    {:else}
                                        <div class="pw-search-poster pw-search-poster-empty">?</div>
                                    {/if}
                                    <div class="pw-search-result-info">
                                        <p class="pw-search-result-title">{r.title}</p>
                                        {#if r.authors}
                                            <p class="pw-search-result-desc">{r.authors}</p>
                                        {/if}
                                        <div class="pw-search-result-tags">
                                            {#if r.kind === 'series'}
                                                <span class="pw-search-result-kind pw-search-kind-series">
                                                    {t('search.kind.series')}
                                                </span>
                                                {#if r.series_count}<span class="pw-search-result-year">
                                                        {plural('books.author.works_count', r.series_count)}
                                                    </span>{/if}
                                            {:else}
                                                <span class="pw-search-result-kind">{t('search.kind.book')}</span>
                                                {#if r.year}<span class="pw-search-result-year">{r.year}</span>{/if}
                                                {#if r.language}<span class="pw-search-result-year">
                                                        {r.language}
                                                    </span>{/if}
                                                {#if r.in_library}
                                                    <span class="pw-search-result-owned-pill">
                                                        <svg
                                                            width="10"
                                                            height="10"
                                                            viewBox="0 0 24 24"
                                                            fill="none"
                                                            stroke="currentColor"
                                                            stroke-width="3"
                                                            stroke-linecap="round"
                                                            stroke-linejoin="round"
                                                        >
                                                            <polyline points="20 6 9 17 4 12" />
                                                        </svg>
                                                        {t('media.in_library')}
                                                    </span>
                                                {/if}
                                            {/if}
                                        </div>
                                    </div>
                                </button>
                            {/each}
                        {:else}
                            {#each searchResults.slice(0, 8) as r (r.tmdb_id + r.media_type)}
                                <button
                                    class="pw-search-result"
                                    disabled={opening === r.tmdb_id}
                                    onclick={() => pickResult(r)}
                                >
                                    {#if r.poster_url}
                                        <img class="pw-search-poster" src={r.poster_url} alt="" loading="lazy" />
                                    {:else}
                                        <div class="pw-search-poster pw-search-poster-empty">?</div>
                                    {/if}
                                    <div class="pw-search-result-info">
                                        <p class="pw-search-result-title">{r.title}</p>
                                        {#if r.overview}
                                            <p class="pw-search-result-desc">{r.overview}</p>
                                        {/if}
                                        <div class="pw-search-result-tags">
                                            <span class="pw-search-result-kind">
                                                {t(`collection.kind.${r.media_type === 'tv' ? 'tv' : 'movie'}`)}
                                            </span>
                                            {#if r.year}<span class="pw-search-result-year">{r.year}</span>{/if}
                                            {#if r.vote_average}<span class="pw-search-result-rating">
                                                    ★ {r.vote_average.toFixed(1)}
                                                </span>{/if}
                                            {#if library.has(r.media_type, r.tmdb_id)}<span
                                                    class="pw-search-result-inlib"
                                                >
                                                    {t('media.in_library')}
                                                </span>{/if}
                                        </div>
                                    </div>
                                </button>
                            {/each}
                        {/if}
                    </div>
                {/if}
            </div>

            <div class="pw-bell-wrap" use:clickOutside={() => (bellOpen = false)}>
                <button
                    class="pw-sq"
                    onclick={toggleBell}
                    aria-haspopup="true"
                    aria-expanded={bellOpen}
                    aria-label={inbox.unread > 0 ? `${t('inbox.tab')}, ${inbox.unread}` : t('inbox.tab')}
                    title={t('inbox.tab')}
                >
                    <Icon name="bell" class="w-5 h-5" />
                    {#if inbox.unread > 0}
                        <span class="pw-avatar-dot">{inbox.unread > 9 ? '9+' : inbox.unread}</span>
                    {/if}
                </button>
                {#if bellOpen}
                    <div class="pw-menu pw-bell-menu">
                        <InboxList onpick={() => (bellOpen = false)} />
                    </div>
                {/if}
            </div>
        {:else}
            <Wordmark />
            {#if tabs.length > 0}
                <nav class="pw-tabs">
                    {#each tabs as tab (tab.key)}
                        <a
                            class="pw-tab"
                            href={homeHref(
                                category.current,
                                tab.key,
                                tab.key === 'discover' ? null : currentKind(page.url)
                            )}
                            aria-current={activeTab === tab.key ? 'page' : undefined}
                            aria-label={t(tab.label)}
                        >
                            {#if activeTab === tab.key}<ActiveMark group="view" strong />{/if}
                            <Icon name={tab.icon} class="w-5 h-5" solid />
                            <span>{t(tab.label)}</span>
                        </a>
                    {/each}
                </nav>
            {/if}
        {/if}
    </div>
</div>

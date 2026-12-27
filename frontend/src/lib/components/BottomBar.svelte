<script lang="ts">
    import Icon from '#lib/components/Icon.svelte';
    import { CATEGORY_ICON } from '#lib/nav.ts';
    import { tick } from 'svelte';
    import { goto, preloadData } from '$app/navigation';
    import { page } from '$app/state';
    import { api, type BookHit, type MangaHit, type TmdbSearchItem, type User } from '#lib/api.ts';
    import { bookCoverSrc, retryBookCover, validateBookCover } from '#lib/bookCover.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { category, CATEGORIES, type Category } from '#lib/category.svelte.ts';
    import { clickOutside } from '#lib/dismiss.ts';
    import UserMenu from '#lib/components/UserMenu.svelte';
    import InboxList from '#lib/components/InboxList.svelte';
    import Ring from '#lib/components/Ring.svelte';
    import { inbox } from '#lib/inbox.svelte.ts';
    import { titleHref } from '#lib/mediaKind.ts';

    let { user }: { user: User } = $props();
    let sheet = $state<'cat' | 'search' | 'inbox' | 'me' | null>(null);

    $effect(() => inbox.start());

    let q = $state('');
    let results = $state<TmdbSearchItem[]>([]);
    let mangaHits = $state<MangaHit[]>([]);
    let bookHits = $state<BookHit[]>([]);
    let busy = $state(false);
    let searchInput = $state<HTMLInputElement>();
    let timer: ReturnType<typeof setTimeout> | undefined;

    function close() {
        sheet = null;
        q = '';
        results = [];
        mangaHits = [];
        bookHits = [];
    }

    function toggle(s: 'cat' | 'search' | 'inbox' | 'me') {
        sheet = sheet === s ? null : s;
        if (sheet === 'search') tick().then(() => searchInput?.focus());
        if (sheet === 'inbox') inbox.markSeen();
    }

    function pickCategory(c: Category) {
        category.set(c);
        close();
        if (page.url.pathname !== '/') goto('/');
    }

    function onSearchInput() {
        clearTimeout(timer);
        if (q.trim().length < 2) {
            results = [];
            mangaHits = [];
            bookHits = [];
            return;
        }
        timer = setTimeout(async () => {
            busy = true;
            try {
                if (category.current === 'manga') {
                    mangaHits = await api.mangaSearch(q);
                    results = [];
                    bookHits = [];
                } else if (category.current === 'books') {
                    bookHits = await api.bookSearch(q);
                    results = [];
                    mangaHits = [];
                } else {
                    results = await api.search(q);
                    mangaHits = [];
                    bookHits = [];
                }
            } catch {
                results = [];
                mangaHits = [];
                bookHits = [];
            } finally {
                busy = false;
            }
        }, 250);
    }

    function pickResult(item: TmdbSearchItem) {
        close();
        goto(titleHref(item.media_type, item.tmdb_id));
    }

    const initial = $derived(user.username.charAt(0).toUpperCase());
</script>

<nav class="pw-bb">
    <button class="pw-bb-item" class:is-on={sheet === 'cat'} onclick={() => toggle('cat')}>
        <Icon name="grid" class="pw-bb-icon" solid />
        <span>{t(`cat.${category.current}`)}</span>
    </button>
    <button class="pw-bb-item" class:is-on={sheet === 'search'} onclick={() => toggle('search')}>
        <Icon name="search" class="pw-bb-icon" solid />
        <span>{t('nav.search')}</span>
    </button>
    <button
        class="pw-bb-item"
        class:is-on={sheet === 'inbox'}
        aria-expanded={sheet === 'inbox'}
        onclick={() => toggle('inbox')}
    >
        <span class="pw-bb-bell">
            <Icon name="bell" class="pw-bb-icon" solid />
            {#if inbox.unread > 0}
                <span class="pw-avatar-dot">{inbox.unread > 9 ? '9+' : inbox.unread}</span>
            {/if}
        </span>
        <span>{t('inbox.tab')}</span>
    </button>
    <button class="pw-bb-item" class:is-on={sheet === 'me'} onclick={() => toggle('me')}>
        <span class="pw-bb-icon pw-bb-ava">{initial}</span>
        <span>{t('nav.profile')}</span>
    </button>
</nav>

{#if sheet === 'cat'}
    <div class="pw-bb-scrim">
        <div class="pw-bb-sheet" use:clickOutside={close}>
            {#each CATEGORIES as c (c)}
                <button class="pw-bb-row" class:is-active={c === category.current} onclick={() => pickCategory(c)}>
                    <Icon name={CATEGORY_ICON[c]} class="w-[22px] h-[22px]" solid />
                    <span class="pw-bb-row-name">{t(`cat.${c}`)}</span>
                    {#if c === category.current}
                        <Icon name="check-alt" class="w-4 h-4" strokeWidth={2.2} />
                    {/if}
                </button>
            {/each}
        </div>
    </div>
{:else if sheet === 'inbox'}
    <div class="pw-bb-scrim">
        <div class="pw-bb-sheet pw-bb-sheet-menu" use:clickOutside={close}>
            <InboxList onpick={close} />
        </div>
    </div>
{:else if sheet === 'me'}
    <div class="pw-bb-scrim">
        <div class="pw-bb-sheet pw-bb-sheet-menu" use:clickOutside={close}>
            <UserMenu {user} onclose={close} />
        </div>
    </div>
{:else if sheet === 'search'}
    <div class="pw-bb-find">
        <div class="pw-bb-find-top">
            <input
                bind:this={searchInput}
                bind:value={q}
                oninput={onSearchInput}
                placeholder={t(`search.placeholder.${category.current}`)}
                spellcheck="false"
                autocomplete="off"
            />
            <button class="pw-bb-find-cancel" onclick={close}>{t('buttons.cancel')}</button>
        </div>
        <div class="pw-bb-find-results">
            {#if busy && results.length === 0 && mangaHits.length === 0 && bookHits.length === 0}
                <div class="pw-search-empty"><Ring /></div>
            {:else if q.trim().length >= 2 && results.length === 0 && mangaHits.length === 0 && bookHits.length === 0 && !busy}
                <div class="pw-search-empty">{t('search.none', { q })}</div>
            {:else if mangaHits.length > 0}
                {#each mangaHits.slice(0, 12) as r (r.md_id)}
                    <button
                        class="pw-search-result"
                        onclick={() => {
                            close();
                            goto(`/manga/${r.md_id}`);
                        }}
                        onpointerdown={() => preloadData(`/manga/${r.md_id}`)}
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
                            </div>
                        </div>
                    </button>
                {/each}
            {:else if bookHits.length > 0}
                {#each bookHits.slice(0, 12) as r (r.ol_key + ':' + (r.kind ?? 'book'))}
                    {@const href =
                        r.kind === 'series' ? `/series/${encodeURIComponent(r.ol_key)}` : `/book/${r.ol_key}`}
                    <button
                        class="pw-search-result"
                        class:pw-search-result-owned={r.in_library}
                        class:pw-search-result-series={r.kind === 'series'}
                        onclick={() => {
                            close();
                            goto(href);
                        }}
                        onpointerdown={() => preloadData(href)}
                    >
                        {#if r.kind === 'series' && r.series_covers && r.series_covers.length > 0}
                            <div class="pw-search-poster pw-search-stack">
                                {#each r.series_covers.slice(0, 3) as c, i (i)}
                                    <img
                                        src={bookCoverSrc(c)}
                                        alt=""
                                        loading="lazy"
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
                                    <span class="pw-search-result-kind pw-search-kind-series"
                                        >{t('search.kind.series')}</span
                                    >
                                    {#if r.series_count}<span class="pw-search-result-year">{r.series_count} books</span
                                        >{/if}
                                {:else}
                                    <span class="pw-search-result-kind">{t('search.kind.book')}</span>
                                    {#if r.year}<span class="pw-search-result-year">{r.year}</span>{/if}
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
                                                stroke-linejoin="round"><polyline points="20 6 9 17 4 12" /></svg
                                            >
                                            {t('media.in_library')}
                                        </span>
                                    {/if}
                                {/if}
                            </div>
                        </div>
                    </button>
                {/each}
            {:else}
                {#each results.slice(0, 12) as r (r.tmdb_id + r.media_type)}
                    <button class="pw-search-result" onclick={() => pickResult(r)}>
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
                                <span class="pw-search-result-kind"
                                    >{t(`collection.kind.${r.media_type === 'tv' ? 'tv' : 'movie'}`)}</span
                                >
                                {#if r.year}<span class="pw-search-result-year">{r.year}</span>{/if}
                                {#if r.vote_average}<span class="pw-search-result-rating"
                                        >★ {r.vote_average.toFixed(1)}</span
                                    >{/if}
                            </div>
                        </div>
                    </button>
                {/each}
            {/if}
        </div>
    </div>
{/if}

<style>
    .pw-bb {
        position: fixed;
        left: 0;
        right: 0;
        bottom: 0;
        z-index: 90;
        display: flex;
        background: var(--pw-deep);
        padding-bottom: env(safe-area-inset-bottom);
    }
    .pw-bb-item {
        flex: 1;
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 3px;
        background: none;
        border: none;
        cursor: pointer;
        padding: 9px 0 7px;
        color: var(--pw-fg-dim);
        font-size: 11.5px;
        font-weight: 500;
    }
    .pw-bb-item :global(.pw-bb-icon) {
        width: 22px;
        height: 22px;
    }
    .pw-bb-item.is-on {
        color: var(--pw-active-fg);
    }
    .pw-bb-bell {
        position: relative;
        display: flex;
    }
    .pw-bb-bell .pw-avatar-dot {
        top: -5px;
        right: -9px;
    }
    .pw-bb-ava {
        /* disc 1px inside the box, like the drawn icons */
        border: 1px solid transparent;
        background-clip: padding-box;
        border-radius: 999px;
        background-color: var(--pw-accent);
        display: grid;
        place-items: center;
        font-size: 11px;
        font-weight: 600;
        line-height: 1;
        color: var(--pw-on-accent);
    }
    .pw-bb-scrim {
        position: fixed;
        inset: 0;
        z-index: 95;
        background: rgba(0, 0, 0, 0.55);
        display: flex;
        flex-direction: column;
        justify-content: flex-end;
    }
    .pw-bb-sheet {
        background: var(--pw-up);
        border-radius: 16px 16px 0 0;
        padding: 10px 10px calc(14px + env(safe-area-inset-bottom));
        animation: pw-bb-up 0.22s cubic-bezier(0.2, 0.7, 0.2, 1);
    }
    .pw-bb-sheet-menu {
        padding: 0 0 calc(8px + env(safe-area-inset-bottom));
        overflow: hidden;
    }
    @keyframes pw-bb-up {
        from {
            transform: translateY(40px);
            opacity: 0;
        }
    }
    .pw-bb-row {
        width: 100%;
        display: flex;
        align-items: center;
        gap: 14px;
        background: none;
        border: none;
        cursor: pointer;
        padding: 13px 12px;
        border-radius: 10px;
        color: rgba(220, 220, 225, 0.75);
        font-size: 15px;
    }
    .pw-bb-row.is-active {
        color: #fff;
        background: var(--pw-active);
    }
    .pw-bb-row-name {
        flex: 1;
        text-align: left;
    }
    .pw-bb-row.is-active :global(svg) {
        color: var(--pw-active-fg);
    }
    .pw-bb-find {
        position: fixed;
        inset: 0;
        z-index: 95;
        background: var(--pw-bg);
        display: flex;
        flex-direction: column;
    }
    .pw-bb-find-top {
        display: flex;
        align-items: center;
        gap: 4px;
        padding: calc(12px + env(safe-area-inset-top)) 12px 10px;
        border-bottom: 1px solid rgba(255, 255, 255, 0.06);
    }
    .pw-bb-find-top input {
        flex: 1;
        min-width: 0;
        background: var(--pw-up);
        border: 0;
        border-radius: 8px;
        padding: 9px 16px;
        color: #ececef;
        font-size: 16px;
        outline: none;
    }
    .pw-bb-find-cancel {
        background: none;
        border: none;
        color: var(--pw-accent);
        font-size: 15px;
        font-weight: 500;
        padding: 0 6px 0 10px;
        cursor: pointer;
        white-space: nowrap;
    }
    .pw-bb-find-results {
        flex: 1;
        overflow-y: auto;
        padding: 6px 8px calc(20px + env(safe-area-inset-bottom));
    }
</style>

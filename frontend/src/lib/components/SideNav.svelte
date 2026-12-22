<script lang="ts">
    import { goto } from '$app/navigation';
    import { page } from '$app/state';
    import { adminCounts } from '#lib/admin.svelte.ts';
    import type { CollectionKind, User } from '#lib/api.ts';
    import { category, CATEGORIES, type Category } from '#lib/category.svelte.ts';
    import { clickOutside } from '#lib/dismiss.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { library, LIBRARY_MAX_AGE_MS } from '#lib/library.svelte.ts';
    import { KIND_ICON, KIND_LABEL, KINDS } from '#lib/mediaKind.ts';
    import {
        ADMIN_PATH,
        ADMIN_TABS,
        adminHref,
        CATEGORY_ICON,
        currentAdminTab,
        currentKind,
        currentTab,
        homeHref,
        TABS
    } from '#lib/nav.ts';
    import ActiveMark from './ActiveMark.svelte';
    import Icon from './Icon.svelte';
    import RefreshButton from './RefreshButton.svelte';
    import UserMenu from './UserMenu.svelte';
    import Wordmark from './Wordmark.svelte';

    let { user }: { user: User } = $props();

    const OTHER_CATEGORIES = CATEGORIES.filter((c) => c !== 'video');

    let menuOpen = $state(false);

    const atHome = $derived(page.url.pathname === '/');
    const inAdmin = $derived(page.url.pathname === ADMIN_PATH);
    const cat = $derived(category.current);
    const tab = $derived(atHome ? currentTab(cat, page.url) : '');
    const kind = $derived(currentKind(page.url));
    /** Discover has its own filters, so kinds there lead back to the library. */
    const kindTab = $derived(cat === 'video' && tab === 'personal' ? tab : undefined);
    const filtering = $derived(cat === 'video' && (tab === 'library' || tab === 'personal'));

    $effect(() => void library.refresh(LIBRARY_MAX_AGE_MS));

    function openCategory(next: Category) {
        category.set(next);
        goto(homeHref(next));
    }

    function keptKind(key: string): CollectionKind | null {
        return cat === 'video' && key !== 'discover' ? kind : null;
    }
</script>

<aside class="side">
    <div class="top">
        <Wordmark />
        <RefreshButton />
    </div>

    <nav>
        {#if inAdmin}
            <div class="group">
                <h2>{t('admin.title')}</h2>
                {#each ADMIN_TABS as item (item.key)}
                    {@const count = adminCounts.byTab[item.key]}
                    {@const on = currentAdminTab(page.url) === item.key}
                    <a class="view" href={adminHref(item.key)} aria-current={on ? 'page' : undefined}>
                        {#if on}<ActiveMark group="view" strong />{/if}
                        <Icon name={item.icon} class="ico" solid />{t(item.label)}
                        {#if count}<em>{count}</em>{/if}
                    </a>
                {/each}
            </div>
        {:else if TABS[cat].length > 0}
            <div class="group">
                {#each TABS[cat] as item (item.key)}
                    {@const on = tab === item.key}
                    <a
                        class="view"
                        href={homeHref(cat, item.key, keptKind(item.key))}
                        aria-current={on ? 'page' : undefined}
                    >
                        {#if on}<ActiveMark group="view" strong />{/if}
                        <Icon name={item.icon} class="ico" solid />{t(item.label)}
                    </a>
                {/each}
            </div>
        {/if}

        <div class="group">
            <h2>{t('cat.video')}</h2>
            {#each [null, ...KINDS] as option (option)}
                {@const on = filtering && kind === option}
                <a
                    href={homeHref('video', kindTab, option)}
                    onclick={() => category.set('video')}
                    aria-current={on ? 'true' : undefined}
                >
                    {#if on}<ActiveMark group="kind" />{/if}
                    <Icon name={KIND_ICON[option ?? 'all']} class="ico" solid />{t(KIND_LABEL[option ?? 'all'])}
                    {#if library.loaded}<em>{library.counts[option ?? 'all']}</em>{/if}
                </a>
            {/each}
        </div>

        <div class="group">
            <h2>{t('nav.more')}</h2>
            {#each OTHER_CATEGORIES as option (option)}
                {@const on = atHome && cat === option}
                <button aria-current={on ? 'true' : undefined} onclick={() => openCategory(option)}>
                    {#if on}<ActiveMark group="kind" />{/if}
                    <Icon name={CATEGORY_ICON[option]} class="ico" solid />{t(`cat.${option}`)}
                </button>
            {/each}
        </div>
    </nav>

    <div class="group user" use:clickOutside={() => (menuOpen = false)}>
        {#if menuOpen}
            <div class="pw-menu"><UserMenu {user} onclose={() => (menuOpen = false)} /></div>
        {/if}
        <button aria-expanded={menuOpen} onclick={() => (menuOpen = !menuOpen)}>
            <span class="ava">{user.username.charAt(0).toUpperCase()}</span>
            <span class="name">{user.username}</span>
            <Icon name="chevrons-vertical" class="ico" strokeWidth={1.8} />
        </button>
    </div>
</aside>

<style>
    .side {
        position: sticky;
        z-index: 60;
        top: 0;
        display: flex;
        flex-direction: column;
        gap: 8px;
        width: var(--pw-side-w);
        height: 100dvh;
        padding: 0 12px 14px;
        background: var(--pw-deep);
    }
    /* Same height as the top bar, so both rows share one centre line */
    .top {
        display: flex;
        flex: none;
        align-items: center;
        justify-content: space-between;
        height: var(--pw-topbar-h);
        /* The icons have empty edges: the drawing itself ends in line with the counts */
        padding: 0 2px 0 10px;
    }
    nav {
        display: grid;
        align-content: start;
        flex: 1;
        gap: 22px;
        min-height: 0;
        overflow-y: auto;
        scrollbar-width: none;
    }
    .group {
        display: grid;
        gap: 1px;
    }
    .group h2 {
        margin: 0;
        padding: 0 10px 6px;
        color: var(--pw-fg-dim);
        font-size: 12.5px;
        font-weight: 500;
    }
    .group > a,
    .group > button {
        position: relative;
        isolation: isolate;
        display: flex;
        align-items: center;
        gap: 12px;
        width: 100%;
        min-height: 34px;
        padding: 0 10px;
        border: 0;
        border-radius: 7px;
        background: none;
        color: var(--pw-fg-soft);
        font: inherit;
        font-size: 14px;
        font-weight: 500;
        text-align: left;
        text-decoration: none;
        cursor: pointer;
        transition:
            background var(--pw-fast),
            color var(--pw-fast);
    }
    .group > a:hover,
    .group > button:hover {
        background: var(--pw-up);
    }
    .group > :hover :global(.ico) {
        color: inherit;
        scale: 1.1;
    }
    .group > [aria-current] {
        background: none;
        color: #fff;
        font-weight: 600;
    }
    .group > [aria-current] :is(:global(.ico), em) {
        color: var(--pw-active-fg);
    }
    .group > .view[aria-current],
    .group > .view[aria-current] :is(:global(.ico), em) {
        color: var(--pw-on-accent);
    }
    .group :focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: -2px;
    }
    .group :global(.ico) {
        flex: none;
        width: 20px;
        height: 20px;
        color: var(--pw-fg-dim);
        transition:
            color var(--pw-fast),
            scale var(--pw-medium) var(--pw-ease);
    }
    .group em {
        margin-left: auto;
        color: var(--pw-fg-dim);
        font-size: 12.5px;
        font-style: normal;
    }
    .user {
        position: relative;
    }
    .user > button {
        min-height: 42px;
    }
    .user > button :global(.ico) {
        width: 15px;
        height: 15px;
        margin-right: -4px;
        margin-left: auto;
        color: var(--pw-fg-dim);
    }
    .user .pw-menu {
        top: auto;
        right: auto;
        bottom: calc(100% + 8px);
        left: 0;
    }
    .name {
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }
    .ava {
        display: grid;
        flex: none;
        width: 24px;
        height: 24px;
        place-items: center;
        border-radius: 50%;
        background: var(--pw-accent);
        color: var(--pw-on-accent);
        font-size: 12px;
        font-weight: 700;
    }
</style>

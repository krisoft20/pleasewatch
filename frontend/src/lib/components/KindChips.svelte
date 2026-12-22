<script lang="ts">
    import { page } from '$app/state';
    import type { CollectionKind } from '#lib/api.ts';
    import { category } from '#lib/category.svelte.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import ActiveMark from './ActiveMark.svelte';
    import { KIND_LABEL, KINDS } from '#lib/mediaKind.ts';
    import { currentKind, currentTab, homeHref } from '#lib/nav.ts';

    let { counts }: { counts?: Record<CollectionKind | 'all', number> } = $props();

    const kind = $derived(currentKind(page.url));
    const tab = $derived(currentTab(category.current, page.url));
</script>

<nav class="pw-kinds" aria-label={t('collection.filter.label')}>
    {#each [null, ...KINDS] as option (option)}
        <a href={homeHref(category.current, tab, option)} aria-current={kind === option ? 'true' : undefined}>
            {#if kind === option}<ActiveMark group="kind" />{/if}
            {t(KIND_LABEL[option ?? 'all'])}{#if counts}<em>{counts[option ?? 'all']}</em>{/if}
        </a>
    {/each}
</nav>

<style>
    .pw-kinds {
        display: flex;
        gap: 4px;
        margin-inline: calc(-1 * var(--pw-gutter));
        padding-inline: var(--pw-gutter);
        margin-bottom: 14px;
        overflow-x: auto;
        scrollbar-width: none;
    }
    a {
        position: relative;
        isolation: isolate;
        display: flex;
        flex: none;
        align-items: center;
        gap: 7px;
        height: 42px;
        padding: 0 13px;
        border-radius: 8px;
        color: var(--pw-fg-soft);
        font-size: 14px;
        font-weight: 550;
        text-decoration: none;
    }
    a[aria-current] {
        color: #fff;
    }
    a[aria-current] em {
        color: var(--pw-active-fg);
    }
    a:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: -2px;
    }
    em {
        color: var(--pw-fg-dim);
        font-size: 12.5px;
        font-style: normal;
    }
</style>

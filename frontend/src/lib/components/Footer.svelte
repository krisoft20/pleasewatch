<script lang="ts">
    import { page } from '$app/state';
    import { t } from '#lib/i18n.svelte.ts';
    import { isBarePage } from '#lib/nav.ts';
    import { LICENCE, SOURCE_URL } from '#lib/project.ts';

    /** Admin has its own full-height layout. */
    const hidden = $derived(isBarePage(page.url.pathname) || page.url.pathname.startsWith('/admin'));
</script>

{#if !hidden}
    <footer>
        <a href="/about">{t('about.title')}</a>
        <a href={SOURCE_URL} target="_blank" rel="noreferrer">{t('about.source')}</a>
        <span>{LICENCE}</span>
    </footer>
{/if}

<style>
    footer {
        display: flex;
        flex-wrap: wrap;
        gap: 8px 22px;
        padding: 26px var(--pw-gutter) 30px;
        color: var(--pw-fg-faint);
        font-size: 13px;
    }
    a:hover {
        color: var(--pw-fg);
    }
    a:focus-visible {
        border-radius: 3px;
        outline: 2px solid var(--pw-accent);
        outline-offset: 3px;
    }
    :global(.pw-app:not(.has-side)) footer {
        padding-bottom: calc(96px + env(safe-area-inset-bottom));
    }
</style>

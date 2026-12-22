<script lang="ts">
    import type { Snippet } from 'svelte';
    import { t } from '#lib/i18n.svelte.ts';
    import Icon, { type IconName } from './Icon.svelte';

    let {
        title = '',
        body = '',
        icon,
        loading = false,
        children
    }: { title?: string; body?: string; icon?: IconName; loading?: boolean; children?: Snippet } = $props();
</script>

<div class="empty" class:loading role={loading ? 'status' : undefined}>
    {#if loading}
        <span class="turn"></span>
        <p>{t('common.loading')}</p>
    {:else}
        {#if icon}<Icon name={icon} class="w-10 h-10" />{/if}
        {#if title}<h2>{title}</h2>{/if}
        {#if body}<p>{body}</p>{/if}
        {@render children?.()}
    {/if}
</div>

<style>
    .empty {
        display: grid;
        justify-items: center;
        gap: 8px;
        max-width: 460px;
        margin: 0 auto;
        padding: 72px 20px;
        color: var(--pw-fg-faint);
        text-align: center;
        animation: pw-fade-up var(--pw-slow) var(--pw-ease) backwards;
    }
    /* Short waits pass without a spinner */
    .loading {
        animation-delay: 220ms;
    }
    h2 {
        margin: 6px 0 0;
        color: var(--pw-fg);
        font-size: 20px;
        font-weight: 600;
        letter-spacing: -0.02em;
    }
    p {
        margin: 0;
        color: var(--pw-fg-dim);
        font-size: 14.5px;
        line-height: 1.5;
    }
    .turn {
        width: 26px;
        height: 26px;
        border: 3px solid var(--pw-up3);
        border-top-color: var(--pw-accent);
        border-radius: 50%;
        animation: turn 0.9s linear infinite;
    }
    @keyframes turn {
        to {
            rotate: 360deg;
        }
    }
</style>

<script lang="ts">
    import type { Snippet } from 'svelte';
    import { i18n, LANGS, t } from '#lib/i18n.svelte.ts';
    import Wordmark from './Wordmark.svelte';

    let {
        title,
        lead = '',
        width = 400,
        children,
        foot
    }: { title: string; lead?: string; width?: number; children: Snippet; foot?: Snippet } = $props();
</script>

<svelte:head><title>{title} - pleasewatch</title></svelte:head>

<div class="entry">
    <div class="glow" aria-hidden="true"></div>
    <header>
        <Wordmark />
        <div role="group" aria-label={t('menu.language')}>
            {#each LANGS as lang (lang.code)}
                <button
                    class="pw-chip"
                    class:is-active={i18n.lang === lang.code}
                    aria-pressed={i18n.lang === lang.code}
                    title={lang.name}
                    onclick={() => i18n.set(lang.code)}
                >
                    {lang.code}
                </button>
            {/each}
        </div>
    </header>
    <main style:max-width="{width}px">
        <h1>{title}</h1>
        {#if lead}<p class="lead">{lead}</p>{/if}
        {@render children()}
        {#if foot}<div class="foot">{@render foot()}</div>{/if}
    </main>
</div>

<style>
    .entry {
        position: relative;
        display: grid;
        grid-template-rows: auto 1fr;
        min-height: 100dvh;
        overflow: clip;
    }
    .glow {
        position: absolute;
        inset: -20%;
        background:
            radial-gradient(38% 42% at 24% 24%, color-mix(in oklch, var(--pw-accent) 20%, transparent), transparent),
            radial-gradient(34% 38% at 80% 78%, color-mix(in oklch, var(--pw-star) 9%, transparent), transparent);
        animation: pw-drift 42s ease-in-out infinite alternate;
        pointer-events: none;
    }
    header {
        position: relative;
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 16px;
        padding: 20px 24px;
    }
    header div {
        display: flex;
        gap: 2px;
    }
    main {
        position: relative;
        align-self: center;
        justify-self: center;
        width: calc(100% - 40px);
        padding: 24px 0 12vh;
        animation: pw-fade-up var(--pw-slow) var(--pw-ease);
    }
    h1 {
        margin: 0;
        font-size: clamp(30px, 7vw, 38px);
        font-weight: 600;
        line-height: 1.1;
        letter-spacing: -0.04em;
        text-wrap: balance;
    }
    .lead {
        margin: 10px 0 0;
        color: var(--pw-fg-soft);
        font-size: 15px;
        line-height: 1.55;
        text-wrap: pretty;
    }
    main :global(form) {
        margin-top: 26px;
    }
    .foot {
        margin-top: 26px;
        color: var(--pw-fg-dim);
        font-size: 14px;
    }
    .foot :global(a) {
        color: var(--pw-accent);
        font-weight: 500;
    }
    @media (prefers-reduced-motion: reduce) {
        .glow {
            animation: none;
        }
    }
</style>

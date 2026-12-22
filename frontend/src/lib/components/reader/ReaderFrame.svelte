<script lang="ts">
    import type { Snippet } from 'svelte';
    import { fade } from 'svelte/transition';
    import { fullscreen } from '#lib/fullscreen.svelte.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { MOTION } from '#lib/motion.ts';
    import { READER_THEMES, type ReaderTheme } from '#lib/reader.ts';
    import Icon from '#lib/components/Icon.svelte';

    let {
        title,
        subtitle = '',
        theme,
        bars,
        progress = null,
        scrolls = false,
        loading = false,
        error = '',
        onBack,
        onTap,
        children,
        tools,
        bottom,
        overlay
    }: {
        title: string;
        subtitle?: string;
        theme: ReaderTheme;
        bars: boolean;
        /** Share read, 0 to 1. */
        progress?: number | null;
        /** Pages form one long strip. */
        scrolls?: boolean;
        loading?: boolean | string;
        error?: string;
        onBack: () => void;
        onTap: (x: number) => void;
        children: Snippet;
        tools?: Snippet;
        bottom?: Snippet;
        overlay?: Snippet;
    } = $props();

    const colours = $derived<{ page: string; ink: string; accent?: string; onAccent?: string }>(READER_THEMES[theme]);
    const showBars = $derived(bars || !!error);

    $effect(fullscreen.follow);
</script>

<svelte:head><title>{title} - pleasewatch</title></svelte:head>

<div
    class="reader pw-paper"
    data-theme={theme}
    style:--page={colours.page}
    style:--ink={colours.ink}
    style:--pw-accent={colours.accent}
    style:--pw-on-accent={colours.onAccent}
>
    <!-- Every tap action is also on the keyboard and in the bars -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div
        class="stage"
        class:scrolls
        onclick={(event) => {
            if (!(event.target as Element).closest('button, a')) onTap(event.clientX);
        }}
    >
        {@render children()}
    </div>

    {#if loading || error}
        <div class="message" role="status">
            {#if error}
                <p>{error}</p>
                <button class="pw-btn" onclick={onBack}>{t('reader.back')}</button>
            {:else}
                <Icon name="spinner" class="w-6 h-6 animate-spin" />
                {#if typeof loading === 'string'}<p>{loading}</p>{/if}
            {/if}
        </div>
    {/if}

    {#if showBars}
        <header transition:fade={{ duration: MOTION.medium }}>
            <button class="pw-tool" onclick={onBack} aria-label={t('reader.back')} title={t('reader.back')}>
                <Icon name="chevron-left" class="w-5 h-5" strokeWidth={2} />
            </button>
            <p>
                <b class="pw-cut">{title}</b>
                {#if subtitle}<small class="pw-cut">{subtitle}</small>{/if}
            </p>
            {#if !error}{@render tools?.()}{/if}
            {#if fullscreen.supported}
                <button
                    class="pw-tool"
                    onclick={fullscreen.toggle}
                    aria-pressed={fullscreen.active}
                    aria-label={t('reader.fullscreen')}
                    title={t('reader.fullscreen')}
                >
                    <Icon name={fullscreen.active ? 'shrink' : 'expand'} class="w-5 h-5" />
                </button>
            {/if}
        </header>
        {#if bottom && !error && !loading}
            <footer transition:fade={{ duration: MOTION.medium }}>{@render bottom()}</footer>
        {/if}
    {/if}

    {#if progress !== null && !loading && !error}
        <div class="progress"><i style:transform="scaleX({progress})"></i></div>
    {/if}
    {@render overlay?.()}
</div>

<style>
    .reader {
        position: fixed;
        z-index: var(--pw-z-screen);
        inset: 0;
        overflow: hidden;
        background: var(--page);
        color: var(--ink);
        user-select: none;
    }
    /* No empty strip where the scrollbar of the page would be */
    :global(html:has(.reader)) {
        scrollbar-gutter: auto;
    }
    .reader:not([data-theme='dark']) {
        color-scheme: light;
    }
    .stage {
        position: absolute;
        inset: 0;
        display: grid;
        place-items: center;
        overflow: auto;
        touch-action: pan-x pan-y pinch-zoom;
    }
    .scrolls {
        display: block;
    }
    .message {
        position: absolute;
        inset: 0;
        display: grid;
        place-content: center;
        justify-items: center;
        gap: 16px;
        padding: 0 24px;
        color: var(--pw-fg-dim);
        font-size: 15px;
        text-align: center;
    }
    p {
        margin: 0;
    }
    header,
    footer {
        position: absolute;
        z-index: 10;
        right: 0;
        left: 0;
        display: flex;
        align-items: center;
        gap: 6px;
        background: color-mix(in oklab, var(--pw-bg), transparent 4%);
    }
    header {
        top: 0;
        padding: calc(9px + env(safe-area-inset-top)) 12px 9px;
    }
    footer {
        bottom: 0;
        padding: 9px 12px calc(12px + env(safe-area-inset-bottom));
    }
    header p {
        display: grid;
        flex: 1;
        min-width: 0;
        padding-left: 4px;
        font-size: 14.5px;
        line-height: 1.35;
    }
    b {
        font-weight: 600;
    }
    small {
        color: var(--pw-fg-dim);
        font-size: 12.5px;
    }
    .reader :global(:is(button, input, textarea):focus-visible) {
        outline: 2px solid var(--pw-accent);
        outline-offset: 1px;
    }
    .progress {
        position: absolute;
        z-index: 11;
        right: 0;
        bottom: 0;
        left: 0;
        height: 2px;
        background: var(--pw-line);
        pointer-events: none;
    }
    .progress i {
        display: block;
        height: 100%;
        background: var(--pw-accent);
        transform-origin: left;
        transition: transform var(--pw-medium) var(--pw-ease);
    }
</style>

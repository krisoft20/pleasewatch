<script lang="ts">
    import type { Snippet } from 'svelte';
    import { MediaQuery } from 'svelte/reactivity';
    import { fade, fly } from 'svelte/transition';
    import Icon from '#lib/components/Icon.svelte';
    import { t } from '#lib/i18n.svelte.ts';
    import { MOTION } from '#lib/motion.ts';

    const phone = new MediaQuery('max-width: 640px');

    let {
        title,
        place = 'top',
        rows = false,
        sheet = phone.current,
        onBack,
        onClose,
        beside,
        children,
        footer
    }: {
        title: string;
        /** Corner next to the buttons that open the panel. */
        place?: 'top' | 'bottom';
        /** For lists: rows have their own padding, so the panel adds little. */
        rows?: boolean;
        /** Attached to the bottom edge at full width. Follows the window size when left out. */
        sheet?: boolean;
        onBack?: () => void;
        onClose: () => void;
        /** Small button right after the title. */
        beside?: Snippet;
        children: Snippet;
        footer?: Snippet;
    } = $props();

    let box = $state<HTMLElement>();

    $effect(() => {
        const back = document.activeElement as HTMLElement | null;
        box?.focus({ preventScroll: true });
        return () => back?.focus?.({ preventScroll: true });
    });
</script>

<button
    class="scrim"
    class:dim={sheet}
    tabindex="-1"
    aria-hidden="true"
    onclick={onClose}
    transition:fade={{ duration: MOTION.medium }}
></button>
<div
    bind:this={box}
    class="panel at-{place}"
    class:sheet
    role="dialog"
    aria-label={title}
    tabindex="-1"
    transition:fly={{ y: MOTION.rise * (sheet ? 6 : 2), duration: MOTION.medium }}
>
    <header>
        {#if onBack}
            <button class="pw-tool" onclick={onBack} aria-label={t('common.back')} title={t('common.back')}>
                <Icon name="chevron-left" class="w-[18px] h-[18px]" strokeWidth={2} />
            </button>
        {/if}
        <h2>{title}</h2>
        {@render beside?.()}
        <button class="pw-tool" onclick={onClose} aria-label={t('common.close')} title={t('common.close')}>
            <Icon name="close" class="w-[18px] h-[18px]" strokeWidth={2} />
        </button>
    </header>
    <div class="body" class:rows>{@render children()}</div>
    {#if footer}<footer>{@render footer()}</footer>{/if}
</div>

<style>
    .scrim {
        position: absolute;
        z-index: 39;
        inset: 0;
        border: 0;
        background: none;
        cursor: default;
    }
    .dim {
        background: rgb(0 0 0 / 0.5);
    }
    .panel {
        position: absolute;
        z-index: 40;
        right: 12px;
        display: flex;
        flex-direction: column;
        width: 372px;
        max-height: calc(100% - 150px);
        overflow: hidden;
        border-radius: 14px;
        outline: 0;
        background: var(--pw-bg);
        box-shadow:
            0 0 0 1px var(--pw-line),
            0 24px 60px -18px rgb(0 0 0 / 0.6);
        color: var(--pw-fg);
    }
    .at-top {
        top: calc(64px + env(safe-area-inset-top));
    }
    .at-bottom {
        right: 32px;
        bottom: 104px;
        max-height: min(560px, calc(100% - 200px));
    }
    header {
        display: flex;
        align-items: center;
        gap: 4px;
        padding: 9px 8px 5px 18px;
    }
    header:has(> :first-child:is(button)) {
        padding-left: 8px;
    }
    header > :last-child {
        margin-left: auto;
    }
    h2 {
        min-width: 0;
        margin: 0;
        overflow: hidden;
        font-size: 16px;
        font-weight: 600;
        letter-spacing: -0.01em;
        text-overflow: ellipsis;
        white-space: nowrap;
    }
    .body {
        display: grid;
        grid-template-columns: minmax(0, 1fr);
        align-content: start;
        /* Without it rows with a long description are squeezed when the list is scrolled */
        grid-auto-rows: max-content;
        gap: 16px;
        min-height: 0;
        padding: 4px 18px 18px;
        overflow-y: auto;
        overscroll-behavior: contain;
        scrollbar-width: thin;
    }
    .rows {
        gap: 0;
        padding: 2px 8px 10px;
    }
    footer {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 8px;
        padding: 12px 18px;
        background: var(--pw-deep);
    }
    .sheet {
        top: auto;
        right: 0;
        bottom: 0;
        left: 0;
        width: auto;
        max-width: 560px;
        max-height: 72%;
        margin-inline: auto;
        border-radius: 16px 16px 0 0;
    }
    .sheet > :last-child {
        padding-bottom: calc(18px + env(safe-area-inset-bottom));
    }
</style>

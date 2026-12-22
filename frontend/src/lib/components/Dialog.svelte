<script lang="ts">
    import type { Snippet } from 'svelte';
    import { fade, fly } from 'svelte/transition';
    import { t } from '#lib/i18n.svelte.ts';
    import { MOTION } from '#lib/motion.ts';
    import Icon from './Icon.svelte';

    let {
        title,
        label = title,
        width = 520,
        locked = false,
        onClose,
        children,
        footer
    }: {
        /** Heading. Without it only the close button is drawn at the top. */
        title?: string;
        label?: string;
        width?: number;
        /** Set while work that cannot be interrupted is running. */
        locked?: boolean;
        onClose: () => void;
        children: Snippet;
        footer?: Snippet;
    } = $props();

    let box = $state<HTMLDialogElement>();
    let card = $state<HTMLElement>();
    let closeButton = $state<HTMLButtonElement>();

    $effect(() => {
        const back = document.activeElement as HTMLElement | null;
        box?.showModal();
        // Without a field to type in, the browser picks the close button
        if (document.activeElement === closeButton) card?.focus();
        return () => back?.focus?.();
    });

    function close() {
        if (!locked) onClose();
    }
</script>

<dialog
    bind:this={box}
    aria-label={label}
    transition:fade={{ duration: MOTION.medium }}
    oncancel={(e) => {
        e.preventDefault();
        close();
    }}
    onclick={(e) => e.target === box && close()}
>
    <div
        class="card"
        bind:this={card}
        tabindex="-1"
        style:max-width="{width}px"
        in:fly={{ y: MOTION.rise * 2, duration: MOTION.medium }}
    >
        <header class:bare={!title}>
            {#if title}<h2>{title}</h2>{/if}
            <button
                bind:this={closeButton}
                onclick={close}
                disabled={locked}
                aria-label={t('common.close')}
                title={t('common.close')}
            >
                <Icon name="close" class="w-[18px] h-[18px]" strokeWidth={2} />
            </button>
        </header>
        <div class="body">{@render children()}</div>
        {#if footer}<footer>{@render footer()}</footer>{/if}
    </div>
</dialog>

<style>
    dialog {
        display: grid;
        width: 100%;
        max-width: none;
        height: 100%;
        max-height: none;
        margin: 0;
        padding: 24px;
        place-items: center;
        overflow: hidden;
        border: 0;
        background: rgb(10 11 12 / 0.68);
        color: var(--pw-fg);
    }
    dialog::backdrop {
        background: none;
    }
    .card {
        --pw-well: var(--pw-bg);
        position: relative;
        display: flex;
        flex-direction: column;
        width: 100%;
        max-height: 100%;
        overflow: hidden;
        border-radius: 14px;
        background: var(--pw-up);
        box-shadow: 0 30px 80px -20px rgb(0 0 0 / 0.8);
        outline: 0;
    }
    header {
        display: flex;
        align-items: center;
        gap: 12px;
        padding: 14px 12px 10px 20px;
    }
    .bare {
        position: absolute;
        z-index: 2;
        top: 0;
        right: 0;
    }
    h2 {
        flex: 1;
        min-width: 0;
        margin: 0;
        font-size: 18px;
        font-weight: 600;
        letter-spacing: -0.02em;
    }
    button {
        display: grid;
        flex: none;
        width: 36px;
        height: 36px;
        padding: 0;
        place-items: center;
        border: 0;
        border-radius: 8px;
        background: none;
        color: var(--pw-fg-dim);
        cursor: pointer;
    }
    button:hover {
        background: var(--pw-up2);
        color: var(--pw-fg);
    }
    button:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: -2px;
    }
    .body {
        min-height: 0;
        padding: 4px 20px 20px;
        overflow-y: auto;
    }
    footer {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 8px;
        padding: 14px 20px;
        background: var(--pw-bg);
    }

    /* On phones the dialog sits at the bottom edge, near the thumb */
    @media (max-width: 640px) {
        dialog {
            padding: 40px 0 0;
            place-items: end center;
        }
        .card {
            border-radius: 16px 16px 0 0;
        }
        footer,
        .body:last-child {
            padding-bottom: calc(20px + env(safe-area-inset-bottom));
        }
    }
</style>

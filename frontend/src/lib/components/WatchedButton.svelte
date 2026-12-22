<script lang="ts">
    import { t } from '#lib/i18n.svelte.ts';
    import WatchedMark from './WatchedMark.svelte';

    /** `title` is the episode the button belongs to, read by screen readers. */
    let { watched, title, onclick }: { watched: boolean; title: string; onclick: () => void } = $props();

    let justMarked = $state(false);
    const hint = $derived(watched ? t('media.mark_unwatched') : t('media.mark_watched'));

    function toggle() {
        justMarked = !watched;
        onclick();
    }
</script>

<button class:pop={justMarked} aria-pressed={watched} aria-label="{hint}: {title}" title={hint} onclick={toggle}>
    <WatchedMark {watched} />
</button>

<style>
    button {
        display: grid;
        width: var(--size, 32px);
        height: var(--size, 32px);
        padding: 0;
        place-items: center;
        border: 0;
        border-radius: 50%;
        background: none;
        cursor: pointer;
    }
    button:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: -2px;
    }
    .pop > :global(*) {
        animation: pop 0.42s var(--pw-ease);
    }
    @keyframes pop {
        40% {
            scale: 1.4;
        }
    }
</style>

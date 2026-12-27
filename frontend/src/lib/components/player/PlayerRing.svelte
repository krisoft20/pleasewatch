<script module lang="ts">
    /** Short waits pass without a ring. */
    const WAIT_MS = 250;
    /** No new delay for a ring shown again within this time. */
    const GAP_MS = 150;

    let since = 0;
    let gone = -Infinity;
    let shown = 0;
</script>

<script lang="ts">
    import { onDestroy } from 'svelte';
    import { fade } from 'svelte/transition';
    import { t } from '#lib/i18n.svelte.ts';
    import { MOTION } from '#lib/motion.ts';
    import Ring from '../Ring.svelte';

    /** `bare` leaves out the dark disc, for the ring around the play button. */
    let { bare = false }: { bare?: boolean } = $props();

    /** Width of the play button on a phone. */
    const RING_PX = 76;

    const now = performance.now();
    if (shown === 0 && now - gone > GAP_MS) since = now;
    shown++;
    const delay = Math.max(0, WAIT_MS - (now - since));

    onDestroy(() => {
        shown--;
        gone = performance.now();
    });
</script>

<div
    class:late={delay > 0}
    class:bare
    style:--delay="{delay}ms"
    role="status"
    aria-label={t('common.loading')}
    out:fade={{ duration: MOTION.medium }}
>
    <Ring size={RING_PX} />
</div>

<style>
    div {
        position: absolute;
        z-index: 23;
        top: 50%;
        left: 50%;
        border-radius: 50%;
        background: rgb(16 18 20 / 0.5);
        pointer-events: none;
        translate: -50% -50%;
    }
    .bare {
        background: none;
    }
    .late {
        animation: appear var(--pw-medium) var(--delay) backwards;
    }
    @keyframes appear {
        from {
            opacity: 0;
        }
    }
</style>

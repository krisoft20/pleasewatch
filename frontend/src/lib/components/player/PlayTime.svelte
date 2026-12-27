<script lang="ts">
    import { fmtClock } from '#lib/duration.ts';
    import { fmtHour } from '#lib/format.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { MOTION } from '#lib/motion.ts';
    import { fmtSpeed } from '#lib/player.ts';
    import { fade } from 'svelte/transition';

    /** `speed` is shown unless normal and counts for the hour at which playback ends. `spread` puts the two times at both edges. */
    let {
        current,
        duration,
        speed,
        spread = false
    }: { current: number; duration: number; speed: number; spread?: boolean } = $props();

    const LEFT_KEY = 'player-time-left';

    let showLeft = $state(localStorage.getItem(LEFT_KEY) === 'true');
    let hovered = $state(false);

    const left = $derived(Math.max(0, duration - current));
    const endsAt = $derived(hovered && left > 0 ? new Date(Date.now() + (left / speed) * 1000) : null);

    function toggle() {
        showLeft = !showLeft;
        localStorage.setItem(LEFT_KEY, String(showLeft));
    }
</script>

<button
    class:spread
    aria-pressed={showLeft}
    aria-label={t('player.show_left')}
    onclick={toggle}
    onpointerenter={(e) => (hovered = e.pointerType === 'mouse')}
    onpointerleave={() => (hovered = false)}
>
    <span>{fmtClock(current)}</span>
    {#if !spread}<i>/</i>{/if}
    <small>{showLeft ? `-${fmtClock(left)}` : fmtClock(duration)}</small>
    {#if speed !== 1}<b transition:fade={{ duration: MOTION.medium }}>{fmtSpeed(speed)}</b>{/if}
    {#if endsAt}<em>{t('player.ends_at', { time: fmtHour(endsAt) })}</em>{/if}
</button>

<style>
    button {
        position: relative;
        display: flex;
        align-items: center;
        gap: 6px;
        height: 46px;
        padding: 0 10px;
        border: 0;
        border-radius: 9px;
        background: none;
        color: inherit;
        font: inherit;
        font-size: 14.5px;
        font-weight: 600;
        font-variant-numeric: tabular-nums;
        cursor: pointer;
    }
    button:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: -2px;
    }
    i,
    small {
        color: rgb(255 255 255 / 0.66);
        font-size: inherit;
        font-style: normal;
        font-weight: 500;
        transition: color var(--pw-fast);
    }
    button:hover small {
        color: #fff;
    }
    b {
        padding: 2px 8px;
        border-radius: 99px;
        background: var(--pw-accent);
        color: var(--pw-on-accent);
        font-size: 12.5px;
        font-weight: 650;
        line-height: 1.4;
    }
    /* Between the two times, which stay at the edges */
    .spread b {
        position: absolute;
        left: 50%;
        translate: -50% 0;
    }
    em {
        position: absolute;
        left: 100%;
        color: rgb(255 255 255 / 0.66);
        font-style: normal;
        font-weight: 500;
        white-space: nowrap;
        pointer-events: none;
    }
    .spread {
        flex: 1 0 100%;
        justify-content: space-between;
        height: auto;
        min-height: 32px;
        padding: 0;
        font-size: 13px;
    }
</style>

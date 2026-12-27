<script lang="ts">
    import { prefersReducedMotion } from 'svelte/motion';
    import { expoOut } from 'svelte/easing';
    import { fmtSpeed } from '#lib/player.ts';
    import Icon from '../Icon.svelte';

    /** `at` is the place of the playhead in percent. */
    let { speed, at }: { speed: number; at: number } = $props();

    /** Width of the dot on the timeline. */
    const DOT_PX = 14;
    const GROW_MS = 150;
    const BOUNCE_MS = 100;
    const SHRINK_MS = 200;
    const BOUNCE = 0.15;

    /** Dot to pill and back, with a small bounce after `grow` ms. */
    function morph(node: HTMLElement, { grow, bounce = 0 }: { grow: number; bounce?: number }) {
        const duration = grow + bounce;
        const { offsetWidth: width, offsetHeight: height } = node;
        if (prefersReducedMotion.current) return { duration, css: (t: number) => `opacity: ${t}` };
        return {
            duration,
            css: (t: number) => {
                const passed = t * duration;
                const w = DOT_PX + (width - DOT_PX) * expoOut(Math.min(1, passed / grow));
                const h = Math.min(w, height);
                const over = Math.max(0, passed - grow);
                const scale = bounce ? 1 + BOUNCE * Math.sin((Math.PI * over) / bounce) : 1;
                return `clip-path: inset(${(height - h) / 2}px ${(width - w) / 2}px round ${height / 2}px); scale: ${scale}`;
            }
        };
    }
</script>

<span
    style:--at="{at}%"
    aria-hidden="true"
    in:morph|global={{ grow: GROW_MS, bounce: BOUNCE_MS }}
    out:morph|global={{ grow: SHRINK_MS }}
>
    {fmtSpeed(speed)}<Icon name="skip-fast" solid class="w-4 h-4" />
</span>

<style>
    /* --edge: room between the timeline and the screen edge that the pill may take */
    span {
        --width: 62px;
        --reach: calc(var(--width) / 2 - var(--edge, 0px));
        position: absolute;
        z-index: 1;
        top: 50%;
        left: clamp(var(--reach), var(--at), calc(100% - var(--reach)));
        display: flex;
        align-items: center;
        justify-content: center;
        gap: 4px;
        width: var(--width);
        height: 32px;
        border-radius: 99px;
        background: var(--pw-accent);
        color: var(--pw-on-accent);
        font-size: 13.5px;
        font-weight: 650;
        font-variant-numeric: tabular-nums;
        pointer-events: none;
        translate: -50% -50%;
    }
</style>

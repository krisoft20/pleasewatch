<script lang="ts">
    let { size = 28 }: { size?: number } = $props();

    const TURN_MS = 1000;
    // one shared angle, no jump between two rings in the same place
    const phase = -(performance.now() % TURN_MS);
</script>

<span class="ring" style:--size="{size}px" style:--turn="{TURN_MS}ms" style:--phase="{phase}ms" aria-hidden="true"
></span>

<style>
    .ring {
        --line: max(2.5px, calc(var(--size) / 19));
        --track: rgb(255 255 255 / 0.14);
        position: relative;
        display: block;
        flex: none;
        width: var(--size);
        height: var(--size);
        border-radius: 50%;
        background: conic-gradient(var(--track) 12%, var(--pw-accent) 88%, var(--head));
        mask: radial-gradient(
            closest-side,
            transparent calc(100% - var(--line) - 0.5px),
            #000 calc(100% - var(--line) + 0.5px) calc(100% - 0.5px),
            transparent
        );
        animation: pw-turn var(--turn) linear var(--phase) infinite;
        --head: color-mix(in oklch, var(--pw-accent) 45%, white);
    }
    /* Round tip of the arc */
    .ring::after {
        position: absolute;
        top: 0;
        left: calc(50% - var(--line) / 2);
        width: var(--line);
        height: var(--line);
        border-radius: 50%;
        background: var(--head);
        content: '';
    }
    @media (prefers-reduced-motion: reduce) {
        .ring {
            animation: pw-pulse 1.6s ease-in-out infinite;
        }
    }
</style>

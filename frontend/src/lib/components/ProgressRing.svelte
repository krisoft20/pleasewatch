<script lang="ts">
    let { percent, busy = false }: { percent: number; busy?: boolean } = $props();
</script>

<span class="ring" class:busy>
    <svg viewBox="0 0 48 48" aria-hidden="true">
        <circle cx="24" cy="24" r="21" pathLength="100" />
        <circle class="done" cx="24" cy="24" r="21" pathLength="100" stroke-dasharray="{busy ? 25 : percent} 100" />
    </svg>
    {#if !busy}<b>{percent}%</b>{/if}
</span>

<style>
    .ring {
        position: relative;
        display: grid;
        width: min(52px, 80cqi);
        aspect-ratio: 1;
        place-items: center;
        border-radius: 50%;
        background: rgb(17 18 20 / 0.78);
        color: #fff;
    }
    svg {
        position: absolute;
        inset: 0;
        fill: none;
        rotate: -90deg;
        stroke-width: 3.5;
    }
    circle {
        stroke: rgb(255 255 255 / 0.18);
    }
    .done {
        stroke: var(--pw-accent);
        stroke-linecap: round;
        transition: stroke-dasharray 0.9s var(--pw-ease);
    }
    b {
        font-size: 12.5px;
        font-weight: 650;
        font-variant-numeric: tabular-nums;
    }
    /* The number does not fit on the small covers of the list */
    @container (width < 60px) {
        b {
            display: none;
        }
    }
    .busy svg {
        animation: turn 1s linear infinite;
    }
    @keyframes turn {
        to {
            rotate: 270deg;
        }
    }
</style>

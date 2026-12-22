<script lang="ts" module>
    export type Bar = { key: string; label: string; value: string; note?: string; amount: number };
</script>

<script lang="ts">
    import Meter from '#lib/components/Meter.svelte';

    let { title, bars, empty = '' }: { title: string; bars: Bar[]; empty?: string } = $props();

    const most = $derived(Math.max(1, ...bars.map((bar) => bar.amount)));
</script>

<section>
    <h3>{title}</h3>
    {#if bars.length === 0}
        <p>{empty}</p>
    {:else}
        <ul>
            {#each bars as bar (bar.key)}
                <li>
                    <span class="pw-cut">{bar.label}</span>
                    <b>{bar.value}</b>
                    <Meter share={bar.amount / most} />
                    {#if bar.note}<small>{bar.note}</small>{/if}
                </li>
            {/each}
        </ul>
    {/if}
</section>

<style>
    section {
        min-width: 0;
        padding: 14px 16px 18px;
        border-radius: 10px;
        background: var(--pw-up);
    }
    h3 {
        margin: 0 0 14px;
        font-size: 14px;
        font-weight: 600;
    }
    ul {
        display: grid;
        gap: 13px;
        margin: 0;
        padding: 0;
        list-style: none;
    }
    li {
        display: grid;
        grid-template-columns: minmax(0, 1fr) auto;
        gap: 6px 12px;
        font-size: 13.5px;
    }
    li > :global(.meter) {
        grid-column: 1 / -1;
    }
    b {
        font-weight: 600;
        font-variant-numeric: tabular-nums;
    }
    small {
        grid-column: 1 / -1;
        color: var(--pw-fg-dim);
        font-size: 12px;
    }
    p {
        margin: 0;
        color: var(--pw-fg-dim);
        font-size: 13.5px;
    }
</style>

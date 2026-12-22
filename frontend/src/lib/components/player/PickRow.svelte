<script lang="ts">
    import type { Snippet } from 'svelte';
    import Icon from '../Icon.svelte';

    let {
        label,
        desc = '',
        picked,
        onPick,
        children
    }: {
        label: string;
        desc?: string;
        picked: boolean;
        onPick: () => void;
        /** Buttons after the label. */
        children?: Snippet;
    } = $props();
</script>

<div class="row" class:picked>
    <button class="pw-opt" aria-pressed={picked} onclick={onPick}>
        <span>
            <b title={label}>{label}</b>
            {#if desc}<small>{desc}</small>{/if}
        </span>
        {#if picked}<Icon name="check-alt" class="w-[18px] h-[18px]" strokeWidth={2.4} />{/if}
    </button>
    {@render children?.()}
</div>

<style>
    .row {
        display: flex;
        align-items: center;
        min-width: 0;
    }
    .picked :global(.pw-opt > :is(span, svg)) {
        color: var(--pw-accent);
    }
</style>

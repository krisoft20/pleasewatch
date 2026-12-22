<script lang="ts">
    import type { Snippet } from 'svelte';
    import { slide } from 'svelte/transition';
    import { MOTION } from '#lib/motion.ts';
    import Icon, { type IconName } from '../Icon.svelte';

    /** Rows of less use, folded under one line. */
    let {
        icon,
        label,
        count,
        open = $bindable(false),
        children
    }: { icon: IconName; label: string; count: number; open?: boolean; children: Snippet } = $props();
</script>

<button class="pw-opt" aria-expanded={open} onclick={() => (open = !open)}>
    <i class="pw-opt-lead"><Icon name={icon} class="w-5 h-5" /></i>
    <span><b>{label}</b></span>
    <em>{count}</em>
    <Icon name="chevron-down" class="arrow w-4 h-4" strokeWidth={2} />
</button>
{#if open}
    <div transition:slide={{ duration: MOTION.medium }}>{@render children()}</div>
{/if}

<style>
    button :global(.arrow) {
        transition: rotate var(--pw-medium) var(--pw-ease);
    }
    [aria-expanded='true'] :global(.arrow) {
        rotate: 180deg;
    }
</style>

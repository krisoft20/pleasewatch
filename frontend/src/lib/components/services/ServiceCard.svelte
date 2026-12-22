<script lang="ts">
    import type { Snippet } from 'svelte';
    import { slide } from 'svelte/transition';
    import Icon, { type IconName } from '#lib/components/Icon.svelte';
    import { t } from '#lib/i18n.svelte.ts';
    import { MOTION } from '#lib/motion.ts';

    let {
        name,
        icon,
        about,
        ready,
        state: stateText = t(ready ? 'services.on' : 'services.off'),
        children
    }: {
        name: string;
        icon: IconName;
        about: string;
        ready: boolean;
        state?: string;
        children: Snippet;
    } = $props();

    let open = $state(false);
</script>

<li>
    <button aria-expanded={open} onclick={() => (open = !open)}>
        <Icon name={icon} class="ico" />
        <span class="text"><b>{name}</b><small>{about}</small></span>
        <span class="pw-state" class:is-ok={ready}>{stateText}</span>
        <Icon name="chevron-down" class="arrow" strokeWidth={2} />
    </button>
    {#if open}
        <div transition:slide={{ duration: MOTION.medium }}><div class="body">{@render children()}</div></div>
    {/if}
</li>

<style>
    li {
        overflow: hidden;
        border-radius: 10px;
        background: var(--pw-up);
    }
    button {
        display: flex;
        align-items: center;
        gap: 14px;
        width: 100%;
        padding: 12px 16px;
        border: 0;
        background: none;
        color: inherit;
        font: inherit;
        text-align: left;
        cursor: pointer;
    }
    button:hover {
        background: var(--pw-up2);
    }
    button:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: -2px;
    }
    button :global(.ico) {
        flex: none;
        width: 24px;
        height: 24px;
        color: var(--pw-fg-dim);
    }
    [aria-expanded='true'] :global(.ico) {
        color: var(--pw-accent);
    }
    button :global(.arrow) {
        flex: none;
        width: 16px;
        height: 16px;
        color: var(--pw-fg-faint);
        transition: rotate var(--pw-medium) var(--pw-ease);
    }
    [aria-expanded='true'] :global(.arrow) {
        rotate: 180deg;
    }
    .text {
        display: grid;
        flex: 1;
        min-width: 0;
        font-size: 14.5px;
        line-height: 1.4;
    }
    b {
        font-weight: 600;
    }
    small {
        color: var(--pw-fg-dim);
        font-size: 13px;
    }
    .body {
        display: grid;
        grid-template-columns: minmax(0, 1fr);
        gap: 16px;
        padding: 8px 16px 18px 54px;
    }
    @media (max-width: 640px) {
        .body {
            padding-left: 16px;
        }
    }
</style>

<script lang="ts" generics="T extends string">
    import { clickOutside } from '#lib/dismiss.ts';
    import Icon from './Icon.svelte';

    let {
        value = $bindable(),
        options,
        label
    }: {
        value: T;
        options: { value: T; label: string }[];
        label: string;
    } = $props();

    let open = $state(false);
    let root = $state<HTMLElement>();
    let button = $state<HTMLButtonElement>();

    const current = $derived(options.find((option) => option.value === value));

    $effect(() => {
        if (open) root?.querySelector<HTMLElement>('[aria-selected="true"]')?.focus();
    });

    function close(focus = false) {
        open = false;
        if (focus) button?.focus();
    }

    function choose(next: T) {
        value = next;
        close(true);
    }

    function onkeydown(event: KeyboardEvent) {
        if (!open) {
            if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
            event.preventDefault();
            open = true;
            return;
        }
        if (event.key === 'Tab') return close();
        if (event.key === 'Escape') return close(true);
        const items = [...(root?.querySelectorAll<HTMLElement>('[role="option"]') ?? [])];
        const at = items.indexOf(document.activeElement as HTMLElement);
        const to = {
            ArrowDown: (at + 1) % items.length,
            ArrowUp: (at - 1 + items.length) % items.length,
            Home: 0,
            End: items.length - 1
        }[event.key];
        if (to === undefined) return;
        event.preventDefault();
        items[to].focus();
    }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="select" bind:this={root} {onkeydown} use:clickOutside={() => close()}>
    <button
        bind:this={button}
        class="open"
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-label="{label}: {current?.label}"
        onclick={() => (open = !open)}
    >
        {current?.label}
        <Icon name="chevron-down" class="arrow" strokeWidth={2.2} />
    </button>
    {#if open}
        <div class="pw-menu" role="listbox" aria-label={label}>
            {#each options as option (option.value)}
                <button role="option" aria-selected={option.value === value} onclick={() => choose(option.value)}>
                    {option.label}
                    {#if option.value === value}<Icon name="check-alt" class="w-4 h-4" strokeWidth={2.4} />{/if}
                </button>
            {/each}
        </div>
    {/if}
</div>

<style>
    .select {
        position: relative;
        flex: none;
    }
    button {
        display: flex;
        align-items: center;
        border: 0;
        color: inherit;
        font: inherit;
        font-size: 14px;
        font-weight: 500;
        white-space: nowrap;
        cursor: pointer;
    }
    .open {
        gap: 10px;
        height: var(--pw-control-h);
        padding: 0 12px 0 14px;
        border-radius: 8px;
        background: var(--pw-well, var(--pw-up));
        transition: background var(--pw-fast);
    }
    .open:hover,
    .open[aria-expanded='true'] {
        background: var(--pw-up2);
    }
    .open :global(.arrow) {
        width: 14px;
        height: 14px;
        color: var(--pw-fg-dim);
        transition: rotate var(--pw-medium) var(--pw-ease);
    }
    .open[aria-expanded='true'] :global(.arrow) {
        rotate: 180deg;
    }
    .pw-menu {
        width: max-content;
        min-width: 100%;
        padding: 6px;
        transform-origin: 100% 0;
    }
    [role='option'] {
        justify-content: space-between;
        gap: 20px;
        width: 100%;
        height: 38px;
        padding: 0 10px;
        border-radius: 7px;
        background: none;
    }
    [role='option']:hover,
    [role='option']:focus-visible {
        outline: 0;
        background: var(--pw-up2);
    }
    [aria-selected='true'] {
        color: var(--pw-accent);
    }
    .open:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: 2px;
    }
</style>

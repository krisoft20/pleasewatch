<script lang="ts" generics="T extends string">
    import { clickOutside } from '#lib/dismiss.ts';
    import Icon from './Icon.svelte';

    let {
        value = $bindable(),
        options,
        label,
        fill = false
    }: {
        value: T;
        options: { value: T; label: string; note?: string; done?: boolean }[];
        label: string;
        /** Takes the free part of a row, with the list opened from the left edge. */
        fill?: boolean;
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

{#snippet note(option: (typeof options)[number] | undefined)}
    {#if option?.note}<small class:done={option.done}>{option.note}</small>{/if}
{/snippet}

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="select" class:fill bind:this={root} {onkeydown} use:clickOutside={() => close()}>
    <button
        bind:this={button}
        class="open"
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-label="{label}: {current?.label}"
        onclick={() => (open = !open)}
    >
        <span class="value">
            <span class="name">{current?.label}</span>
            {@render note(current)}
        </span>
        <Icon name="chevron-down" class="arrow" strokeWidth={2.2} />
    </button>
    {#if open}
        <div class="pw-menu" role="listbox" aria-label={label}>
            {#each options as option (option.value)}
                <button role="option" aria-selected={option.value === value} onclick={() => choose(option.value)}>
                    <span class="name">{option.label}</span>
                    {@render note(option)}
                    <span class="tick">
                        {#if option.value === value}<Icon name="check-alt" class="w-4 h-4" strokeWidth={2.4} />{/if}
                    </span>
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
    /* The note drops to a hidden second line when there is no room next to the name */
    .value {
        display: flex;
        flex-wrap: wrap;
        align-items: baseline;
        gap: 0 8px;
        min-width: 0;
        height: 1lh;
        overflow: hidden;
    }
    .name {
        max-width: 100%;
        overflow: hidden;
        text-overflow: ellipsis;
    }
    .tick {
        flex: none;
        width: 16px;
    }
    small {
        color: var(--pw-fg-dim);
        font-size: 12.5px;
        font-weight: 450;
        line-height: inherit;
    }
    small.done {
        color: var(--pw-ok);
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
        max-height: min(60dvh, 420px);
        padding: 6px;
        overflow-y: auto;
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
    .fill {
        flex: 1;
        min-width: 0;
        max-width: 260px;
    }
    .fill > .open {
        justify-content: space-between;
        width: 100%;
    }
    .fill > .pw-menu {
        right: auto;
        left: 0;
        max-width: calc(100vw - 2 * var(--pw-gutter));
        transform-origin: 0 0;
    }
    .fill [role='option'] {
        height: var(--pw-control-h);
    }
    .fill .name {
        margin-right: auto;
    }
    .fill .value .name {
        margin-right: 0;
    }
    .open:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: 2px;
    }
</style>

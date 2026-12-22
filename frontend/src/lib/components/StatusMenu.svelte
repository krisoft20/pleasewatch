<script lang="ts" generics="T extends string">
    import { clickOutside } from '#lib/dismiss.ts';
    import Icon, { type IconName } from './Icon.svelte';

    let {
        value,
        options,
        placeholder,
        label,
        removeLabel,
        busy = false,
        busyLabel = '',
        error = '',
        open = $bindable(false),
        onChoose,
        onRemove
    }: {
        value: T | null;
        /** An option marked done has the colour of finished titles. */
        options: { value: T; label: string; icon: IconName; done?: boolean }[];
        /** Button text when nothing is chosen. */
        placeholder: string;
        label: string;
        removeLabel: string;
        busy?: boolean;
        busyLabel?: string;
        error?: string;
        open?: boolean;
        onChoose: (value: T) => void;
        onRemove: () => void;
    } = $props();

    const current = $derived(options.find((option) => option.value === value));
</script>

<div class:open class="status" use:clickOutside={() => (open = false)}>
    <button
        class="pw-btn"
        type="button"
        disabled={busy}
        aria-haspopup="menu"
        aria-expanded={open}
        onclick={() => (open = !open)}
    >
        <span class:completed={current?.done} class="state-icon" aria-hidden="true">
            <Icon
                name={current?.icon ?? 'plus'}
                class={current?.done ? 'w-3.5 h-3.5' : 'w-4 h-4'}
                strokeWidth={current?.done ? 3 : 1.8}
            />
        </span>
        <span>{busy && busyLabel ? busyLabel : (current?.label ?? placeholder)}</span>
        <Icon name="chevron-down" class="chevron" strokeWidth={1.8} />
    </button>

    {#if open}
        <div class="menu" role="menu" aria-label={label}>
            {#each options as option (option.value)}
                <button
                    class:selected={option.value === value}
                    type="button"
                    role="menuitemradio"
                    aria-checked={option.value === value}
                    disabled={busy}
                    onclick={() => onChoose(option.value)}
                >
                    <span class="radio" aria-hidden="true">
                        {#if option.value === value}<Icon name="check-alt" class="w-3 h-3" strokeWidth={3} />{/if}
                    </span>
                    <span>{option.label}</span>
                </button>
            {/each}
            {#if current}
                <button class="remove" type="button" role="menuitem" disabled={busy} onclick={onRemove}>
                    <Icon name="trash" class="w-3.5 h-3.5" strokeWidth={1.8} />
                    <span>{removeLabel}</span>
                </button>
            {/if}
            {#if error}<div class="error" role="status">{error}</div>{/if}
        </div>
    {/if}
</div>

<svelte:window onkeydown={(e) => e.key === 'Escape' && (open = false)} />

<style>
    .status {
        position: relative;
        z-index: 2;
        display: inline-flex;
    }

    .status.open {
        z-index: 100;
    }

    .state-icon {
        display: grid;
        width: 18px;
        height: 18px;
        place-items: center;
        color: rgba(255, 255, 255, 0.75);
    }

    .state-icon.completed {
        border-radius: 50%;
        background: var(--pw-plat-solid);
        color: var(--pw-on-accent);
    }

    :global(.chevron) {
        width: 13px;
        height: 13px;
        margin-left: 1px;
        opacity: 0.55;
        transition: transform 0.15s ease;
    }

    .open :global(.chevron) {
        transform: rotate(180deg);
    }

    .menu {
        position: absolute;
        top: calc(100% + 8px);
        left: 0;
        width: 220px;
        padding: 6px;
        border-radius: 10px;
        background: var(--pw-up);
        box-shadow: 0 18px 45px rgba(0, 0, 0, 0.5);
    }

    .menu button {
        display: flex;
        align-items: center;
        gap: 9px;
        width: 100%;
        min-height: 38px;
        padding: 7px 8px;
        border: 0;
        border-radius: 7px;
        background: transparent;
        color: rgba(255, 255, 255, 0.76);
        font: inherit;
        font-size: 14px;
        text-align: left;
        cursor: pointer;
    }

    .menu button:hover,
    .menu button:focus-visible {
        background: var(--pw-up2);
        color: #fff;
        outline: none;
    }

    .menu button.selected {
        color: var(--pw-fg);
    }

    .menu button:disabled {
        cursor: default;
        opacity: 0.55;
    }

    .radio {
        display: grid;
        width: 18px;
        height: 18px;
        flex: 0 0 auto;
        place-items: center;
        border: 1px solid rgba(255, 255, 255, 0.18);
        border-radius: 50%;
    }

    .selected .radio {
        border-color: var(--pw-plat-solid);
        background: var(--pw-plat-solid);
        color: var(--pw-on-accent);
    }

    .menu .remove {
        margin-top: 5px;
        padding-top: 9px;
        border-top: 1px solid rgba(255, 255, 255, 0.08);
        border-radius: 0 0 7px 7px;
        color: var(--pw-danger);
    }

    .menu .remove:hover,
    .menu .remove:focus-visible {
        color: var(--pw-danger);
    }

    .error {
        padding: 6px 8px 3px;
        color: var(--pw-danger);
        font-size: 12.5px;
        line-height: 1.35;
    }

    /* Phone layout, see viewport.svelte.ts */
    :global(.pw-app:not(.has-side)) {
        .status {
            position: static;
        }

        .menu {
            position: fixed;
            top: auto;
            right: 12px;
            bottom: calc(64px + env(safe-area-inset-bottom));
            left: 12px;
            width: auto;
            max-width: 420px;
            margin: 0 auto;
        }
    }

    @media (prefers-reduced-motion: reduce) {
        :global(.chevron) {
            transition: none;
        }
    }
</style>

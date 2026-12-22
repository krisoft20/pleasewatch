<script lang="ts" generics="T extends string | number">
    import { t } from '#lib/i18n.svelte.ts';

    let {
        label,
        options,
        value,
        onChange
    }: {
        label: string;
        /** `label` of an option is a translation key. */
        options: { value: T; label: string }[];
        value: T;
        onChange: (value: T) => void;
    } = $props();
</script>

<div role="group" aria-label={label}>
    <span>{label}</span>
    <div class="row">
        {#each options as option (option.value)}
            <button aria-pressed={value === option.value} onclick={() => onChange(option.value)}>
                {t(option.label)}
            </button>
        {/each}
    </div>
</div>

<style>
    span {
        display: block;
        margin-bottom: 7px;
        color: var(--pw-fg-dim);
        font-size: 13px;
    }
    .row {
        display: grid;
        grid-auto-columns: minmax(0, auto);
        grid-auto-flow: column;
        gap: 2px;
        padding: 3px;
        border-radius: 10px;
        background: var(--pw-up);
    }
    button {
        min-width: 0;
        height: 34px;
        padding: 0 8px;
        overflow: hidden;
        border: 0;
        border-radius: 7px;
        background: none;
        color: var(--pw-fg-dim);
        font: inherit;
        font-size: 13.5px;
        font-weight: 550;
        text-overflow: ellipsis;
        white-space: nowrap;
        cursor: pointer;
        transition: background var(--pw-fast);
    }
    button:hover {
        color: var(--pw-fg);
    }
    [aria-pressed='true'] {
        background: var(--pw-up3);
        color: var(--pw-fg);
    }
</style>

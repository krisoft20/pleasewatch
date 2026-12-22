<script lang="ts" generics="T extends string | number">
    let {
        value = $bindable(),
        options,
        label,
        onChange
    }: {
        value: T;
        options: { value: T; label: string; count?: number | null }[];
        label: string;
        onChange?: (value: T) => void;
    } = $props();
</script>

<div class="chips" role="group" aria-label={label}>
    {#each options as option (option.value)}
        <button
            class="pw-chip"
            class:is-active={value === option.value}
            aria-pressed={value === option.value}
            onclick={() => {
                value = option.value;
                onChange?.(option.value);
            }}
        >
            {option.label}{#if option.count != null}<span class="pw-chip-n">{option.count}</span>{/if}
        </button>
    {/each}
</div>

<style>
    .chips {
        display: flex;
        gap: 2px;
        min-width: 0;
        overflow-x: auto;
        scrollbar-width: none;
    }
</style>

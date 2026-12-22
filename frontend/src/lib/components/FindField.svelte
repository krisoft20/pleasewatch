<script lang="ts">
    import Icon from './Icon.svelte';

    let { value = $bindable(), label, wide = false }: { value: string; label: string; wide?: boolean } = $props();
</script>

<label class:wide>
    <Icon name="search" class="w-4 h-4" />
    <input type="search" bind:value placeholder={label} aria-label={label} />
</label>

<style>
    label {
        position: relative;
        display: flex;
        align-items: center;
    }
    label > :global(svg) {
        position: absolute;
        left: 12px;
        color: var(--pw-fg-faint);
        pointer-events: none;
    }
    input {
        width: 220px;
        height: var(--pw-control-h);
        padding: 0 12px 0 36px;
        border: 0;
        border-radius: 8px;
        background: var(--pw-well, var(--pw-up));
        color: inherit;
        font: inherit;
        font-size: 14px;
    }
    .wide {
        flex: 1 1 240px;
    }
    .wide input {
        width: 100%;
    }
    input::placeholder {
        color: var(--pw-fg-faint);
    }
    input:focus-visible {
        outline: 2px solid var(--pw-accent);
    }
    @media (max-width: 640px) {
        label,
        input {
            width: 100%;
        }
    }
</style>

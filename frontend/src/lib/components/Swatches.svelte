<script lang="ts">
    import { t } from '#lib/i18n.svelte.ts';

    let {
        label,
        names,
        colours,
        value = null,
        onPick
    }: {
        label: string;
        /** Translation key in front of each colour name. */
        names: string;
        /** CSS colour by name. */
        colours: Record<string, string>;
        value?: string | null;
        onPick: (name: string) => void;
    } = $props();
</script>

<div role="group" aria-label={label}>
    {#each Object.entries(colours) as [name, colour] (name)}
        <button
            style:background={colour}
            aria-pressed={value === name}
            aria-label={t(`${names}.${name}`)}
            title={t(`${names}.${name}`)}
            onclick={() => onPick(name)}
        ></button>
    {/each}
</div>

<style>
    div {
        display: flex;
        gap: 10px;
    }
    button {
        width: 28px;
        height: 28px;
        padding: 0;
        border: 0;
        border-radius: 50%;
        box-shadow: 0 0 0 1px var(--pw-line);
        cursor: pointer;
        transition: transform var(--pw-fast);
    }
    button:hover {
        transform: scale(1.12);
    }
    [aria-pressed='true'] {
        box-shadow:
            0 0 0 2px var(--pw-bg),
            0 0 0 4px var(--pw-fg);
    }
</style>

<script lang="ts">
    import Icon, { type IconName } from '#lib/components/Icon.svelte';
    import Meter, { type Level } from '#lib/components/Meter.svelte';

    let {
        icon,
        label,
        value,
        of,
        note,
        share,
        level
    }: {
        icon: IconName;
        label: string;
        value: string | number;
        /** Total that the value is a part of. */
        of?: string | number;
        note?: string;
        share?: number;
        level?: Level;
    } = $props();
</script>

<div class="tile">
    <span class="name"><Icon name={icon} class="w-[18px] h-[18px]" />{label}</span>
    <b
        >{value}{#if of !== undefined}<small>/ {of}</small>{/if}</b
    >
    {#if share !== undefined}<Meter {share} {level} />{/if}
    {#if note}<span class="note">{note}</span>{/if}
</div>

<style>
    .tile {
        display: flex;
        flex-direction: column;
        gap: 8px;
        min-width: 0;
        padding: 14px 16px;
        border-radius: 10px;
        background: var(--pw-up);
    }
    .name {
        display: flex;
        align-items: center;
        gap: 8px;
        color: var(--pw-fg-dim);
        font-size: 13px;
        font-weight: 500;
    }
    b {
        font-size: 24px;
        font-weight: 600;
        line-height: 1.15;
        letter-spacing: -0.03em;
        font-variant-numeric: tabular-nums;
    }
    small {
        margin-left: 6px;
        color: var(--pw-fg-dim);
        font-size: 14px;
        font-weight: 500;
        letter-spacing: 0;
    }
    .note {
        margin-top: auto;
        color: var(--pw-fg-dim);
        font-size: 12.5px;
        font-variant-numeric: tabular-nums;
    }
</style>

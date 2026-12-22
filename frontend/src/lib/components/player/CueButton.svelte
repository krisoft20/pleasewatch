<script lang="ts">
    import Icon, { type IconName } from '../Icon.svelte';

    let {
        icon,
        label,
        note = '',
        quiet = false,
        progress = 0,
        onClick
    }: {
        icon: IconName;
        label: string;
        note?: string;
        quiet?: boolean;
        /** Share of a countdown that has passed, 0 to 1. */
        progress?: number;
        onClick: () => void;
    } = $props();
</script>

<button class:quiet onclick={onClick}>
    {#if progress > 0}<i style:transform="scaleX({progress})"></i>{/if}
    <Icon name={icon} class="w-[18px] h-[18px]" />
    <span>{label}</span>
    {#if note}<small>{note}</small>{/if}
</button>

<style>
    button {
        position: relative;
        display: flex;
        align-items: center;
        gap: 10px;
        height: 46px;
        padding: 0 20px 0 16px;
        overflow: hidden;
        border: 0;
        border-radius: 10px;
        background: var(--pw-fg);
        color: var(--pw-deep);
        font: inherit;
        font-size: 15px;
        font-weight: 600;
        white-space: nowrap;
        cursor: pointer;
        transition: background var(--pw-fast);
    }
    button:hover {
        background: #fff;
    }
    .quiet {
        background: rgb(16 18 20 / 0.78);
        color: var(--pw-fg);
    }
    .quiet:hover {
        background: rgb(32 35 39 / 0.92);
    }
    button > :not(i) {
        position: relative;
    }
    i {
        position: absolute;
        inset: 0;
        background: rgb(0 0 0 / 0.16);
        transform-origin: 0 50%;
        transition: transform 1s linear;
    }
    small {
        opacity: 0.7;
        font-size: 14px;
        font-weight: 500;
        font-variant-numeric: tabular-nums;
    }
</style>

<script lang="ts">
    import Icon, { type IconName } from '../Icon.svelte';

    let {
        icon,
        label,
        desc = '',
        value,
        onChange
    }: {
        icon?: IconName;
        label: string;
        desc?: string;
        value: boolean;
        onChange: () => void;
    } = $props();
</script>

<button class="pw-opt" role="switch" aria-checked={value} aria-label={label} onclick={onChange}>
    {#if icon}<Icon name={icon} class="w-[18px] h-[18px]" />{/if}
    <span>
        <b>{label}</b>
        {#if desc}<small>{desc}</small>{/if}
    </span>
    <i class:on={value}></i>
</button>

<style>
    i {
        position: relative;
        flex: none;
        width: 36px;
        height: 21px;
        border-radius: 99px;
        background: var(--pw-up3);
        transition: background var(--pw-medium);
    }
    i::after {
        position: absolute;
        top: 3px;
        left: 3px;
        width: 15px;
        height: 15px;
        border-radius: 50%;
        background: var(--pw-fg);
        transition: translate var(--pw-medium) var(--pw-ease);
        content: '';
    }
    .on {
        background: var(--pw-accent);
    }
    .on::after {
        background: var(--pw-on-accent);
        translate: 15px 0;
    }
</style>

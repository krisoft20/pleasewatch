<script lang="ts">
    import Icon, { type IconName } from '../Icon.svelte';
    import Switch from '../Switch.svelte';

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
    {#if icon}<i class="pw-opt-lead"><Icon name={icon} class="w-5 h-5" /></i>{/if}
    <span>
        <b>{label}</b>
        {#if desc}<small>{desc}</small>{/if}
    </span>
    <Switch on={value} />
</button>

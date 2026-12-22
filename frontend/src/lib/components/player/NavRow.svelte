<script lang="ts">
    import Icon, { type IconName } from '../Icon.svelte';

    let {
        icon,
        label,
        value = '',
        count = 0,
        tone,
        leads = true,
        onClick
    }: {
        icon?: IconName;
        label: string;
        value?: string;
        count?: number;
        tone?: 'ok' | 'danger';
        /** Draws an arrow: the row opens another page of the panel. */
        leads?: boolean;
        onClick: () => void;
    } = $props();
</script>

<button class="pw-opt {tone ?? ''}" onclick={onClick}>
    {#if icon}<Icon name={icon} class="w-[18px] h-[18px]" />{/if}
    <span><b>{label}</b></span>
    {#if value}<em>{value}</em>{/if}
    {#if count > 0}<i>{count}</i>{/if}
    {#if leads}<Icon name="chevron-right" class="w-4 h-4" strokeWidth={2} />{/if}
</button>

<style>
    .ok {
        color: var(--pw-ok);
    }
    .danger {
        color: var(--pw-danger);
    }
    i {
        min-width: 20px;
        padding: 1px 6px;
        border-radius: 99px;
        background: var(--pw-accent);
        color: var(--pw-on-accent);
        font-size: 12px;
        font-style: normal;
        font-weight: 600;
        text-align: center;
    }
</style>

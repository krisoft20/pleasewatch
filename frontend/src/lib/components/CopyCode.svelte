<script lang="ts">
    import CopyButton from './CopyButton.svelte';

    let { code }: { code: string } = $props();
</script>

<div class="code">
    <pre>{code}</pre>
    <CopyButton text={code} />
</div>

<style>
    .code {
        display: flex;
        align-items: start;
        gap: 6px;
        margin: 8px 0 0;
        padding: 6px 6px 6px 14px;
        border-radius: 8px;
        background: var(--pw-deep);
    }
    pre {
        flex: 1;
        min-width: 0;
        margin: 0;
        padding: 6px 0;
        color: var(--pw-fg-soft);
        font-size: 12.5px;
        line-height: 1.55;
        white-space: pre-wrap;
        overflow-wrap: anywhere;
    }
</style>

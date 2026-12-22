<script lang="ts">
    import type { ShareKind } from '#lib/api.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import Icon from '#lib/components/Icon.svelte';
    import ShareSheet from '#lib/components/ShareSheet.svelte';

    let {
        kind,
        key,
        title,
        cover = null,
        iconOnly = false
    }: { kind: ShareKind; key: string; title: string; cover?: string | null; iconOnly?: boolean } = $props();

    let open = $state(false);
</script>

<button
    class="pw-btn"
    onclick={() => (open = true)}
    aria-label={t('share.button')}
    title={iconOnly ? t('share.button') : undefined}
>
    <Icon name="share" class="w-[18px] h-[18px]" />
    {#if !iconOnly}{t('share.button')}{/if}
</button>

{#if open}
    <ShareSheet {kind} {key} {title} {cover} onclose={() => (open = false)} />
{/if}

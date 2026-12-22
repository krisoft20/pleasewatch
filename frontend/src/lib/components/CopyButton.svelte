<script lang="ts">
    import { copyText } from '#lib/clipboard.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { tellError } from '#lib/notices.svelte.ts';
    import Icon from './Icon.svelte';

    let {
        text,
        label = t('common.copy'),
        wide = false
    }: {
        text: string;
        label?: string;
        /** Full button with the label instead of an icon. */
        wide?: boolean;
    } = $props();

    const DONE_MS = 1400;

    let done = $state(false);

    async function copy() {
        done = await copyText(text);
        if (done) setTimeout(() => (done = false), DONE_MS);
        else tellError(null, t('common.copy_failed'));
    }
</script>

<button type="button" class={wide ? 'pw-btn' : 'pw-mini'} class:done onclick={copy} aria-label={label} title={label}>
    <Icon name={done ? 'check-alt' : wide ? 'link' : 'copy'} class="w-4 h-4" strokeWidth={2.4} />
    {#if wide}<span aria-live="polite">{done ? t('common.copied') : label}</span>{/if}
</button>

<style>
    .done {
        color: var(--pw-ok);
    }
</style>

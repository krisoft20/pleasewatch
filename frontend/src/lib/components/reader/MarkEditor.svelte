<script lang="ts">
    import type { BookMark } from '#lib/api.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import HighlightDots from './HighlightDots.svelte';

    let {
        mark,
        onColour,
        onSave,
        onDelete
    }: {
        mark: BookMark;
        onColour: (colour: string) => void;
        onSave: (note: string) => void;
        onDelete: () => void;
    } = $props();

    // svelte-ignore state_referenced_locally
    let note = $state(mark.note ?? '');
</script>

{#if mark.snippet}<blockquote>{mark.snippet}</blockquote>{/if}
<HighlightDots value={mark.color} onPick={onColour} />
<label class="pw-field">
    <span>{t('reader.note')}</span>
    <textarea rows="3" bind:value={note}></textarea>
</label>
<div class="actions">
    <button class="pw-btn is-go" onclick={() => onSave(note)}>{t('common.save')}</button>
    <button class="pw-btn" onclick={onDelete}>{t('common.delete')}</button>
</div>

<style>
    blockquote {
        display: -webkit-box;
        margin: 0;
        overflow: hidden;
        color: var(--pw-fg-soft);
        font-size: 14.5px;
        font-style: italic;
        line-height: 1.5;
        -webkit-box-orient: vertical;
        -webkit-line-clamp: 4;
        line-clamp: 4;
    }
    textarea {
        width: 100%;
        font-family: inherit;
        font-size: 14.5px;
        resize: vertical;
        user-select: text;
    }
    .actions {
        display: flex;
        gap: 8px;
    }
</style>

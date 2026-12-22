<script lang="ts">
    import { flip } from 'svelte/animate';
    import { fade, fly } from 'svelte/transition';
    import { t } from '#lib/i18n.svelte.ts';
    import { MOTION } from '#lib/motion.ts';
    import { notices } from '#lib/notices.svelte.ts';
    import Dialog from './Dialog.svelte';
    import Icon from './Icon.svelte';

    const DIALOG_W = 420;

    let list = $state<HTMLElement>();

    /** Opened again for each message, which places the list above a dialog opened in between. */
    $effect(() => {
        const any = notices.notes.length > 0;
        if (!list) return;
        if (list.matches(':popover-open')) list.hidePopover();
        if (any) list.showPopover();
    });
</script>

{#if notices.question}
    {@const question = notices.question}
    <Dialog title={question.title} width={DIALOG_W} onClose={() => notices.answer(false)}>
        {#if question.body}<p class="body">{question.body}</p>{/if}
        {#snippet footer()}
            <!-- svelte-ignore a11y_autofocus -->
            <button class="pw-btn" autofocus={question.danger} onclick={() => notices.answer(false)}
                >{t('common.cancel')}</button
            >
            <!-- svelte-ignore a11y_autofocus -->
            <button
                class="pw-btn {question.danger ? 'is-harm' : 'is-go'}"
                autofocus={!question.danger}
                onclick={() => notices.answer(true)}
            >
                {question.action}
            </button>
        {/snippet}
    </Dialog>
{/if}

<div class="notes" popover="manual" role="status" bind:this={list}>
    {#each notices.notes as note (note.id)}
        <button
            class:failed={note.failed}
            animate:flip={{ duration: MOTION.medium }}
            in:fly={{ y: MOTION.rise * 2, duration: MOTION.medium }}
            out:fade={{ duration: MOTION.medium }}
            onclick={() => notices.drop(note.id)}
            title={t('common.close')}
        >
            <Icon name={note.failed ? 'warning' : 'check-alt'} class="w-[18px] h-[18px]" strokeWidth={2.2} />
            {note.text}
        </button>
    {/each}
</div>

<style>
    .body {
        margin: 0;
        color: var(--pw-fg-soft);
        font-size: 14.5px;
        line-height: 1.55;
        white-space: pre-line;
    }
    .notes {
        position: fixed;
        inset: auto 0 calc(24px + env(safe-area-inset-bottom)) 0;
        width: fit-content;
        max-width: calc(100vw - 32px);
        margin: 0 auto;
        padding: 0;
        border: 0;
        overflow: visible;
        background: none;
    }
    .notes:popover-open {
        display: grid;
        justify-items: center;
        gap: 8px;
    }
    button:not(.pw-btn) {
        display: flex;
        align-items: center;
        gap: 10px;
        padding: 12px 16px;
        border: 0;
        border-radius: 10px;
        background: var(--pw-up3);
        box-shadow: 0 18px 44px -12px rgb(0 0 0 / 0.75);
        color: var(--pw-fg);
        font: inherit;
        font-size: 14px;
        font-weight: 500;
        text-align: left;
        cursor: pointer;
    }
    button :global(svg) {
        flex: none;
        color: var(--pw-ok);
    }
    .failed :global(svg) {
        color: var(--pw-danger);
    }
    @media (max-width: 820px) {
        .notes {
            bottom: calc(84px + env(safe-area-inset-bottom));
        }
    }
</style>

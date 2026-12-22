<script lang="ts">
    import { onDestroy, onMount } from 'svelte';
    import { api, type ShareKind } from '#lib/api.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { sharePath } from '#lib/inbox.svelte.ts';
    import CopyButton from './CopyButton.svelte';
    import Dialog from './Dialog.svelte';

    let {
        kind,
        key,
        title,
        cover = null,
        onclose
    }: { kind: ShareKind; key: string; title: string; cover?: string | null; onclose: () => void } = $props();

    /** Time to take a message back before it is sent. */
    const UNDO_MS = 5000;
    const NOTE_MAX = 200;

    type Sent = 'wait' | 'busy' | 'ok' | 'err';

    let users = $state<{ id: string; username: string }[] | null>(null);
    let sent = $state<Record<string, Sent>>({});
    let note = $state('');
    const waiting = new Map<string, { timer: ReturnType<typeof setTimeout>; note: string }>();

    onMount(async () => {
        users = await api.shareUsers().catch(() => []);
    });

    onDestroy(() => {
        for (const id of [...waiting.keys()]) void deliver(id);
    });

    function send(id: string) {
        if (sent[id] === 'wait') {
            clearTimeout(waiting.get(id)?.timer);
            waiting.delete(id);
            delete sent[id];
            return;
        }
        sent[id] = 'wait';
        waiting.set(id, { timer: setTimeout(() => deliver(id), UNDO_MS), note: note.trim() });
    }

    async function deliver(id: string) {
        const message = waiting.get(id);
        clearTimeout(message?.timer);
        waiting.delete(id);
        sent[id] = 'busy';
        try {
            await api.shareSend({ to: id, kind, key, title, cover_url: cover, note: message?.note || undefined });
            sent[id] = 'ok';
        } catch {
            sent[id] = 'err';
        }
    }
</script>

<Dialog title={t('share.title')} width={420} onClose={onclose}>
    <p class="what pw-cut">{title}</p>
    <CopyButton text={location.origin + sharePath(kind, key)} label={t('share.copy')} wide />
    <label class="pw-field">
        <span>{t('share.note')}</span>
        <input bind:value={note} maxlength={NOTE_MAX} />
    </label>
    <h3>{t('share.send_to')}</h3>
    {#if !users}
        <p>{t('common.loading')}</p>
    {:else if users.length === 0}
        <p>{t('share.nobody')}</p>
    {:else}
        <ul class="pw-stack" aria-live="polite">
            {#each users as user (user.id)}
                {@const state = sent[user.id]}
                <li>
                    <button disabled={state === 'busy' || state === 'ok'} onclick={() => send(user.id)}>
                        <span class="pw-ava" aria-hidden="true">{user.username.charAt(0).toUpperCase()}</span>
                        <b class="pw-cut">{user.username}</b>
                        {#if state === 'wait'}
                            <span>{t('share.sent')} · <em>{t('share.undo')}</em></span>
                        {:else if state === 'ok'}
                            <span class="pw-state is-ok">{t('share.sent')}</span>
                        {:else if state === 'err'}
                            <span class="pw-state is-bad">{t('share.failed')}</span>
                        {:else if state === 'busy'}
                            <span>{t('common.wait')}</span>
                        {:else}
                            <em>{t('player.send')}</em>
                        {/if}
                    </button>
                </li>
            {/each}
        </ul>
    {/if}
</Dialog>

<style>
    p {
        margin: 0;
        color: var(--pw-fg-dim);
        font-size: 14.5px;
    }
    .what {
        margin-bottom: 14px;
    }
    label {
        margin-top: 18px;
    }
    h3 {
        margin: 20px 0 8px;
        font-size: 15px;
        font-weight: 600;
    }
    li button {
        display: flex;
        align-items: center;
        gap: 12px;
        width: 100%;
        padding: 9px 14px 9px 10px;
        border: 0;
        border-radius: 10px;
        background: var(--pw-bg);
        color: var(--pw-fg-dim);
        font: inherit;
        font-size: 13.5px;
        text-align: left;
        cursor: pointer;
    }
    li button:hover:not(:disabled) {
        background: var(--pw-up2);
    }
    li button:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: -2px;
    }
    li button:disabled {
        cursor: default;
    }
    b {
        flex: 1;
        color: var(--pw-fg);
        font-size: 14.5px;
        font-weight: 500;
    }
    em {
        color: var(--pw-accent);
        font-style: normal;
        font-weight: 500;
    }
</style>

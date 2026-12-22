<script lang="ts">
    import { onMount } from 'svelte';
    import { api, type BookEditor, type User } from '#lib/api.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { clickOutside } from '#lib/dismiss.ts';

    type Props = {
        olKey: string;
        onClose: () => void;
    };

    let { olKey, onClose }: Props = $props();

    let editors = $state<BookEditor[]>([]);
    let users = $state<User[]>([]);
    let pick = $state('');
    let busy = $state(false);
    let err = $state('');
    let loaded = $state(false);

    const candidates = $derived(users.filter((u) => u.role === 'user' && !editors.some((e) => e.user_id === u.id)));

    onMount(async () => {
        try {
            [editors, users] = await Promise.all([api.bookEditors(olKey), api.listUsers()]);
        } catch (e) {
            err = (e as Error).message;
        } finally {
            loaded = true;
        }
    });

    async function grant() {
        if (!pick) return;
        busy = true;
        err = '';
        try {
            editors = await api.bookEditorGrant(olKey, pick);
            pick = '';
        } catch (e) {
            err = (e as Error).message;
        } finally {
            busy = false;
        }
    }

    async function revoke(id: string) {
        busy = true;
        err = '';
        try {
            editors = await api.bookEditorRevoke(olKey, id);
        } catch (e) {
            err = (e as Error).message;
        } finally {
            busy = false;
        }
    }

    function day(s: string) {
        const d = new Date(s.includes('T') ? s : s.replace(' ', 'T') + 'Z');
        return isNaN(d.getTime()) ? s : d.toLocaleDateString([], { day: 'numeric', month: 'short', year: 'numeric' });
    }

    function onKey(e: KeyboardEvent) {
        if (e.key === 'Escape') onClose();
    }
</script>

<svelte:window onkeydown={onKey} />

<div class="pw-be-scrim">
    <div class="pw-be-pop" role="dialog" aria-label={t('edit.access.title')} use:clickOutside={onClose}>
        <div class="pw-be-head">
            <span>{t('edit.access.title')}</span>
            <button class="pw-be-x" onclick={onClose} aria-label="close">
                <svg
                    width="15"
                    height="15"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="2"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    ><line x1="18" y1="6" x2="6" y2="18" /><line x1="6" y1="6" x2="18" y2="18" /></svg
                >
            </button>
        </div>

        <div class="pw-be-list">
            {#if !loaded}
                <div class="pw-be-skel"></div>
            {:else if editors.length === 0}
                <p class="pw-be-empty">{t('edit.access.none')}</p>
            {:else}
                {#each editors as e (e.user_id)}
                    <div class="pw-be-row">
                        <span class="pw-be-avatar">{(e.username ?? '?').charAt(0).toUpperCase()}</span>
                        <span class="pw-be-who">
                            <span class="pw-be-name">{e.username ?? e.user_id}</span>
                            <span class="pw-be-since">{t('edit.access.since', { date: day(e.granted_at) })}</span>
                        </span>
                        <button class="pw-be-remove" disabled={busy} onclick={() => revoke(e.user_id)}
                            >{t('edit.access.remove')}</button
                        >
                    </div>
                {/each}
            {/if}
        </div>

        <div class="pw-be-grant">
            {#if loaded && candidates.length === 0}
                <p class="pw-be-empty">{t('edit.access.nobody')}</p>
            {:else}
                <select class="pw-be-select" bind:value={pick} aria-label={t('edit.access.pick')} disabled={!loaded}>
                    <option value="">{t('edit.access.pick')}</option>
                    {#each candidates as u (u.id)}
                        <option value={u.id}>{u.username}</option>
                    {/each}
                </select>
                <button class="pw-be-give" disabled={!pick || busy} onclick={grant}>{t('edit.access.give')}</button>
            {/if}
        </div>
        {#if err}
            <p class="pw-be-err">{err}</p>
        {/if}
    </div>
</div>

<style>
    .pw-be-scrim {
        position: fixed;
        inset: 0;
        z-index: 120;
        background: rgba(0, 0, 0, 0.55);
        display: flex;
        align-items: center;
        justify-content: center;
        padding: 16px;
    }
    .pw-be-pop {
        width: 100%;
        max-width: 400px;
        max-height: min(80vh, 600px);
        display: flex;
        flex-direction: column;
        background: var(--ed-raised);
        border: 1px solid rgb(var(--ed-ink) / 0.08);
        border-radius: 16px;
        overflow: hidden;
        animation: pw-be-in 0.18s cubic-bezier(0.2, 0.7, 0.2, 1);
    }
    @keyframes pw-be-in {
        from {
            transform: translateY(14px);
            opacity: 0;
        }
    }
    .pw-be-head {
        display: flex;
        align-items: center;
        justify-content: space-between;
        padding: 14px 16px 10px;
        font-size: 14px;
        font-weight: 600;
        color: var(--ed-strong);
    }
    .pw-be-x {
        width: 32px;
        height: 32px;
        margin: -6px -8px -6px 0;
        display: inline-flex;
        align-items: center;
        justify-content: center;
        border: 0;
        border-radius: 8px;
        background: transparent;
        color: rgb(var(--ed-fg-rgb) / 0.6);
        cursor: pointer;
    }
    .pw-be-x:hover {
        background: rgb(var(--ed-ink) / 0.07);
        color: var(--ed-hi);
    }
    .pw-be-list {
        overflow-y: auto;
        padding: 0 8px 4px;
    }
    .pw-be-empty {
        margin: 0;
        padding: 6px 8px 10px;
        font-size: 13px;
        color: rgb(var(--ed-fg-rgb) / 0.55);
    }
    .pw-be-row {
        display: flex;
        align-items: center;
        gap: 10px;
        padding: 8px;
        border-radius: 8px;
    }
    .pw-be-row:hover {
        background: rgb(var(--ed-ink) / 0.04);
    }
    .pw-be-avatar {
        flex: none;
        width: 30px;
        height: 30px;
        border-radius: 50%;
        display: inline-flex;
        align-items: center;
        justify-content: center;
        background: var(--pw-accent);
        color: #08090b;
        font-size: 13px;
        font-weight: 700;
    }
    .pw-be-who {
        display: flex;
        flex-direction: column;
        min-width: 0;
        flex: 1;
    }
    .pw-be-name {
        font-size: 14px;
        color: var(--ed-strong);
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }
    .pw-be-since {
        font-size: 11.5px;
        color: rgb(var(--ed-fg-rgb) / 0.45);
    }
    .pw-be-remove {
        flex: none;
        min-height: 32px;
        padding: 0 10px;
        border: 0;
        border-radius: 7px;
        background: transparent;
        color: rgb(var(--ed-fg-rgb) / 0.6);
        font-size: 12.5px;
        cursor: pointer;
    }
    .pw-be-remove:hover:not(:disabled) {
        background: rgba(239, 68, 68, 0.16);
        color: var(--ed-danger);
    }
    .pw-be-grant {
        display: flex;
        gap: 8px;
        padding: 10px 16px 16px;
        border-top: 1px solid rgb(var(--ed-ink) / 0.06);
    }
    .pw-be-select {
        flex: 1;
        min-width: 0;
        height: 38px;
        padding: 0 10px;
        border-radius: 8px;
        border: 1px solid rgb(var(--ed-ink) / 0.1);
        background: rgb(var(--ed-ink) / 0.05);
        color: var(--ed-strong);
        font-size: 14px;
    }
    .pw-be-select option {
        background: var(--ed-raised);
    }
    .pw-be-give {
        flex: none;
        height: 38px;
        padding: 0 16px;
        border-radius: 8px;
        border: 0;
        background: var(--pw-accent);
        color: #08090b;
        font-weight: 600;
        font-size: 14px;
        cursor: pointer;
    }
    .pw-be-give:disabled {
        opacity: 0.4;
        cursor: default;
    }
    .pw-be-select:focus-visible,
    .pw-be-give:focus-visible,
    .pw-be-remove:focus-visible,
    .pw-be-x:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: 2px;
    }
    .pw-be-err {
        margin: -6px 16px 14px;
        font-size: 12px;
        color: var(--ed-warn);
    }
    .pw-be-skel {
        height: 46px;
        margin: 4px;
        border-radius: 8px;
        background: rgb(var(--ed-ink) / 0.04);
        animation: pw-pulse 1.6s ease-in-out infinite;
    }
</style>

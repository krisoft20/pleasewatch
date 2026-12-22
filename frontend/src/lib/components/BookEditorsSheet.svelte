<script lang="ts">
    import { onMount } from 'svelte';
    import { api, type BookEditor, type User } from '#lib/api.ts';
    import { fmtDay } from '#lib/format.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { tellError } from '#lib/notices.svelte.ts';
    import Dialog from './Dialog.svelte';
    import EmptyState from './EmptyState.svelte';
    import SelectMenu from './SelectMenu.svelte';

    let { olKey, onClose }: { olKey: string; onClose: () => void } = $props();

    let editors = $state<BookEditor[]>([]);
    let users = $state<User[]>([]);
    let chosen = $state('');
    let busy = $state(false);
    let loading = $state(true);

    const candidates = $derived(
        users.filter((user) => user.role === 'user' && !editors.some((editor) => editor.user_id === user.id))
    );

    onMount(async () => {
        try {
            [editors, users] = await Promise.all([api.bookEditors(olKey), api.listUsers()]);
        } catch (e) {
            tellError(e, t('common.load_failed'));
        } finally {
            loading = false;
        }
    });

    async function change(request: Promise<BookEditor[]>) {
        busy = true;
        try {
            editors = await request;
            chosen = '';
        } catch (e) {
            tellError(e, t('common.save_failed'));
        } finally {
            busy = false;
        }
    }
</script>

<Dialog title={t('edit.access.title')} width={460} {onClose}>
    {#if loading}
        <EmptyState loading />
    {:else}
        {#if editors.length === 0}<p>{t('edit.access.none')}</p>{/if}
        <ul class="pw-rows">
            {#each editors as editor (editor.user_id)}
                {@const name = editor.username ?? editor.user_id}
                <li>
                    <span class="pw-ava">{name.charAt(0).toUpperCase()}</span>
                    <span class="who">
                        <b class="pw-cut">{name}</b>
                        <small>{t('edit.access.since', { date: fmtDay(editor.granted_at) })}</small>
                    </span>
                    <button
                        class="pw-btn"
                        disabled={busy}
                        onclick={() => change(api.bookEditorRevoke(olKey, editor.user_id))}
                    >
                        {t('common.remove')}
                    </button>
                </li>
            {/each}
        </ul>
        {#if candidates.length === 0}
            <p>{t('edit.access.nobody')}</p>
        {:else}
            <div class="grant">
                <SelectMenu
                    bind:value={chosen}
                    label={t('edit.access.pick')}
                    options={candidates.map((user) => ({ value: user.id, label: user.username }))}
                />
                <button
                    class="pw-btn is-go"
                    disabled={!chosen || busy}
                    onclick={() => change(api.bookEditorGrant(olKey, chosen))}
                >
                    {t('edit.access.give')}
                </button>
            </div>
        {/if}
    {/if}
</Dialog>

<style>
    p {
        margin: 0 0 12px;
        color: var(--pw-fg-dim);
        font-size: 14px;
    }
    ul + p {
        margin: 14px 0 0;
    }
    li {
        background: var(--pw-bg) !important;
    }
    .who {
        display: grid;
        flex: 1;
        min-width: 0;
        font-size: 14.5px;
    }
    b {
        font-weight: 600;
    }
    small {
        color: var(--pw-fg-dim);
        font-size: 13px;
    }
    .grant {
        display: flex;
        flex-wrap: wrap;
        gap: 8px;
        margin-top: 16px;
    }
</style>

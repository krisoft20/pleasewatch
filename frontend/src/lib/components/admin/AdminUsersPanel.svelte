<script lang="ts">
    import { onMount } from 'svelte';
    import { flip } from 'svelte/animate';
    import { adminCounts } from '#lib/admin.svelte.ts';
    import { api, type User } from '#lib/api.ts';
    import EmptyState from '#lib/components/EmptyState.svelte';
    import { fmtDay } from '#lib/format.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { MOTION } from '#lib/motion.ts';
    import { ask, tellError } from '#lib/notices.svelte.ts';
    import { refresher } from '#lib/refresher.svelte.ts';

    let { me }: { me: User } = $props();

    let users = $state<User[]>([]);
    let loading = $state(true);

    const waiting = $derived(users.filter((user) => user.role === 'pending'));
    const accounts = $derived(users.filter((user) => user.role !== 'pending'));

    async function load() {
        try {
            users = await api.listUsers();
        } catch (e) {
            tellError(e, t('common.load_failed'));
        } finally {
            loading = false;
        }
    }

    onMount(load);
    $effect(() => refresher.onRefresh(load));

    async function change(work: () => Promise<unknown>) {
        try {
            await work();
            await Promise.all([load(), adminCounts.refresh()]);
        } catch (e) {
            tellError(e, t('common.save_failed'));
        }
    }

    async function remove(user: User) {
        const agreed = await ask({
            title: t('admin.users.delete_confirm', { name: user.username }),
            body: t('admin.users.delete_confirm.body'),
            action: t('common.delete'),
            danger: true
        });
        if (agreed) await change(() => api.deleteUser(user.id));
    }
</script>

{#snippet row(user: User)}
    <span class="pw-ava">{user.username.charAt(0).toUpperCase()}</span>
    <span class="who">
        <b class="pw-cut">
            {user.username}{#if user.id === me.id}<em>{t('admin.users.you')}</em>{/if}
        </b>
        <small class="pw-cut">{user.email} · {t('admin.users.since', { date: fmtDay(user.created_at) })}</small>
    </span>
{/snippet}

{#if loading}
    <EmptyState loading />
{:else}
    {#if waiting.length > 0}
        <section>
            <h2 class="pw-h2">{t('admin.users.waiting')}<span class="pw-count">{waiting.length}</span></h2>
            <ul class="pw-rows">
                {#each waiting as user (user.id)}
                    <li animate:flip={{ duration: MOTION.medium }}>
                        {@render row(user)}
                        <span class="tools">
                            <button class="pw-btn is-go" onclick={() => change(() => api.approveUser(user.id))}>
                                {t('admin.users.approve')}
                            </button>
                            <button class="pw-btn is-danger" onclick={() => remove(user)}>
                                {t('admin.users.reject')}
                            </button>
                        </span>
                    </li>
                {/each}
            </ul>
        </section>
    {/if}
    <section>
        <h2 class="pw-h2">{t('admin.users.accounts')}<span class="pw-count">{accounts.length}</span></h2>
        <ul class="pw-rows">
            {#each accounts as user (user.id)}
                {@const admin = user.role === 'admin'}
                <li animate:flip={{ duration: MOTION.medium }}>
                    {@render row(user)}
                    {#if admin}<span class="pw-tag">{t('admin.users.admin')}</span>{/if}
                    {#if user.id !== me.id}
                        <span class="tools">
                            <button
                                class="pw-btn"
                                onclick={() => change(() => api.setUserRole(user.id, admin ? 'user' : 'admin'))}
                            >
                                {admin ? t('admin.users.demote') : t('admin.users.promote')}
                            </button>
                            <button class="pw-btn is-danger" onclick={() => remove(user)}>{t('common.delete')}</button>
                        </span>
                    {/if}
                </li>
            {/each}
        </ul>
    </section>
{/if}

<style>
    section {
        margin-bottom: 34px;
    }
    h2 {
        display: flex;
        align-items: baseline;
        gap: 10px;
        margin-bottom: 12px;
    }
    li {
        flex-wrap: wrap;
    }
    .who {
        flex: 1 1 180px;
        min-width: 0;
        font-size: 14px;
        line-height: 1.4;
    }
    b {
        font-weight: 600;
    }
    em {
        margin-left: 8px;
        color: var(--pw-fg-dim);
        font-style: normal;
        font-weight: 500;
    }
    small {
        color: var(--pw-fg-dim);
        font-size: 13px;
    }
    .tools {
        display: flex;
        gap: 6px;
    }
</style>

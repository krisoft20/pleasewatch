<script lang="ts">
    import { onMount } from 'svelte';
    import { flip } from 'svelte/animate';
    import { adminCounts } from '#lib/admin.svelte.ts';
    import { api, type DownloadStatus } from '#lib/api.ts';
    import ChipGroup from '#lib/components/ChipGroup.svelte';
    import EmptyState from '#lib/components/EmptyState.svelte';
    import Icon from '#lib/components/Icon.svelte';
    import Meter from '#lib/components/Meter.svelte';
    import { downloads, isRunning, percentOf, phaseOf } from '#lib/downloads.svelte.ts';
    import { fmtAgo } from '#lib/format.ts';
    import { plural, t } from '#lib/i18n.svelte.ts';
    import { MOTION } from '#lib/motion.ts';
    import { ask, tell, tellError } from '#lib/notices.svelte.ts';
    import { askCancelDownload } from '#lib/questions.ts';
    import { refresher } from '#lib/refresher.svelte.ts';
    import { fmtSpeed } from '#lib/speed.ts';

    type Group = 'all' | 'running' | 'complete' | 'failed';
    const GROUPS: Group[] = ['all', 'running', 'complete', 'failed'];

    let items = $state<DownloadStatus[]>([]);
    let loading = $state(true);
    let group = $state<Group>('all');

    async function load() {
        try {
            items = await api.listDownloads();
        } catch (e) {
            tellError(e, t('common.load_failed'));
        } finally {
            loading = false;
        }
    }

    onMount(() => {
        void load();
        return downloads.listen();
    });
    $effect(() => refresher.onRefresh(load));
    $effect(() => {
        if (downloads.ended > 0) void load();
    });

    function groupOf(item: DownloadStatus): Group {
        if (item.status === 'complete') return 'complete';
        return isRunning(item.status) ? 'running' : 'failed';
    }

    const now = $derived(new Map(downloads.list.map((update) => [update.download_id, update])));
    const counts = $derived(
        Object.fromEntries(
            GROUPS.map((key) => [key, items.filter((item) => key === 'all' || groupOf(item) === key).length])
        )
    );
    const shown = $derived(items.filter((item) => group === 'all' || groupOf(item) === group));

    function stateOf(item: DownloadStatus): string {
        const kind = groupOf(item);
        if (kind === 'complete') return t('admin.dl.complete');
        if (kind === 'failed') return t(item.status === 'cancelled' ? 'admin.dl.cancelled' : 'admin.dl.failed');
        const update = now.get(item.id);
        if (!update) return t('dl.queued');
        const phase = phaseOf([update]);
        return phase === 'downloading' ? fmtSpeed(update.dlspeed ?? 0) : t(`dl.${phase}`);
    }

    async function cancel(item: DownloadStatus) {
        if (!(await askCancelDownload())) return;
        try {
            await api.cancelDownload(item.id);
            downloads.forget(item.id);
            await Promise.all([load(), adminCounts.refresh()]);
        } catch (e) {
            tellError(e, t('media.error.cancel'));
        }
    }

    async function clean() {
        const agreed = await ask({
            title: t('admin.dl.clean_confirm'),
            body: t('admin.dl.clean_confirm.body'),
            action: t('common.remove'),
            danger: true
        });
        if (!agreed) return;
        try {
            const { removed } = await api.cleanupErrored();
            tell(plural('admin.dl.cleaned', removed));
            await load();
        } catch (e) {
            tellError(e, t('common.save_failed'));
        }
    }
</script>

<div class="pw-list-head">
    <ChipGroup
        bind:value={group}
        label={t('admin.tab.downloads')}
        options={GROUPS.map((key) => ({ value: key, label: t(`admin.dl.${key}`), count: counts[key] }))}
    />
    {#if counts.failed > 0}
        <span class="pw-list-tools">
            <button class="pw-btn is-danger" onclick={clean}>
                <Icon name="trash" class="w-[18px] h-[18px]" />{t('admin.dl.clean')}
            </button>
        </span>
    {/if}
</div>

{#if loading}
    <EmptyState loading />
{:else if shown.length === 0}
    <EmptyState icon="download" title={t('admin.dl.none')} />
{:else}
    <ul class="pw-rows">
        {#each shown as item (item.id)}
            {@const kind = groupOf(item)}
            {@const update = now.get(item.id)}
            {@const percent = update ? percentOf([update]) : Math.round(item.progress * 100)}
            <li animate:flip={{ duration: MOTION.medium }}>
                <span class="text">
                    <b class="pw-cut" title={item.title}>{item.title ?? item.id}</b>
                    <small>{fmtAgo(item.created_at)}</small>
                    {#if kind === 'running'}<Meter share={percent / 100} label={item.title ?? item.id} />{/if}
                </span>
                {#if kind === 'running'}<span class="pct">{percent}%</span>{/if}
                <span class="pw-state" class:is-ok={kind === 'complete'} class:is-bad={kind === 'failed'}>
                    {stateOf(item)}
                </span>
                {#if kind === 'running'}
                    <button
                        class="pw-mini is-danger"
                        onclick={() => cancel(item)}
                        aria-label={t('media.cancel_download')}
                        title={t('media.cancel_download')}
                    >
                        <Icon name="close" class="w-4 h-4" strokeWidth={2} />
                    </button>
                {/if}
            </li>
        {/each}
    </ul>
{/if}

<style>
    .text {
        display: grid;
        flex: 1;
        gap: 3px;
        min-width: 0;
        font-size: 14px;
    }
    .text > :global(.meter) {
        margin-top: 5px;
    }
    b {
        font-weight: 600;
    }
    small {
        color: var(--pw-fg-dim);
        font-size: 12.5px;
    }
    .pct {
        font-weight: 600;
        font-variant-numeric: tabular-nums;
    }
</style>

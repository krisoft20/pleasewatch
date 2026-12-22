<script lang="ts">
    import { onMount } from 'svelte';
    import { fly } from 'svelte/transition';
    import { api, type WatchStats } from '#lib/api.ts';
    import EmptyState from '#lib/components/EmptyState.svelte';
    import Icon from '#lib/components/Icon.svelte';
    import Meter from '#lib/components/Meter.svelte';
    import { fmtSpan } from '#lib/duration.ts';
    import { plural, t } from '#lib/i18n.svelte.ts';
    import { MOTION } from '#lib/motion.ts';
    import { tellError } from '#lib/notices.svelte.ts';
    import { refresher } from '#lib/refresher.svelte.ts';

    type Viewer = WatchStats['leaderboard'][number];

    const PODIUM = 3;
    const STEP_MS = 60;

    let stats = $state<WatchStats | null>(null);
    let loading = $state(true);

    async function load() {
        try {
            stats = await api.watchStats();
        } catch (e) {
            tellError(e, t('common.load_failed'));
        } finally {
            loading = false;
        }
    }

    onMount(load);
    $effect(() => refresher.onRefresh(load));

    const viewers = $derived(stats?.leaderboard ?? []);
    const most = $derived(viewers[0]?.watch_seconds || 1);
    const average = $derived(viewers.length > 0 ? (stats?.total_watch_seconds ?? 0) / viewers.length : 0);

    const nameOf = (viewer: Viewer) => viewer.username || t('admin.board.no_name');
</script>

{#snippet person(viewer: Viewer)}
    <span class="pw-ava">{nameOf(viewer).charAt(0).toUpperCase()}</span>
    <span class="who">
        <b class="pw-cut">{nameOf(viewer)}</b>
        <small>{plural('admin.board.finished', viewer.completed_episodes)}</small>
    </span>
{/snippet}

{#if loading}
    <EmptyState loading />
{:else if stats && viewers.length > 0}
    <p class="sum">
        {t('admin.board.sum', { total: fmtSpan(stats.total_watch_seconds), average: fmtSpan(average) })}
    </p>
    <ol class="podium">
        {#each viewers.slice(0, PODIUM) as viewer, i (viewer.user_id)}
            <li class="place-{i + 1}" in:fly={{ y: MOTION.rise * 2, duration: MOTION.medium, delay: i * STEP_MS }}>
                <Icon name="trophy" class="cup" />
                {@render person(viewer)}
                <strong>{fmtSpan(viewer.watch_seconds)}</strong>
                <Meter share={viewer.watch_seconds / most} />
            </li>
        {/each}
    </ol>
    {#if viewers.length > PODIUM}
        <ol class="pw-rows" start={PODIUM + 1}>
            {#each viewers.slice(PODIUM) as viewer, i (viewer.user_id)}
                <li>
                    <span class="rank">{PODIUM + i + 1}</span>
                    {@render person(viewer)}
                    <span class="bar"><Meter share={viewer.watch_seconds / most} /></span>
                    <strong>{fmtSpan(viewer.watch_seconds)}</strong>
                </li>
            {/each}
        </ol>
    {/if}
{:else}
    <EmptyState icon="trophy" title={t('admin.board.none')} body={t('admin.board.none.body')} />
{/if}

<style>
    .sum {
        margin: 0 0 16px;
        color: var(--pw-fg-dim);
        font-size: 14px;
    }
    .podium {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(min(100%, 230px), 1fr));
        gap: 10px;
        margin: 0 0 20px;
        padding: 0;
        list-style: none;
    }
    .podium li {
        --cup: #ffcf5c;
        position: relative;
        display: grid;
        grid-template-columns: auto minmax(0, 1fr);
        align-items: center;
        gap: 12px;
        padding: 16px;
        overflow: hidden;
        border-radius: 12px;
        background: radial-gradient(
                120% 140% at 100% 0,
                color-mix(in oklch, var(--cup) 22%, transparent),
                transparent 62%
            )
            var(--pw-up);
    }
    .podium .place-2 {
        --cup: #c9d1da;
    }
    .podium .place-3 {
        --cup: #d9935b;
    }
    .podium :global(.cup) {
        position: absolute;
        top: 14px;
        right: 14px;
        width: 26px;
        height: 26px;
        color: var(--cup);
    }
    .podium strong,
    .podium li > :global(.meter) {
        grid-column: 1 / -1;
    }
    .podium strong {
        margin-top: 6px;
        font-size: 24px;
        letter-spacing: -0.03em;
    }
    .podium .who {
        padding-right: 34px;
    }
    .who {
        flex: 1;
        min-width: 0;
        font-size: 14px;
        line-height: 1.4;
    }
    b,
    strong {
        font-weight: 600;
        font-variant-numeric: tabular-nums;
    }
    small {
        color: var(--pw-fg-dim);
        font-size: 12.5px;
    }
    .rank {
        width: 22px;
        color: var(--pw-fg-dim);
        font-variant-numeric: tabular-nums;
        text-align: right;
    }
    .bar {
        flex: 0 1 200px;
    }
    .pw-rows strong {
        min-width: 96px;
        font-size: 14px;
        text-align: right;
    }
    @media (max-width: 640px) {
        .bar {
            display: none;
        }
    }
</style>

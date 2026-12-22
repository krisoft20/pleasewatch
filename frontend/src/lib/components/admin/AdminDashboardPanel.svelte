<script lang="ts">
    import { onMount } from 'svelte';
    import { api, type AppMetrics, type HealthCheck, type Insight, type SystemMetrics } from '#lib/api.ts';
    import { fmtSpan } from '#lib/duration.ts';
    import EmptyState from '#lib/components/EmptyState.svelte';
    import Icon, { type IconName } from '#lib/components/Icon.svelte';
    import { levelOf } from '#lib/components/Meter.svelte';
    import { fmtBytes, languageName, locale } from '#lib/format.ts';
    import { plural, t } from '#lib/i18n.svelte.ts';
    import { adminHref, type AdminTab } from '#lib/nav.ts';
    import { refresher } from '#lib/refresher.svelte.ts';
    import BarList, { type Bar } from './BarList.svelte';
    import StatTile from './StatTile.svelte';

    const POLL_MS = 30_000;
    const BARS = 6;
    /** Shares of use from which a meter changes color: [warning, critical]. */
    const LIMITS = { cpu: [0.5, 0.8], memory: [0.5, 0.8], disk: [0.75, 0.9] } as const;
    const INSIGHT_ICON: Record<Insight['severity'], IconName> = {
        info: 'info',
        warning: 'warning',
        critical: 'warning'
    };
    /** Reasons given by the server, with the text shown for each. */
    const REASONS: Record<string, string> = {
        'not configured': 'services.off',
        'api key not set': 'services.no_key'
    };

    let system = $state<SystemMetrics | null>(null);
    let app = $state<AppMetrics | null>(null);
    let health = $state<HealthCheck[]>([]);
    let insights = $state<Insight[]>([]);
    let loading = $state(true);

    async function load() {
        const parts = await Promise.allSettled([
            api.adminSystem().then((value) => (system = value)),
            api.adminMetrics().then((value) => (app = value)),
            api.adminInsights().then((value) => (insights = value.insights)),
            api.adminHealth().then((value) => (health = value))
        ]);
        for (const part of parts) if (part.status === 'rejected') console.error('[admin] load failed', part.reason);
        loading = false;
    }

    onMount(() => {
        void load();
        const poll = setInterval(load, POLL_MS);
        return () => clearInterval(poll);
    });
    $effect(() => refresher.onRefresh(load));

    const percent = (share: number) => share.toLocaleString(locale(), { style: 'percent', maximumFractionDigits: 0 });
    const diskShare = $derived(system?.disk_total_bytes ? system.disk_used_bytes / system.disk_total_bytes : 0);

    function used(bytes: number, total: number): string {
        return t('admin.used_of', { used: fmtBytes(bytes), total: fmtBytes(total) });
    }

    function insightTitle(insight: Insight): string {
        if (!insight.code) return insight.title;
        return insight.code === 'pending'
            ? plural('admin.insight.pending', insight.count)
            : t(`admin.insight.${insight.code}`);
    }

    function insightTab(insight: Insight): AdminTab {
        return insight.code === 'pending' ? 'users' : 'settings';
    }

    function bars(rows: { name: string; count: number }[], label: (name: string) => string): Bar[] {
        return rows.slice(0, BARS).map(({ name, count }) => ({
            key: name,
            label: label(name),
            value: count.toLocaleString(locale()),
            amount: count
        }));
    }
</script>

{#if loading}<EmptyState loading />{/if}

{#if insights.length > 0}
    <ul class="insights">
        {#each insights as insight (insight.title)}
            <li class={insight.severity}>
                <Icon name={INSIGHT_ICON[insight.severity]} class="w-[22px] h-[22px]" />
                <span>
                    <b>{insightTitle(insight)}</b>
                    <small>{insight.code ? t(`admin.insight.${insight.code}.body`) : insight.detail}</small>
                </span>
                <a class="pw-btn" href={adminHref(insightTab(insight))}>{t('common.open')}</a>
            </li>
        {/each}
    </ul>
{/if}

{#if system}
    <section>
        <h2 class="pw-h2">{t('admin.system')}</h2>
        <div class="pw-tiles">
            <StatTile
                icon="gauge"
                label={t('admin.cpu')}
                value={percent(system.cpu_percent / 100)}
                share={system.cpu_percent / 100}
                level={levelOf(system.cpu_percent / 100, ...LIMITS.cpu)}
                note={t('admin.load', { load: system.load_avg.map((n) => n.toFixed(2)).join(' · ') })}
            />
            <StatTile
                icon="database"
                label={t('admin.memory')}
                value={percent(system.memory_percent / 100)}
                share={system.memory_percent / 100}
                level={levelOf(system.memory_percent / 100, ...LIMITS.memory)}
                note={used(system.memory_used_bytes, system.memory_total_bytes)}
            />
            <StatTile
                icon="disks"
                label={t('admin.disk')}
                value={percent(diskShare)}
                share={diskShare}
                level={levelOf(diskShare, ...LIMITS.disk)}
                note={used(system.disk_used_bytes, system.disk_total_bytes)}
            />
            <StatTile
                icon="clock"
                label={t('admin.uptime')}
                value={fmtSpan(system.uptime_seconds)}
                note={t('admin.uptime.note')}
            />
        </div>
    </section>
{/if}

{#if app}
    <section>
        <h2 class="pw-h2">{t('admin.app')}</h2>
        <div class="pw-tiles">
            <StatTile
                icon="library"
                label={t('admin.titles')}
                value={app.media.ready}
                of={app.media.total}
                note={app.media.error > 0 ? t('admin.failed_n', { n: app.media.error }) : t('admin.on_disk')}
            />
            <StatTile
                icon="series"
                label={t('admin.episodes')}
                value={app.episodes.ready}
                of={app.episodes.total}
                note={t('admin.on_disk')}
            />
            <StatTile
                icon="download"
                label={t('admin.tab.downloads')}
                value={app.downloads.active}
                note={app.downloads.errored > 0
                    ? t('admin.failed_n', { n: app.downloads.errored })
                    : t('admin.in_progress')}
            />
            <StatTile
                icon="play"
                label={t('admin.watched_day')}
                value={app.watch.active_last_24h}
                note={t('admin.finished_total', { n: app.watch.completed_records.toLocaleString(locale()) })}
            />
        </div>
        <div class="pw-pair">
            <BarList
                title={t('admin.subs.languages', { n: app.subtitles.total.toLocaleString(locale()) })}
                empty={t('admin.subs.none')}
                bars={bars(
                    app.subtitles.by_language.map((row) => ({ name: row.language, count: row.count })),
                    languageName
                )}
            />
            <BarList
                title={t('admin.subs.sources')}
                empty={t('admin.subs.none')}
                bars={bars(
                    app.subtitles.by_source.map((row) => ({ name: row.source, count: row.count })),
                    (name) => name
                )}
            />
        </div>
    </section>
{/if}

{#if health.length > 0}
    <section>
        <h2 class="pw-h2">{t('admin.services')}</h2>
        <ul class="services">
            {#each health as service (service.name)}
                <li>
                    <span class="pw-state" class:is-ok={service.ok} class:is-bad={!service.ok}>{service.name}</span>
                    <small class="pw-cut" title={service.detail}>
                        {#if service.ok}
                            {service.latency_ms !== null ? `${service.latency_ms} ms` : ''}
                        {:else}
                            {service.detail && REASONS[service.detail]
                                ? t(REASONS[service.detail])
                                : (service.detail ?? t('services.down'))}
                        {/if}
                    </small>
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
        margin-bottom: 12px;
    }
    .insights,
    .services {
        display: grid;
        gap: 8px;
        margin: 0;
        padding: 0;
        list-style: none;
    }
    .insights {
        margin-bottom: 30px;
    }
    .insights li {
        --tone: var(--pw-accent);
        display: flex;
        align-items: center;
        gap: 14px;
        padding: 10px 10px 10px 16px;
        border-radius: 10px;
        background: color-mix(in oklch, var(--tone) 12%, var(--pw-up));
    }
    .insights .warning {
        --tone: var(--pw-star);
    }
    .insights .critical {
        --tone: var(--pw-danger);
    }
    .insights li > :global(svg) {
        flex: none;
        color: var(--tone);
    }
    .insights span {
        flex: 1;
        min-width: 0;
        font-size: 14px;
        line-height: 1.4;
    }
    .insights b {
        display: block;
        font-weight: 600;
    }
    small {
        color: var(--pw-fg-dim);
        font-size: 13px;
    }
    .services {
        grid-template-columns: repeat(auto-fill, minmax(min(100%, 250px), 1fr));
    }
    .services li {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 14px;
        min-height: 44px;
        padding: 0 16px;
        border-radius: 10px;
        background: var(--pw-up);
        font-size: 14px;
    }
</style>

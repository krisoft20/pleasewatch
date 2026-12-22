<script lang="ts">
    import { onMount } from 'svelte';
    import { api, type StorageBucket, type StorageMediaItem, type StorageView } from '#lib/api.ts';
    import ChipGroup from '#lib/components/ChipGroup.svelte';
    import EmptyState from '#lib/components/EmptyState.svelte';
    import FindField from '#lib/components/FindField.svelte';
    import Icon from '#lib/components/Icon.svelte';
    import Meter from '#lib/components/Meter.svelte';
    import SelectMenu from '#lib/components/SelectMenu.svelte';
    import { fmtBytes, locale, parseTime } from '#lib/format.ts';
    import { plural, t } from '#lib/i18n.svelte.ts';
    import { ask, tell, tellError } from '#lib/notices.svelte.ts';
    import { refresher } from '#lib/refresher.svelte.ts';
    import BarList, { type Bar } from './BarList.svelte';
    import StatTile from './StatTile.svelte';
    import StorageRow from './StorageRow.svelte';

    const DOWNLOADS_KEY = '_dl';
    /** Titles drawn at first and with each click on the button below the list. */
    const PAGE = 60;

    const FILTERS = {
        all: () => true,
        movie: (item: StorageMediaItem) => item.media_type === 'movie' && !item.is_anime,
        tv: (item: StorageMediaItem) => item.media_type === 'tv' && !item.is_anime,
        anime: (item: StorageMediaItem) => item.is_anime,
        empty: (item: StorageMediaItem) => !item.has_files
    };
    const SORTS = {
        size: (a: StorageMediaItem, b: StorageMediaItem) => b.bytes - a.bytes,
        recent: (a: StorageMediaItem, b: StorageMediaItem) => addedAt(b) - addedAt(a),
        name: (a: StorageMediaItem, b: StorageMediaItem) => a.title.localeCompare(b.title, locale())
    };
    type Filter = keyof typeof FILTERS;
    type Sort = keyof typeof SORTS;

    let view = $state<StorageView | null>(null);
    let loading = $state(true);
    let cleaning = $state(false);
    let filter = $state<Filter>('all');
    let sort = $state<Sort>('size');
    let query = $state('');
    let limit = $state(PAGE);
    let openId = $state<string | null>(null);

    async function load() {
        try {
            view = await api.adminStorage();
        } catch (e) {
            tellError(e, t('common.load_failed'));
        } finally {
            loading = false;
        }
    }

    onMount(load);
    $effect(() => refresher.onRefresh(load));

    const addedAt = (item: StorageMediaItem) => parseTime(item.added_at)?.getTime() ?? 0;

    const items = $derived(view?.items ?? []);
    const shown = $derived.by(() => {
        const wanted = query.trim().toLowerCase();
        return items
            .filter((item) => FILTERS[filter](item) && item.title.toLowerCase().includes(wanted))
            .sort(SORTS[sort]);
    });
    const cache = $derived(view?.directories.find((bucket) => bucket.key === DOWNLOADS_KEY));
    const total = $derived(view?.total_bytes ?? 0);
    const others = $derived(view ? Math.max(0, (view.used_bytes ?? 0) - view.app_bytes) : 0);

    function bucketBars(buckets: StorageBucket[]): Bar[] {
        return buckets
            .filter((bucket) => bucket.bytes > 0)
            .sort((a, b) => b.bytes - a.bytes)
            .map((bucket) => ({
                key: bucket.key,
                label: t(`admin.bucket.${bucket.key}`),
                value: fmtBytes(bucket.bytes),
                note: plural('admin.files', bucket.files),
                amount: bucket.bytes
            }));
    }

    async function cleanCache() {
        const agreed = await ask({
            title: t('admin.storage.clean_confirm'),
            body: t('admin.storage.clean_confirm.body'),
            action: t('common.delete'),
            danger: true
        });
        if (!agreed) return;
        cleaning = true;
        try {
            const { cleaned_bytes } = await api.cleanDownloads();
            tell(t('admin.storage.cleaned', { size: fmtBytes(cleaned_bytes) }));
            await load();
        } catch (e) {
            tellError(e, t('common.save_failed'));
        } finally {
            cleaning = false;
        }
    }

    async function remove(item: StorageMediaItem) {
        const agreed = await ask({
            title: t('admin.storage.delete_confirm', { title: item.title }),
            body: t('admin.storage.delete_confirm.body', { size: fmtBytes(item.bytes) }),
            action: t('common.delete'),
            danger: true
        });
        if (!agreed) return;
        try {
            await api.deleteMedia(item.id);
            await load();
        } catch (e) {
            tellError(e, t('common.save_failed'));
        }
    }
</script>

{#if loading}
    <EmptyState loading />
{:else if !view}
    <EmptyState icon="disks" title={t('common.load_failed')} body={t('common.try_again')} />
{:else}
    <section class="disk">
        <p>
            <strong>{fmtBytes(view.free_bytes)}</strong>
            <span>{t('admin.storage.free', { total: fmtBytes(total), path: view.media_root })}</span>
        </p>
        <Meter share={total ? view.app_bytes / total : 0} rest={total ? others / total : 0} label={t('admin.disk')} />
        <ul>
            <li>pleasewatch <b>{fmtBytes(view.app_bytes)}</b></li>
            <li class="rest">{t('admin.storage.others')} <b>{fmtBytes(others)}</b></li>
            <li class="free">{t('admin.storage.free_space')} <b>{fmtBytes(view.free_bytes)}</b></li>
        </ul>
        {#if cache?.bytes}
            <div class="cache">
                <span>
                    <b>{t('admin.storage.cache', { size: fmtBytes(cache.bytes) })}</b>
                    <small>{t('admin.storage.cache.body')}</small>
                </span>
                <button class="pw-btn" onclick={cleanCache} disabled={cleaning}>
                    <Icon name="trash" class="w-[18px] h-[18px]" />{t('admin.storage.clean')}
                </button>
            </div>
        {/if}
    </section>

    <section>
        <div class="pw-tiles">
            <StatTile
                icon="library"
                label={t('admin.titles')}
                value={view.inventory.ready_items}
                of={view.inventory.total_items}
                note={t('admin.on_disk')}
            />
            <StatTile
                icon="series"
                label={t('admin.episodes')}
                value={view.inventory.ready_episodes}
                of={view.inventory.total_episodes}
                note={t('admin.on_disk')}
            />
            <StatTile
                icon="translate"
                label={t('admin.storage.subs')}
                value={view.inventory.subtitle_tracks.toLocaleString(locale())}
            />
            <StatTile icon="warning" label={t('admin.storage.empty')} value={view.inventory.without_files} />
        </div>
        <div class="pw-pair">
            <BarList title={t('admin.storage.folders')} bars={bucketBars(view.directories)} />
            <BarList title={t('admin.storage.types')} bars={bucketBars(view.file_types)} />
        </div>
    </section>

    <section>
        <h2 class="pw-h2">{t('admin.titles')}<span class="pw-count">{shown.length}</span></h2>
        <div class="pw-list-head">
            <ChipGroup
                bind:value={filter}
                label={t('admin.titles')}
                onChange={() => (limit = PAGE)}
                options={(Object.keys(FILTERS) as Filter[]).map((key) => ({
                    value: key,
                    label: t(`admin.storage.filter.${key}`),
                    count: items.filter(FILTERS[key]).length
                }))}
            />
            <span class="pw-list-tools">
                <FindField bind:value={query} label={t('admin.storage.search')} />
                <SelectMenu
                    bind:value={sort}
                    label={t('lib.sort')}
                    options={(Object.keys(SORTS) as Sort[]).map((key) => ({
                        value: key,
                        label: t(key === 'size' ? 'admin.storage.sort.size' : `lib.sort.${key}`)
                    }))}
                />
            </span>
        </div>
        {#if shown.length === 0}
            <EmptyState icon="search" title={t('common.none_match')} />
        {:else}
            <ul class="pw-rows">
                {#each shown.slice(0, limit) as item (item.id)}
                    <StorageRow
                        {item}
                        open={openId === item.id}
                        onToggle={() => (openId = openId === item.id ? null : item.id)}
                        onRemove={() => remove(item)}
                    />
                {/each}
            </ul>
            {#if shown.length > limit}
                <p class="more">
                    <button class="pw-btn" onclick={() => (limit += PAGE)}>
                        {t('shelf.more', { n: shown.length - limit })}
                    </button>
                </p>
            {/if}
        {/if}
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
    .disk {
        padding: 18px 20px 20px;
        border-radius: 12px;
        background: var(--pw-up);
    }
    .disk > p {
        display: flex;
        flex-wrap: wrap;
        align-items: baseline;
        gap: 4px 12px;
        margin: 0 0 14px;
        color: var(--pw-fg-dim);
        font-size: 14px;
    }
    .disk strong {
        color: var(--pw-fg);
        font-size: 30px;
        font-weight: 600;
        letter-spacing: -0.035em;
    }
    .disk > :global(.meter) {
        height: 12px;
    }
    .disk ul {
        display: flex;
        flex-wrap: wrap;
        gap: 6px 22px;
        margin: 12px 0 0;
        padding: 0;
        color: var(--pw-fg-dim);
        font-size: 13px;
        list-style: none;
    }
    .disk li {
        --dot: var(--pw-accent);
        display: flex;
        align-items: center;
        gap: 7px;
    }
    .disk li::before {
        width: 8px;
        height: 8px;
        border-radius: 50%;
        background: var(--dot);
        content: '';
    }
    .disk .rest {
        --dot: var(--pw-fg-faint);
    }
    .disk .free {
        --dot: var(--pw-up3);
    }
    b {
        color: var(--pw-fg);
        font-weight: 600;
        font-variant-numeric: tabular-nums;
    }
    .cache {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 12px;
        margin-top: 18px;
        padding: 10px 10px 10px 16px;
        border-radius: 10px;
        background: var(--pw-bg);
        font-size: 14px;
        line-height: 1.4;
    }
    .cache span {
        display: grid;
        flex: 1 1 220px;
    }
    .cache small {
        color: var(--pw-fg-dim);
        font-size: 13px;
    }
    .more {
        display: flex;
        justify-content: center;
        margin: 16px 0 0;
    }
</style>

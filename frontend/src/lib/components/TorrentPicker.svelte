<script lang="ts">
    import { onDestroy, onMount, untrack } from 'svelte';
    import { api, unmergedEdits, type AdminSettings, type TorrentOption } from '#lib/api.ts';
    import { explain } from '#lib/errors.ts';
    import { languageName } from '#lib/format.ts';
    import { plural, t } from '#lib/i18n.svelte.ts';
    import { askReplaceEditedBook } from '#lib/questions.ts';
    import type { ServiceId } from '#lib/services.ts';
    import {
        byQuality,
        countBy,
        isHuge,
        isPreferred,
        NO_QUALITY,
        nextReleases,
        qualityOf,
        qualityTone,
        RELEASE_LANGS,
        releaseKey,
        type NextRelease,
        type TitleKind
    } from '#lib/torrents.ts';
    import { TorrentSearch } from '#lib/torrentSearch.svelte.ts';
    import Dialog from './Dialog.svelte';
    import EmptyState from './EmptyState.svelte';
    import FindField from './FindField.svelte';
    import Icon from './Icon.svelte';
    import SelectMenu from './SelectMenu.svelte';
    import NextEpisodes from './torrents/NextEpisodes.svelte';
    import ReleaseRow from './torrents/ReleaseRow.svelte';
    import ServiceList from './services/ServiceList.svelte';

    let {
        query,
        imdbId,
        mediaId,
        tmdbId,
        mediaType,
        episodeId,
        season,
        episode,
        kind,
        absOffset,
        haveEpisodes = [],
        maxEpisode,
        olKey,
        onClose,
        onStarted,
        onMoreStarted
    }: {
        query: string;
        imdbId?: string;
        mediaId?: string;
        tmdbId?: number;
        mediaType?: 'movie' | 'tv';
        episodeId?: string;
        season?: number;
        episode?: number;
        kind?: TitleKind;
        absOffset?: number;
        haveEpisodes?: number[];
        maxEpisode?: number;
        /** Set for a book. */
        olKey?: string;
        onClose: () => void;
        onStarted?: (release: TorrentOption) => void;
        onMoreStarted?: (episodes: number[]) => void;
    } = $props();

    const TYPING_MS = 350;
    const INDEXERS: ServiceId[] = ['jackett', 'prowlarr'];
    const ANY = 'any';

    const search = new TorrentSearch();
    let text = $state(untrack(() => query));
    let lang = $state(ANY);
    const wanted = $derived([text.trim(), RELEASE_LANGS[lang]].filter(Boolean).join(' '));

    let typed = false;
    $effect(() => {
        const next = wanted;
        const timer = setTimeout(() => run(next), typed ? TYPING_MS : 0);
        typed = true;
        return () => clearTimeout(timer);
    });
    onDestroy(() => search.stop());

    const run = (words: string) => search.run(words, { kind, imdb: imdbId, abs: absOffset });

    /** Readable by admins only. */
    let settings = $state<AdminSettings | null>(null);
    onMount(() => {
        api.getSettings().then(
            (loaded) => (settings = loaded),
            () => {}
        );
    });
    /** Services to set up before a download can start. */
    let missing = $state<ServiceId[]>([]);
    const setup = $derived(missing.length > 0 ? missing : search.unset ? INDEXERS : []);

    function onSaved(next: AdminSettings) {
        settings = next;
        missing = [];
        void run(wanted);
    }

    // Filters and order

    type Order = 'best' | 'seeds' | 'big' | 'small';
    const ORDERS: Record<Order, ((a: TorrentOption, b: TorrentOption) => number) | null> = {
        best: null,
        seeds: (a, b) => b.seeds - a.seeds,
        big: (a, b) => b.size - a.size,
        small: (a, b) => (a.size || Infinity) - (b.size || Infinity)
    };
    const FILTERS = {
        quality: qualityOf,
        codec: (release: TorrentOption) => release.video_codec,
        source: (release: TorrentOption) => release.aggregator
    };
    type Filter = keyof typeof FILTERS;
    const NONE: Record<Filter, string[]> = { quality: [], codec: [], source: [] };

    let order = $state<Order>('best');
    let picked = $state(NONE);
    let seededOnly = $state(false);
    let moreFilters = $state(false);

    const filtered = $derived(seededOnly || Object.values(picked).some((names) => names.length > 0));
    const qualities = $derived(countBy(search.results, FILTERS.quality).sort(byQuality));
    const others = $derived(
        (['codec', 'source'] as const)
            .map((filter) => ({ filter, options: countBy(search.results, FILTERS[filter]) }))
            .filter(({ options }) => options.length > 1)
    );
    const shown = $derived.by(() => {
        const list = search.results.filter(
            (release) =>
                (!seededOnly || release.seeds > 0) &&
                (Object.keys(FILTERS) as Filter[]).every(
                    (filter) => picked[filter].length === 0 || picked[filter].includes(FILTERS[filter](release) ?? '')
                )
        );
        const compare = ORDERS[order];
        return compare ? list.sort(compare) : list;
    });
    /** With the default order, releases like the earlier downloads have their own heading. */
    const groups = $derived.by(() => {
        const preferred = order === 'best' ? shown.filter(isPreferred) : [];
        if (preferred.length === 0) return [{ title: '', list: shown }];
        return [
            { title: t('torrents.like_yours'), list: preferred },
            { title: t('torrents.others'), list: shown.filter((release) => !isPreferred(release)) }
        ].filter((group) => group.list.length > 0);
    });

    function flip(filter: Filter, name: string) {
        const names = picked[filter];
        picked = { ...picked, [filter]: names.includes(name) ? names.filter((n) => n !== name) : [...names, name] };
    }

    function clearFilters() {
        picked = NONE;
        seededOnly = false;
    }

    // Downloads

    let starting = $state('');
    let errors = $state<Record<string, string>>({});
    let looking = $state(false);
    let next = $state<NextRelease[]>([]);
    let nextError = $state('');
    let adding = $state(false);

    const download = (release: TorrentOption, ep = episode, epId = episodeId) =>
        api.createDownload({
            magnet: release.magnet,
            media_id: mediaId,
            tmdb_id: tmdbId,
            media_type: mediaType,
            episode_id: epId ?? null,
            season: season ?? null,
            episode: ep ?? null,
            title: release.title,
            torrent: release
        });

    /** Returns false when the edited book is to be kept. */
    async function addToBook(key: string, release: TorrentOption): Promise<boolean> {
        const body = { magnet: release.magnet, title: release.title };
        try {
            await api.bookTorrentAdd(key, body);
        } catch (e) {
            const edits = unmergedEdits(e);
            if (!edits) throw e;
            if (!(await askReplaceEditedBook(edits))) return false;
            await api.bookTorrentAdd(key, body, true);
        }
        return true;
    }

    async function start(release: TorrentOption) {
        const key = releaseKey(release);
        starting = key;
        delete errors[key];
        try {
            if (olKey) {
                if (!(await addToBook(olKey, release))) return;
            } else {
                await download(release);
            }
        } catch (e) {
            if (settings && !settings.qbit_ready) missing = ['qbit'];
            else errors[key] = explain(e, t('torrents.start_failed'));
            return;
        } finally {
            starting = '';
        }
        onStarted?.(release);
        if (olKey || episode == null) return onClose();
        looking = true;
        next = await nextReleases(release, {
            query: wanted,
            episode,
            last: maxEpisode,
            have: haveEpisodes,
            kind,
            imdb: imdbId,
            abs: absOffset
        });
        looking = false;
        if (next.length === 0) onClose();
    }

    async function downloadNext() {
        adding = true;
        nextError = '';
        const started: number[] = [];
        for (const item of next.filter((item) => item.on)) {
            try {
                await download(item.release, item.episode, undefined);
            } catch (e) {
                nextError = `${t('player.episode_n', { n: item.episode })}: ${explain(e, t('torrents.start_failed'))}`;
                break;
            }
            started.push(item.episode);
            item.on = false;
        }
        adding = false;
        if (started.length > 0) onMoreStarted?.(started);
        if (!nextError) onClose();
    }

    const nextCount = $derived(next.filter((item) => item.on).length);
</script>

{#snippet chip(label: string, on: boolean, onclick: () => void, count?: number, tone?: string)}
    <button class="pw-chip" class:is-active={on} aria-pressed={on} {onclick}>
        {#if tone}<i class="dot" style:background={tone}></i>{/if}{label}{#if count !== undefined}<span
                class="pw-chip-n">{count}</span
            >{/if}
    </button>
{/snippet}

{#snippet nextActions()}
    <button class="pw-btn is-go" onclick={downloadNext} disabled={adding || nextCount === 0}>
        <Icon name="download" class="w-[18px] h-[18px]" />
        {adding ? t('common.wait') : plural('torrents.next.get', nextCount)}
    </button>
    <button class="pw-btn" onclick={onClose} disabled={adding}>{t('torrents.next.skip')}</button>
    {#if nextError}<p class="pw-error" role="alert">{nextError}</p>{/if}
{/snippet}

{#if next.length > 0}
    <Dialog title={t('torrents.next.title')} locked={adding} footer={nextActions} {onClose}>
        <NextEpisodes bind:items={next} />
    </Dialog>
{:else}
    <Dialog title={t('torrents.title')} width={860} {onClose}>
        <div class="find">
            <div class="bar">
                <FindField bind:value={text} label={t('torrents.search')} wide />
                <SelectMenu
                    bind:value={lang}
                    label={t('torrents.language')}
                    options={[
                        { value: ANY, label: t('torrents.any_language') },
                        ...Object.keys(RELEASE_LANGS).map((code) => ({ value: code, label: languageName(code) }))
                    ]}
                />
            </div>

            {#if setup.length > 0}
                {#if settings}
                    <p class="note">{t('torrents.setup')}</p>
                    <ServiceList ids={setup} {settings} {onSaved} />
                {:else}
                    <EmptyState icon="plug" title={t('torrents.setup')} body={t('torrents.setup.ask')} />
                {/if}
            {:else if looking}
                <EmptyState icon="check-alt" title={t('torrents.started')} body={t('torrents.looking')} />
            {:else if search.loading}
                <EmptyState loading />
            {:else if search.error}
                <EmptyState icon="warning" title={explain(search.error, t('torrents.search_failed'))}>
                    <button class="pw-btn" onclick={() => run(wanted)}>{t('common.retry')}</button>
                </EmptyState>
            {:else if search.results.length === 0}
                <EmptyState icon="search" title={t('torrents.none')} body={t('torrents.none.hint')} />
            {:else}
                <div class="bar">
                    <div class="chips" role="group" aria-label={t('torrents.quality')}>
                        {#each qualities as [name, count] (name)}
                            {@render chip(
                                name === NO_QUALITY ? t('torrents.quality.other') : name,
                                picked.quality.includes(name),
                                () => flip('quality', name),
                                count,
                                qualityTone(name)
                            )}
                        {/each}
                    </div>
                    <button
                        class="pw-tool"
                        aria-expanded={moreFilters}
                        onclick={() => (moreFilters = !moreFilters)}
                        title={t('torrents.filters')}
                        aria-label={t('torrents.filters')}
                    >
                        <Icon name="sliders" class="w-5 h-5" />
                    </button>
                    <SelectMenu
                        bind:value={order}
                        label={t('torrents.order')}
                        options={(Object.keys(ORDERS) as Order[]).map((value) => ({
                            value,
                            label: t(`torrents.order.${value}`)
                        }))}
                    />
                </div>
                {#if moreFilters}
                    <div class="more">
                        {@render chip(t('torrents.seeded'), seededOnly, () => (seededOnly = !seededOnly))}
                        {#each others as { filter, options } (filter)}
                            <i></i>
                            {#each options as [name, count] (name)}
                                {@render chip(name, picked[filter].includes(name), () => flip(filter, name), count)}
                            {/each}
                        {/each}
                    </div>
                {/if}

                <p class="note" aria-live="polite">
                    {filtered
                        ? t('torrents.shown', { n: shown.length, all: search.results.length })
                        : plural('torrents.found', search.results.length)}
                    {#if search.waiting.length > 0}· {t('torrents.still_searching')}{/if}
                    {#if filtered}<button onclick={clearFilters}>{t('torrents.clear')}</button>{/if}
                </p>
                {#each groups as group (group.title)}
                    {#if group.title}<h3>{group.title}</h3>{/if}
                    <ul class="pw-stack">
                        {#each group.list as release (release.provider_id + release.magnet)}
                            {@const key = releaseKey(release)}
                            <ReleaseRow
                                {release}
                                huge={isHuge(release, episode != null)}
                                busy={starting === key}
                                disabled={starting !== ''}
                                error={errors[key]}
                                onPick={() => start(release)}
                            />
                        {/each}
                    </ul>
                {/each}
            {/if}
        </div>
    </Dialog>
{/if}

<style>
    .dot {
        width: 8px;
        height: 8px;
        border-radius: 50%;
    }
    /* The dialog keeps one height while the results change */
    .find {
        display: flex;
        flex-direction: column;
        gap: 12px;
        min-height: min(64dvh, 640px);
    }
    .bar {
        display: flex;
        align-items: center;
        gap: 8px;
    }
    .chips {
        display: flex;
        flex: 1;
        gap: 2px;
        min-width: 0;
        overflow-x: auto;
        scrollbar-width: none;
    }
    .more {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 4px;
        padding: 8px;
        border-radius: 10px;
        background: var(--pw-bg);
    }
    .more i {
        width: 1px;
        height: 20px;
        margin: 0 6px;
        background: var(--pw-line);
    }
    .note {
        margin: 0;
        color: var(--pw-fg-dim);
        font-size: 13.5px;
    }
    .note button {
        margin-left: 8px;
        padding: 0;
        border: 0;
        background: none;
        color: var(--pw-accent);
        font: inherit;
        font-weight: 500;
        cursor: pointer;
    }
    h3 {
        margin: 6px 0 0;
        font-size: 15px;
        font-weight: 600;
    }
    @media (max-width: 640px) {
        .find {
            min-height: 70dvh;
        }
        .bar:has(.chips) {
            flex-wrap: wrap;
        }
        .bar :global(label) {
            flex-basis: 0;
        }
        .chips {
            flex-basis: 100%;
        }
    }
</style>

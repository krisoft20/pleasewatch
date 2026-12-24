<script lang="ts">
    import { onMount } from 'svelte';
    import { page } from '$app/state';
    import { goto } from '$app/navigation';
    import {
        api,
        type MediaWithEpisodes,
        type TmdbCollection,
        type TmdbDetail,
        type TmdbSearchItem,
        type TmdbVideo,
        type User
    } from '#lib/api.ts';
    import { explain } from '#lib/errors.ts';
    import EmptyState from '#lib/components/EmptyState.svelte';
    import TopBar from '#lib/components/TopBar.svelte';
    import TrailerModal from '#lib/components/TrailerModal.svelte';
    import TorrentPicker from '#lib/components/TorrentPicker.svelte';
    import CastModal from '#lib/components/CastModal.svelte';
    import CastRow from '#lib/components/CastRow.svelte';
    import CollectionRow from '#lib/components/CollectionRow.svelte';
    import CollectionControl from '#lib/components/CollectionControl.svelte';
    import TmdbShelf from '#lib/components/TmdbShelf.svelte';
    import ShareButton from '#lib/components/ShareButton.svelte';
    import Icon from '#lib/components/Icon.svelte';
    import TitleHero from '#lib/components/TitleHero.svelte';
    import { downloads, percentOf, phaseOf, type DownloadUpdate } from '#lib/downloads.svelte.ts';
    import { fmtDuration } from '#lib/duration.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { titleFacts, titlePages } from '#lib/titlePages.ts';
    import { refresher } from '#lib/refresher.svelte.ts';
    import { watchHref } from '#lib/resume.ts';
    import { transferStats } from '#lib/speed.ts';
    import { tellError } from '#lib/notices.svelte.ts';
    import { askCancelDownload, askRemoveTitle } from '#lib/questions.ts';
    import { uploadLocal, VIDEO_FILES } from '#lib/uploadLocal.ts';

    let user = $state<User | null>(null);
    let media = $state<MediaWithEpisodes | null>(null);
    let detail = $state<TmdbDetail | null>(null);
    let trailer = $state<TmdbVideo | null>(null);
    let trailerOpen = $state(false);
    let collection = $state<TmdbCollection | null>(null);
    let similar = $state<TmdbSearchItem[]>([]);
    let started = $state(false);
    let pickerOpen = $state(false);
    let castOpenId = $state<number | null>(null);
    let loading = $state(true);
    let err = $state('');
    let adding = $state(false);
    let activeDl = $state<DownloadUpdate | null>(null);

    const tmdbId = $derived(Number(page.params.tmdb_id));

    let loadToken = 0;

    onMount(async () => {
        try {
            user = await api.me();
        } catch {
            goto('/login', { replace: true });
            return;
        }
    });

    $effect(() => {
        const id = tmdbId;
        if (!Number.isFinite(id)) {
            err = t('media.error.load');
            loading = false;
            return;
        }
        void loadTmdb(id);
    });

    $effect(() => {
        const busy = (!!activeDl && !media?.file_path) || !!media?.subs_processing;
        if (!busy) return;
        const token = loadToken;
        const id = setInterval(() => {
            api.getMediaByTmdb('movie', tmdbId)
                .then((m) => {
                    if (loadToken === token) media = m;
                })
                .catch(() => {});
        }, 12000);
        return () => clearInterval(id);
    });

    async function loadTmdb(id: number) {
        const token = ++loadToken;
        media = null;
        detail = null;
        trailer = null;
        collection = null;
        similar = [];
        started = false;
        activeDl = null;
        err = '';
        loading = true;

        try {
            const [d, m] = await Promise.all([
                api.tmdbDetail('movie', id),
                api.getMediaByTmdb('movie', id).catch(() => null)
            ]);
            if (loadToken !== token) return;
            detail = d;
            media = m;

            applyUpdates(downloads.list);
            loadStarted();

            api.tmdbVideos('movie', id)
                .then((vs) => {
                    if (loadToken === token) trailer = vs[0] ?? null;
                })
                .catch(() => {});

            const collId = d?.belongs_to_collection?.id;
            if (collId) {
                api.tmdbCollection(collId)
                    .then((c) => {
                        if (loadToken === token) collection = c;
                    })
                    .catch(() => {});
            }

            api.tmdbSimilar('movie', id)
                .then((s) => {
                    if (loadToken === token) similar = s;
                })
                .catch(() => {});
        } catch (caught) {
            if (loadToken !== token) return;
            err = caught instanceof Error ? caught.message : t('media.error.load');
        } finally {
            if (loadToken === token) loading = false;
        }
    }

    async function loadStarted() {
        const token = loadToken;
        if (!media?.file_path) return;
        const list = await api.listMediaProgress(media.id).catch(() => []);
        if (loadToken === token) started = list.some((p) => !p.completed && p.position > 0);
    }

    async function reload() {
        const token = loadToken;
        const fresh = await api.getMediaByTmdb('movie', tmdbId).catch(() => media);
        if (loadToken !== token) return;
        media = fresh;
        await loadStarted();
    }

    function applyUpdates(updates: DownloadUpdate[]) {
        for (const u of updates) {
            if (!media || u.media_id !== media.id) continue;
            if (u.status === 'gone' || u.status === 'complete') {
                activeDl = null;
                api.getMediaByTmdb('movie', tmdbId)
                    .then((m) => {
                        media = m;
                    })
                    .catch(() => {});
                continue;
            }
            activeDl = u;
        }
    }

    $effect(() => downloads.listen(applyUpdates));
    $effect(() => refresher.onRefresh(reload));

    async function addToLibrary() {
        if (media) return;
        adding = true;
        try {
            const added = await api.addMedia(tmdbId, 'movie');
            media = { ...added, episodes: [] };
        } catch (e) {
            err = explain(e, t('media.error.add'));
        } finally {
            adding = false;
        }
    }

    async function remove() {
        if (!media) return;
        if (!(await askRemoveTitle(media.title))) return;
        try {
            await api.deleteMedia(media.id);
            goto('/');
        } catch (caught) {
            err = caught instanceof Error ? caught.message : t('media.error.remove');
        }
    }

    async function cancelActiveDownload() {
        if (!activeDl) return;
        const id = activeDl.download_id;
        if (!(await askCancelDownload())) return;
        activeDl = null;
        if (id !== 'pending') {
            try {
                await api.cancelDownload(id);
            } catch (e) {
                tellError(e, t('media.error.cancel'));
            }
        }
    }

    let magnetBusy = $state(false);
    async function addCustomMagnet() {
        if (magnetBusy || activeDl) return;
        const m = prompt(t('media.magnet_prompt'));
        if (!m || !m.trim()) return;
        magnetBusy = true;
        const showName = media?.title ?? detail?.title ?? 'movie';
        try {
            const dl = await api.createDownload({
                magnet: m.trim(),
                media_id: media?.id,
                tmdb_id: tmdbId,
                media_type: 'movie',
                title: `${showName} (custom)`
            });
            activeDl = {
                download_id: dl.id ?? 'pending',
                media_id: dl.media_id,
                status: dl.status ?? 'queued',
                progress: 0,
                state: 'starting',
                title: dl.title ?? `${showName} (custom)`,
                episodes: []
            };
            try {
                media = await api.getMediaByTmdb('movie', tmdbId);
            } catch {}
        } catch (caught) {
            tellError(caught, t('media.error.add'));
        } finally {
            magnetBusy = false;
        }
    }

    let uploadInput = $state<HTMLInputElement | null>(null);
    let uploadBusy = $state(false);
    let uploadPct = $state(0);

    function uploadLocalFile() {
        if (uploadBusy) return;
        uploadInput?.click();
    }

    async function onUploadPicked(ev: Event) {
        const input = ev.target as HTMLInputElement;
        const file = input.files?.[0];
        input.value = '';
        if (!file) return;
        if (!media) {
            try {
                const added = await api.addMedia(tmdbId, 'movie');
                media = { ...added, episodes: [] };
            } catch (e) {
                tellError(e, t('media.error.add'));
                return;
            }
        }
        uploadBusy = true;
        uploadPct = 0;
        try {
            await uploadLocal(media.id, file, { onPercent: (percent) => (uploadPct = percent) });
            try {
                media = await api.getMediaByTmdb('movie', tmdbId);
            } catch {}
        } catch (e) {
            tellError(e, t('media.error.upload'));
        } finally {
            uploadBusy = false;
            uploadPct = 0;
        }
    }

    const isAdmin = $derived(user?.role === 'admin');
    const addedByMe = $derived(!!media && !!user && media.added_by === user.id);
    const canManage = $derived(isAdmin || addedByMe);
    const inLibrary = $derived(!!media);
    const dlPercent = $derived(activeDl ? percentOf([activeDl]) : 0);
    const dlPhase = $derived(activeDl && phaseOf([activeDl]));
    /** Set once the file is downloaded. */
    const dlAfter = $derived(
        dlPhase === 'waiting' ? t('dl.waiting') : dlPhase === 'processing' ? t('dl.processing') : ''
    );
    const title = $derived(detail?.title ?? media?.title ?? 'movie');
    const year = $derived(detail?.year ?? (media?.year ? String(media.year) : null));
    const poster = $derived(detail?.poster_url ?? media?.poster_url ?? null);
    const overview = $derived(detail?.overview ?? media?.overview ?? null);
</script>

<svelte:head><title>{title} - pleasewatch</title></svelte:head>

{#if user}
    <div class="pw-page">
        <TopBar back />

        {#if loading}
            <EmptyState loading />
        {:else if err}
            <section class="pw-section">
                <div class="pw-error" style="max-width: 480px;">{err}</div>
            </section>
        {:else if detail || media}
            <TitleHero
                {title}
                {poster}
                {overview}
                backdrop={detail?.backdrop_url}
                links={titlePages('movie', tmdbId, title, detail?.imdb_id)}
                facts={titleFacts(year, detail, [
                    {
                        label: t('media.length'),
                        value: fmtDuration(detail?.runtime ? detail.runtime * 60 : media?.duration)
                    },
                    {
                        label: t('media.on_disk'),
                        value: inLibrary ? (media?.file_path ? t('common.yes') : t('common.no')) : null
                    }
                ])}
                note={media?.file_path && media.subs_processing ? t('media.subs_processing') : ''}
            >
                {#snippet actions()}
                    {#if media?.file_path}
                        <a class="pw-btn is-go" href={watchHref(media.id)} data-sveltekit-replacestate>
                            <Icon name="play" class="w-4 h-4" />{started ? t('media.resume') : t('media.watch')}
                        </a>
                    {:else if activeDl}
                        <span class="pw-btn pw-v1-btn-dl">
                            <span class="pw-v1-btn-dl-bar" style:width="{dlPercent}%"></span>
                            <span class="pw-v1-btn-dl-text">
                                {#if dlPhase === 'waiting'}
                                    {dlAfter}
                                {:else}
                                    {t(dlAfter ? 'media.processing' : 'media.downloading', { n: dlPercent })}
                                {/if}
                            </span>
                        </span>
                        {#if canManage}
                            <button class="pw-btn is-danger" onclick={cancelActiveDownload}
                                >{t('media.cancel_download')}</button
                            >
                        {/if}
                    {:else}
                        <button class="pw-btn is-go" onclick={() => (pickerOpen = true)}>
                            <Icon name="download" class="w-[18px] h-[18px]" />{t('media.download')}
                        </button>
                        <button class="pw-btn" onclick={addCustomMagnet} disabled={magnetBusy}>
                            <Icon name="magnet" class="w-[18px] h-[18px]" />{t('media.magnet')}
                        </button>
                        {#if canManage || !inLibrary}
                            <button class="pw-btn" onclick={uploadLocalFile} disabled={uploadBusy}>
                                <Icon name="upload" class="w-[18px] h-[18px]" />
                                {uploadBusy ? `${uploadPct}%` : t('media.upload')}
                            </button>
                            <input
                                bind:this={uploadInput}
                                type="file"
                                accept={VIDEO_FILES}
                                hidden
                                onchange={onUploadPicked}
                            />
                        {/if}
                    {/if}
                    <CollectionControl
                        {tmdbId}
                        kind="movie"
                        {title}
                        {year}
                        posterUrl={poster}
                        backdropUrl={detail?.backdrop_url ?? null}
                    />
                    {#if !inLibrary}
                        <button class="pw-btn" onclick={addToLibrary} disabled={adding}>
                            <Icon name="plus" class="w-4 h-4" strokeWidth={2} />{t('media.add_to_library')}
                        </button>
                    {/if}
                    {#if trailer}
                        <button class="pw-btn" onclick={() => (trailerOpen = true)} aria-label={t('media.trailer')}>
                            <Icon name="film" class="w-[18px] h-[18px]" />
                            <span class="pw-wide">{t('media.trailer')}</span>
                        </button>
                    {/if}
                    <ShareButton kind="movie" key={String(tmdbId)} {title} cover={poster} iconOnly />
                    {#if inLibrary && canManage}
                        <button
                            class="pw-btn is-danger"
                            onclick={remove}
                            aria-label={t('lib.remove')}
                            title={t('lib.remove')}
                        >
                            <Icon name="trash" class="w-[18px] h-[18px]" />
                        </button>
                    {/if}
                {/snippet}
            </TitleHero>

            {#if activeDl}
                <section class="pw-v1-body">
                    <div class="pw-dl-strip">
                        <div class="pw-dl-strip-head">
                            <span class="pw-dl-strip-title">{activeDl.title ?? title}</span>
                            <span class="pw-dl-strip-stats">{dlAfter || transferStats(activeDl)}</span>
                            <span class="pw-dl-strip-pct">{dlPercent}%</span>
                        </div>
                        <div class="pw-dl-strip-bar">
                            <div class="pw-dl-strip-fill" style:width="{dlPercent}%"></div>
                        </div>
                    </div>
                </section>
            {/if}

            {#if collection && collection.parts.length > 1}
                <section class="pw-v1-body pw-title-rows">
                    <CollectionRow parts={collection.parts} collectionName={collection.name} currentTmdbId={tmdbId} />
                </section>
            {/if}

            <section class="pw-v1-body pw-title-rows">
                {#if detail?.cast?.length}
                    <CastRow cast={detail.cast} onSelect={(id) => (castOpenId = id)} />
                {/if}
                <TmdbShelf title={t('media.similar')} items={similar} />
            </section>
        {/if}

        <div style="height: 60px;"></div>
    </div>

    {#if trailerOpen && trailer}
        <TrailerModal videoKey={trailer.key} onClose={() => (trailerOpen = false)} />
    {/if}

    {#if castOpenId !== null}
        <CastModal personId={castOpenId} onClose={() => (castOpenId = null)} />
    {/if}

    {#if pickerOpen && (detail || media)}
        <TorrentPicker
            query={`${title}${year ? ` ${year}` : ''}`}
            mediaId={media?.id}
            {tmdbId}
            mediaType="movie"
            imdbId={detail?.imdb_id ?? undefined}
            kind="movie"
            onClose={() => (pickerOpen = false)}
            onStarted={(t) => {
                if (media) {
                    activeDl = {
                        download_id: 'pending',
                        media_id: media.id,
                        status: 'queued',
                        progress: 0,
                        state: 'starting',
                        title: t.title,
                        episodes: []
                    };
                }
                api.getMediaByTmdb('movie', tmdbId)
                    .then((m) => (media = m))
                    .catch(() => {});
            }}
        />
    {/if}
{/if}

<script lang="ts">
    import { onMount } from 'svelte';
    import { page } from '$app/state';
    import { goto } from '$app/navigation';
    import {
        api,
        type DownloadStatus,
        type Episode,
        type MediaWithEpisodes,
        type TmdbDetail,
        type TmdbEpisode,
        type TmdbSearchItem,
        type TmdbVideo,
        type User,
        type WatchProgress
    } from '#lib/api.ts';
    import { explain } from '#lib/errors.ts';
    import EmptyState from '#lib/components/EmptyState.svelte';
    import TopBar from '#lib/components/TopBar.svelte';
    import TrailerModal from '#lib/components/TrailerModal.svelte';
    import TorrentPicker from '#lib/components/TorrentPicker.svelte';
    import PackFilesModal from '#lib/components/PackFilesModal.svelte';
    import CastModal from '#lib/components/CastModal.svelte';
    import CastRow from '#lib/components/CastRow.svelte';
    import EpisodeOptions from '#lib/components/EpisodeOptions.svelte';
    import Scroller from '#lib/components/Scroller.svelte';
    import SelectMenu from '#lib/components/SelectMenu.svelte';
    import { desk } from '#lib/viewport.svelte.ts';
    import { prefersReducedMotion } from 'svelte/motion';
    import CollectionControl from '#lib/components/CollectionControl.svelte';
    import TmdbShelf from '#lib/components/TmdbShelf.svelte';
    import ShareButton from '#lib/components/ShareButton.svelte';
    import EpisodeCard from '#lib/components/EpisodeCard.svelte';
    import Icon from '#lib/components/Icon.svelte';
    import TitleHero from '#lib/components/TitleHero.svelte';
    import { downloads, type DownloadUpdate } from '#lib/downloads.svelte.ts';
    import { episodeCode, seasonCode } from '#lib/episodeCode.ts';
    import { episodeName } from '#lib/episodeName.ts';
    import { byEpisode, toggleWatched } from '#lib/watched.ts';
    import type { EpisodeState } from '#lib/episodeTone.ts';
    import { i18n, plural, t } from '#lib/i18n.svelte.ts';
    import { titleFacts, titlePages } from '#lib/titlePages.ts';
    import { refresher } from '#lib/refresher.svelte.ts';
    import { resumeEpisode, watchHref } from '#lib/resume.ts';
    import { transferStats } from '#lib/speed.ts';
    import { ask, tellError } from '#lib/notices.svelte.ts';
    import { askCancelDownload, askRemoveTitle } from '#lib/questions.ts';
    import { uploadLocal, VIDEO_FILES } from '#lib/uploadLocal.ts';

    type EpisodePick = {
        season: number;
        episode: number;
        display: number;
        episodeId?: string;
        query: string;
    };

    let user = $state<User | null>(null);
    let media = $state<MediaWithEpisodes | null>(null);
    let detail = $state<TmdbDetail | null>(null);
    let loading = $state(true);
    let err = $state('');
    let adding = $state(false);
    let activeDl = $state<DownloadUpdate | null>(null);
    let dlByEp = $state<Map<string, DownloadUpdate>>(new Map());
    let epProgress = $state<Map<string, number>>(new Map());
    let epSkipped = $state<Map<string, boolean>>(new Map());
    let dlRows = $state<DownloadStatus[]>([]);
    let packFilesFor = $state<{ id: string; title: string } | null>(null);
    let watched = $state<Map<string, WatchProgress>>(new Map());

    let activeSeason = $state<number | null>(null);
    let seasonStrip = $state<HTMLDivElement>();
    let centred: HTMLElement | undefined;
    $effect(() => {
        if (activeSeason === null || !seasonStrip) return;
        const tab = seasonStrip.querySelector<HTMLElement>('[aria-pressed="true"]');
        if (!tab) return;
        const left = tab.offsetLeft - (seasonStrip.clientWidth - tab.offsetWidth) / 2;
        // At the right place from the start, moved smoothly after a click
        const smooth = centred === seasonStrip && !prefersReducedMotion.current;
        seasonStrip.scrollTo({ left, behavior: smooth ? 'smooth' : 'instant' });
        centred = seasonStrip;
    });
    let episodes = $state<TmdbEpisode[]>([]);
    let loadingEps = $state(false);
    const cache = new Map<number, TmdbEpisode[]>();

    let trailer = $state<TmdbVideo | null>(null);
    let trailerOpen = $state(false);
    let similar = $state<TmdbSearchItem[]>([]);
    let pickerEpisode = $state<EpisodePick | null>(null);
    let castOpenId = $state<number | null>(null);
    let pickerSeasonPack = $state(false);

    const tmdbId = $derived(Number(page.params.tmdb_id));

    const omdbSeasons = $derived(detail?.omdb_seasons ?? null);
    const omdbOverride = $derived(!!omdbSeasons && omdbSeasons.length > 1);
    function omdbOffset(virtualSeason: number): number {
        if (!omdbSeasons) return 0;
        let offset = 0;
        for (let i = 0; i < virtualSeason - 1 && i < omdbSeasons.length; i++) offset += omdbSeasons[i];
        return offset;
    }
    function realSeasonFor(virtualSeason: number): number {
        return omdbOverride ? 1 : virtualSeason;
    }
    function displayEpisodeFor(virtualSeason: number, episode: number): number {
        return omdbOverride ? episode - omdbOffset(virtualSeason) : episode;
    }
    function epBelongsToVirtual(realSeason: number, realEp: number, virtual: number): boolean {
        if (!omdbOverride || !omdbSeasons) return realSeason === virtual;
        if (realSeason !== 1) return false;
        const lo = omdbOffset(virtual) + 1;
        const hi = omdbOffset(virtual) + (omdbSeasons[virtual - 1] ?? 0);
        return realEp >= lo && realEp <= hi;
    }
    function epBelongsToView(realSeason: number, realEp: number, virtual: number): boolean {
        if (!omdbOverride || !omdbSeasons) return realSeason === virtual;
        if (epBelongsToVirtual(realSeason, realEp, virtual)) return true;
        if (realSeason !== virtual) return false;
        if (virtual === 1 && realEp > (omdbSeasons[0] ?? 0)) return false;
        return true;
    }
    function episodeSlots(virtualSeason: number, episode: number) {
        const display = displayEpisodeFor(virtualSeason, episode);
        const slots = [{ season: virtualSeason, episode: display }];
        const real = realSeasonFor(virtualSeason);
        if (real !== virtualSeason || display !== episode) {
            slots.push({ season: real, episode });
        }
        return slots;
    }
    function findEpisodeFile(virtualSeason: number, episode: number) {
        for (const slot of episodeSlots(virtualSeason, episode)) {
            const hit = media?.episodes?.find((e) => e.season === slot.season && e.episode === slot.episode);
            if (hit) return hit;
        }
        return undefined;
    }
    function seasonEpisodeFiles(season: number) {
        return (media?.episodes ?? []).filter((e) => epBelongsToView(e.season, e.episode, season));
    }
    function progressForEpisode(virtualSeason: number, episode: number) {
        for (const slot of episodeSlots(virtualSeason, episode)) {
            const hit = epProgress.get(episodeCode(slot.season, slot.episode));
            if (hit !== undefined) return hit;
        }
        return undefined;
    }
    /** Share of the work on the file done, undefined until it starts. */
    function processedForEpisode(virtualSeason: number, episode: number) {
        const files = downloadForEpisode(virtualSeason, episode)?.episodes ?? [];
        for (const slot of episodeSlots(virtualSeason, episode)) {
            const hit = files.find((e) => e.season === slot.season && e.episode === slot.episode);
            if (hit) return hit.processed;
        }
        return undefined;
    }
    function skippedForEpisode(virtualSeason: number, episode: number) {
        for (const slot of episodeSlots(virtualSeason, episode)) {
            const hit = epSkipped.get(episodeCode(slot.season, slot.episode));
            if (hit !== undefined) return hit;
        }
        return false;
    }
    function downloadForEpisode(virtualSeason: number, episode: number) {
        for (const slot of episodeSlots(virtualSeason, episode)) {
            const hit = dlByEp.get(episodeCode(slot.season, slot.episode));
            if (hit) return hit;
        }
        return undefined;
    }

    /** "Season 3" is translated, a title such as "Book One: Water" is kept. */
    function seasonName(season: { season_number: number; name: string }): string {
        const plain = !season.name || /^season \d+$/i.test(season.name);
        return plain ? t('media.season_n', { n: season.season_number }) : season.name;
    }
    function episodeState(
        file: Episode | undefined,
        fraction: number | undefined,
        processed: number | undefined
    ): EpisodeState {
        if (file?.file_path) return 'ready';
        if (file?.status === 'processing' || processed !== undefined) return 'processing';
        if (fraction === undefined) return 'missing';
        return fraction >= 1 ? 'waiting' : 'downloading';
    }
    /** Percent shown on an episode that is not ready, null when there is none to show. */
    function loadPercent(status: EpisodeState, fraction = 0, processed?: number): number | null {
        const share = status === 'downloading' ? fraction : status === 'processing' ? processed : undefined;
        return share === undefined ? null : Math.round(share * 100);
    }

    let loadToken = 0;

    function storageKeyFor(id: number) {
        return `pw-show-${id}-season`;
    }

    function readSavedSeasonFor(id: number): number | null {
        try {
            const v = localStorage.getItem(storageKeyFor(id));
            return v ? Number(v) : null;
        } catch {
            return null;
        }
    }

    function saveSeason(n: number) {
        try {
            localStorage.setItem(storageKeyFor(tmdbId), String(n));
        } catch {}
    }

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

    onMount(() => {
        const onFocus = () => {
            if (media) loadWatched();
        };
        window.addEventListener('focus', onFocus);
        return () => window.removeEventListener('focus', onFocus);
    });

    async function loadTmdb(id: number) {
        const token = ++loadToken;
        let firstVisit = false;
        media = null;
        detail = null;
        trailer = null;
        similar = [];
        activeSeason = null;
        episodes = [];
        cache.clear();
        epProgress = new Map();
        watched = new Map();
        activeDl = null;
        err = '';
        loading = true;

        try {
            const [d, m] = await Promise.all([
                api.tmdbDetail('tv', id),
                api.getMediaByTmdb('tv', id).catch(() => null)
            ]);
            if (loadToken !== token) return;
            detail = d;
            media = m;

            api.tmdbVideos('tv', id)
                .then((vs) => {
                    if (loadToken === token) trailer = vs[0] ?? null;
                })
                .catch(() => {});

            api.tmdbSimilar('tv', id)
                .then((s) => {
                    if (loadToken === token) similar = s;
                })
                .catch(() => {});

            const rawSeasons = d?.seasons ?? [];
            const ovr = d?.omdb_seasons ?? null;
            const pickFrom: number[] =
                ovr && ovr.length > 1 ? ovr.map((_, i) => i + 1) : rawSeasons.map((s) => s.season_number);
            const localSeasons = Array.from(new Set((m?.episodes ?? []).map((e) => e.season))).filter((s) => s > 0);
            for (const s of localSeasons) {
                if (!pickFrom.includes(s)) pickFrom.push(s);
            }
            pickFrom.sort((a, b) => a - b);
            if (pickFrom.length > 0) {
                const saved = readSavedSeasonFor(id);
                const validSaved = saved !== null && pickFrom.includes(saved);
                firstVisit = !validSaved;
                activeSeason = validSaved ? saved : pickFrom[0];

                const idle: (cb: () => void) => void =
                    typeof (window as any).requestIdleCallback === 'function'
                        ? (cb) => (window as any).requestIdleCallback(cb)
                        : (cb) => setTimeout(cb, 400);
                idle(() => {
                    if (loadToken === token) prefetchOtherSeasons(id);
                });
            }
        } catch (caught) {
            if (loadToken !== token) return;
            err = caught instanceof Error ? caught.message : t('media.error.load');
        } finally {
            if (loadToken === token) loading = false;
        }

        if (loadToken === token) {
            applyUpdates(downloads.list);
            seedActiveDownload();
            await loadWatched();
            const nextSeason = resume?.episode.season;
            const listed = seasons.some((s) => s.season_number === nextSeason);
            if (loadToken === token && firstVisit && !omdbOverride && nextSeason && listed) activeSeason = nextSeason;
        }
    }

    async function loadWatched() {
        if (!media) return;
        try {
            watched = byEpisode(await api.listMediaProgress(media.id));
        } catch {}
    }

    function markWatched(episode: { id: string; duration: number | null }) {
        if (media) void toggleWatched(media.id, episode, watched, (changed) => (watched = changed));
    }

    /** Nearer dates are written as "in 3 days". */
    const AIRING_SOON_DAYS = 14;

    function airingLabel(dateStr: string | null | undefined): string | null {
        if (!dateStr) return null;
        const air = new Date(`${dateStr}T00:00:00`);
        if (isNaN(air.getTime())) return null;
        const today = new Date();
        today.setHours(0, 0, 0, 0);
        const days = Math.round((air.getTime() - today.getTime()) / 86_400_000);
        if (days <= 0) return null;
        if (days < AIRING_SOON_DAYS) {
            return new Intl.RelativeTimeFormat(i18n.lang.toLowerCase(), { numeric: 'auto' }).format(days, 'day');
        }
        return air.toLocaleDateString(i18n.lang.toLowerCase(), { day: 'numeric', month: 'short', year: 'numeric' });
    }

    async function seedActiveDownload() {
        if (!media) return;
        try {
            const dls = await api.listDownloads();
            dlRows = dls;
            const mine = dls.find(
                (d) =>
                    d.media_id === media!.id &&
                    (d.status === 'queued' || d.status === 'downloading' || d.status === 'processing')
            );
            if (mine) {
                activeDl = {
                    download_id: mine.id,
                    media_id: mine.media_id,
                    status: mine.status,
                    progress: mine.progress,
                    state: mine.state,
                    title: mine.title,
                    episodes: []
                };
            }
        } catch {}
    }

    async function reload() {
        const token = loadToken;
        const fresh = await api.getMediaByTmdb('tv', tmdbId).catch(() => media);
        if (loadToken !== token) return;
        media = fresh;
        await Promise.all([loadWatched(), seedActiveDownload()]);
    }

    function applyUpdates(updates: DownloadUpdate[]) {
        let dirty = false;
        for (const u of updates) {
            if (!media || u.media_id !== media.id) continue;
            if (u.status === 'gone' || u.status === 'complete') {
                activeDl = null;
                epProgress = new Map();
                epSkipped = new Map();
                const purged = new Map(dlByEp);
                for (const [k, dl] of purged) {
                    if (dl.download_id === u.download_id) purged.delete(k);
                }
                dlByEp = purged;
                seedActiveDownload();
                api.getMediaByTmdb('tv', tmdbId)
                    .then((m) => {
                        media = m;
                    })
                    .catch(() => {});
                continue;
            }
            activeDl = u;
            const next = new Map(epProgress);
            const nextSkipped = new Map(epSkipped);
            const nextMap = new Map(dlByEp);
            for (const [k, dl] of nextMap) {
                if (dl.download_id !== u.download_id) continue;
                next.delete(k);
                nextSkipped.delete(k);
                nextMap.delete(k);
            }
            for (const e of u.episodes ?? []) {
                const k = episodeCode(e.season, e.episode);
                next.set(k, e.progress);
                nextSkipped.set(k, !e.wanted);
                nextMap.set(k, u);
            }
            epProgress = next;
            epSkipped = nextSkipped;
            dlByEp = nextMap;
            dirty = true;
        }
        if (dirty) {
            api.getMediaByTmdb('tv', tmdbId)
                .then((m) => {
                    media = m;
                })
                .catch(() => {});
        }
    }

    $effect(() => downloads.listen(applyUpdates));
    $effect(() => refresher.onRefresh(reload));

    async function addToLibrary() {
        if (media) return;
        adding = true;
        try {
            const added = await api.addMedia(tmdbId, 'tv');
            media = { ...added, episodes: [] };
        } catch (e) {
            err = explain(e, t('media.error.add'));
        } finally {
            adding = false;
        }
    }

    async function prefetchOtherSeasons(id: number) {
        if (!detail?.seasons) return;
        for (const s of detail.seasons) {
            if (cache.has(s.season_number)) continue;
            if (s.season_number === activeSeason) continue;
            try {
                const eps = await api.tmdbSeason(id, s.season_number);
                if (id !== tmdbId) return;
                cache.set(s.season_number, eps);
            } catch {}
        }
    }

    $effect(() => {
        if (!detail || activeSeason === null) return;
        const season = activeSeason;
        const id = tmdbId;
        saveSeason(season);

        const fetchSeason = omdbOverride ? 1 : season;
        const cached = cache.get(fetchSeason);

        const applySlice = (raw: TmdbEpisode[]) => {
            if (!omdbOverride || !omdbSeasons) return raw;
            const start = omdbOffset(season);
            const end = start + (omdbSeasons[season - 1] ?? 0);
            return raw.slice(start, end);
        };

        if (cached) {
            episodes = applySlice(cached);
            loadingEps = false;
            return;
        }

        loadingEps = true;
        episodes = [];
        api.tmdbSeason(id, fetchSeason)
            .then((eps) => {
                if (id !== tmdbId || activeSeason !== season) return;
                cache.set(fetchSeason, eps);
                episodes = applySlice(eps);
            })
            .catch(() => {})
            .finally(() => {
                if (id === tmdbId && activeSeason === season) loadingEps = false;
            });
    });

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

    let magnetBusy = $state(false);
    async function addCustomMagnet() {
        if (magnetBusy) return;
        const m = prompt(t('media.magnet_prompt'));
        if (!m || !m.trim()) return;
        magnetBusy = true;
        const showName = media?.title ?? detail?.title ?? 'show';
        try {
            const dl = await api.createDownload({
                magnet: m.trim(),
                media_id: media?.id,
                tmdb_id: tmdbId,
                media_type: 'tv',
                season: activeSeason ?? null,
                title: `${showName} ${seasonCode(activeSeason ?? 0)} (custom)`
            });
            activeDl = {
                download_id: dl.id ?? 'pending',
                media_id: dl.media_id,
                status: dl.status ?? 'queued',
                progress: 0,
                state: 'starting',
                title: dl.title ?? `${showName} ${seasonCode(activeSeason ?? 0)} (custom)`,
                episodes: []
            };
            try {
                media = await api.getMediaByTmdb('tv', tmdbId);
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
        if (!media || uploadBusy) return;
        uploadInput?.click();
    }

    async function onUploadPicked(ev: Event) {
        const input = ev.target as HTMLInputElement;
        const file = input.files?.[0];
        input.value = '';
        if (!file || !media) return;

        uploadBusy = true;
        uploadPct = 0;

        try {
            await uploadLocal(media.id, file, { season: activeSeason, onPercent: (percent) => (uploadPct = percent) });
            try {
                media = await api.getMediaByTmdb('tv', tmdbId);
            } catch {}
        } catch (e) {
            tellError(e, t('media.error.upload'));
        } finally {
            uploadBusy = false;
            uploadPct = 0;
        }
    }

    async function removeEpisodeFile(episodeId: string) {
        if (!(await ask({ title: t('media.remove_file_confirm'), action: t('common.delete'), danger: true }))) return;
        try {
            await api.deleteEpisodeFile(episodeId);
            if (media) {
                media = await api.getMediaByTmdb('tv', tmdbId);
            }
        } catch (e) {
            tellError(e, t('media.error.remove'));
        }
    }

    async function cancelActiveDownload(downloadId?: string) {
        const id = downloadId ?? activeDl?.download_id;
        if (!id) return;
        if (!(await askCancelDownload())) return;
        if (activeDl?.download_id === id) activeDl = null;
        epProgress = new Map();
        const purged = new Map(dlByEp);
        for (const [k, dl] of purged) {
            if (dl.download_id === id) purged.delete(k);
        }
        dlByEp = purged;
        if (id !== 'pending') {
            try {
                await api.cancelDownload(id);
            } catch (e) {
                tellError(e, t('media.error.cancel'));
            }
        }
    }

    async function removeSeason() {
        if (!media || activeSeason === null) return;
        const seasonEps = seasonEpisodeFiles(activeSeason);
        const ready = seasonEps.filter((e) => !!e.file_path).length;
        const total = seasonEps.length + (activeDl ? 1 : 0);
        if (total === 0) return;
        if (
            !(await ask({
                title: t('media.remove_season_confirm', { season: activeSeason }),
                body: t('media.remove_season_confirm.body', { n: ready }),
                action: t('common.delete'),
                danger: true
            }))
        )
            return;

        try {
            const dls = await api.listDownloads();
            const seasonEpIds = new Set(seasonEps.map((e) => e.id));
            for (const d of dls) {
                if (d.media_id !== media.id) continue;
                if (d.status !== 'queued' && d.status !== 'downloading' && d.status !== 'processing') continue;
                if (d.episode_id) {
                    if (!seasonEpIds.has(d.episode_id)) continue;
                } else {
                    const m = d.title?.match(/[Ss](\d{1,2})(?!\d)/);
                    if (!m) continue;
                    if (parseInt(m[1], 10) !== activeSeason) continue;
                }
                try {
                    await api.cancelDownload(d.id);
                } catch {}
            }
        } catch {}

        for (const ep of seasonEps) {
            try {
                await api.deleteEpisodeFile(ep.id);
            } catch {}
        }

        if (activeDl && activeDl.media_id === media.id) {
            const m = activeDl.title?.match(/[Ss](\d{1,2})(?!\d)/);
            const dlSeason = m ? parseInt(m[1], 10) : null;
            if (dlSeason === activeSeason) {
                activeDl = null;
                epProgress = new Map();
            }
        }
        try {
            media = await api.getMediaByTmdb('tv', tmdbId);
        } catch {}
    }

    function readyInSeason(season: number): number {
        return seasonEpisodeFiles(season).filter((e) => !!e.file_path).length;
    }

    const seasonDownloadActive = $derived.by(() => {
        if (activeSeason === null) return false;
        if (activeDl && media && activeDl.media_id === media.id) {
            const m = activeDl.title?.match(/[Ss](\d{1,2})(?!\d)/);
            const dlSeason = m ? parseInt(m[1], 10) : null;
            if (dlSeason !== null && dlSeason === activeSeason) return true;
        }
        return seasonEpisodeFiles(activeSeason).some((e) => e.status === 'processing' || e.status === 'downloading');
    });

    const packDownload = $derived.by(() => {
        const m = media;
        if (!m) return null;
        return (
            dlRows.find(
                (d) =>
                    d.media_id === m.id &&
                    !d.episode_id &&
                    (d.status === 'queued' || d.status === 'downloading' || d.status === 'processing')
            ) ?? null
        );
    });

    function openPackFiles() {
        if (!packDownload) return;
        packFilesFor = {
            id: packDownload.id,
            title: packDownload.title ?? `${title} ${seasonCode(activeSeason ?? 0)}`
        };
    }
    const seasonPackActive = $derived.by(() => {
        if (!packDownload || activeSeason === null) return false;
        const m = packDownload.title?.match(/[Ss](\d{1,2})(?!\d)/);
        return !m || parseInt(m[1], 10) === activeSeason;
    });
    const seasonHasAny = $derived(activeSeason !== null && (readyInSeason(activeSeason) > 0 || seasonDownloadActive));

    const isAdmin = $derived(user?.role === 'admin');
    const addedByMe = $derived(!!media && !!user && media.added_by === user.id);
    const canManage = $derived(isAdmin || addedByMe);
    const inLibrary = $derived(!!media);
    const title = $derived(detail?.title ?? media?.title ?? 'show');
    const year = $derived(detail?.year ?? (media?.year ? String(media.year) : null));
    const poster = $derived(detail?.poster_url ?? media?.poster_url ?? null);
    const resume = $derived(media ? resumeEpisode(media.episodes, [...watched.values()]) : null);
    const readyTotal = $derived((media?.episodes ?? []).filter((e) => e.file_path).length);
    const collectionKind = $derived(media?.is_anime || detail?.is_anime ? 'anime' : 'tv');
    const overview = $derived(detail?.overview ?? media?.overview ?? null);
    const localSeasonCounts = $derived.by(() => {
        const counts = new Map<number, number>();
        for (const ep of media?.episodes ?? []) {
            if (ep.season <= 0) continue;
            counts.set(ep.season, (counts.get(ep.season) ?? 0) + 1);
        }
        return counts;
    });
    const seasons = $derived.by(() => {
        const base =
            omdbOverride && omdbSeasons
                ? omdbSeasons.map((count, i) => ({
                      season_number: i + 1,
                      name: '',
                      episode_count: count,
                      overview: null,
                      poster_url: null
                  }))
                : (detail?.seasons ?? []).map((s) => ({ ...s }));

        const seen = new Set(base.map((s) => s.season_number));
        for (const [season, count] of localSeasonCounts) {
            const existing = base.find((s) => s.season_number === season);
            if (existing) {
                existing.episode_count = Math.max(existing.episode_count, count);
                continue;
            }
            base.push({
                season_number: season,
                name: '',
                episode_count: count,
                overview: null,
                poster_url: null
            });
        }
        return base.sort((a, b) => a.season_number - b.season_number);
    });

    const seasonOptions = $derived(
        seasons.map((s) => {
            const ready = readyInSeason(s.season_number);
            return {
                value: String(s.season_number),
                label: seasonName(s),
                note: ready > 0 ? `${ready}/${s.episode_count}` : String(s.episode_count),
                done: ready >= s.episode_count
            };
        })
    );
    const seasonChoice = $derived(String(activeSeason));
    const chooseSeason = (season: string) => (activeSeason = Number(season));

    const episodeTotal = $derived(seasons.reduce((sum, s) => sum + (s.season_number > 0 ? s.episode_count : 0), 0));

    function openEpisodePicker(ep: number, episodeId?: string) {
        if (activeSeason === null) return;
        if (!detail && !media) return;

        const season = activeSeason;
        const display = displayEpisodeFor(season, ep);
        pickerEpisode = {
            season,
            episode: ep,
            display,
            episodeId,
            query: `${title} ${episodeCode(season, display)}`
        };
    }
    const expectedEps = $derived(seasons.find((s) => s.season_number === activeSeason)?.episode_count ?? 0);
    const seasonCount = (season: number | null | undefined) =>
        seasons.find((s) => s.season_number === season)?.episode_count ?? 0;
    function haveDisplays(season: number | null | undefined): number[] {
        if (season == null) return [];
        const out: number[] = [];
        for (let ep = 1; ep <= seasonCount(season); ep++) {
            const d = displayEpisodeFor(season, ep);
            const f = findEpisodeFile(season, ep);
            if (
                f?.file_path ||
                f?.status === 'downloading' ||
                f?.status === 'processing' ||
                epProgress.has(episodeCode(season, d))
            )
                out.push(d);
        }
        return out;
    }
    const absBefore = (season: number | null | undefined) =>
        season == null
            ? 0
            : seasons
                  .filter((s) => s.season_number > 0 && s.season_number < season)
                  .reduce((n, s) => n + s.episode_count, 0);
    const seasonComplete = $derived(
        activeSeason !== null && expectedEps > 0 && readyInSeason(activeSeason) >= expectedEps
    );
    /** The open season, with the state of each episode. */
    const rows = $derived(
        episodes.map((ep) => {
            const season = activeSeason ?? -1;
            const stored = findEpisodeFile(season, ep.episode_number);
            const fraction = progressForEpisode(season, ep.episode_number);
            const processed = processedForEpisode(season, ep.episode_number);
            const status = episodeState(
                stored,
                skippedForEpisode(season, ep.episode_number) ? undefined : fraction,
                processed
            );
            const progress = stored && watched.get(stored.id);
            const airs = airingLabel(ep.air_date);
            return {
                ep,
                stored,
                percent: loadPercent(status, fraction, processed),
                status,
                progress,
                airs,
                number: displayEpisodeFor(season, ep.episode_number),
                download: downloadForEpisode(season, ep.episode_number)
            };
        })
    );
    const orphanEps = $derived.by(() => {
        if (activeSeason === null || !media?.episodes) return [];
        const shown = new Set<string>();
        for (const ep of episodes) {
            for (const slot of episodeSlots(activeSeason, ep.episode_number)) {
                shown.add(episodeCode(slot.season, slot.episode));
            }
        }
        return media.episodes
            .filter((e) => epBelongsToView(e.season, e.episode, activeSeason!) && !!e.file_path)
            .filter((e) => !shown.has(episodeCode(e.season, e.episode)))
            .sort((a, b) => a.episode - b.episode);
    });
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
                links={titlePages('tv', tmdbId, title, detail?.imdb_id)}
                facts={titleFacts(year, detail, [
                    {
                        label: t('media.length'),
                        value: seasons.length > 0 ? plural('media.seasons', seasons.length) : null
                    },
                    {
                        label: t('media.on_disk'),
                        value: inLibrary ? t('media.episodes_of', { n: readyTotal, total: episodeTotal }) : null
                    }
                ])}
                note={media?.subs_processing ? t('media.subs_processing') : ''}
            >
                {#snippet actions()}
                    {#if media && resume}
                        <a
                            class="pw-btn is-go"
                            href={watchHref(media.id, resume.episode.id)}
                            data-sveltekit-replacestate
                        >
                            <Icon name="play" class="w-4 h-4" />
                            {resume.started ? t('media.resume') : t('media.watch')}
                            {episodeCode(resume.episode.season, resume.episode.episode)}
                        </a>
                    {:else if !media}
                        <button class="pw-btn is-go" onclick={addToLibrary} disabled={adding}>
                            <Icon name="plus" class="w-4 h-4" strokeWidth={2} />{t('media.add_to_library')}
                        </button>
                    {/if}
                    <CollectionControl
                        {tmdbId}
                        kind={collectionKind}
                        {title}
                        {year}
                        posterUrl={poster}
                        backdropUrl={detail?.backdrop_url ?? null}
                    />
                    {#if trailer}
                        <button class="pw-btn" onclick={() => (trailerOpen = true)} aria-label={t('media.trailer')}>
                            <Icon name="film" class="w-[18px] h-[18px]" />
                            <span class="pw-wide">{t('media.trailer')}</span>
                        </button>
                    {/if}
                    <ShareButton kind="tv" key={String(tmdbId)} {title} cover={poster} iconOnly />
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

            <section class="pw-v1-body">
                {#if seasons.length > 0}
                    <div class="pw-seasons">
                        {#if desk.current}
                            <Scroller
                                tabs
                                class="pw-season-tabs"
                                label={t('media.seasons_label')}
                                bind:row={seasonStrip}
                            >
                                {#each seasonOptions as option (option.value)}
                                    <button
                                        class="pw-season-tab"
                                        aria-pressed={seasonChoice === option.value}
                                        onclick={() => chooseSeason(option.value)}
                                    >
                                        {option.label}
                                        <span class:all={option.done}>{option.note}</span>
                                    </button>
                                {/each}
                            </Scroller>
                        {:else}
                            <SelectMenu
                                fill
                                bind:value={() => seasonChoice, chooseSeason}
                                options={seasonOptions}
                                label={t('media.seasons_label')}
                            />
                        {/if}
                        {#if activeSeason !== null}
                            <div class="pw-season-actions">
                                {#if !seasonComplete && !seasonPackActive}
                                    <button
                                        class="pw-btn"
                                        onclick={() => (pickerSeasonPack = true)}
                                        aria-label={t('media.download_season')}
                                    >
                                        <Icon name="download" class="w-[18px] h-[18px]" />
                                        <span class="pw-wide">{t('media.download_season')}</span>
                                    </button>
                                {/if}
                                {#if packDownload && canManage}
                                    <button
                                        class="pw-btn"
                                        onclick={openPackFiles}
                                        aria-label={t('media.skip_episodes')}
                                    >
                                        <Icon name="list-lines" class="w-[18px] h-[18px]" />
                                        <span class="pw-wide">{t('media.skip_episodes')}</span>
                                    </button>
                                {/if}
                                <button
                                    class="pw-sq"
                                    onclick={addCustomMagnet}
                                    disabled={magnetBusy}
                                    aria-label={t('media.magnet')}
                                    title={t('media.magnet')}
                                >
                                    <Icon name="magnet" class="w-[18px] h-[18px]" />
                                </button>
                                {#if canManage}
                                    <button
                                        class="pw-sq"
                                        onclick={uploadLocalFile}
                                        disabled={uploadBusy}
                                        aria-label={t('media.upload')}
                                        title={t('media.upload')}
                                    >
                                        {#if uploadBusy}
                                            <small>{uploadPct}%</small>
                                        {:else}
                                            <Icon name="upload" class="w-[18px] h-[18px]" />
                                        {/if}
                                    </button>
                                    <input
                                        bind:this={uploadInput}
                                        type="file"
                                        accept={VIDEO_FILES}
                                        hidden
                                        onchange={onUploadPicked}
                                    />
                                    {#if seasonHasAny}
                                        <button
                                            class="pw-sq is-danger"
                                            onclick={removeSeason}
                                            aria-label={t('media.remove_season')}
                                            title={t('media.remove_season')}
                                        >
                                            <Icon name="trash" class="w-[18px] h-[18px]" />
                                        </button>
                                    {/if}
                                {/if}
                                <EpisodeOptions
                                    mediaId={media?.id ?? null}
                                    episodes={media?.episodes ?? []}
                                    airing={airingLabel}
                                />
                            </div>
                        {/if}
                    </div>

                    {#if loadingEps}
                        <EmptyState loading />
                    {:else if episodes.length === 0 && orphanEps.length === 0}
                        <p class="pw-ep-note">{t('media.no_episodes')}</p>
                    {/if}

                    {#key activeSeason}
                        <div class="pw-episodes">
                            {#each rows as { ep, stored, percent, status, progress, airs, number, download }, i (ep.episode_number)}
                                <EpisodeCard
                                    {number}
                                    title={episodeName(number, ep.name)}
                                    overview={ep.overview}
                                    still={ep.still_url}
                                    duration={stored?.duration ?? (ep.runtime ? ep.runtime * 60 : null)}
                                    href={status === 'ready' && media && stored ? watchHref(media.id, stored.id) : null}
                                    {status}
                                    {progress}
                                    next={!!stored && stored.id === resume?.episode.id}
                                    loadPercent={percent}
                                    downloadStats={transferStats(download)}
                                    {airs}
                                    {canManage}
                                    onWatched={() => stored && markWatched(stored)}
                                    onRemove={() => stored && removeEpisodeFile(stored.id)}
                                    onCancel={() => cancelActiveDownload(download?.download_id)}
                                    index={i}
                                    onDownload={() => openEpisodePicker(ep.episode_number)}
                                />
                            {/each}
                        </div>
                    {/key}

                    {#if orphanEps.length > 0}
                        <h2 class="pw-ep-extra">{t('media.extra_files')}</h2>
                        <div class="pw-episodes">
                            {#each orphanEps as ep (ep.id)}
                                <EpisodeCard
                                    number={ep.episode}
                                    title={ep.source_name ?? episodeCode(ep.season, ep.episode)}
                                    duration={ep.duration}
                                    href={media ? watchHref(media.id, ep.id) : null}
                                    status="ready"
                                    progress={watched.get(ep.id)}
                                    next={ep.id === resume?.episode.id}
                                    {canManage}
                                    onWatched={() => markWatched(ep)}
                                    onRemove={() => removeEpisodeFile(ep.id)}
                                />
                            {/each}
                        </div>
                    {/if}
                {/if}

                <div class="pw-title-rows">
                    {#if detail?.cast?.length}
                        <CastRow cast={detail.cast} onSelect={(id) => (castOpenId = id)} />
                    {/if}
                    <TmdbShelf title={t('media.similar')} items={similar} />
                </div>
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

    {#if pickerSeasonPack && (detail || media) && activeSeason !== null}
        <TorrentPicker
            query={`${title} ${seasonCode(activeSeason)}`}
            mediaId={media?.id}
            {tmdbId}
            mediaType="tv"
            season={activeSeason}
            imdbId={detail?.imdb_id ?? undefined}
            kind={collectionKind}
            absOffset={absBefore(activeSeason)}
            onClose={() => (pickerSeasonPack = false)}
            onStarted={async (t) => {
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
                try {
                    media = await api.getMediaByTmdb('tv', tmdbId);
                } catch {}
                seedActiveDownload();
            }}
        />
    {/if}

    {#if pickerEpisode}
        <TorrentPicker
            query={pickerEpisode?.query ?? title}
            mediaId={media?.id}
            {tmdbId}
            mediaType="tv"
            episodeId={pickerEpisode?.episodeId}
            season={pickerEpisode?.season}
            episode={pickerEpisode?.display}
            imdbId={detail?.imdb_id ?? undefined}
            kind={collectionKind}
            absOffset={absBefore(pickerEpisode?.season)}
            haveEpisodes={haveDisplays(pickerEpisode?.season)}
            maxEpisode={pickerEpisode && seasonCount(pickerEpisode.season)
                ? displayEpisodeFor(pickerEpisode.season, seasonCount(pickerEpisode.season))
                : undefined}
            onMoreStarted={async (eps) => {
                const s = pickerEpisode?.season;
                if (s != null) {
                    const next = new Map(epProgress);
                    for (const d of eps) next.set(episodeCode(s, d), 0.01);
                    epProgress = next;
                }
                try {
                    media = await api.getMediaByTmdb('tv', tmdbId);
                } catch {}
                seedActiveDownload();
            }}
            onClose={() => (pickerEpisode = null)}
            onStarted={async (t) => {
                const pick = pickerEpisode;
                if (pick) {
                    const k = episodeCode(pick.season, pick.display);
                    const next = new Map(epProgress);
                    next.set(k, 0.01);
                    epProgress = next;
                }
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
                try {
                    media = await api.getMediaByTmdb('tv', tmdbId);
                } catch {}
                seedActiveDownload();
            }}
        />
    {/if}

    {#if packFilesFor}
        <PackFilesModal downloadId={packFilesFor.id} title={packFilesFor.title} onClose={() => (packFilesFor = null)} />
    {/if}
{/if}

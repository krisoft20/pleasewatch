<script lang="ts">
    import { fade, fly } from 'svelte/transition';
    import {
        api,
        type MediaWithEpisodes,
        type Media,
        type TmdbDetail,
        type TmdbSearchItem,
        type WatchProgress
    } from '#lib/api.ts';
    import { fmtDuration } from '#lib/duration.ts';
    import { episodeName } from '#lib/episodeName.ts';
    import { plural, t } from '#lib/i18n.svelte.ts';
    import { titleHref } from '#lib/mediaKind.ts';
    import { MOTION } from '#lib/motion.ts';
    import { resumeEpisode, watchHref } from '#lib/resume.ts';
    import CastModal from './CastModal.svelte';
    import Cover from './Cover.svelte';
    import Icon from './Icon.svelte';

    let { item, onclose }: { item: Media; onclose: () => void } = $props();

    type Extra = {
        media: MediaWithEpisodes | null;
        progress: WatchProgress[];
        detail: TmdbDetail | null;
        similar: TmdbSearchItem[];
        /** Titles in the season of the next episode, by episode number */
        titles: Map<number, string>;
    };

    /** Holding an arrow key moves through many titles, so requests wait for a pause. */
    const PAUSE_MS = 140;
    const CAST_MAX = 6;
    const SIMILAR_MAX = 6;
    /** Watched episodes shown above the next one. */
    const EPISODES_BEFORE = 2;
    const EPISODES_MAX = 8;

    const cache = new Map<string, Extra>();
    let extra = $state.raw<Extra | null>(null);
    let personId = $state<number | null>(null);

    const isShow = $derived(item.media_type === 'tv');
    const href = $derived(titleHref(item.media_type, item.tmdb_id ?? item.id));
    const episodes = $derived(extra?.media?.episodes ?? []);
    const next = $derived(resumeEpisode(episodes, extra?.progress ?? []));
    const started = $derived(isShow ? !!next?.started : !!extra?.progress.some((p) => !p.completed && p.position > 0));
    const playHref = $derived(
        isShow ? next && watchHref(item.id, next.episode.id) : item.file_path ? watchHref(item.id) : null
    );
    const seen = $derived(new Set(extra?.progress.filter((p) => p.completed).map((p) => p.episode_id)));
    const season = $derived.by(() => {
        if (!next) return [];
        const list = episodes
            .filter((ep) => ep.season === next.episode.season && ep.file_path)
            .sort((a, b) => a.episode - b.episode);
        const at = list.findIndex((ep) => ep.id === next.episode.id);
        const from = Math.max(0, Math.min(at - EPISODES_BEFORE, list.length - EPISODES_MAX));
        return list.slice(from, from + EPISODES_MAX);
    });
    const meta = $derived(
        [
            item.year,
            extra?.detail?.genres.slice(0, 2).join(', '),
            isShow
                ? extra?.detail?.seasons?.length && plural('media.seasons', extra.detail.seasons.length)
                : fmtDuration(item.duration)
        ].filter(Boolean)
    );

    async function seasonTitles(tmdbId: number, show: MediaWithEpisodes, progress: WatchProgress[]) {
        const at = resumeEpisode(show.episodes, progress);
        const list = at ? await api.tmdbSeason(tmdbId, at.episode.season).catch(() => []) : [];
        return new Map(list.map((ep) => [ep.episode_number, ep.name]));
    }

    $effect(() => {
        const { id, media_type, tmdb_id } = item;
        const known = cache.get(id);
        extra = known ?? null;
        if (known) return;
        let stale = false;
        const timer = setTimeout(async () => {
            const kind = media_type === 'movie' ? 'movie' : 'tv';
            const local = Promise.all([
                kind === 'tv' ? api.getMedia(id).catch(() => null) : null,
                api.listMediaProgress(id).catch(() => [])
            ]);
            const [[media, progress], titles, detail, similar] = await Promise.all([
                local,
                local.then(([show, done]) =>
                    show && tmdb_id != null ? seasonTitles(tmdb_id, show, done) : new Map<number, string>()
                ),
                tmdb_id == null ? null : api.tmdbDetail(kind, tmdb_id).catch(() => null),
                tmdb_id == null ? [] : api.tmdbSimilar(kind, tmdb_id).catch(() => [])
            ]);
            if (stale) return;
            extra = { media, progress, detail, similar, titles };
            cache.set(id, extra);
        }, PAUSE_MS);
        return () => {
            stale = true;
            clearTimeout(timer);
        };
    });
</script>

<aside class="panel" aria-label={item.title} in:fly={{ x: 24, duration: MOTION.medium }}>
    <div class="wide">
        {#key item.id}
            {#if item.backdrop_url ?? item.poster_url}
                <img
                    in:fade={{ duration: MOTION.medium }}
                    src={item.backdrop_url ?? item.poster_url}
                    alt=""
                    decoding="async"
                />
            {/if}
        {/key}
        <button onclick={onclose} aria-label={t('lib.panel.hide')} title={t('lib.panel.hide')}>
            <Icon name="close" class="w-4 h-4" strokeWidth={2} />
        </button>
    </div>

    {#key item.id}
        <div class="in" in:fly={{ y: MOTION.rise, duration: MOTION.medium }}>
            <h2><a {href}>{item.title}</a></h2>
            <p class="dim">{meta.join(' · ')}</p>
            {#if item.overview}<p class="sum">{item.overview}</p>{/if}

            <div class="acts">
                {#if playHref}
                    <a class="pw-btn is-go" href={playHref}>
                        <Icon name="play" class="w-4 h-4" />{started ? t('media.resume') : t('media.watch')}
                    </a>
                {/if}
                <a class="pw-btn" {href}>{t('media.open')}</a>
            </div>

            {#if season.length > 0}
                <section>
                    <h3>{t('media.season_n', { n: season[0].season })}</h3>
                    {#each season as ep (ep.id)}
                        <a
                            class="line"
                            class:seen={seen.has(ep.id)}
                            class:on={ep.id === next?.episode.id}
                            href={watchHref(item.id, ep.id)}
                        >
                            <span>{ep.episode}</span>
                            <span class="pw-cut"
                                >{episodeName(ep.episode, extra?.titles.get(ep.episode), ep.title)}</span
                            >
                            <span>{fmtDuration(ep.duration)}</span>
                        </a>
                    {/each}
                </section>
            {/if}

            {#if !isShow && extra?.detail?.cast.length}
                <section>
                    <h3>{t('media.cast')}</h3>
                    <div class="cast">
                        {#each extra.detail.cast.slice(0, CAST_MAX) as person (person.id)}
                            <button onclick={() => (personId = person.id)}>
                                {#if person.photo_url}
                                    <img src={person.photo_url} alt="" loading="lazy" />
                                {:else}
                                    <span class="face">{person.name.charAt(0)}</span>
                                {/if}
                                <span class="who">
                                    <b class="pw-cut">{person.name}</b>
                                    <small class="pw-cut">{person.character}</small>
                                </span>
                            </button>
                        {/each}
                    </div>
                </section>
            {/if}

            {#if extra?.similar.length}
                <section>
                    <h3>{t('media.similar')}</h3>
                    <div class="similar">
                        {#each extra.similar.slice(0, SIMILAR_MAX) as other (other.tmdb_id)}
                            <a href={titleHref(other.media_type, other.tmdb_id)} title={other.title}>
                                <Cover src={other.poster_url} />
                                <small class="pw-cut">{other.title}</small>
                            </a>
                        {/each}
                    </div>
                </section>
            {/if}
        </div>
    {/key}
</aside>

{#if personId != null}
    <CastModal {personId} onClose={() => (personId = null)} />
{/if}

<style>
    .panel {
        position: sticky;
        top: calc(var(--pw-topbar-h) + 6px);
        max-height: calc(100dvh - var(--pw-topbar-h) - 24px);
        overflow-y: auto;
        border-radius: 12px;
        background: color-mix(in srgb, var(--pw-bg) 45%, var(--pw-up));
        font-size: 14px;
        scrollbar-width: none;
    }
    .wide {
        position: relative;
        aspect-ratio: 16 / 9;
        background: var(--pw-up);
    }
    .wide img {
        display: block;
        width: 100%;
        height: 100%;
        object-fit: cover;
    }
    .wide button {
        position: absolute;
        top: 10px;
        right: 10px;
        display: grid;
        width: 32px;
        height: 32px;
        padding: 0;
        place-items: center;
        border: 0;
        border-radius: 8px;
        background: rgb(17 18 20 / 0.78);
        color: #fff;
        cursor: pointer;
    }
    .in {
        padding: 16px 18px 20px;
    }
    h2 {
        margin: 0;
        font-size: 22px;
        font-weight: 650;
        line-height: 1.18;
        letter-spacing: -0.02em;
        text-wrap: balance;
    }
    h2 a {
        color: inherit;
        text-decoration: none;
    }
    h2 a:hover {
        text-decoration: underline 2px;
        text-underline-offset: 4px;
    }
    p {
        margin: 6px 0 0;
    }
    .dim,
    small {
        color: var(--pw-fg-dim);
        font-size: 13px;
    }
    .sum {
        display: -webkit-box;
        margin-top: 10px;
        overflow: hidden;
        line-height: 1.5;
        -webkit-box-orient: vertical;
        -webkit-line-clamp: 4;
        line-clamp: 4;
    }
    .acts {
        display: flex;
        gap: 8px;
        margin-top: 16px;
    }
    .acts .is-go,
    .acts :only-child {
        flex: 1;
    }
    section {
        margin-top: 20px;
    }
    h3 {
        margin: 0 0 8px;
        font-size: 14px;
        font-weight: 600;
    }
    .line {
        display: grid;
        grid-template-columns: 22px minmax(0, 1fr) auto;
        align-items: center;
        gap: 8px;
        min-height: 34px;
        margin-inline: -8px;
        padding: 0 8px;
        border-radius: 6px;
        color: inherit;
        text-decoration: none;
    }
    .line:hover {
        background: var(--pw-up2);
    }
    .line > :first-child,
    .line > :last-child,
    .line.seen {
        color: var(--pw-fg-dim);
    }
    .line.on {
        color: var(--pw-accent);
        font-weight: 600;
    }
    .cast {
        display: grid;
        grid-template-columns: repeat(2, minmax(0, 1fr));
        gap: 4px 8px;
    }
    .cast button {
        display: flex;
        align-items: center;
        gap: 9px;
        min-width: 0;
        margin-left: -5px;
        padding: 5px;
        border: 0;
        border-radius: 8px;
        background: none;
        color: inherit;
        font: inherit;
        font-size: 13px;
        line-height: 1.3;
        text-align: left;
        cursor: pointer;
    }
    .cast button:hover {
        background: var(--pw-up2);
    }
    .cast img,
    .face {
        flex: none;
        width: 38px;
        height: 38px;
        border-radius: 50%;
        object-fit: cover;
        object-position: 50% 20%;
    }
    .face {
        display: grid;
        place-items: center;
        background: var(--pw-up2);
        color: var(--pw-fg-dim);
        font-weight: 600;
    }
    .who {
        min-width: 0;
    }
    .who b {
        font-weight: 550;
    }
    .who small {
        font-size: 12px;
    }
    .similar {
        display: grid;
        grid-template-columns: repeat(3, minmax(0, 1fr));
        gap: 12px 8px;
    }
    .similar a {
        color: inherit;
        text-decoration: none;
    }
    .similar small {
        margin-top: 5px;
        font-size: 12px;
    }
    .similar a:hover small {
        color: #fff;
    }
    a:focus-visible,
    button:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: 2px;
        border-radius: 8px;
    }
</style>

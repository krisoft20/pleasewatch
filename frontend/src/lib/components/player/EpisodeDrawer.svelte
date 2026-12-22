<script lang="ts">
    import { onMount, tick } from 'svelte';
    import { api } from '#lib/api.ts';
    import FloatPanel from '#lib/components/FloatPanel.svelte';
    import { fmtDay } from '#lib/format.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import type { EpisodeRecord, TmdbEpisode, WatchProgress } from '#lib/types.ts';
    import Icon from '../Icon.svelte';
    import NavRow from './NavRow.svelte';
    import PickRow from './PickRow.svelte';

    let {
        episodes,
        currentEpisodeId,
        currentSeason,
        currentEpisodeNum,
        tmdbEpisodes = [],
        tmdbId = null,
        episodeProgress = new Map(),
        isMobile = false,
        onSelect,
        onClose
    }: {
        episodes: EpisodeRecord[];
        currentEpisodeId: string | null;
        currentSeason: number;
        currentEpisodeNum: number;
        tmdbEpisodes?: TmdbEpisode[];
        tmdbId?: number | null;
        episodeProgress?: Map<string, WatchProgress>;
        isMobile?: boolean;
        onSelect: (ep: EpisodeRecord) => void;
        onClose: () => void;
    } = $props();

    // svelte-ignore state_referenced_locally
    let season = $state(currentSeason);
    // svelte-ignore state_referenced_locally
    let details = $state.raw<TmdbEpisode[]>(tmdbEpisodes);
    let pickingSeason = $state(false);
    let list = $state<HTMLElement>();

    const seasons = $derived([...new Set(episodes.map((e) => e.season))].sort((a, b) => a - b));
    const shown = $derived(seasons.length > 1 ? episodes.filter((e) => e.season === season) : episodes);
    const seasonName = $derived(season > 0 ? t('player.season_n', { n: season }) : t('player.episodes'));

    async function showCurrent() {
        await tick();
        list?.querySelector('[aria-current="true"]')?.scrollIntoView({ block: 'center' });
    }
    onMount(showCurrent);

    async function pickSeason(next: number) {
        season = next;
        pickingSeason = false;
        details = next === currentSeason ? tmdbEpisodes : [];
        void showCurrent();
        if (!tmdbId || next === currentSeason) return;
        const loaded = await api.getSeasonEpisodes(tmdbId, next).catch(() => []);
        if (season === next) details = loaded;
    }

    function pick(ep: EpisodeRecord) {
        onClose();
        onSelect(ep);
    }

    function isCurrent(ep: EpisodeRecord) {
        return (
            ep.id === currentEpisodeId ||
            (currentEpisodeNum > 0 && ep.episode === currentEpisodeNum && ep.season === currentSeason)
        );
    }

    function shareWatched(progress: WatchProgress | undefined) {
        return progress && progress.duration > 0 ? progress.position / progress.duration : 0;
    }
</script>

<FloatPanel
    title={pickingSeason ? t('player.season') : seasonName}
    place="bottom"
    rows
    sheet={isMobile}
    onBack={pickingSeason ? () => pickSeason(season) : undefined}
    {onClose}
>
    {#if pickingSeason}
        {#each seasons as n (n)}
            <PickRow label={t('player.season_n', { n })} picked={n === season} onPick={() => pickSeason(n)} />
        {/each}
    {:else}
        {#if seasons.length > 1}
            <NavRow icon="episodes" label={t('player.other_season')} onClick={() => (pickingSeason = true)} />
        {/if}
        <div class="list" bind:this={list}>
            {#each shown as ep (ep.id)}
                {@const current = isCurrent(ep)}
                {@const meta = details.find((d) => d.episode_number === ep.episode)}
                {@const progress = episodeProgress.get(ep.id)}
                {@const watched = !!progress?.completed || ep.status === 'cleaned'}
                {@const share = shareWatched(progress)}
                <button
                    class:seen={watched && !current}
                    aria-current={current}
                    disabled={ep.status !== 'ready'}
                    onclick={() => pick(ep)}
                >
                    <span class="still">
                        {#if meta?.still_url}<img src={meta.still_url} alt="" loading="lazy" />{:else}{ep.episode}{/if}
                        {#if current}
                            <span class="playing" aria-hidden="true"><i></i><i></i><i></i></span>
                        {:else if watched}
                            <span class="check"><Icon name="check-alt" class="w-3 h-3" strokeWidth={3} /></span>
                        {/if}
                        {#if share > 0 && !watched}<span class="bar" style:width="{share * 100}%"></span>{/if}
                    </span>
                    <span class="text">
                        <b>{ep.episode}. {meta?.name || ep.title || t('player.episode_n', { n: ep.episode })}</b>
                        <small>
                            {#if ep.status !== 'ready'}
                                {t('player.episode_missing')}
                            {:else}
                                {[
                                    meta?.runtime && t('player.minutes', { n: meta.runtime }),
                                    meta?.air_date && fmtDay(meta.air_date),
                                    watched && t('player.watched')
                                ]
                                    .filter(Boolean)
                                    .join(' · ')}
                            {/if}
                        </small>
                    </span>
                </button>
            {/each}
        </div>
    {/if}
</FloatPanel>

<style>
    .list {
        display: grid;
        gap: 2px;
    }
    button {
        display: flex;
        align-items: center;
        gap: 12px;
        min-width: 0;
        padding: 7px 10px 7px 7px;
        border: 0;
        border-radius: 10px;
        background: none;
        color: inherit;
        font: inherit;
        text-align: left;
        cursor: pointer;
        transition: background var(--pw-fast);
    }
    button:hover:not(:disabled) {
        background: var(--pw-up);
    }
    button:disabled {
        opacity: 0.45;
        cursor: default;
    }
    [aria-current='true'] {
        background: color-mix(in oklab, var(--pw-accent) 16%, transparent);
    }
    .still {
        position: relative;
        display: grid;
        flex: none;
        width: 104px;
        aspect-ratio: 16 / 9;
        place-items: center;
        overflow: hidden;
        border-radius: 7px;
        background: var(--pw-up2);
        color: var(--pw-fg-faint);
        font-weight: 600;
    }
    img {
        width: 100%;
        height: 100%;
        object-fit: cover;
    }
    .seen img {
        opacity: 0.45;
    }
    .check {
        position: absolute;
        top: 5px;
        right: 5px;
        display: grid;
        width: 18px;
        height: 18px;
        place-items: center;
        border-radius: 50%;
        background: var(--pw-accent);
        color: var(--pw-on-accent);
    }
    .bar {
        position: absolute;
        bottom: 0;
        left: 0;
        height: 3px;
        background: var(--pw-accent);
    }
    .playing {
        position: absolute;
        inset: 0;
        display: flex;
        align-items: center;
        justify-content: center;
        gap: 3px;
        background: rgb(0 0 0 / 0.5);
    }
    .playing i {
        width: 3px;
        height: 16px;
        border-radius: 99px;
        background: var(--pw-accent);
        animation: beat 0.9s ease-in-out infinite alternate;
    }
    .playing i:nth-child(2) {
        animation-delay: -0.5s;
    }
    .playing i:nth-child(3) {
        animation-delay: -0.2s;
    }
    @keyframes beat {
        from {
            transform: scaleY(0.3);
        }
    }
    .text {
        display: grid;
        gap: 2px;
        min-width: 0;
    }
    b {
        display: -webkit-box;
        overflow: hidden;
        font-size: 14px;
        font-weight: 550;
        line-height: 1.3;
        -webkit-box-orient: vertical;
        -webkit-line-clamp: 2;
        line-clamp: 2;
    }
    small {
        color: var(--pw-fg-dim);
        font-size: 12.5px;
    }
    @media (prefers-reduced-motion: reduce) {
        .playing i {
            animation: none;
        }
    }
</style>

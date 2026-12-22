<script lang="ts">
    import { onMount } from 'svelte';
    import { api, type LiveGame } from '#lib/api.ts';
    import { locale } from '#lib/format.ts';
    import { byStart, countdown, daysFromToday, gameState, isMine, leagueOf, startOf } from '#lib/games.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { loadPlayer, preloadLive } from '#lib/lazyPlayer.ts';
    import { abbrOf, FAMILIES, familyOfGame, favTeams, livePick, sourceOf, teamColor } from '#lib/live.svelte.ts';
    import { refresher } from '#lib/refresher.svelte.ts';
    import { StreamSession } from '#lib/streamSession.svelte.ts';
    import ChipGroup from './ChipGroup.svelte';
    import Crest from './Crest.svelte';
    import EmptyState from './EmptyState.svelte';
    import GameCard from './GameCard.svelte';
    import Icon from './Icon.svelte';
    import SelectMenu from './SelectMenu.svelte';
    import YoutubeFrame from './YoutubeFrame.svelte';

    let { tab }: { tab: string } = $props();

    const POLL_MS = 45_000;
    const DAYS_AHEAD = 6;
    /** Filter value that keeps every game. */
    const ALL = 'all';
    /** Reasons given by the server, with the text shown for each. */
    const REASONS: Record<string, string> = {
        'youtube only': 'live.error.youtube',
        'p2p only': 'live.error.p2p',
        'dead stream': 'live.error.dead'
    };

    let games = $state<LiveGame[]>([]);
    let loading = $state(true);
    let failed = $state(false);
    let family = $state(ALL);
    let league = $state(ALL);
    let pickedDay = $state(0);
    let mineOnly = $state(false);

    const stream = new StreamSession<LiveGame>({
        open: async (game) => {
            const { master_url, youtube } = await api.liveResolve(game.source_url);
            return { url: master_url, youtube };
        },
        explain,
        retries: 4,
        gapMs: 8000
    });

    function explain(game: LiveGame, error?: unknown): string {
        const reason = error instanceof Error ? error.message : '';
        if (reason !== 'dead stream' || gameState(game) !== 'soon') return t(REASONS[reason] ?? 'live.error');
        const when = countdown(game.starts_in);
        return when ? t('live.error.early', { when }) : t('live.error.notyet');
    }

    async function load() {
        try {
            games = (await api.liveSchedule()).games;
            failed = false;
        } catch (e) {
            console.error('[live] schedule failed', e);
            failed = true;
        } finally {
            loading = false;
        }
    }

    onMount(() => {
        preloadLive();
        void load();
        const poll = setInterval(() => !stream.current && load(), POLL_MS);
        return () => clearInterval(poll);
    });
    $effect(() => refresher.onRefresh(load));

    /** A game picked in the search opens right away. */
    $effect(() => {
        const picked = games.find((game) => game.id === livePick.id);
        if (!picked) return;
        livePick.id = null;
        void stream.open(picked);
    });

    /** Values with the number of games, the most common first. */
    function countBy<K>(list: LiveGame[], keyOf: (game: LiveGame) => K | null): Map<K, number> {
        const counts = new Map<K, number>();
        for (const game of list) {
            const key = keyOf(game);
            if (key !== null) counts.set(key, (counts.get(key) ?? 0) + 1);
        }
        return new Map([...counts].sort((a, b) => b[1] - a[1]));
    }

    function groupBy(list: LiveGame[], keyOf: (game: LiveGame) => string): [string, LiveGame[]][] {
        const groups = new Map<string, LiveGame[]>();
        for (const game of list) groups.set(keyOf(game), [...(groups.get(keyOf(game)) ?? []), game]);
        return [...groups];
    }

    const sorted = $derived([...games].sort(byStart));
    const byFamily = $derived(countBy(games, familyOfGame));
    const inFamily = $derived(byFamily.has(family) ? sorted.filter((game) => familyOfGame(game) === family) : sorted);
    const byLeague = $derived(countBy(inFamily, leagueOf));
    const inLeague = $derived(byLeague.has(league) ? inFamily.filter((game) => leagueOf(game) === league) : inFamily);
    const mine = $derived(sorted.filter(isMine));

    const soon = $derived(sorted.filter((game) => gameState(game) === 'soon' && startOf(game)));
    const byDay = $derived(countBy(soon, (game) => daysFromToday(startOf(game)!)));
    const days = $derived(
        [...byDay]
            .filter(([offset]) => offset >= 0 && offset <= DAYS_AHEAD)
            .sort(([a], [b]) => a - b)
            .map(([value, count]) => ({ value, count, label: dayName(value) }))
    );

    /** The picked day, or the first one with games. */
    const day = $derived(byDay.has(pickedDay) ? pickedDay : (days[0]?.value ?? 0));

    function dayName(offset: number): string {
        if (offset === 0) return t('live.today');
        const date = new Date();
        date.setDate(date.getDate() + offset);
        return date.toLocaleDateString(locale(), { weekday: 'long' });
    }

    function clock(game: LiveGame): string {
        return startOf(game)!.toLocaleTimeString(locale(), { hour: '2-digit', minute: '2-digit' });
    }

    const live = (list: LiveGame[]) => list.filter((game) => gameState(game) === 'live');
    const rest = (list: LiveGame[]) => list.filter((game) => gameState(game) !== 'live');

    const sections = $derived.by((): { title: string; note?: string; games: LiveGame[] }[] => {
        if (tab === 'teams')
            return [
                { title: t('live.teams.playing'), games: live(mine) },
                { title: t('live.teams.next'), games: rest(mine) }
            ];
        if (tab === 'schedule') {
            const today = soon.filter((game) => daysFromToday(startOf(game)!) === day && (!mineOnly || isMine(game)));
            return groupBy(today, clock).map(([title, list]) => ({
                title,
                note: countdown(list[0].starts_in),
                games: list
            }));
        }
        return [
            { title: t('live.now'), games: live(inLeague) },
            ...groupBy(rest(inLeague), leagueOf).map(([title, list]) => ({ title, games: list }))
        ];
    });
    const filled = $derived(sections.filter((section) => section.games.length > 0));

    const EMPTY: Record<string, [title: string, body: string]> = {
        live: ['live.empty', 'live.sports.hint'],
        teams: ['live.empty.mine', 'live.teams.hint'],
        schedule: ['live.schedule.none', 'live.sports.hint']
    };
</script>

<div class="pw-section pw-section-tight">
    {#if tab === 'live' && byFamily.size > 1}
        <div class="pw-list-head">
            <ChipGroup
                bind:value={family}
                label={t('live.sport')}
                onChange={() => (league = ALL)}
                options={[
                    { value: ALL, label: t('live.filter.all'), count: games.length },
                    ...FAMILIES.filter((key) => byFamily.has(key)).map((key) => ({
                        value: key as string,
                        label: t(`live.sport.${key}`),
                        count: byFamily.get(key)
                    }))
                ]}
            />
            {#if family !== ALL && byLeague.size > 1}
                <span class="pw-list-tools">
                    <SelectMenu
                        bind:value={league}
                        label={t('live.league')}
                        options={[
                            { value: ALL, label: t('live.filter.allLeagues') },
                            ...[...byLeague.keys()].map((name) => ({ value: name, label: name }))
                        ]}
                    />
                </span>
            {/if}
        </div>
    {:else if tab === 'schedule' && days.length > 0}
        <div class="pw-list-head">
            <ChipGroup
                value={day}
                onChange={(value) => (pickedDay = value)}
                label={t('live.tab.schedule')}
                options={days}
            />
            {#if favTeams.teams.length > 0}
                <button
                    class="pw-chip only"
                    class:is-active={mineOnly}
                    aria-pressed={mineOnly}
                    onclick={() => (mineOnly = !mineOnly)}
                >
                    <Icon name="star" class="w-4 h-4" />{t('live.schedule.mineOnly')}
                </button>
            {/if}
        </div>
    {:else if tab === 'teams' && favTeams.teams.length > 0}
        <ul class="teams">
            {#each favTeams.teams as team (team.name)}
                <li>
                    <Crest
                        team={{
                            abbr: abbrOf(team.name),
                            logo: team.logo,
                            color: team.color ?? teamColor(team.name)
                        }}
                    />
                    <span>
                        <b class="pw-cut">{team.name}</b>
                        {#if team.league}<small class="pw-cut">{team.league}</small>{/if}
                    </span>
                    <button
                        onclick={() => favTeams.remove(team.name)}
                        aria-label={t('live.unfollow', { name: team.name })}
                        title={t('live.unfollow', { name: team.name })}
                    >
                        <Icon name="close" class="w-4 h-4" strokeWidth={2} />
                    </button>
                </li>
            {/each}
        </ul>
    {/if}

    {#if stream.error}<p class="pw-error" role="status">{stream.error}</p>{/if}

    {#if loading}
        <EmptyState loading />
    {:else if failed && games.length === 0}
        <EmptyState icon="sport" title={t('live.failed')} body={t('common.try_again')} />
    {:else if tab === 'teams' && favTeams.teams.length === 0}
        <EmptyState icon="star" title={t('live.teams.none')} body={t('live.teams.hint')} />
    {:else if filled.length === 0}
        <EmptyState icon="calendar" title={t(EMPTY[tab][0])} body={t(EMPTY[tab][1])} />
    {/if}

    {#each filled as section (section.title)}
        <section>
            <h2 class="pw-h2">
                {section.title}<span class="pw-count">{section.note ?? section.games.length}</span>
            </h2>
            <div class="games">
                {#each section.games as game (game.id)}
                    <GameCard {game} opening={stream.opening === game.id} onOpen={() => stream.open(game)} />
                {/each}
            </div>
        </section>
    {/each}
</div>

{#if stream.current?.youtube}
    <YoutubeFrame id={stream.current.youtube} title={stream.current.item.label} onBack={stream.close} />
{:else if stream.current}
    {@const source = sourceOf(stream.current.item.source_url)}
    {#await loadPlayer() then { default: Player }}
        <Player
            src={stream.current.url}
            title={stream.current.item.label}
            onBack={stream.close}
            onStreamError={stream.reopen}
            live
            sourceName={source.name}
            sourceMirrors={source.mirrors}
        />
    {/await}
{/if}

<style>
    section {
        margin-bottom: 30px;
    }
    h2 {
        display: flex;
        align-items: baseline;
        gap: 10px;
        margin: 6px 0 12px;
    }
    .games {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(min(100%, 280px), 1fr));
        gap: 10px;
    }
    .teams {
        display: flex;
        flex-wrap: wrap;
        gap: 8px;
        margin: 6px 0 28px;
        padding: 0;
        list-style: none;
    }
    .teams li {
        display: flex;
        align-items: center;
        gap: 10px;
        min-width: 0;
        padding: 7px 6px 7px 9px;
        border-radius: 10px;
        background: var(--pw-up);
        font-size: 14px;
        line-height: 1.3;
    }
    .teams span {
        min-width: 0;
    }
    .teams b {
        font-weight: 600;
    }
    .teams small {
        color: var(--pw-fg-dim);
        font-size: 12px;
    }
    .teams button {
        display: grid;
        width: 30px;
        height: 30px;
        padding: 0;
        place-items: center;
        border: 0;
        border-radius: 7px;
        background: none;
        color: var(--pw-fg-faint);
        cursor: pointer;
    }
    .teams button:hover {
        background: var(--pw-up3);
        color: var(--pw-danger);
    }
    .teams button:focus-visible {
        outline: 2px solid var(--pw-accent);
    }
</style>

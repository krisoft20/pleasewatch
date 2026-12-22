<script lang="ts">
    import type { LiveGame } from '#lib/api.ts';
    import { gameState, gameTeams, gameTime, type GameTeam } from '#lib/games.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { favTeams } from '#lib/live.svelte.ts';
    import Crest from './Crest.svelte';
    import Icon from './Icon.svelte';

    let { game, opening = false, onOpen }: { game: LiveGame; opening?: boolean; onOpen: () => void } = $props();

    const state = $derived(gameState(game));
    const teams = $derived(gameTeams(game));

    function follow({ name, color, logo }: GameTeam) {
        favTeams.toggle({ name, color, logo: logo ?? undefined, league: game.league });
    }
</script>

<article class={state} class:opening style:--a={teams[0].color} style:--b={teams.at(-1)!.color}>
    <button class="open" onclick={onOpen} aria-label={t('live.open', { game: game.label })}></button>
    {#each teams as team (team.name)}
        <div class="team" class:behind={team.behind}>
            <Crest {team} />
            <span class="name">
                <b class="pw-cut">{team.name}</b>
                {#if team.record}<small class="pw-cut">{team.record}</small>{/if}
            </span>
            <button
                class="star"
                aria-pressed={team.mine}
                aria-label={t(team.mine ? 'live.unfollow' : 'live.follow', { name: team.name })}
                title={t(team.mine ? 'live.unfollow' : 'live.follow', { name: team.name })}
                onclick={() => follow(team)}
            >
                <Icon name="star" class="w-[18px] h-[18px]" />
            </button>
            {#if team.score}<span class="score">{team.score}</span>{/if}
        </div>
    {/each}
    <footer>
        <span class="state">{t(`live.status.${state}`)}</span>
        <span class="pw-cut">{[gameTime(game), game.espn?.network].filter(Boolean).join(' · ')}</span>
        <span class="go"><Icon name="play" class="w-3.5 h-3.5" /></span>
    </footer>
</article>

<style>
    article {
        position: relative;
        display: flex;
        flex-direction: column;
        gap: 4px;
        min-width: 0;
        padding: 12px 14px 10px;
        overflow: hidden;
        border-radius: 12px;
        background:
            radial-gradient(120% 90% at 0 0, color-mix(in srgb, var(--a) 26%, transparent), transparent 62%),
            radial-gradient(120% 90% at 0 100%, color-mix(in srgb, var(--b) 22%, transparent), transparent 62%),
            var(--pw-up);
    }
    .over {
        opacity: 0.62;
    }
    .open {
        position: absolute;
        padding: 0;
        border: 0;
        border-radius: inherit;
        background: none;
        cursor: pointer;
        inset: 0;
        transition: background var(--pw-fast);
    }
    .open:hover {
        background: rgb(255 255 255 / 0.045);
    }
    .open:focus-visible,
    .star:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: -2px;
    }
    /* Clicks go through to the button that covers the card */
    .team,
    footer {
        position: relative;
        pointer-events: none;
    }
    .team {
        display: flex;
        align-items: center;
        gap: 11px;
        min-height: 40px;
    }
    .name {
        flex: 1;
        min-width: 0;
        font-size: 14.5px;
        line-height: 1.3;
    }
    .name b {
        font-weight: 600;
    }
    .name small {
        color: var(--pw-fg-dim);
        font-size: 12px;
    }
    .score {
        min-width: 1.4ch;
        font-size: 24px;
        font-weight: 700;
        font-variant-numeric: tabular-nums;
        letter-spacing: -0.03em;
        text-align: right;
    }
    .behind .score,
    .behind .name b {
        color: var(--pw-fg-dim);
    }
    .star {
        display: grid;
        flex: none;
        width: 34px;
        height: 34px;
        padding: 0;
        place-items: center;
        border: 0;
        border-radius: 7px;
        background: none;
        color: var(--pw-fg-faint);
        cursor: pointer;
        opacity: 0;
        pointer-events: auto;
    }
    article:hover .star,
    .star:focus-visible,
    .star[aria-pressed='true'] {
        opacity: 1;
    }
    .star:hover {
        background: rgb(255 255 255 / 0.08);
    }
    .star[aria-pressed='true'] {
        color: var(--pw-star);
    }
    footer {
        display: flex;
        align-items: center;
        gap: 8px;
        margin-top: 4px;
        color: var(--pw-fg-dim);
        font-size: 13px;
        font-variant-numeric: tabular-nums;
    }
    .live .state {
        display: inline-flex;
        align-items: center;
        gap: 7px;
        color: var(--pw-live);
        font-weight: 600;
    }
    .live .state::before {
        width: 7px;
        height: 7px;
        border-radius: 50%;
        background: currentColor;
        animation: beat 1.8s ease-in-out infinite;
        content: '';
    }
    .soon .state {
        display: none;
    }
    .go {
        display: grid;
        width: 28px;
        height: 28px;
        margin-left: auto;
        place-items: center;
        border-radius: 50%;
        background: rgb(255 255 255 / 0.09);
        color: var(--pw-fg);
    }
    article:hover .go {
        background: var(--pw-accent);
        color: var(--pw-on-accent);
    }
    .opening .go {
        animation: beat 0.9s ease-in-out infinite;
        background: var(--pw-accent);
        color: var(--pw-on-accent);
    }
    @keyframes beat {
        50% {
            opacity: 0.35;
        }
    }
    @media (hover: none) {
        .star {
            opacity: 1;
        }
    }
</style>

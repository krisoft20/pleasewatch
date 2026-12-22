import type { LiveGame } from '#lib/api.ts';
import { fmtDuration } from '#lib/duration.ts';
import { locale } from '#lib/format.ts';
import { t } from '#lib/i18n.svelte.ts';
import { abbrOf, favTeams, pairColors } from '#lib/live.svelte.ts';

export type GameState = 'live' | 'soon' | 'over';

export type GameTeam = {
    name: string;
    abbr: string;
    logo: string | null;
    color: string;
    record: string;
    score: string;
    /** Set when the other team has more points. */
    behind: boolean;
    mine: boolean;
};

const DAY_MIN = 24 * 60;
const DAY_MS = DAY_MIN * 60_000;
const STATES: Record<string, GameState> = { pre: 'soon', in: 'live', post: 'over' };
const ORDER: GameState[] = ['live', 'soon', 'over'];

export function gameState(game: LiveGame): GameState {
    return STATES[game.espn?.state ?? ''] ?? (game.status === 'live' ? 'live' : 'soon');
}

export function leagueOf(game: LiveGame): string {
    return game.league || game.sport.toUpperCase();
}

/** Games on now first, then by the time left to the start. */
export function byStart(a: LiveGame, b: LiveGame): number {
    return (
        ORDER.indexOf(gameState(a)) - ORDER.indexOf(gameState(b)) ||
        (a.starts_in ?? Infinity) - (b.starts_in ?? Infinity) ||
        0
    );
}

export function startOf(game: LiveGame): Date | null {
    return game.starts_in === null ? null : new Date(Date.now() + game.starts_in * 60_000);
}

/** 0 is today, 1 is tomorrow. */
export function daysFromToday(date: Date): number {
    return Math.floor((date.getTime() - new Date().setHours(0, 0, 0, 0)) / DAY_MS);
}

/** "in 1h 20m", from a day on "tomorrow" or "in 3 days". */
export function countdown(minutes: number | null | undefined): string {
    if (minutes == null || minutes < 0) return '';
    if (minutes < DAY_MIN) return t('live.in', { t: fmtDuration(minutes * 60) || t('time.m', { n: 1 }) });
    return new Intl.RelativeTimeFormat(locale(), { numeric: 'auto' }).format(Math.round(minutes / DAY_MIN), 'day');
}

/** An event with a single name, such as a race, has one team without a score. */
export function gameTeams(game: LiveGame): GameTeam[] {
    const [away, home] = [game.away || game.label, game.home];
    const colors = pairColors(away, home || game.label);
    const scored = gameState(game) !== 'soon';
    const teams = [
        { name: away, espn: game.espn?.away, color: colors[0] },
        ...(game.away ? [{ name: home, espn: game.espn?.home, color: colors[1] }] : [])
    ].map(({ name, espn, color }) => ({
        name: espn?.name || name,
        abbr: espn?.abbr || abbrOf(name),
        logo: espn?.logo ?? null,
        color: espn?.color || color,
        record: espn?.record ?? '',
        score: scored ? (espn?.score ?? '') : '',
        mine: favTeams.has(name)
    }));
    const best = Math.max(...teams.map((team) => Number(team.score) || 0));
    return teams.map((team) => ({ ...team, behind: team.score !== '' && Number(team.score) < best }));
}

export function isMine(game: LiveGame): boolean {
    return [game.away, game.home, game.label].some((name) => favTeams.has(name));
}

/** Match clock while the game is on, time to the start before it. */
export function gameTime(game: LiveGame): string {
    const known = game.espn?.detail || '';
    return gameState(game) === 'soon' ? countdown(game.starts_in) || known || (game.start_hint ?? '') : known;
}

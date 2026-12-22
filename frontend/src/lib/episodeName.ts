import { t } from '#lib/i18n.svelte.ts';

/** The first known title, else "Episode 7". Files on disk have a number only, so titles come from TMDB. */
export function episodeName(number: number, ...titles: (string | null | undefined)[]): string {
    return titles.find(Boolean) || t('player.episode_n', { n: number });
}

import type { ContinueItem } from '#lib/api.ts';
import { fmtDuration } from '#lib/duration.ts';
import { episodeCode } from '#lib/episodeCode.ts';
import { t } from '#lib/i18n.svelte.ts';

function timeLeft(item: ContinueItem): string {
    if (item.position === 0) return t('cw.next_up');
    const left = fmtDuration(item.duration - item.position);
    return left && t('cw.left', { t: left });
}

/** Title of the episode, then its code and the time left. Season and number stand in for an unknown title. */
export function continueLines(item: ContinueItem): string[] {
    const { episode_season: s, episode_number: e, episode_title: title } = item;
    const lines =
        s == null || e == null
            ? [[timeLeft(item)]]
            : title
              ? [[title], [episodeCode(s, e), timeLeft(item)]]
              : [[t('cw.season_ep', { s, e })], [timeLeft(item)]];
    return lines.map((parts) => parts.filter(Boolean).join(' · ')).filter(Boolean);
}

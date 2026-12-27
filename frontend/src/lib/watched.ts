import { api, type WatchProgress } from '#lib/api.ts';
import { t } from '#lib/i18n.svelte.ts';
import { tellError } from '#lib/notices.svelte.ts';

export type ProgressByEpisode = Map<string, WatchProgress>;

/** Positions outside these limits count as not started or nearly finished. */
const STARTED_AFTER_S = 5;
const NEARLY_DONE = 0.95;

export function byEpisode(list: WatchProgress[]): ProgressByEpisode {
    return new Map(list.flatMap((p) => (p.episode_id ? [[p.episode_id, p] as const] : [])));
}

export function hasStarted(progress: WatchProgress | null | undefined): boolean {
    return !!progress && (progress.completed || progress.position > STARTED_AFTER_S);
}

/** Seconds left in an episode stopped in the middle, else 0. */
export function secondsLeft(progress: WatchProgress | null | undefined): number {
    if (!progress || progress.completed || !hasStarted(progress)) return 0;
    if (progress.position >= progress.duration * NEARLY_DONE) return 0;
    return progress.duration - progress.position;
}

/**
 * Marks an episode as watched, or takes the mark off. `show` gets the changed list at once,
 * and the old one again when saving fails. Returns whether the change was saved.
 */
export async function toggleWatched(
    mediaId: string,
    episode: { id: string; duration: number | null },
    progress: ProgressByEpisode,
    show: (progress: ProgressByEpisode) => void
): Promise<boolean> {
    const old = progress.get(episode.id);
    const watched = !old?.completed;
    const changed = new Map(progress);
    if (watched) {
        const duration = episode.duration ?? old?.duration ?? 1;
        changed.set(episode.id, {
            id: old?.id ?? '',
            user_id: '',
            media_id: mediaId,
            episode_id: episode.id,
            position: duration,
            duration,
            completed: true,
            dismissed: false,
            updated_at: new Date().toISOString()
        });
    } else {
        changed.delete(episode.id);
    }
    show(changed);
    try {
        await api.markWatched(mediaId, watched, episode.id, episode.duration ?? undefined);
        return true;
    } catch (e) {
        show(progress);
        tellError(e, t('media.error.watched'));
        return false;
    }
}

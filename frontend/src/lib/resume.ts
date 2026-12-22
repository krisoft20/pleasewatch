import type { Episode, WatchProgress } from '#lib/api.ts';

export type Resume = { episode: Episode; started: boolean };

/**
 * Episode to play next: the unfinished one watched last, else the one after the last finished,
 * else the first one on disk.
 */
export function resumeEpisode(episodes: Episode[], progress: WatchProgress[]): Resume | null {
    const ready = episodes.filter((ep) => ep.file_path).sort((a, b) => a.season - b.season || a.episode - b.episode);
    if (ready.length === 0) return null;

    const indexOf = new Map(ready.map((ep, i) => [ep.id, i]));
    const last = progress
        .filter((p) => p.episode_id && indexOf.has(p.episode_id))
        .sort((a, b) => b.updated_at.localeCompare(a.updated_at))[0];
    if (!last) return { episode: ready[0], started: false };

    const at = indexOf.get(last.episode_id!)!;
    if (!last.completed) return { episode: ready[at], started: true };
    return { episode: ready[at + 1] ?? ready[0], started: false };
}

export function watchHref(mediaId: string, episodeId?: string | null): string {
    return episodeId ? `/watch/${mediaId}?ep=${episodeId}` : `/watch/${mediaId}`;
}

export function percent(position: number, duration: number): number {
    return duration > 0 ? Math.min(100, Math.round((position / duration) * 100)) : 0;
}

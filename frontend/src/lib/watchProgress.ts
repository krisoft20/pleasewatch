import { api } from '#lib/api.ts';

/** Progress is saved after a jump of this many seconds, or once per period. */
const JUMP_S = 5;
const EVERY_MS = 10_000;

type Watched = { media_id: string; episode_id: string | null };

/** Handler for the player. The title is read at each save, since the episode can change. */
export function progressSaver(watched: () => Watched | null) {
    let position = 0;
    let at = 0;
    return (next: number, duration: number) => {
        const title = watched();
        if (!title || duration <= 0) return;
        if (Math.abs(next - position) <= JUMP_S && Date.now() - at <= EVERY_MS) return;
        position = next;
        at = Date.now();
        api.saveProgress({ ...title, position: Math.floor(next), duration: Math.floor(duration) }).catch(() => {});
    };
}

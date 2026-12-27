import type { ContinueItem, WatchProgress } from '#lib/api.ts';
import { hasStarted } from '#lib/watched.ts';

const LS_KEY = 'pw-no-spoilers';

/** Pictures and descriptions of episodes nobody started, hidden on request. */
class Spoilers {
    hidden = $state(false);

    constructor() {
        if (typeof localStorage !== 'undefined') this.hidden = localStorage.getItem(LS_KEY) === 'true';
    }

    toggle() {
        this.hidden = !this.hidden;
        try {
            localStorage.setItem(LS_KEY, String(this.hidden));
        } catch {}
    }

    covers(progress: WatchProgress | null | undefined): boolean {
        return this.hidden && !hasStarted(progress);
    }

    /** Picture of the episode to continue, null when it would give something away. */
    still(item: ContinueItem | undefined): string | null {
        if (!item || (this.hidden && item.position === 0)) return null;
        return item.episode_still_url ?? null;
    }
}

export const spoilers = new Spoilers();

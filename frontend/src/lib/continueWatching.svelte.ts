import { api, type ContinueItem } from '#lib/api.ts';
import { SharedList } from '#lib/sharedList.svelte.ts';

/** Age at which the list is loaded again when the window gets focus. */
export const CONTINUE_MAX_AGE_MS = 15_000;

/** Started titles of the signed-in user, last watched first. */
class ContinueWatching extends SharedList<ContinueItem> {
    constructor() {
        super('continue', () => api.continueWatching());
    }

    async dismiss(mediaId: string) {
        const before = this.items;
        this.items = before.filter((item) => item.media_id !== mediaId);
        try {
            await api.dismissContinue(mediaId);
        } catch {
            this.items = before;
        }
    }
}

export const continueWatching = new ContinueWatching();

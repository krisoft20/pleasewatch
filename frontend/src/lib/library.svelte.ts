import { api, type Media } from '#lib/api.ts';
import { countKinds, kindOf } from '#lib/mediaKind.ts';
import { SharedList } from '#lib/sharedList.svelte.ts';

/** Age at which pages load the list again when they open. */
export const LIBRARY_MAX_AGE_MS = 30_000;

/** Movies and shows on the server, shared by the home page, the side menu and search. */
class Library extends SharedList<Media> {
    counts = $derived(countKinds(this.items.map(kindOf)));

    constructor() {
        super('lib', () => api.listMedia());
    }

    async remove(id: string) {
        await api.deleteMedia(id);
        this.items = this.items.filter((item) => item.id !== id);
    }

    has(mediaType: string, tmdbId: number): boolean {
        return this.items.some((item) => item.media_type === mediaType && item.tmdb_id === tmdbId);
    }
}

export const library = new Library();

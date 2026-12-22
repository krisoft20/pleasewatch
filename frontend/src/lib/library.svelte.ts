import { api, type Media } from '#lib/api.ts';
import { countKinds, kindOf } from '#lib/mediaKind.ts';

/** Age at which pages load the list again when they open. */
export const LIBRARY_MAX_AGE_MS = 30_000;

/** Movies and shows on the server, shared by the home page, the side menu and search. */
class Library {
    items = $state.raw<Media[]>([]);
    loaded = $state(false);
    counts = $derived(countKinds(this.items.map(kindOf)));
    #syncedAt = 0;
    #pending: Promise<void> | null = null;

    /** Reloads the list unless the last load is younger than `maxAgeMs`. */
    refresh(maxAgeMs = 0): Promise<void> {
        if (this.#pending) return this.#pending;
        if (this.loaded && Date.now() - this.#syncedAt < maxAgeMs) return Promise.resolve();
        this.#pending = api
            .listMedia()
            .then((items) => {
                this.items = items;
                this.#syncedAt = Date.now();
            })
            .catch((e) => console.error('[lib] failed to load media', e))
            .finally(() => {
                this.loaded = true;
                this.#pending = null;
            });
        return this.#pending;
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

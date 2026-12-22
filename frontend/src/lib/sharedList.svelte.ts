/** A list from the server, kept between pages, so a page opens with the last known state. */
export class SharedList<T> {
    items = $state.raw<T[]>([]);
    /** True after the first answer, also after an error. */
    loaded = $state(false);
    #load: () => Promise<T[]>;
    #name: string;
    #syncedAt = 0;
    #pending: Promise<void> | null = null;

    constructor(name: string, load: () => Promise<T[]>) {
        this.#name = name;
        this.#load = load;
    }

    /** Reloads the list unless the last load is younger than `maxAgeMs`. */
    refresh(maxAgeMs = 0): Promise<void> {
        if (this.#pending) return this.#pending;
        if (this.loaded && Date.now() - this.#syncedAt < maxAgeMs) return Promise.resolve();
        this.#pending = this.#load()
            .then((items) => {
                this.items = items;
                this.#syncedAt = Date.now();
            })
            .catch((e) => console.error(`[${this.#name}] failed to load`, e))
            .finally(() => {
                this.loaded = true;
                this.#pending = null;
            });
        return this.#pending;
    }
}

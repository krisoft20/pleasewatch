import { library } from '#lib/library.svelte.ts';

type Reload = () => unknown;

/** Reloads the data of the open page without reloading the page itself. */
class Refresher {
    busy = $state(false);
    /** Part of a {#key} around components that load their own data. */
    count = $state(0);
    #page: Reload | null = null;

    /** Called by a page with the function that loads its data. Returns the clean-up. */
    onRefresh(reload: Reload): () => void {
        this.#page = reload;
        return () => {
            if (this.#page === reload) this.#page = null;
        };
    }

    async run() {
        if (this.busy) return;
        if (!this.#page) {
            location.reload();
            return;
        }
        this.busy = true;
        try {
            await Promise.allSettled([library.refresh(), this.#page()]);
            this.count++;
        } finally {
            this.busy = false;
        }
    }
}

export const refresher = new Refresher();

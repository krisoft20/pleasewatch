type Source = { url: string; youtube?: string };

type Options<T> = {
    open: (item: T) => Promise<Source>;
    /** Text shown when the stream cannot be opened, or drops for good (no error given). */
    explain: (item: T, error?: unknown) => string;
    retries: number;
    /** Shortest time between two attempts. */
    gapMs: number;
};

/** One live stream that is opened again when it drops. */
export class StreamSession<T extends { id: string }> {
    current = $state.raw<(Source & { item: T }) | null>(null);
    /** Id of the item that is being opened. */
    opening = $state<string | null>(null);
    error = $state('');
    #options: Options<T>;
    #tries = 0;
    #lastTry = 0;
    #busy = false;

    constructor(options: Options<T>) {
        this.#options = options;
    }

    open = async (item: T) => {
        if (this.opening) return;
        this.opening = item.id;
        this.error = '';
        this.#tries = this.#lastTry = 0;
        try {
            this.current = { ...(await this.#options.open(item)), item };
        } catch (e) {
            console.error('[stream] open failed', e);
            this.error = this.#options.explain(item, e);
        } finally {
            this.opening = null;
        }
    };

    close = () => {
        this.current = null;
    };

    reopen = async () => {
        const dropped = this.current;
        if (!dropped || this.#busy) return;
        this.#busy = true;
        try {
            if (this.#tries >= this.#options.retries) {
                this.#fail(dropped.item);
                return;
            }
            const wait = this.#lastTry + this.#options.gapMs - Date.now();
            if (wait > 0) await new Promise((resolve) => setTimeout(resolve, wait));
            if (this.current !== dropped) return;
            this.#tries++;
            this.#lastTry = Date.now();
            const { url } = await this.#options.open(dropped.item);
            // The address can be the same, and the player only reloads for a new one.
            if (this.current === dropped) this.current = { url: `${url}?r=${this.#lastTry}`, item: dropped.item };
        } catch (e) {
            this.#fail(dropped.item, e);
        } finally {
            this.#busy = false;
        }
    };

    #fail(item: T, error?: unknown) {
        this.current = null;
        this.error = this.#options.explain(item, error);
    }
}

import { untrack } from 'svelte';
import { api } from '#lib/api.ts';

export type DownloadEpisode = {
    season: number;
    episode: number;
    progress: number;
    /** Share of the work on the file done, 0 to 1. Missing until it starts. */
    processed?: number;
    wanted: boolean;
    name: string;
};

export type DownloadUpdate = {
    download_id: string;
    media_id: string;
    status: string;
    /** 0 to 1. */
    progress: number;
    /** Share of the work on the downloaded files done, 0 to 1. Missing until it starts. */
    processed?: number;
    /** State name from qBittorrent. */
    state: string | null;
    title: string | null;
    episodes: DownloadEpisode[];
    seeds?: number;
    peers?: number;
    dlspeed?: number;
    /** Place in the shared order, counted from 1. Missing until the server has sent it. */
    queue?: number;
};

export type DownloadPhase = 'queued' | 'searching' | 'downloading' | 'waiting' | 'processing';

/** All running downloads of one title. */
export type TitleDownload = {
    mediaId: string;
    parts: DownloadUpdate[];
    percent: number;
    speed: number;
    phase: DownloadPhase;
};

type Listener = (updates: DownloadUpdate[]) => void;

const FEED_PATH = '/ws/downloads';
const RECONNECT_MS = 2000;
const RUNNING = new Set(['queued', 'downloading', 'processing']);
/** qBittorrent states of a torrent with nobody to download from. */
const NO_SOURCE = new Set(['stalledDL', 'metaDL', 'forcedMetaDL']);
/** qBittorrent state of a torrent that waits for its turn. */
const WAITING = 'queuedDL';
/** Time after a reorder in which older positions from the server are ignored. */
const ORDER_HOLD_MS = 4000;
/** Longest wait for the first message. Without any downloads the server sends none. */
const SETTLE_MS = 900;
/** After a longer break the last known list is too old to show. */
const KEEP_MS = 5 * 60_000;

export function isRunning(status: string): boolean {
    return RUNNING.has(status);
}

export function phaseOf(parts: DownloadUpdate[]): DownloadPhase {
    if (parts.every((part) => part.progress >= 1)) {
        return parts.some((part) => part.processed !== undefined) ? 'processing' : 'waiting';
    }
    if (parts.some((part) => (part.dlspeed ?? 0) > 0)) return 'downloading';
    if (parts.some((part) => part.state && NO_SOURCE.has(part.state))) return 'searching';
    return parts.every((part) => part.status === 'queued' || part.state === WAITING) ? 'queued' : 'downloading';
}

/** Percent of the current phase: the transfer first, then the work on the files from 0 again. */
export function percentOf(parts: DownloadUpdate[]): number {
    const landed = parts.every((part) => part.progress >= 1);
    const done = parts.reduce((sum, part) => sum + (landed ? (part.processed ?? 0) : part.progress), 0);
    return Math.round((done / parts.length) * 100);
}

const placeOf = (part: DownloadUpdate) => part.queue ?? Number.MAX_SAFE_INTEGER;

/** Titles in the order they are downloaded. `wanted` lists the ids of titles moved a moment ago. */
function inOrder(titles: Map<string, TitleDownload>, wanted: string[] | null): Map<string, TitleDownload> {
    const place = (title: TitleDownload) => {
        const at = wanted?.indexOf(title.mediaId) ?? -1;
        return at >= 0 ? at : (wanted?.length ?? 0) + Math.min(...title.parts.map(placeOf));
    };
    const keyed = [...titles].map(([id, title]) => ({ id, title, at: place(title) }));
    keyed.sort((a, b) => a.at - b.at);
    return new Map(keyed.map(({ id, title }) => [id, title]));
}

function group(updates: Iterable<DownloadUpdate>): Map<string, TitleDownload> {
    const parts = new Map<string, DownloadUpdate[]>();
    for (const update of updates) parts.set(update.media_id, [...(parts.get(update.media_id) ?? []), update]);
    return new Map(
        [...parts].map(([mediaId, list]) => [
            mediaId,
            {
                mediaId,
                parts: list,
                percent: percentOf(list),
                speed: list.reduce((sum, part) => sum + (part.dlspeed ?? 0), 0),
                phase: phaseOf(list)
            }
        ])
    );
}

/** Running downloads. One connection to the server is shared by every page that shows them. */
class Downloads {
    #running = $state.raw<Map<string, DownloadUpdate>>(new Map());
    #wanted = $state.raw<string[] | null>(null);
    byTitle = $derived(inOrder(group(this.#running.values()), this.#wanted));
    /** Grows by one each time a download ends, so lists know when to load again. */
    ended = $state(0);
    /** False while the first message is on its way, so a page can wait and draw everything at once. */
    loaded = $state(false);

    #listeners = new Set<Listener>();
    #socket: WebSocket | null = null;
    #retry: ReturnType<typeof setTimeout> | undefined;
    #hold: ReturnType<typeof setTimeout> | undefined;
    #settle: ReturnType<typeof setTimeout> | undefined;
    #closedAt = 0;

    get list(): DownloadUpdate[] {
        return [...this.#running.values()];
    }

    /** Opens the connection and returns a function that ends this use of it. */
    listen(listener: Listener = () => {}): () => void {
        this.#listeners.add(listener);
        untrack(() => {
            if (!this.#socket && this.#closedAt && Date.now() - this.#closedAt > KEEP_MS) this.#forgetAll();
            this.#connect();
        });
        return () => {
            this.#listeners.delete(listener);
            if (this.#listeners.size === 0) this.#close();
        };
    }

    #forgetAll() {
        this.#running = new Map();
        this.loaded = false;
    }

    forget(downloadId: string) {
        const next = new Map(this.#running);
        if (next.delete(downloadId)) this.#running = next;
    }

    /** Changes the order for everyone. The new order is shown at once and taken back after an error. */
    async reorder(mediaIds: string[]) {
        clearTimeout(this.#hold);
        this.#wanted = mediaIds;
        const byPlace = (a: DownloadUpdate, b: DownloadUpdate) => placeOf(a) - placeOf(b);
        const parts = mediaIds.flatMap((id) => [...(this.byTitle.get(id)?.parts ?? [])].sort(byPlace));
        try {
            await api.orderDownloads(parts.map((part) => part.download_id));
        } catch (e) {
            if (this.#wanted === mediaIds) this.#wanted = null;
            throw e;
        }
        if (this.#wanted !== mediaIds) return;
        this.#hold = setTimeout(() => (this.#wanted = null), ORDER_HOLD_MS);
    }

    #connect() {
        if (this.#socket) return;
        clearTimeout(this.#retry);
        this.#settle ??= setTimeout(() => (this.loaded = true), SETTLE_MS);
        const scheme = location.protocol === 'https:' ? 'wss:' : 'ws:';
        const socket = new WebSocket(`${scheme}//${location.host}${FEED_PATH}`);
        this.#socket = socket;
        let first = true;
        socket.onmessage = (event) => {
            try {
                const updates: DownloadUpdate[] = JSON.parse(event.data);
                this.#apply(first ? this.#withGone(updates) : updates);
                first = false;
            } catch (e) {
                console.error('[downloads] bad message', e);
            }
        };
        socket.onclose = () => {
            if (this.#socket !== socket) return;
            this.#socket = null;
            this.#retry = setTimeout(() => this.#connect(), RECONNECT_MS);
        };
    }

    #close() {
        clearTimeout(this.#retry);
        clearTimeout(this.#settle);
        this.#settle = undefined;
        this.#closedAt = Date.now();
        const socket = this.#socket;
        this.#socket = null;
        socket?.close();
    }

    /** The first message lists everything, so entries missing from it ended during the break. */
    #withGone(updates: DownloadUpdate[]): DownloadUpdate[] {
        const listed = new Set(updates.map((update) => update.download_id));
        const gone = this.list.filter((update) => !listed.has(update.download_id));
        return [...updates, ...gone.map((update) => ({ ...update, status: 'gone' }))];
    }

    #apply(updates: DownloadUpdate[]) {
        const next = new Map(this.#running);
        let ended = 0;
        for (const update of updates) {
            if (isRunning(update.status)) next.set(update.download_id, update);
            else if (next.delete(update.download_id)) ended++;
        }
        this.#running = next;
        this.loaded = true;
        this.ended += ended;
        for (const listener of this.#listeners) listener(updates);
    }
}

export const downloads = new Downloads();

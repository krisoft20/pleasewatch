import { untrack } from 'svelte';

export type DownloadEpisode = { season: number; episode: number; progress: number; wanted: boolean; name: string };

export type DownloadUpdate = {
    download_id: string;
    media_id: string;
    status: string;
    /** 0 to 1. */
    progress: number;
    /** State name from qBittorrent. */
    state: string | null;
    title: string | null;
    episodes: DownloadEpisode[];
    seeds?: number;
    peers?: number;
    dlspeed?: number;
};

export type DownloadPhase = 'queued' | 'searching' | 'downloading' | 'processing';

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

export function isRunning(status: string): boolean {
    return RUNNING.has(status);
}

export function phaseOf(parts: DownloadUpdate[]): DownloadPhase {
    if (parts.every((part) => part.progress >= 1 || part.status === 'processing')) return 'processing';
    if (parts.some((part) => (part.dlspeed ?? 0) > 0)) return 'downloading';
    if (parts.some((part) => part.state && NO_SOURCE.has(part.state))) return 'searching';
    return parts.every((part) => part.status === 'queued') ? 'queued' : 'downloading';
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
                percent: Math.round((list.reduce((sum, part) => sum + part.progress, 0) / list.length) * 100),
                speed: list.reduce((sum, part) => sum + (part.dlspeed ?? 0), 0),
                phase: phaseOf(list)
            }
        ])
    );
}

/** Running downloads. One connection to the server is shared by every page that shows them. */
class Downloads {
    #running = $state.raw<Map<string, DownloadUpdate>>(new Map());
    byTitle = $derived(group(this.#running.values()));
    /** Grows by one each time a download ends, so lists know when to load again. */
    ended = $state(0);

    #listeners = new Set<Listener>();
    #socket: WebSocket | null = null;
    #retry: ReturnType<typeof setTimeout> | undefined;

    get list(): DownloadUpdate[] {
        return [...this.#running.values()];
    }

    /** Opens the connection and returns a function that ends this use of it. */
    listen(listener: Listener = () => {}): () => void {
        this.#listeners.add(listener);
        untrack(() => this.#connect());
        return () => {
            this.#listeners.delete(listener);
            if (this.#listeners.size === 0) this.#close();
        };
    }

    forget(downloadId: string) {
        const next = new Map(this.#running);
        if (next.delete(downloadId)) this.#running = next;
    }

    #connect() {
        if (this.#socket) return;
        clearTimeout(this.#retry);
        const scheme = location.protocol === 'https:' ? 'wss:' : 'ws:';
        const socket = new WebSocket(`${scheme}//${location.host}${FEED_PATH}`);
        this.#socket = socket;
        /** The first message lists everything, so older entries are dropped. */
        socket.onopen = () => (this.#running = new Map());
        socket.onmessage = (event) => {
            try {
                this.#apply(JSON.parse(event.data));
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
        const socket = this.#socket;
        this.#socket = null;
        socket?.close();
        this.#running = new Map();
    }

    #apply(updates: DownloadUpdate[]) {
        const next = new Map(this.#running);
        let ended = 0;
        for (const update of updates) {
            if (isRunning(update.status)) next.set(update.download_id, update);
            else if (next.delete(update.download_id)) ended++;
        }
        this.#running = next;
        this.ended += ended;
        for (const listener of this.#listeners) listener(updates);
    }
}

export const downloads = new Downloads();

export type LogEntry = { seq: number; ts: string; level: string; tag: string; msg: string };

const FEED_PATH = '/ws/admin/logs';
const RECONNECT_MS = 2000;
const KEEP = 4000;

/** Server log over a socket. Entries that arrive during a pause are dropped. */
export class LogFeed {
    entries = $state.raw<LogEntry[]>([]);
    paused = $state(false);
    connected = $state(false);
    #socket: WebSocket | null = null;
    #retry: ReturnType<typeof setTimeout> | undefined;
    #open = false;

    start(): () => void {
        this.#open = true;
        this.#connect();
        return () => {
            this.#open = false;
            clearTimeout(this.#retry);
            this.#socket?.close();
            this.#socket = null;
        };
    }

    clear() {
        this.entries = [];
    }

    #connect() {
        const scheme = location.protocol === 'https:' ? 'wss:' : 'ws:';
        const socket = new WebSocket(`${scheme}//${location.host}${FEED_PATH}`);
        this.#socket = socket;
        socket.onopen = () => (this.connected = true);
        socket.onmessage = (event) => {
            if (this.paused) return;
            try {
                this.#add(JSON.parse(event.data));
            } catch (e) {
                console.error('[logs] bad message', e);
            }
        };
        socket.onclose = () => {
            if (this.#socket !== socket) return;
            this.connected = false;
            if (this.#open) this.#retry = setTimeout(() => this.#connect(), RECONNECT_MS);
        };
    }

    /** The server repeats recent entries after each connection. */
    #add(batch: LogEntry[]) {
        const known = new Set(this.entries.map((entry) => entry.seq));
        const fresh = batch.filter((entry) => !known.has(entry.seq));
        if (fresh.length > 0) this.entries = [...this.entries, ...fresh].slice(-KEEP);
    }
}

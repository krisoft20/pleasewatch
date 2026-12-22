import { tick } from 'svelte';
import { MOTION } from '#lib/motion.ts';

type Point = { x: number; y: number };
type Options = {
    /** Keys of the list in their present order. */
    keys: () => string[];
    /** Called with the new order after a drop or an arrow key. */
    onSort: (keys: string[]) => void;
};

/** Distance from the top or bottom of the window at which the page scrolls during a drag. */
const EDGE = 90;
const SCROLL_STEP = 10;
const ARROWS: Record<string, number> = { ArrowUp: -1, ArrowLeft: -1, ArrowDown: 1, ArrowRight: 1 };

export function moved<T>(list: T[], from: number, to: number): T[] {
    const next = [...list];
    next.splice(to, 0, ...next.splice(from, 1));
    return next;
}

/**
 * Drag to reorder for a list or a grid, with mouse, touch and arrow keys.
 *
 * Elements stay in place in the document until the drop and are only shifted with `translate`,
 * because an element moved in the document during a touch gesture ends that gesture.
 */
export class Sorter {
    /** Key of the element being dragged. */
    active = $state<string | null>(null);
    /** The element slides into its place after the drop. */
    landing = $state(false);
    #keys = $state.raw<string[]>([]);
    #to = $state(0);
    #shift = $state.raw<Point>({ x: 0, y: 0 });

    #options: Options;
    #list: HTMLElement | null = null;
    /** Corners of the places in the list, relative to the list. */
    #places: DOMRect[] = [];
    #start: Point = { x: 0, y: 0 };
    #pointer: Point = { x: 0, y: 0 };
    #stop: AbortController | null = null;

    constructor(options: Options) {
        this.#options = options;
    }

    /** Starts a drag. `event` comes from the handle, `list` is the parent of the elements. */
    start(event: PointerEvent, key: string, list: HTMLElement) {
        if (event.button !== 0 || this.active) return;
        event.preventDefault();
        (event.currentTarget as HTMLElement).focus({ preventScroll: true });
        this.#list = list;
        this.#keys = this.#options.keys();
        this.#to = this.#keys.indexOf(key);
        const origin = list.getBoundingClientRect();
        this.#places = [...list.children].map((child) => {
            const box = child.getBoundingClientRect();
            return new DOMRect(box.x - origin.x, box.y - origin.y, box.width, box.height);
        });
        this.#pointer = { x: event.clientX, y: event.clientY };
        this.#start = this.#inList();
        this.#shift = { x: 0, y: 0 };
        this.active = key;

        this.#stop = new AbortController();
        const { signal } = this.#stop;
        window.addEventListener(
            'pointermove',
            (move) => {
                if (move.pointerId !== event.pointerId) return;
                this.#pointer = { x: move.clientX, y: move.clientY };
                this.#follow();
            },
            { signal }
        );
        window.addEventListener('scroll', () => this.#follow(), { signal, passive: true });
        window.addEventListener('pointerup', () => this.#drop(), { signal });
        window.addEventListener('pointercancel', () => this.cancel(), { signal });
        window.addEventListener('keydown', (e) => e.key === 'Escape' && this.cancel(), { signal });
        this.#scrollAtEdges(signal);
    }

    /** Moves an element with the arrow keys. */
    key(event: KeyboardEvent, key: string) {
        const step = ARROWS[event.key];
        if (!step || this.active) return;
        event.preventDefault();
        const keys = this.#options.keys();
        const from = keys.indexOf(key);
        const to = from + step;
        if (to < 0 || to >= keys.length) return;
        const handle = event.currentTarget as HTMLElement;
        this.#options.onSort(moved(keys, from, to));
        // An element that moves in the document loses focus.
        void tick().then(() => handle.focus());
    }

    /** Ends the drag and leaves the order as it was. */
    cancel() {
        this.#stop?.abort();
        this.active = null;
        this.landing = false;
    }

    /** Position the element has now, counted from 1. */
    place(key: string, index: number): number {
        if (!this.active) return index + 1;
        return moved(this.#keys, this.#keys.indexOf(this.active), this.#to).indexOf(key) + 1;
    }

    /** Value of the CSS `translate` property for an element. */
    translate(key: string): string | undefined {
        if (!this.active) return undefined;
        if (key === this.active && !this.landing) return `${this.#shift.x}px ${this.#shift.y}px`;
        const from = this.#keys.indexOf(key);
        const [a, b] = [this.#places[from], this.#places[this.place(key, from) - 1]];
        return a && b ? `${b.x - a.x}px ${b.y - a.y}px` : undefined;
    }

    #inList(): Point {
        const origin = this.#list!.getBoundingClientRect();
        return { x: this.#pointer.x - origin.x, y: this.#pointer.y - origin.y };
    }

    #follow() {
        if (this.landing) return;
        const at = this.#inList();
        this.#shift = { x: at.x - this.#start.x, y: at.y - this.#start.y };
        const over = this.#places.findIndex(
            (box) => at.x >= box.left && at.x <= box.right && at.y >= box.top && at.y <= box.bottom
        );
        if (over >= 0) this.#to = over;
    }

    #scrollAtEdges(signal: AbortSignal) {
        const tick = () => {
            if (signal.aborted) return;
            const { y } = this.#pointer;
            if (y < EDGE) window.scrollBy(0, -SCROLL_STEP);
            else if (y > window.innerHeight - EDGE) window.scrollBy(0, SCROLL_STEP);
            requestAnimationFrame(tick);
        };
        requestAnimationFrame(tick);
    }

    #drop() {
        this.#stop?.abort();
        this.landing = true;
        setTimeout(() => {
            if (!this.active) return;
            const from = this.#keys.indexOf(this.active);
            const next = moved(this.#keys, from, this.#to);
            this.cancel();
            if (from !== this.#to) this.#options.onSort(next);
        }, MOTION.medium);
    }
}

export const SORTS = ['recent', 'name', 'year'] as const;
export type Sort = (typeof SORTS)[number];

/** Cover width in pixels, set with the slider. */
export const COVER = { min: 96, max: 220, step: 4, start: 124 };

const LS_KEY = 'pw-library-view';

type Saved = { cover: number; list: boolean; sort: Sort; panel: boolean };

const DEFAULTS: Saved = { cover: COVER.start, list: false, sort: 'recent', panel: true };

function load(): Saved {
    try {
        const raw = JSON.parse(localStorage.getItem(LS_KEY) ?? '{}');
        const cover = Number(raw.cover) || DEFAULTS.cover;
        return {
            cover: Math.min(COVER.max, Math.max(COVER.min, cover)),
            list: raw.list === true,
            sort: SORTS.find((sort) => sort === raw.sort) ?? DEFAULTS.sort,
            panel: raw.panel !== false
        };
    } catch {
        return { ...DEFAULTS };
    }
}

/** Layout of the library page, remembered in this browser. */
class LibraryView {
    #saved = $state(load());

    get cover() {
        return this.#saved.cover;
    }
    set cover(value: number) {
        this.#set({ cover: value });
    }
    get list() {
        return this.#saved.list;
    }
    set list(value: boolean) {
        this.#set({ list: value });
    }
    get sort() {
        return this.#saved.sort;
    }
    set sort(value: Sort) {
        this.#set({ sort: value });
    }
    get panel() {
        return this.#saved.panel;
    }
    set panel(value: boolean) {
        this.#set({ panel: value });
    }

    #set(change: Partial<Saved>) {
        Object.assign(this.#saved, change);
        try {
            localStorage.setItem(LS_KEY, JSON.stringify(this.#saved));
        } catch {}
    }
}

export const libraryView = new LibraryView();

import { api, type BookShelfItem } from '#lib/api.ts';
import { bookCoverNeedsRefresh, COVER_RETRY_MS } from '#lib/bookCover.ts';

/** Books of the signed-in user with their reading state, goal and yearly numbers. */
class BookShelf {
    items = $state.raw<BookShelfItem[]>([]);
    readTotal = $state(0);
    readYear = $state(0);
    goal = $state<number | null>(null);
    loaded = $state(false);
    #retry: ReturnType<typeof setTimeout> | undefined;

    readonly year = new Date().getFullYear();
    reading = $derived(this.items.filter((item) => item.status === 'reading'));
    want = $derived(this.items.filter((item) => item.status === 'want'));
    /** Newest first. */
    read = $derived(
        this.items
            .filter((item) => item.status === 'read')
            .sort((a, b) => (b.finished_at ?? '').localeCompare(a.finished_at ?? ''))
    );
    readThisYear = $derived(this.read.filter((item) => item.finished_at?.startsWith(String(this.year))));

    async refresh(retryCovers = true) {
        clearTimeout(this.#retry);
        try {
            const shelf = await api.bookShelf();
            this.items = shelf.items;
            this.readTotal = shelf.read_total;
            this.readYear = shelf.read_year;
            this.goal = shelf.goal;
            // The request itself starts the search for missing covers, so a second one returns them.
            if (retryCovers && shelf.items.some((item) => bookCoverNeedsRefresh(item.cover_url)))
                this.#retry = setTimeout(() => this.refresh(false), COVER_RETRY_MS);
        } catch (e) {
            console.error('[books] shelf failed', e);
        } finally {
            this.loaded = true;
        }
    }

    async setGoal(goal: number) {
        await api.bookGoalSet(goal);
        this.goal = goal > 0 ? goal : null;
    }
}

export const bookShelf = new BookShelf();

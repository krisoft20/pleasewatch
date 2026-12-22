<script lang="ts">
    import type { BookShelfItem } from '#lib/api.ts';
    import { bookCover, firstAuthor } from '#lib/books.ts';
    import { bookShelf } from '#lib/bookShelf.svelte.ts';
    import { locale, parseTime } from '#lib/format.ts';
    import { plural, t } from '#lib/i18n.svelte.ts';
    import CoverShelf from './CoverShelf.svelte';
    import Dialog from './Dialog.svelte';
    import EmptyState from './EmptyState.svelte';

    let { onClose }: { onClose: () => void } = $props();

    const books = $derived(bookShelf.readThisYear);
    const pages = $derived(books.reduce((sum, book) => sum + (book.pages ?? 0), 0));
    const byLength = $derived(books.filter((book) => book.pages).sort((a, b) => b.pages! - a.pages!));

    /** Value shared by most of the books. */
    function top(valueOf: (book: BookShelfItem) => string): { name: string; n: number } | null {
        const counts = new Map<string, number>();
        for (const book of books) {
            const value = valueOf(book);
            if (value) counts.set(value, (counts.get(value) ?? 0) + 1);
        }
        const [best] = [...counts].sort((a, b) => b[1] - a[1]);
        return best ? { name: best[0], n: best[1] } : null;
    }

    const month = $derived(top((book) => parseTime(book.finished_at)!.toLocaleDateString(locale(), { month: 'long' })));
    const favourites = $derived([
        { label: 'books.yir.top_author', best: top((book) => firstAuthor(book.authors)) },
        { label: 'books.yir.top_genre', best: top((book) => firstAuthor(book.subjects)) }
    ]);

    const facts = $derived([
        ...[byLength[0], byLength.length > 1 && byLength.at(-1)]
            .filter((book) => !!book)
            .map((book, i) => ({
                label: i === 0 ? 'books.yir.longest' : 'books.yir.shortest',
                name: book.title,
                note: plural('books.meta.pages', book.pages!)
            })),
        ...favourites
            .filter(({ best }) => best && best.n > 1)
            .map(({ label, best }) => ({ label, name: best!.name, note: plural('books.yir.n_books', best!.n) }))
    ]);
</script>

<Dialog title={`${t('books.yir.eyebrow')} ${bookShelf.year}`} width={760} {onClose}>
    {#if books.length === 0}
        <EmptyState icon="book" title={t('books.yir.empty')} />
    {:else}
        <dl class="big">
            <div>
                <dd>{books.length}</dd>
                <dt>{t('books.yir.books')}</dt>
            </div>
            <div>
                <dd>{pages.toLocaleString(locale())}</dd>
                <dt>{t('books.yir.pages')}</dt>
            </div>
            {#if month}
                <div>
                    <dd>{month.name}</dd>
                    <dt>{t('books.yir.best_month')}</dt>
                </div>
            {/if}
        </dl>
        <CoverShelf title={t('books.my.completed')} icon="book" width={96} items={books.map(bookCover)} />
        <dl class="facts">
            {#each facts as fact (fact.label)}
                <div>
                    <dt>{t(fact.label)}</dt>
                    <dd>{fact.name}</dd>
                    <small>{fact.note}</small>
                </div>
            {/each}
        </dl>
    {/if}
</Dialog>

<style>
    dl {
        margin: 0;
    }
    dd {
        margin: 0;
    }
    dt,
    small {
        color: var(--pw-fg-dim);
        font-size: 13px;
    }
    .big {
        display: flex;
        flex-wrap: wrap;
        gap: 12px 44px;
        margin: 6px 0 28px;
    }
    .big div {
        display: flex;
        flex-direction: column;
    }
    .big dd {
        font-size: 40px;
        font-weight: 700;
        letter-spacing: -0.035em;
        line-height: 1.15;
    }
    .big div:first-child dd {
        color: var(--pw-accent);
    }
    .facts {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
        gap: 18px 24px;
        margin-top: 28px;
    }
    .facts dd {
        font-weight: 600;
    }
</style>

<script lang="ts">
    import { onMount } from 'svelte';
    import { api, type Book, type BookHit, type User } from '#lib/api.ts';
    import { bookCover, bookReading, type ShelfStatus } from '#lib/books.ts';
    import { bookShelf } from '#lib/bookShelf.svelte.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { askRemoveTitle } from '#lib/questions.ts';
    import { refresher } from '#lib/refresher.svelte.ts';
    import BookGreeting from './BookGreeting.svelte';
    import CoverShelf, { type ShelfItem } from './CoverShelf.svelte';
    import DailyQuote from './DailyQuote.svelte';
    import EmptyState from './EmptyState.svelte';
    import MyBooks from './MyBooks.svelte';
    import ReadingShelf from './ReadingShelf.svelte';

    let { user, tab }: { user: User; tab: string } = $props();

    let books = $state<(Book | BookHit)[]>([]);
    let loading = $state(true);

    async function load() {
        const shelf = tab === 'discover' ? null : bookShelf.refresh();
        try {
            if (tab === 'library') books = await api.bookList();
            else if (tab === 'discover') books = await api.bookPopular();
        } catch (e) {
            console.error('[books] list failed', e);
        }
        await shelf;
        loading = false;
    }

    onMount(load);
    $effect(() => refresher.onRefresh(load));

    async function remove({ key, title }: ShelfItem) {
        if (!(await askRemoveTitle(title))) return;
        try {
            await api.bookDelete(key);
            books = books.filter((book) => book.ol_key !== key);
        } catch (e) {
            console.error('[books] delete failed', e);
        }
    }

    const status = $derived(new Map(bookShelf.items.map((item) => [item.ol_key, item.status])));

    /** Books in the library that nobody put on a shelf count as waiting. */
    function onShelf(wanted: ShelfStatus) {
        return books.filter((book) => (status.get(book.ol_key) ?? 'want') === wanted).map(bookCover);
    }

    const nothing = $derived(tab === 'personal' ? bookShelf.items.length === 0 : books.length === 0);
    const onRemove = $derived(user.role === 'admin' ? remove : undefined);
</script>

{#if loading}
    <EmptyState loading />
{:else if nothing}
    <EmptyState icon="book" title={t('books.empty.title')} body={t('books.empty.body')} />
{:else}
    <div class="pw-section pw-section-tight">
        {#if tab === 'discover'}
            <CoverShelf title={t('books.popular')} icon="book" items={books.map(bookCover)} />
        {:else}
            <BookGreeting {user} />
            {#if tab === 'personal'}
                <MyBooks />
            {:else}
                <ReadingShelf title={t('books.my.reading')} items={bookShelf.reading.map(bookReading)} />
                <DailyQuote />
                <CoverShelf title={t('books.my.toread')} icon="book" count items={onShelf('want')} {onRemove} />
                <CoverShelf
                    title={t('books.my.completed')}
                    icon="book"
                    count
                    items={onShelf('read').map((item) => ({ ...item, done: true }))}
                    {onRemove}
                />
            {/if}
        {/if}
    </div>
{/if}

<script lang="ts">
    import { goto } from '$app/navigation';
    import { onMount } from 'svelte';
    import { page } from '$app/state';
    import { api, unmergedEdits, type BookDetail, type BookHit, type BookSource, type User } from '#lib/api.ts';
    import { explain } from '#lib/errors.ts';
    import { bookCoverNeedsRefresh, COVER_RETRY_MS } from '#lib/bookCover.ts';
    import {
        FINISHED_FROM,
        firstAuthor,
        readerHref,
        seriesHref,
        SHELF_STATUSES,
        siblingCover,
        uniqueBooks,
        wholePercent,
        yearSpan,
        type ShelfStatus
    } from '#lib/books.ts';
    import AuthorModal from '#lib/components/AuthorModal.svelte';
    import BookSources from '#lib/components/BookSources.svelte';
    import CoverShelf from '#lib/components/CoverShelf.svelte';
    import EmptyState from '#lib/components/EmptyState.svelte';
    import Icon from '#lib/components/Icon.svelte';
    import ShareButton from '#lib/components/ShareButton.svelte';
    import StatusMenu from '#lib/components/StatusMenu.svelte';
    import TitleHero from '#lib/components/TitleHero.svelte';
    import TopBar from '#lib/components/TopBar.svelte';
    import TorrentPicker from '#lib/components/TorrentPicker.svelte';
    import { fmtAgo, fmtBytes } from '#lib/format.ts';
    import { plural, t } from '#lib/i18n.svelte.ts';
    import { askReplaceEditedBook } from '#lib/questions.ts';
    import { refresher } from '#lib/refresher.svelte.ts';

    /** Waits before the author data is asked for again, since the server looks it up in the background. */
    const AUTHOR_RETRIES_MS = [1500, 3000, 6000, 9000];
    const CONVERT_POLL_MS = 2000;
    const SUBJECTS_MAX = 5;
    const MORE_BY_MAX = 18;
    const UPLOAD_TYPES = '.epub,.pdf,.mobi,.azw3,.fb2';

    const olKey = $derived(page.params.ol_key ?? '');

    let user = $state<User | null>(null);
    let detail = $state<BookDetail | null>(null);
    let series = $state<BookHit[]>([]);
    let byAuthor = $state<BookHit[]>([]);
    let loading = $state(true);
    let busy = $state(false);
    let uploading = $state(false);
    let error = $state('');
    let shelfOpen = $state(false);
    let sourcesOpen = $state(false);
    let torrentsOpen = $state(false);
    let authorOpen = $state<string | null>(null);
    let fileInput = $state<HTMLInputElement>();

    onMount(async () => {
        try {
            user = await api.me();
        } catch {
            goto('/login', { replace: true });
        }
    });

    $effect(() => {
        if (!user) return;
        const key = olKey;
        let open = true;
        detail = null;
        series = byAuthor = [];
        loading = true;
        error = '';
        sourcesOpen = torrentsOpen = shelfOpen = false;
        void start(key, () => open);
        return () => (open = false);
    });
    $effect(() => refresher.onRefresh(load));

    async function start(key: string, isOpen: () => boolean) {
        await load();
        if (!isOpen()) return;
        loading = false;
        if (!detail) return;
        void loadSiblings(isOpen);

        if (bookCoverNeedsRefresh(detail.book.cover_url)) {
            await wait(COVER_RETRY_MS);
            if (!isOpen()) return;
            await load();
        }
        for (const delay of AUTHOR_RETRIES_MS) {
            if (detail?.author_keys?.length) return;
            await wait(delay);
            if (!isOpen() || key !== olKey) return;
            await load();
        }
    }

    function wait(ms: number): Promise<void> {
        return new Promise((resolve) => setTimeout(resolve, ms));
    }

    async function load() {
        const key = olKey;
        try {
            const fresh = await api.bookDetail(key);
            if (key === olKey) detail = fresh;
        } catch (e) {
            console.error('[book] detail failed', e);
        }
    }

    async function loadSiblings(isOpen: () => boolean) {
        const { series: name, authors } = detail!.book;
        const author = firstAuthor(authors);
        await Promise.allSettled([
            name && api.bookSeries(name).then((books) => isOpen() && (series = books)),
            author && api.bookByAuthor(author, olKey).then((books) => isOpen() && (byAuthor = books))
        ]);
    }

    const book = $derived(detail?.book);
    const title = $derived(book?.title ?? '');
    const status = $derived(book?.status ?? '');
    const share = $derived(detail?.progress?.percent ?? 0);
    const finished = $derived(
        !!detail?.in_library && status === 'ready' && (detail.shelf === 'read' || share >= FINISHED_FROM)
    );
    const pct = $derived(finished ? 100 : wholePercent(share));
    const pageNow = $derived(book?.pages ? Math.round(book.pages * share) : null);
    const searchFor = $derived(`${title} ${firstAuthor(book?.authors)}`.trim());
    const archiveUrl = $derived(`/api/books/anna?q=${encodeURIComponent(searchFor)}`);

    const subjects = $derived(
        [...new Map((book?.subjects ?? '').split(', ').map((name) => [name.toLowerCase(), name])).values()]
            .filter(Boolean)
            .slice(0, SUBJECTS_MAX)
            .join(', ')
    );
    const seriesBooks = $derived(uniqueBooks(series));
    const authorBooks = $derived(
        uniqueBooks(byAuthor, [olKey, ...series.map((other) => other.ol_key)]).slice(0, MORE_BY_MAX)
    );
    const seriesYears = $derived.by(() => {
        const years = seriesBooks.map((other) => other.year).filter((year) => year !== null);
        return years.length > 0 ? yearSpan(Math.min(...years), Math.max(...years)) : '';
    });

    $effect(() => {
        if (status !== 'processing') return;
        const timer = setInterval(load, CONVERT_POLL_MS);
        return () => clearInterval(timer);
    });

    /** Runs a change on the server, then loads the book again. */
    async function change(run: () => Promise<unknown>) {
        if (busy) return;
        busy = true;
        error = '';
        try {
            await run();
            await load();
        } catch (e) {
            error = explain(e, t('collection.error.update'));
        } finally {
            busy = false;
        }
    }

    function toggleLibrary() {
        return change(() => (detail!.in_library ? api.bookDelete(olKey) : api.bookAdd(olKey)));
    }

    /**
     * Replaces the file. Edits that are not part of the master copy would be lost, so they need a yes first.
     * Returns false when the answer was no.
     */
    async function replaceFile(run: (force: boolean) => Promise<unknown>): Promise<boolean> {
        try {
            await run(false);
        } catch (e) {
            const edits = unmergedEdits(e);
            if (!edits) throw e;
            if (!(await askReplaceEditedBook(edits))) return false;
            await run(true);
        }
        await load();
        sourcesOpen = false;
        return true;
    }

    async function fetchSource(source: BookSource) {
        await replaceFile((force) => api.bookFetch(olKey, source.md5, source.ext, force));
    }

    async function upload(event: Event) {
        const input = event.currentTarget as HTMLInputElement;
        const file = input.files?.[0];
        if (!file) return;
        uploading = true;
        error = '';
        try {
            await replaceFile((force) => api.bookUpload(olKey, file, force));
        } catch (e) {
            error = explain(e, t('books.fetch.fail'));
        } finally {
            uploading = false;
            input.value = '';
        }
    }
</script>

<svelte:head><title>{title || t('cat.books')} - pleasewatch</title></svelte:head>

{#if user}
    <div class="pw-page">
        <TopBar back />

        {#if loading}
            <EmptyState loading />
        {:else if !detail || !book}
            <EmptyState icon="book" title={t('media.error.load')} />
        {:else}
            <TitleHero
                {title}
                icon="book"
                poster={book.cover_url}
                overview={book.description}
                done={finished}
                progress={share > 0 || finished
                    ? {
                          pct,
                          label: [
                              finished ? t('books.finished') : `${pct}%`,
                              !finished && pageNow && t('manga.page_of', { n: pageNow, total: book.pages! }),
                              fmtAgo(detail.progress?.updated_at)
                          ]
                              .filter(Boolean)
                              .join(' · ')
                      }
                    : null}
                facts={[
                    {
                        label: t('media.author'),
                        value: book.authors,
                        onclick: detail.author_keys?.length ? () => (authorOpen = detail!.author_keys![0]) : undefined
                    },
                    { label: t('media.year'), value: book.year ? String(book.year) : null },
                    {
                        label: t('media.length'),
                        value: book.pages ? plural('books.meta.pages', book.pages) : null
                    },
                    { label: t('manga.language'), value: book.language?.toUpperCase() },
                    { label: t('media.genre'), value: subjects },
                    {
                        label: t('media.score'),
                        value: book.rating
                            ? [
                                  `★ ${book.rating.toFixed(1)}`,
                                  book.rating_count && plural('media.votes', book.rating_count)
                              ]
                                  .filter(Boolean)
                                  .join(' · ')
                            : null
                    },
                    { label: t('books.publisher'), value: book.publisher },
                    {
                        label: t('books.format'),
                        value: book.ext
                            ? [book.ext.toUpperCase(), detail.file_size && fmtBytes(detail.file_size)]
                                  .filter(Boolean)
                                  .join(' · ')
                            : null
                    }
                ]}
                links={[{ name: "Anna's Archive", href: archiveUrl }]}
                note={error || (status === 'processing' || status === 'error' ? t(`books.status.${status}`) : '')}
            >
                {#snippet actions()}
                    {#if status === 'ready'}
                        <a
                            class="pw-btn is-go"
                            href={finished ? `${readerHref(olKey)}?restart=1` : readerHref(olKey)}
                            data-sveltekit-replacestate
                        >
                            <Icon name="book" class="w-[18px] h-[18px]" />
                            {t(`books.action.${finished ? 'read_again' : share > 0 ? 'continue' : 'read'}`)}
                        </a>
                    {:else}
                        <button
                            class="pw-btn is-go"
                            onclick={() => (sourcesOpen = true)}
                            disabled={status === 'processing'}
                        >
                            <Icon name="download" class="w-[18px] h-[18px]" />
                            {status === 'processing'
                                ? t('books.status.processing')
                                : t(`books.action.${status === 'error' ? 'retry' : 'get_file'}`)}
                        </button>
                    {/if}
                    <StatusMenu
                        bind:open={shelfOpen}
                        value={detail!.shelf as ShelfStatus | null}
                        options={SHELF_STATUSES.map((option) => ({ ...option, label: t(option.label) }))}
                        placeholder={t('books.shelf.add')}
                        label={t('books.shelf.title')}
                        removeLabel={t('books.shelf.remove')}
                        {busy}
                        onChoose={(next) => {
                            shelfOpen = false;
                            void change(() => api.bookShelfSet(olKey, next));
                        }}
                        onRemove={() => {
                            shelfOpen = false;
                            void change(() => api.bookShelfRemove(olKey));
                        }}
                    />
                    {#if !detail!.in_library}
                        <button class="pw-btn" onclick={toggleLibrary} disabled={busy}>
                            <Icon name="plus" class="w-[18px] h-[18px]" />{t('books.lib.add')}
                        </button>
                    {/if}
                    {#if detail!.in_library && detail!.can_edit}
                        <a class="pw-btn" href="/edit-book/{olKey}">
                            <Icon name="pencil" class="w-[18px] h-[18px]" />
                            {t('edit.open')}
                            {#if detail!.unmerged_edits}
                                <span class="pw-chip-n" title={plural('edit.hist.unmerged', detail!.unmerged_edits)}
                                    >{detail!.unmerged_edits}</span
                                >
                            {/if}
                        </a>
                    {/if}
                    {#if book!.file_path}
                        <button
                            class="pw-btn"
                            onclick={() => (sourcesOpen = true)}
                            aria-label={t('books.sources.toggle_show')}
                            title={t('books.sources.toggle_show')}
                        >
                            <Icon name="folder" class="w-[18px] h-[18px]" />
                        </button>
                        {#if detail!.in_library}
                            <a
                                class="pw-btn"
                                href={api.bookDownloadUrl(olKey)}
                                download
                                aria-label={t('books.action.download')}
                                title={t('books.action.download')}
                            >
                                <Icon name="download" class="w-[18px] h-[18px]" />
                            </a>
                        {/if}
                    {:else}
                        <button
                            class="pw-btn"
                            onclick={() => fileInput?.click()}
                            disabled={uploading}
                            aria-label={t('books.upload')}
                            title={t('books.upload')}
                        >
                            <Icon name="upload" class="w-[18px] h-[18px]" />
                        </button>
                    {/if}
                    <ShareButton kind="book" key={olKey} {title} cover={book!.cover_url} iconOnly />
                    {#if detail!.in_library}
                        <button
                            class="pw-btn is-danger"
                            onclick={toggleLibrary}
                            disabled={busy}
                            aria-label={t('books.lib.remove')}
                            title={t('books.lib.remove')}
                        >
                            <Icon name="trash" class="w-[18px] h-[18px]" />
                        </button>
                    {/if}
                {/snippet}
            </TitleHero>

            <div class="pw-v1-body pw-title-rows">
                {#if book.series}
                    <CoverShelf
                        title={book.series}
                        href={seriesHref(book.series)}
                        note={seriesYears}
                        layout="row"
                        icon="book"
                        items={seriesBooks.map((other, i) => ({
                            ...siblingCover(other),
                            badge: String(i + 1),
                            current: other.ol_key === olKey
                        }))}
                    />
                {/if}
                <CoverShelf
                    title={t('books.more_by', { name: firstAuthor(book.authors) })}
                    layout="row"
                    icon="book"
                    items={authorBooks.map(siblingCover)}
                />
            </div>
        {/if}
    </div>

    <input bind:this={fileInput} type="file" accept={UPLOAD_TYPES} hidden onchange={upload} />

    {#if sourcesOpen}
        <BookSources
            {olKey}
            {archiveUrl}
            {uploading}
            onFetch={fetchSource}
            onUpload={() => fileInput?.click()}
            onTorrents={() => {
                sourcesOpen = false;
                torrentsOpen = true;
            }}
            onClose={() => (sourcesOpen = false)}
        />
    {/if}
    {#if torrentsOpen}
        <TorrentPicker
            query={searchFor}
            kind="book"
            {olKey}
            onClose={() => (torrentsOpen = false)}
            onStarted={() => {
                torrentsOpen = false;
                void load();
            }}
        />
    {/if}
    {#if authorOpen}
        <AuthorModal olid={authorOpen} onClose={() => (authorOpen = null)} />
    {/if}
{/if}

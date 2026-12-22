<script lang="ts">
    import { onMount } from 'svelte';
    import { api, type BookSource } from '#lib/api.ts';
    import { explain } from '#lib/errors.ts';
    import { fmtBytes } from '#lib/format.ts';
    import { plural, t } from '#lib/i18n.svelte.ts';
    import ChipGroup from './ChipGroup.svelte';
    import Dialog from './Dialog.svelte';
    import EmptyState from './EmptyState.svelte';

    let {
        olKey,
        archiveUrl,
        uploading,
        onFetch,
        onUpload,
        onTorrents,
        onClose
    }: {
        olKey: string;
        archiveUrl: string;
        uploading: boolean;
        /** Rejects with the reason when the file cannot be saved. */
        onFetch: (source: BookSource) => Promise<void>;
        onUpload: () => void;
        onTorrents: () => void;
        onClose: () => void;
    } = $props();

    /** Files below this size in bytes are usually excerpts. */
    const SAMPLE_BELOW: Record<string, number> = {
        epub: 220_000,
        pdf: 200_000,
        mobi: 150_000,
        azw3: 150_000,
        djvu: 500_000,
        fb2: 80_000,
        txt: 40_000
    };
    const SAMPLE_BELOW_OTHER = 50_000;

    const FORMATS = ['all', 'epub', 'pdf', 'other'] as const;
    const LANGUAGES = ['all', 'en'] as const;

    let sources = $state<BookSource[] | null>(null);
    let error = $state('');
    let format = $state<(typeof FORMATS)[number]>('all');
    let language = $state<(typeof LANGUAGES)[number]>('all');
    let fetching = $state<string | null>(null);

    onMount(async () => {
        try {
            sources = await api.bookSources(olKey);
        } catch (e) {
            console.error('[book] sources failed', e);
            error = t('books.sources.fail');
            sources = [];
        }
    });

    function formatOf(source: BookSource): (typeof FORMATS)[number] {
        return FORMATS.find((known) => known === source.ext.toLowerCase()) ?? 'other';
    }

    function isSample(source: BookSource): boolean {
        return !!source.size && source.size < (SAMPLE_BELOW[source.ext.toLowerCase()] ?? SAMPLE_BELOW_OTHER);
    }

    /** Files without a language stay in the list, since most of them are English. */
    function speaks(source: BookSource): boolean {
        return language === 'all' || !source.language || source.language.toLowerCase().startsWith(language);
    }

    const shown = $derived(
        (sources ?? []).filter((source) => (format === 'all' || formatOf(source) === format) && speaks(source))
    );
    const groups = $derived([
        { title: '', rows: shown.filter((source) => !isSample(source)) },
        { title: t('books.sources.samples'), rows: shown.filter(isSample) }
    ]);

    async function choose(source: BookSource) {
        if (fetching) return;
        fetching = source.md5;
        error = '';
        try {
            await onFetch(source);
        } catch (e) {
            error = explain(e, t('books.fetch.fail'));
        } finally {
            fetching = null;
        }
    }
</script>

<Dialog title={t('books.sources.title')} width={620} locked={!!fetching} {onClose}>
    {#if !sources}
        <EmptyState loading />
    {:else}
        {#if sources.length > 0}
            <div class="filters">
                <ChipGroup
                    bind:value={format}
                    label={t('books.format')}
                    options={FORMATS.map((value) => ({ value, label: t(`books.sources.filter.${value}`) }))}
                />
                <ChipGroup
                    bind:value={language}
                    label={t('manga.language')}
                    options={LANGUAGES.map((value) => ({ value, label: t(`books.sources.lang.${value}`) }))}
                />
            </div>
        {/if}
        {#if error}<p class="pw-error">{error}</p>{/if}
        {#if shown.length === 0 && !error}
            <EmptyState icon="book" title={t(sources.length > 0 ? 'books.sources.no_match' : 'books.sources.none')} />
        {/if}
        {#each groups as group (group.title)}
            {#if group.rows.length > 0}
                {#if group.title}<h3>{group.title} <small>{t('books.sources.samples_hint')}</small></h3>{/if}
                <ul>
                    {#each group.rows as source (source.md5)}
                        <li>
                            <button
                                disabled={fetching !== null}
                                class:busy={fetching === source.md5}
                                onclick={() => choose(source)}
                            >
                                <span class="ext">{source.ext}</span>
                                <span class="text">
                                    <b class="pw-cut">{source.title}</b>
                                    <small class="pw-cut">
                                        {[
                                            source.publisher,
                                            source.year,
                                            source.pages && plural('books.meta.pages', source.pages),
                                            source.language
                                        ]
                                            .filter(Boolean)
                                            .join(' · ')}
                                    </small>
                                </span>
                                <span class="side">
                                    {fetching === source.md5
                                        ? t('books.fetch.busy')
                                        : source.size
                                          ? fmtBytes(source.size)
                                          : ''}
                                </span>
                            </button>
                        </li>
                    {/each}
                </ul>
            {/if}
        {/each}
    {/if}
    {#snippet footer()}
        <button class="pw-btn" onclick={onUpload} disabled={uploading}>
            {uploading ? t('common.loading') : t('books.upload')}
        </button>
        <button class="pw-btn" onclick={onTorrents}>{t('books.search.torrent')}</button>
        <a class="pw-btn" href={archiveUrl} target="_blank" rel="noreferrer noopener">{t('books.search.anna')}</a>
    {/snippet}
</Dialog>

<style>
    .filters {
        display: flex;
        flex-wrap: wrap;
        justify-content: space-between;
        gap: 4px 20px;
        margin: 0 -6px 10px;
    }
    h3 {
        margin: 20px 0 8px;
        font-size: 14px;
        font-weight: 600;
    }
    h3 small {
        font-weight: 450;
    }
    ul {
        margin: 0 -8px;
        padding: 0;
        list-style: none;
    }
    li button {
        display: flex;
        align-items: center;
        gap: 14px;
        width: 100%;
        min-height: 54px;
        padding: 6px 10px 6px 8px;
        border: 0;
        border-radius: 8px;
        background: none;
        color: inherit;
        font: inherit;
        text-align: left;
        cursor: pointer;
    }
    li button:hover:enabled {
        background: var(--pw-up2);
    }
    li button:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: -2px;
    }
    li button:disabled:not(.busy) {
        opacity: 0.4;
    }
    .busy .side {
        color: var(--pw-accent);
    }
    .ext {
        flex: none;
        width: 48px;
        color: var(--pw-accent);
        font-size: 13px;
        font-weight: 650;
        text-align: center;
        text-transform: uppercase;
    }
    .text {
        flex: 1;
        min-width: 0;
        font-size: 14px;
        line-height: 1.4;
    }
    b {
        font-weight: 550;
    }
    small,
    .side {
        color: var(--pw-fg-dim);
        font-size: 12.5px;
    }
    .side {
        flex: none;
        font-variant-numeric: tabular-nums;
    }
</style>

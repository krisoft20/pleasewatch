<script lang="ts">
    import { onMount } from 'svelte';
    import { goto } from '$app/navigation';
    import { page } from '$app/state';
    import {
        api,
        type MangaAnimeLink,
        type MangaChapter,
        type MangaDetail,
        type MangaRecommended,
        type MangaRelated,
        type User
    } from '#lib/api.ts';
    import ChipGroup from '#lib/components/ChipGroup.svelte';
    import CoverShelf from '#lib/components/CoverShelf.svelte';
    import EmptyState from '#lib/components/EmptyState.svelte';
    import Icon from '#lib/components/Icon.svelte';
    import SelectMenu from '#lib/components/SelectMenu.svelte';
    import ShareButton from '#lib/components/ShareButton.svelte';
    import TitleHero from '#lib/components/TitleHero.svelte';
    import TopBar from '#lib/components/TopBar.svelte';
    import { fmtAgo, fmtCount } from '#lib/format.ts';
    import { plural, t } from '#lib/i18n.svelte.ts';
    import {
        anilistHref,
        chapterHref,
        chapterNumber,
        chapterSource,
        pageLine,
        publisherName,
        statusLabel,
        type ChapterState
    } from '#lib/manga.ts';
    import { titleHref } from '#lib/mediaKind.ts';
    import { refresher } from '#lib/refresher.svelte.ts';
    import { percent } from '#lib/resume.ts';

    const TAGS_MAX = 6;
    const AUTHORS_MAX = 3;
    /** Language filter value that keeps every chapter. */
    const ANY = 'all';

    const mdId = $derived(page.params.md_id ?? '');

    let user = $state<User | null>(null);
    let detail = $state<MangaDetail | null>(null);
    let chapters = $state<MangaChapter[]>([]);
    let anime = $state<MangaAnimeLink>(null);
    let related = $state<MangaRelated[]>([]);
    let recs = $state<MangaRecommended[]>([]);
    let loading = $state(true);
    let chaptersLoading = $state(true);
    let failed = $state(false);
    let busy = $state(false);
    let lang = $state(ANY);
    let sort = $state<'new' | 'old'>('new');
    let view = $state<'all' | 'unread'>('all');

    onMount(async () => {
        try {
            user = await api.me();
        } catch {
            goto('/login', { replace: true });
            return;
        }
        await load();
    });

    async function load() {
        const id = mdId;
        const chapterList = api.mangaChapters(id).catch((e) => {
            console.error('[manga] chapters failed', e);
            return null;
        });
        try {
            detail = await api.mangaDetail(id);
        } catch (e) {
            console.error('[manga] detail failed', e);
            failed = !detail;
        }
        loading = false;
        chapters = (await chapterList) ?? chapters;
        chaptersLoading = false;

        if (!detail?.anilist_id) return;
        await Promise.allSettled([
            api.mangaAnime(id).then((link) => (anime = link)),
            api.mangaRelated(id).then((list) => (related = list)),
            api.mangaRecommendations(id).then((list) => (recs = list))
        ]);
    }

    $effect(() => refresher.onRefresh(load));

    const title = $derived(detail?.manga.title ?? t('cat.manga'));
    const progress = $derived(detail?.progress ?? null);
    const reached = $derived(progress?.chapter ? parseFloat(progress.chapter) : null);
    const langs = $derived([...new Set(chapters.map((chapter) => chapter.lang))]);
    const inLang = $derived(lang === ANY ? chapters : chapters.filter((chapter) => chapter.lang === lang));
    const oldestFirst = $derived([...inLang].sort((a, b) => chapterNumber(a) - chapterNumber(b)));
    const latest = $derived(Math.max(0, ...chapters.map(chapterNumber)));
    const total = $derived(detail?.last_chapter ? parseFloat(detail.last_chapter) : latest || inLang.length);

    function stateOf(chapter: MangaChapter): ChapterState {
        if (!progress) return 'unread';
        if (chapter.id === progress.chapter_id) return 'current';
        const number = chapterNumber(chapter);
        if (reached === null || number < 0) return 'unread';
        return number < reached ? 'read' : 'unread';
    }

    const rows = $derived.by(() => {
        const list = oldestFirst.map((chapter) => ({ chapter, state: stateOf(chapter) }));
        const wanted = view === 'unread' ? list.filter((row) => row.state !== 'read') : list;
        return sort === 'new' ? wanted.reverse() : wanted;
    });
    const unread = $derived(inLang.filter((chapter) => stateOf(chapter) !== 'read').length);

    const official = $derived(detail?.links?.engtl ?? detail?.links?.raw ?? null);
    /** Set when the chapters come from another source or are missing because of licensing. */
    const restricted = $derived(
        inLang.some((chapter) => chapterSource(chapter.id)) ||
            (!!detail?.restricted && (lang === ANY || detail.restricted_langs.includes(lang)))
    );
    const authors = $derived(
        [...new Set([...(detail?.authors ?? []), ...(detail?.artists ?? [])])].slice(0, AUTHORS_MAX).join(', ')
    );

    async function toggleLibrary() {
        if (!detail || busy) return;
        busy = true;
        try {
            if (detail.in_library) await api.mangaDelete(mdId);
            else await api.mangaAdd(mdId);
            detail.in_library = !detail.in_library;
        } catch (e) {
            console.error('[manga] library toggle failed', e);
        } finally {
            busy = false;
        }
    }
</script>

<svelte:head><title>{title} - pleasewatch</title></svelte:head>

{#if user}
    <div class="pw-page">
        <TopBar back />

        {#if loading}
            <EmptyState loading />
        {:else if failed || !detail}
            <EmptyState icon="manga" title={t('media.error.load')} />
        {:else}
            <TitleHero
                {title}
                icon="manga"
                poster={detail.manga.cover_url}
                overview={detail.manga.description}
                progress={progress && {
                    pct: percent(reached ?? 0, total),
                    label: [
                        t('manga.chapter_of', { n: progress.chapter ?? '?', total: total || '?' }),
                        pageLine(progress.page, progress.pages),
                        fmtAgo(progress.updated_at)
                    ].join(' · ')
                }}
                facts={[
                    { label: t('media.author'), value: authors },
                    { label: t('media.year'), value: detail.manga.year ? String(detail.manga.year) : null },
                    { label: t('manga.status'), value: statusLabel(detail.manga.status) },
                    { label: t('media.genre'), value: detail.tags.slice(0, TAGS_MAX).join(', ') },
                    {
                        label: t('media.score'),
                        value: detail.score
                            ? [
                                  `★ ${detail.score.toFixed(1)}`,
                                  detail.score_count && plural('media.votes', detail.score_count)
                              ]
                                  .filter(Boolean)
                                  .join(' · ')
                            : null
                    },
                    {
                        label: t('manga.followers'),
                        value: detail.follow_count ? fmtCount(detail.follow_count) : null
                    }
                ]}
                links={[
                    ...(official ? [{ name: publisherName(official), href: official }] : []),
                    ...(detail.anilist_id ? [{ name: 'AniList', href: anilistHref(detail.anilist_id) }] : [])
                ]}
                note={restricted ? t('manga.restricted') : ''}
            >
                {#snippet actions()}
                    {#if progress}
                        <a
                            class="pw-btn is-go"
                            href={chapterHref(mdId, progress.chapter_id, progress.page)}
                            data-sveltekit-replacestate
                        >
                            <Icon name="book" class="w-[18px] h-[18px]" />
                            {t('manga.read.continue', { n: progress.chapter ?? '' })}
                        </a>
                    {:else if oldestFirst.length > 0}
                        <a class="pw-btn is-go" href={chapterHref(mdId, oldestFirst[0].id)} data-sveltekit-replacestate>
                            <Icon name="book" class="w-[18px] h-[18px]" />{t('manga.read.start')}
                        </a>
                    {/if}
                    {#if !detail!.in_library}
                        <button class="pw-btn" onclick={toggleLibrary} disabled={busy}>
                            <Icon name="plus" class="w-[18px] h-[18px]" />{t('manga.lib.add')}
                        </button>
                    {/if}
                    {#if anime?.tmdb}
                        <a class="pw-btn" href={titleHref(anime.tmdb.media_type, anime.tmdb.tmdb_id)}>
                            <Icon name="anime" class="w-[18px] h-[18px]" />{t('manga.watch_anime')}
                        </a>
                    {/if}
                    <ShareButton kind="manga" key={mdId} {title} cover={detail!.manga.cover_url} iconOnly />
                    {#if detail!.in_library}
                        <button
                            class="pw-btn is-danger"
                            onclick={toggleLibrary}
                            disabled={busy}
                            aria-label={t('manga.lib.remove')}
                            title={t('manga.lib.remove')}
                        >
                            <Icon name="trash" class="w-[18px] h-[18px]" />
                        </button>
                    {/if}
                {/snippet}
            </TitleHero>

            <section class="pw-v1-body pw-title-rows">
                <div class="pw-list-head">
                    <h2 class="pw-h2">{t('manga.chapters')}<span class="pw-count">{inLang.length}</span></h2>
                    {#if progress}
                        <ChipGroup
                            bind:value={view}
                            label={t('manga.chapters')}
                            options={[
                                { value: 'all', label: t('live.filter.all') },
                                { value: 'unread', label: t('manga.unread'), count: unread }
                            ]}
                        />
                    {/if}
                    <span class="pw-list-tools">
                        {#if langs.length > 1}
                            <SelectMenu
                                bind:value={lang}
                                label={t('manga.language')}
                                options={[
                                    { value: ANY, label: t('manga.any_language') },
                                    ...langs.map((code) => ({ value: code, label: code.toUpperCase() }))
                                ]}
                            />
                        {/if}
                        <SelectMenu
                            bind:value={sort}
                            label={t('lib.sort')}
                            options={[
                                { value: 'new', label: t('manga.newest') },
                                { value: 'old', label: t('manga.oldest') }
                            ]}
                        />
                    </span>
                </div>

                {#if chaptersLoading}
                    <EmptyState loading />
                {:else if inLang.length === 0}
                    <EmptyState
                        icon="manga"
                        title={t('manga.empty.chapters')}
                        body={detail.restricted ? t('manga.restricted') : ''}
                    >
                        {#if official}
                            <a class="pw-btn" href={official} target="_blank" rel="noopener noreferrer">
                                {publisherName(official)}
                            </a>
                        {/if}
                    </EmptyState>
                {:else}
                    <div class="chapters">
                        {#each rows as { chapter, state } (chapter.id)}
                            <a
                                class={state}
                                href={chapterHref(mdId, chapter.id, state === 'current' ? progress?.page : 0)}
                                aria-current={state === 'current' ? 'true' : undefined}
                                data-sveltekit-replacestate
                            >
                                <span class="nr">{chapter.chapter ?? '–'}</span>
                                <span class="words">
                                    <b class="pw-cut"
                                        >{chapter.title || t('manga.chapter_n', { n: chapter.chapter ?? '?' })}</b
                                    >
                                    <small class="pw-cut">
                                        {[
                                            state === 'current' && progress && pageLine(progress.page, progress.pages),
                                            fmtAgo(chapter.published_at),
                                            chapterSource(chapter.id),
                                            langs.length > 1 && lang === ANY && chapter.lang.toUpperCase()
                                        ]
                                            .filter(Boolean)
                                            .join(' · ')}
                                    </small>
                                </span>
                                {#if state === 'read'}<Icon name="check-alt" class="w-4 h-4" strokeWidth={2.2} />{/if}
                            </a>
                        {/each}
                    </div>
                {/if}

                <div class="pw-title-rows">
                    <CoverShelf
                        title={t('manga.related')}
                        layout="row"
                        icon="manga"
                        items={related.map((item) => ({
                            key: String(item.anilist_id),
                            href: anilistHref(item.anilist_id),
                            title: item.title,
                            sub: item.relation.replaceAll('_', ' ').toLowerCase(),
                            cover: item.cover_url,
                            external: true
                        }))}
                    />
                    <CoverShelf
                        title={t('manga.recommendations')}
                        layout="row"
                        icon="manga"
                        items={recs.map((item) => ({
                            key: String(item.anilist_id),
                            href: anilistHref(item.anilist_id),
                            title: item.title,
                            cover: item.cover_url,
                            external: true
                        }))}
                    />
                </div>
            </section>
        {/if}
    </div>
{/if}

<style>
    .chapters {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(min(100%, 290px), 1fr));
        gap: 2px 20px;
        margin-inline: -8px;
    }
    .chapters a {
        display: flex;
        align-items: center;
        gap: 12px;
        min-width: 0;
        min-height: 50px;
        padding: 6px 12px 6px 8px;
        border-radius: 8px;
        color: inherit;
        text-decoration: none;
        content-visibility: auto;
        contain-intrinsic-height: 50px;
    }
    .chapters a:hover {
        background: var(--pw-up);
    }
    .chapters a:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: -2px;
    }
    .chapters .current {
        background: var(--pw-up);
    }
    .nr {
        flex: none;
        min-width: 34px;
        color: var(--pw-fg-dim);
        font-size: 15px;
        font-weight: 600;
        font-variant-numeric: tabular-nums;
        text-align: right;
    }
    .words {
        flex: 1;
        min-width: 0;
        font-size: 14px;
        line-height: 1.4;
    }
    b {
        font-weight: 550;
    }
    small {
        color: var(--pw-fg-dim);
        font-size: 12.5px;
    }
    .read b,
    .read .nr {
        color: var(--pw-fg-faint);
    }
    .read > :global(svg) {
        color: var(--pw-ok);
    }
    .current b,
    .current .nr {
        color: var(--pw-accent);
    }
</style>

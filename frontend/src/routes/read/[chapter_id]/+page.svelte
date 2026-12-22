<script lang="ts">
    import { onMount } from 'svelte';
    import { goto } from '$app/navigation';
    import { page } from '$app/state';
    import { api, type MangaChapter, type MangaDetail } from '#lib/api.ts';
    import Icon from '#lib/components/Icon.svelte';
    import ReaderFrame from '#lib/components/reader/ReaderFrame.svelte';
    import FloatPanel from '#lib/components/FloatPanel.svelte';
    import Segments from '#lib/components/reader/Segments.svelte';
    import Stepper from '#lib/components/reader/Stepper.svelte';
    import { fullscreen } from '#lib/fullscreen.svelte.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { chapterHref, mangaHref } from '#lib/manga.ts';
    import { loadSettings, saveSettings, tapZone, THEME_OPTIONS, type ReaderTheme } from '#lib/reader.ts';

    type Mode = 'paged' | 'double' | 'webtoon';
    type Direction = 'rtl' | 'ltr';
    type Fit = 'screen' | 'width' | 'height' | 'original';
    type Settings = { mode: Mode; dir: Direction; fit: Record<Mode, Fit>; theme: ReaderTheme; preload: number };

    const DEFAULTS: Settings = {
        mode: 'paged',
        dir: 'rtl',
        fit: { paged: 'screen', double: 'screen', webtoon: 'width' },
        theme: 'dark',
        preload: 3
    };
    const SETTINGS_KEY = 'pw-manga-prefs';
    /** Left by an older version of the reader. */
    const OLD_LTR_KEY = 'pw-manga-ltr';
    const HINT_KEY = 'pw-manga-tap-hint';
    const HINT_MS = 1700;
    const SAVE_DELAY_MS = 600;
    const PRELOAD = { min: 1, max: 10 };
    /** Tags of comics drawn as one long strip. */
    const STRIP_TAGS = new Set(['Long Strip', 'Web Comic', 'Webtoon', 'Full Color']);

    const MODES: { value: Mode; label: string }[] = [
        { value: 'paged', label: 'reader.mode.paged' },
        { value: 'double', label: 'reader.mode.double' },
        { value: 'webtoon', label: 'reader.mode.webtoon' }
    ];
    const DIRECTIONS: { value: Direction; label: string }[] = [
        { value: 'rtl', label: 'reader.dir.rtl' },
        { value: 'ltr', label: 'reader.dir.ltr' }
    ];
    const FITS: { value: Fit; label: string }[] = [
        { value: 'screen', label: 'reader.fit.screen' },
        { value: 'width', label: 'reader.fit.width' },
        { value: 'height', label: 'reader.fit.height' },
        { value: 'original', label: 'reader.fit.original' }
    ];

    const chapterId = $derived(page.params.chapter_id ?? '');
    const mangaId = $derived(page.url.searchParams.get('md') ?? '');

    let settings = $state<Settings>({ ...DEFAULTS });
    let pages = $state<string[]>([]);
    let at = $state(0);
    /** Pages wider than tall: they are shown alone in the two-page mode. */
    let wide = $state<Record<number, boolean>>({});
    let loading = $state(true);
    let error = $state('');
    let bars = $state(true);
    let settingsOpen = $state(false);
    let finished = $state(false);
    let hint = $state(false);
    let chapters = $state<MangaChapter[]>([]);
    let detail = $state<MangaDetail | null>(null);

    const mode = $derived(settings.mode);
    const strip = $derived(mode === 'webtoon');
    const fit = $derived(settings.fit[mode]);
    const rtl = $derived(!strip && settings.dir === 'rtl');
    const seriesKey = $derived(mangaId && `${SETTINGS_KEY}-${mangaId}`);

    const chapter = $derived(chapters.find((c) => c.id === chapterId));
    const sameLanguage = $derived(chapter ? chapters.filter((c) => c.lang === chapter.lang) : []);
    const position = $derived(sameLanguage.findIndex((c) => c.id === chapterId));
    const nextChapter = $derived(position >= 0 ? sameLanguage[position + 1] : undefined);
    const previousChapter = $derived(position > 0 ? sameLanguage[position - 1] : undefined);
    const heading = $derived(
        [chapter?.chapter && t('manga.chapter_n', { n: chapter.chapter }), chapter?.title].filter(Boolean).join(' · ')
    );

    const pair = $derived(mode === 'double' && at > 0 && at < pages.length - 1 && !wide[at] && !wide[at + 1]);
    const shown = $derived.by(() => {
        const indexes = pair ? [at, at + 1] : [at];
        return rtl ? indexes.reverse() : indexes;
    });

    function restoreSettings() {
        const common = loadSettings<Settings>(SETTINGS_KEY);
        const own = seriesKey ? loadSettings<Settings>(seriesKey) : {};
        settings = { ...DEFAULTS, ...common, ...own, fit: { ...DEFAULTS.fit, ...common.fit, ...own.fit } };
        if (!common.dir && !own.dir && localStorage.getItem(OLD_LTR_KEY) === '1') settings.dir = 'ltr';
    }

    function change(next: Partial<Settings>) {
        settings = { ...settings, ...next };
        finished = false;
        saveSettings(SETTINGS_KEY, settings);
        const { mode, dir, fit } = settings;
        if (seriesKey) saveSettings(seriesKey, { mode, dir, fit });
    }

    onMount(() => {
        restoreSettings();
        if (!mangaId) return;
        if (!sessionStorage.getItem(HINT_KEY)) {
            hint = true;
            setTimeout(() => (hint = false), HINT_MS);
            sessionStorage.setItem(HINT_KEY, '1');
        }
        api.mangaChapters(mangaId)
            .then((list) => (chapters = list))
            .catch((e) => console.error('[reader] chapters failed', e));
        api.mangaDetail(mangaId)
            .then((found) => {
                detail = found;
                const chosen = seriesKey && localStorage.getItem(seriesKey);
                if (!chosen && found.tags?.some((tag) => STRIP_TAGS.has(tag))) settings.mode = 'webtoon';
            })
            .catch((e) => console.error('[reader] details failed', e));
    });

    $effect(() => {
        const id = chapterId;
        if (!id) return;
        let stale = false;
        loading = true;
        error = '';
        finished = false;
        wide = {};
        pages = [];
        api.mangaChapterPages(id)
            .then((found) => {
                if (stale) return;
                const wanted = Number(page.url.searchParams.get('page') ?? 0);
                at = wanted > 0 && wanted < found.pages.length ? wanted : 0;
                pages = found.pages;
            })
            .catch((e) => {
                console.error('[reader] pages failed', e);
                if (!stale) error = t('reader.error.chapter');
            })
            .finally(() => {
                if (!stale) loading = false;
            });
        return () => (stale = true);
    });

    $effect(() => {
        if (strip) return;
        for (let i = at - 1; i <= at + settings.preload; i++) {
            if (i !== at && pages[i]) new Image().src = pages[i];
        }
    });

    $effect(() => {
        const progress = {
            md_id: mangaId,
            chapter_id: chapterId,
            chapter: chapter?.chapter ?? null,
            page: at,
            pages: pages.length
        };
        if (!mangaId || pages.length === 0) return;
        const timer = setTimeout(() => {
            api.mangaProgress(progress).catch((e) => console.error('[reader] progress not saved', e));
        }, SAVE_DELAY_MS);
        return () => clearTimeout(timer);
    });

    function next() {
        if (strip || pages.length === 0) return;
        const target = at + (pair ? 2 : 1);
        if (target < pages.length) at = target;
        else finished = true;
    }

    function previous() {
        if (strip) return;
        if (finished) finished = false;
        else if (at === 0) openChapter(previousChapter);
        else at -= mode === 'double' && at > 2 && !wide[at - 1] && !wide[at - 2] ? 2 : 1;
    }

    function openChapter(target: MangaChapter | undefined) {
        if (target) void goto(chapterHref(mangaId, target.id), { replace: true });
    }

    function leave() {
        if (mangaId) void goto(mangaHref(mangaId), { replace: true });
        else if (history.length > 1) history.back();
        else void goto('/', { replace: true });
    }

    function onTap(x: number) {
        const zone = tapZone(x);
        if (strip || zone === 'middle') bars = !bars;
        else if ((zone === 'left') === rtl) next();
        else previous();
    }

    function onkeydown(event: KeyboardEvent) {
        if (event.key === 'Escape') {
            if (settingsOpen) settingsOpen = false;
            else if (fullscreen.active) fullscreen.leave();
            else leave();
            return;
        }
        if (settingsOpen || strip || event.target instanceof HTMLInputElement) return;
        if (event.key === 'ArrowRight') (rtl ? previous : next)();
        else if (event.key === 'ArrowLeft') (rtl ? next : previous)();
        else if (event.key === ' ' && !(event.target instanceof HTMLButtonElement)) {
            event.preventDefault();
            next();
        }
    }

    /** Loads the pages of the strip as they come near and follows the one on screen. */
    function followStrip(root: HTMLElement) {
        const observer = new IntersectionObserver(
            (entries) => {
                for (const { target, isIntersecting, intersectionRatio, rootBounds, boundingClientRect } of entries) {
                    const image = target as HTMLImageElement;
                    if (!isIntersecting) continue;
                    if (!image.src) image.src = pages[Number(image.dataset.i)];
                    const middle = window.innerHeight / 2;
                    const onScreen = boundingClientRect.top < middle && boundingClientRect.bottom > middle;
                    if (rootBounds && intersectionRatio > 0 && onScreen) at = Number(image.dataset.i);
                }
            },
            { rootMargin: '200% 0px', threshold: [0, 0.2, 0.4, 0.6, 0.8, 1] }
        );
        const images = root.querySelectorAll('img');
        images.forEach((image) => observer.observe(image));
        if (at > 0) images[at]?.scrollIntoView();
        return () => observer.disconnect();
    }
</script>

<svelte:window {onkeydown} />

{#snippet chapterButtons()}
    {#if nextChapter}
        <button class="pw-btn is-go" onclick={() => openChapter(nextChapter)}>{t('reader.next_chapter')}</button>
    {/if}
    <button class="pw-btn" class:is-go={!nextChapter} onclick={leave}>{t('reader.to_series')}</button>
{/snippet}

<ReaderFrame
    title={detail?.manga.title ?? heading}
    subtitle={detail ? heading : ''}
    theme={settings.theme}
    {bars}
    progress={pages.length ? (at + 1) / pages.length : null}
    scrolls={strip}
    {loading}
    {error}
    onBack={leave}
    {onTap}
>
    {#if strip}
        {#key pages}
            <div class="strip" {@attach followStrip}>
                {#each pages as _, i (i)}
                    <img
                        class:narrow={fit === 'height'}
                        class:original={fit === 'original'}
                        data-i={i}
                        alt={t('reader.page', { n: i + 1 })}
                        draggable="false"
                    />
                {/each}
                {#if pages.length}<div class="after">{@render chapterButtons()}</div>{/if}
            </div>
        {/key}
    {:else if finished}
        <div class="finished">
            <h2>{t('reader.finished')}</h2>
            {#if heading}<p>{heading}</p>{/if}
            <div class="after">{@render chapterButtons()}</div>
        </div>
    {:else}
        <div class="pages fit-{fit}" class:pair>
            {#each shown as i (pages[i])}
                {#if pages[i]}
                    <img
                        src={pages[i]}
                        alt={t('reader.page', { n: i + 1 })}
                        draggable="false"
                        onload={({ currentTarget }) => {
                            const image = currentTarget as HTMLImageElement;
                            wide[i] = image.naturalWidth > image.naturalHeight;
                        }}
                    />
                {/if}
            {/each}
        </div>
    {/if}

    {#snippet tools()}
        <button
            class="pw-tool"
            onclick={() => (settingsOpen = !settingsOpen)}
            aria-pressed={settingsOpen}
            aria-label={t('reader.settings')}
            title={t('reader.settings')}
        >
            <Icon name="gear" class="w-5 h-5" />
        </button>
    {/snippet}

    {#snippet bottom()}
        <button
            class="pw-tool"
            disabled={!previousChapter}
            onclick={() => openChapter(previousChapter)}
            aria-label={t('reader.previous_chapter')}
            title={t('reader.previous_chapter')}
        >
            <Icon name="next-track" class="w-5 h-5 -scale-x-100" />
        </button>
        <span class="count">{at + 1} / {pages.length}</span>
        {#if strip}
            <span class="fill"></span>
        {:else}
            <input
                class="fill"
                type="range"
                min="0"
                max={pages.length - 1}
                value={at}
                dir={settings.dir}
                aria-label={t('reader.choose_page')}
                oninput={(e) => {
                    at = e.currentTarget.valueAsNumber;
                    finished = false;
                }}
            />
        {/if}
        <button
            class="pw-tool"
            disabled={!nextChapter}
            onclick={() => openChapter(nextChapter)}
            aria-label={t('reader.next_chapter')}
            title={t('reader.next_chapter')}
        >
            <Icon name="next-track" class="w-5 h-5" />
        </button>
    {/snippet}

    {#snippet overlay()}
        {#if settingsOpen}
            <FloatPanel title={t('reader.settings')} onClose={() => (settingsOpen = false)}>
                <Segments
                    label={t('reader.mode_label')}
                    options={MODES}
                    value={mode}
                    onChange={(value) => change({ mode: value })}
                />
                {#if !strip}
                    <Segments
                        label={t('reader.dir_label')}
                        options={DIRECTIONS}
                        value={settings.dir}
                        onChange={(dir) => change({ dir })}
                    />
                {/if}
                <Segments
                    label={t('reader.fit_label')}
                    options={FITS}
                    value={fit}
                    onChange={(value) => change({ fit: { ...settings.fit, [mode]: value } })}
                />
                <Segments
                    label={t('reader.theme_label')}
                    options={THEME_OPTIONS}
                    value={settings.theme}
                    onChange={(theme) => change({ theme })}
                />
                {#if !strip}
                    <Stepper
                        label={t('reader.preload_label')}
                        value={settings.preload}
                        {...PRELOAD}
                        onChange={(preload) => change({ preload })}
                    />
                {/if}
            </FloatPanel>
        {/if}
        {#if hint && !strip && !loading && !error}
            <div class="hint" style:animation-duration="{HINT_MS}ms">
                <span>{t(rtl ? 'reader.zone.next' : 'reader.zone.prev')}</span>
                <span>{t('reader.zone.menu')}</span>
                <span>{t(rtl ? 'reader.zone.prev' : 'reader.zone.next')}</span>
            </div>
        {/if}
    {/snippet}
</ReaderFrame>

<style>
    .pages {
        display: flex;
        align-items: center;
        justify-content: center;
        min-height: 100dvh;
    }
    .pages img {
        flex: none;
        object-fit: contain;
    }
    .fit-screen img {
        max-width: 100vw;
        max-height: 100dvh;
    }
    .fit-screen.pair img {
        max-width: 50vw;
    }
    .fit-width img {
        width: 100vw;
        height: auto;
    }
    .fit-width.pair img {
        width: 50vw;
    }
    .fit-height img {
        width: auto;
        max-width: none;
        height: 100dvh;
    }
    .fit-original img {
        max-width: none;
    }
    .strip {
        display: grid;
        justify-items: center;
        padding-bottom: env(safe-area-inset-bottom);
    }
    .strip img {
        display: block;
        width: 100%;
        max-width: 920px;
        /* Room for a page that is not loaded yet */
        min-height: 60vh;
    }
    .strip img[src] {
        min-height: 0;
    }
    .strip .narrow {
        max-width: 640px;
    }
    .strip .original {
        width: auto;
        max-width: none;
    }
    .after {
        display: flex;
        flex-wrap: wrap;
        justify-content: center;
        gap: 8px;
    }
    .strip .after {
        padding: 44px 16px 110px;
    }
    .finished {
        padding: 24px;
        text-align: center;
    }
    h2 {
        margin: 0;
        font-size: 24px;
        font-weight: 600;
        letter-spacing: -0.03em;
    }
    p {
        margin: 6px 0 0;
        color: var(--pw-fg-dim);
        font-size: 15px;
    }
    .finished .after {
        margin-top: 22px;
    }
    .count {
        min-width: 64px;
        color: var(--pw-fg-soft);
        font-size: 13.5px;
        font-variant-numeric: tabular-nums;
        text-align: center;
    }
    .fill {
        flex: 1;
        min-width: 0;
        margin: 0 8px;
    }
    input {
        accent-color: var(--pw-accent);
        cursor: pointer;
    }
    .hint {
        position: absolute;
        z-index: 9;
        inset: 0;
        display: grid;
        grid-template-columns: repeat(3, 1fr);
        animation: hint ease forwards;
        pointer-events: none;
    }
    .hint span {
        display: grid;
        place-items: center;
        background: color-mix(in oklab, var(--page), transparent 45%);
        color: var(--ink);
        font-size: 15px;
        font-weight: 600;
    }
    .hint span:nth-child(2) {
        background: color-mix(in oklab, var(--page), transparent 65%);
    }
    @keyframes hint {
        70% {
            opacity: 1;
        }
        100% {
            opacity: 0;
        }
    }
</style>

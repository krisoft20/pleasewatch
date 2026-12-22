<script lang="ts">
    import { onMount, onDestroy, tick } from 'svelte';
    import { goto } from '$app/navigation';
    import { page } from '$app/state';
    import { api, type BookDetail, type BookMark } from '#lib/api.ts';
    import { explain, OPEN_TIMED_OUT } from '#lib/errors.ts';
    import { bookHref, readerHref } from '#lib/books.ts';
    import Icon from '#lib/components/Icon.svelte';
    import BookContents, { fileOf, type TocItem } from '#lib/components/reader/BookContents.svelte';
    import HighlightDots from '#lib/components/reader/HighlightDots.svelte';
    import MarkEditor from '#lib/components/reader/MarkEditor.svelte';
    import ReaderFrame from '#lib/components/reader/ReaderFrame.svelte';
    import FloatPanel from '#lib/components/FloatPanel.svelte';
    import Segments from '#lib/components/reader/Segments.svelte';
    import Stepper from '#lib/components/reader/Stepper.svelte';
    import { fullscreen } from '#lib/fullscreen.svelte.ts';
    import { plural, t } from '#lib/i18n.svelte.ts';
    import { tellError } from '#lib/notices.svelte.ts';
    import {
        DEFAULT_HIGHLIGHT,
        HIGHLIGHTS,
        loadSettings,
        READER_THEMES,
        saveSettings,
        tapZone,
        THEME_OPTIONS,
        type ReaderTheme
    } from '#lib/reader.ts';

    type Family = 'default' | 'serif' | 'sans';
    type Margin = 'narrow' | 'normal' | 'wide';
    type Flow = 'paginated' | 'scrolled';
    type Settings = {
        fontSize: number;
        theme: ReaderTheme;
        flow: Flow;
        family: Family;
        lineHeight: number;
        margin: Margin;
        prog: 'pages' | 'time';
        /** Average seconds spent on a page. */
        spp: number;
    };

    const DEFAULTS: Settings = {
        fontSize: 110,
        theme: 'dark',
        flow: 'paginated',
        family: 'default',
        lineHeight: 1.55,
        margin: 'normal',
        prog: 'pages',
        spp: 45
    };
    const SETTINGS_KEY = 'pw-book-prefs';
    const LOCATIONS_KEY = 'pw-book-locs';
    const FONT_SIZE = { min: 70, max: 180, step: 10 };
    const SNIPPET_MAX = 500;
    /** Characters between two stored places of a book. */
    const LOCATION_CHARS = 1000;
    const OPEN_TIMEOUT_MS = 15000;
    const SAVE_DELAY_MS = 700;
    const SYNC_EVERY_MS = 15000;
    const RESUME_OFFER_MS = 10000;
    /** Smallest lead of another device that is worth offering. */
    const RESUME_LEAD = 0.01;
    /** Page turns outside this range say nothing about reading speed. */
    const TURN_SECONDS = { min: 2, max: 120 };
    const TURN_WEIGHT = 0.2;

    const FAMILIES: Record<Exclude<Family, 'default'>, string> = {
        serif: "Georgia, 'Times New Roman', serif",
        sans: "system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif"
    };
    const MARGINS: Record<Margin, { width: number; pad: number }> = {
        narrow: { width: 1080, pad: 10 },
        normal: { width: 900, pad: 18 },
        wide: { width: 700, pad: 34 }
    };
    const FAMILY_OPTIONS: { value: Family; label: string }[] = [
        { value: 'default', label: 'reader.font.book' },
        { value: 'serif', label: 'reader.font.serif' },
        { value: 'sans', label: 'reader.font.sans' }
    ];
    const SPACING_OPTIONS = [
        { value: 1.4, label: 'reader.spacing.tight' },
        { value: 1.55, label: 'reader.spacing.normal' },
        { value: 1.8, label: 'reader.spacing.loose' }
    ];
    const MARGIN_OPTIONS: { value: Margin; label: string }[] = [
        { value: 'narrow', label: 'reader.margin.narrow' },
        { value: 'normal', label: 'reader.margin.normal' },
        { value: 'wide', label: 'reader.margin.wide' }
    ];
    const FLOW_OPTIONS: { value: Flow; label: string }[] = [
        { value: 'paginated', label: 'reader.flow.pages' },
        { value: 'scrolled', label: 'reader.flow.scroll' }
    ];
    const LEFT_OPTIONS: { value: Settings['prog']; label: string }[] = [
        { value: 'pages', label: 'reader.left.as_pages' },
        { value: 'time', label: 'reader.left.as_time' }
    ];

    const olKey = $derived(page.params.ol_key ?? '');

    let host: HTMLDivElement | undefined = $state();
    let detail = $state<BookDetail | null>(null);
    let loading = $state(true);
    let loadPct = $state(0);
    let err = $state('');
    let bars = $state(true);
    let panel = $state<'settings' | 'contents' | 'mark' | null>(null);
    let settings = $state<Settings>({ ...DEFAULTS });
    let mode = $state<'epub' | 'pdf' | 'other'>('epub');
    let chapter = $state('');
    let curHref = $state('');
    let tocList = $state<TocItem[]>([]);
    let marks = $state<BookMark[]>([]);
    let pendingSel = $state<{ cfi: string; text: string } | null>(null);
    let editMark = $state<BookMark | null>(null);
    let resume = $state<{ cfi: string; pct: number } | null>(null);
    let EpubCFI = $state<any>(null);
    let pageInCh = $state(0);
    let pagesInCh = $state(0);
    let percent = $state(0);

    let book: any = null;
    let rendition: any = null;
    let lastCfi = $state<string | null>(null);
    let lastTurn = 0;
    let hadFirstRelocate = false;
    let toc: Record<string, string> = {};
    let saveTimer: ReturnType<typeof setTimeout> | undefined;
    let selContents: any = null;
    let hlTapped = false;
    let lastSync = 0;
    let resumeTimer: ReturnType<typeof setTimeout> | undefined;

    function change(next: Partial<Settings>) {
        settings = { ...settings, ...next };
        saveSettings(SETTINGS_KEY, settings);
    }

    async function readBody(res: Response): Promise<ArrayBuffer> {
        const total = Number(res.headers.get('content-length') ?? 0);
        if (!res.body || !total) return res.arrayBuffer();
        const reader = res.body.getReader();
        const chunks: Uint8Array[] = [];
        let got = 0;
        for (;;) {
            const { done, value } = await reader.read();
            if (done) break;
            chunks.push(value);
            got += value.length;
            loadPct = Math.min(99, Math.round((got / total) * 100));
        }
        const out = new Uint8Array(got);
        let off = 0;
        for (const c of chunks) {
            out.set(c, off);
            off += c.length;
        }
        return out.buffer;
    }

    function themeRules(name: ReaderTheme) {
        const { page, ink } = READER_THEMES[name];
        const rules: Record<string, Record<string, string>> = {
            body: { background: page, color: ink },
            a: { color: 'inherit' },
            'p, li, blockquote': { 'line-height': `${settings.lineHeight} !important` }
        };
        if (settings.family !== 'default') {
            rules['body, p, div, span, li, blockquote, h1, h2, h3, h4, h5, h6'] = {
                'font-family': `${FAMILIES[settings.family]} !important`
            };
        }
        return rules;
    }

    function applyThemes() {
        if (!rendition) return;
        for (const name of Object.keys(READER_THEMES) as ReaderTheme[]) {
            rendition.themes.register(name, themeRules(name));
        }
        rendition.themes.select(settings.theme);
        rendition.themes.fontSize(`${settings.fontSize}%`);
    }

    function tocLabel(href: string): string {
        const clean = fileOf(href);
        if (toc[clean]) return toc[clean];
        const hit = Object.keys(toc).find((k) => k.endsWith(clean) || clean.endsWith(k));
        return hit ? toc[hit] : '';
    }

    function drawHighlight(mark: BookMark) {
        rendition?.annotations.highlight(mark.cfi, { id: mark.id }, () => openMark(mark.id), 'pw-hl', {
            fill: HIGHLIGHTS[mark.color ?? DEFAULT_HIGHLIGHT]
        });
    }

    function eraseHighlight(mark: BookMark) {
        try {
            rendition?.annotations.remove(mark.cfi, 'highlight');
        } catch (e) {
            console.warn('[reader] highlight not drawn', e);
        }
    }

    function openMark(id: string) {
        hlTapped = true;
        editMark = marks.find((mark) => mark.id === id) ?? null;
        if (editMark) panel = 'mark';
    }

    function clearSel() {
        try {
            selContents?.window?.getSelection?.()?.removeAllRanges();
        } catch {}
        pendingSel = null;
    }

    async function addHighlight(color: string) {
        if (!pendingSel) return;
        const { cfi, text } = pendingSel;
        clearSel();
        const existing = marks.find((mark) => mark.kind === 'highlight' && mark.cfi === cfi);
        if (existing) return recolour(existing, color);
        try {
            const mark = await api.bookMarkCreate(olKey, {
                kind: 'highlight',
                cfi,
                color,
                snippet: text,
                chapter: chapter || undefined
            });
            marks = [...marks, mark];
            drawHighlight(mark);
        } catch (e) {
            tellError(e, t('common.save_failed'));
        }
    }

    /** Stores a change of a mark. */
    async function updateMark(mark: BookMark, next: { color?: string; note?: string }): Promise<BookMark | null> {
        try {
            await api.bookMarkUpdate(mark.id, next);
            const updated = { ...mark, ...next };
            marks = marks.map((other) => (other.id === mark.id ? updated : other));
            return updated;
        } catch (e) {
            tellError(e, t('common.save_failed'));
            return null;
        }
    }

    async function recolour(mark: BookMark, color: string) {
        const updated = await updateMark(mark, { color });
        if (!updated) return;
        if (editMark?.id === mark.id) editMark = updated;
        eraseHighlight(mark);
        drawHighlight(updated);
    }

    async function saveNote(mark: BookMark, note: string) {
        if (await updateMark(mark, { note })) panel = null;
    }

    async function deleteMark(mark: BookMark) {
        try {
            await api.bookMarkDelete(mark.id);
            marks = marks.filter((other) => other.id !== mark.id);
            if (mark.kind === 'highlight') eraseHighlight(mark);
            if (panel === 'mark') panel = null;
        } catch (e) {
            tellError(e, t('common.save_failed'));
        }
    }

    async function toggleBookmark() {
        if (!lastCfi) return;
        if (bookmarkHere) return deleteMark(bookmarkHere);
        try {
            const mark = await api.bookMarkCreate(olKey, {
                kind: 'bookmark',
                cfi: lastCfi,
                snippet: [chapter, `${Math.round(percent * 100)}%`].filter(Boolean).join(' · '),
                chapter: chapter || undefined
            });
            marks = [...marks, mark];
        } catch (e) {
            tellError(e, t('common.save_failed'));
        }
    }

    async function loadLocations() {
        // keyed by file version so an edited book gets fresh page positions
        const prefix = `${LOCATIONS_KEY}-${olKey}`;
        const key = detail?.file_version ? `${prefix}-${detail.file_version}` : prefix;
        try {
            const cached = localStorage.getItem(key);
            if (cached) {
                book.locations.load(cached);
            } else {
                await book.locations.generate(LOCATION_CHARS);
                try {
                    for (const k of Object.keys(localStorage)) {
                        if ((k === prefix || k.startsWith(`${prefix}-`)) && k !== key) localStorage.removeItem(k);
                    }
                    localStorage.setItem(key, book.locations.save());
                } catch {}
            }
            if (lastCfi) percent = book.locations.percentageFromCfi(lastCfi) || percent;
        } catch (e) {
            console.error('[reader] locations failed', e);
        }
    }

    async function mountRendition(target: string | undefined) {
        if (!host || !book) return;
        rendition = book.renderTo(host, {
            width: '100%',
            height: '100%',
            ...(settings.flow === 'scrolled'
                ? { flow: 'scrolled-doc' }
                : { spread: 'auto', manager: 'default', flow: 'paginated' })
        });

        applyThemes();

        rendition.on('relocated', (loc: any) => {
            const cfi = loc?.start?.cfi ?? null;
            lastCfi = cfi;
            if (book.locations?.length()) percent = loc?.start?.percentage ?? 0;
            pageInCh = loc?.start?.displayed?.page ?? 0;
            pagesInCh = loc?.start?.displayed?.total ?? 0;
            if (loc?.atEnd && hadFirstRelocate && book.locations?.length()) percent = 1;
            hadFirstRelocate = true;
            curHref = fileOf(loc?.start?.href ?? '');
            chapter = tocLabel(loc?.start?.href ?? '');

            const now = Date.now();
            if (lastTurn) {
                const dt = (now - lastTurn) / 1000;
                if (dt > TURN_SECONDS.min && dt < TURN_SECONDS.max) {
                    change({ spp: Math.round(settings.spp * (1 - TURN_WEIGHT) + dt * TURN_WEIGHT) });
                }
            }
            lastTurn = now;
            resume = null;

            queueSave(cfi, percent);
        });

        rendition.on('keyup', onKey);

        rendition.on('selected', (cfiRange: string, contents: any) => {
            const text = contents?.window?.getSelection?.()?.toString() ?? '';
            if (!text.trim()) return;
            pendingSel = { cfi: cfiRange, text: text.trim().slice(0, SNIPPET_MAX) };
            selContents = contents;
        });

        rendition.on('click', (e: MouseEvent, contents: any) => {
            if (mode !== 'epub') return;
            const sel = contents?.window?.getSelection?.();
            if (sel && !sel.isCollapsed) return;
            if (pendingSel) {
                clearSel();
                return;
            }
            const left = (e.view as any)?.frameElement?.getBoundingClientRect?.()?.left ?? 0;
            const x = left + e.clientX;
            setTimeout(() => {
                if (hlTapped) {
                    hlTapped = false;
                    return;
                }
                onTap(x);
            }, 0);
        });

        await rendition.display(target);
        marks.filter((mark) => mark.kind === 'highlight').forEach(drawHighlight);
    }

    async function remount() {
        if (!rendition) return;
        try {
            rendition.destroy();
        } catch {}
        rendition = null;
        await mountRendition(lastCfi ?? undefined);
    }

    onMount(async () => {
        settings = { ...DEFAULTS, ...loadSettings<Settings>(SETTINGS_KEY) };
        if (!(settings.theme in READER_THEMES)) settings.theme = DEFAULTS.theme;

        api.me().catch(() => goto('/login', { replace: true }));
        const restart = page.url.searchParams.get('restart') === '1';
        const jumpCfi = page.url.searchParams.get('cfi');
        const detailP = api.bookDetail(olKey);
        const marksP = api.bookMarks(olKey).catch(() => [] as BookMark[]);
        const epubP = import('epubjs');
        const fileCtl = new AbortController();
        const fileP = fetch(api.bookFileUrl(olKey), { signal: fileCtl.signal, cache: 'default' }).catch(() => null);

        try {
            detail = await detailP;
        } catch (e) {
            console.error('[reader] detail failed', e);
            fileCtl.abort();
            err = t('common.load_failed');
            loading = false;
            return;
        }

        if (!detail.in_library || detail.book.status !== 'ready') {
            fileCtl.abort();
            err = t('reader.error.no_file');
            loading = false;
            return;
        }

        percent = detail.progress?.percent ?? 0;

        const ext = detail.book.ext ?? '';
        mode = ext === 'epub' ? 'epub' : ext === 'pdf' ? 'pdf' : 'other';
        if (mode !== 'epub') {
            fileCtl.abort();
            loading = false;
            return;
        }

        let bail: ReturnType<typeof setTimeout> | undefined;
        try {
            const deadline = new Promise<never>((_, reject) => {
                bail = setTimeout(() => reject(new Error(OPEN_TIMED_OUT)), OPEN_TIMEOUT_MS);
            });

            const res = await Promise.race([fileP, deadline]);
            if (!res || !res.ok) {
                err = t('reader.error.file');
                return;
            }
            const buf = await Promise.race([readBody(res), deadline]);
            loadPct = 100;

            const mod = await epubP;
            const ePub = (mod as any).default ?? mod;
            EpubCFI = (mod as any).EpubCFI ?? null;
            book = ePub(buf);

            marks = await marksP;

            await Promise.race([book.ready, deadline]);

            book.loaded.navigation
                .then((nav: any) => {
                    const list: TocItem[] = [];
                    const walk = (items: any[], depth: number) => {
                        for (const it of items) {
                            const href = fileOf(it.href ?? '');
                            const label = (it.label ?? '').trim();
                            if (href && label) list.push({ href: it.href, label, depth });
                            if (href && !toc[href]) toc[href] = label;
                            if (it.subitems?.length) walk(it.subitems, depth + 1);
                        }
                    };
                    walk(nav?.toc ?? [], 0);
                    tocList = list;
                    chapter = tocLabel(rendition?.location?.start?.href ?? '');
                })
                .catch(() => {});

            if (!host) {
                err = t('reader.error.file');
                return;
            }
            loading = false;
            await tick();
            const initialCfi = restart ? undefined : (jumpCfi ?? detail.progress?.cfi ?? undefined);
            await Promise.race([mountRendition(initialCfi), deadline]);
            if (restart || jumpCfi) goto(readerHref(olKey), { shallow: true, replace: true, state: {} });
            loadLocations();
        } catch (e) {
            console.error('[reader] epub failed', e);
            fileCtl.abort();
            err = explain(e, t('reader.error.file'));
        } finally {
            clearTimeout(bail);
            loading = false;
        }
    });

    function closePanel() {
        panel = null;
        editMark = null;
    }

    function onKey(e: KeyboardEvent) {
        if (e.key === 'Escape') {
            if (panel) closePanel();
            else if (pendingSel) clearSel();
            else if (fullscreen.active) fullscreen.leave();
            else exit();
            return;
        }
        if (mode !== 'epub' || panel || e.target instanceof HTMLTextAreaElement) return;
        if (e.key === 'ArrowRight' || (e.key === ' ' && !(e.target instanceof HTMLButtonElement))) {
            e.preventDefault();
            next();
        } else if (e.key === 'ArrowLeft') prev();
    }

    function onvisibilitychange() {
        if (document.visibilityState !== 'visible' || Date.now() - lastSync < SYNC_EVERY_MS) return;
        lastSync = Date.now();
        void checkRemote();
    }

    async function checkRemote() {
        if (mode !== 'epub' || loading || err || !rendition || !book?.locations?.length()) return;
        try {
            const d = await api.bookDetail(olKey);
            const srv = d.progress;
            if (!srv?.cfi || srv.cfi === lastCfi) return;
            if (srv.percent - percent <= RESUME_LEAD) return;
            resume = { cfi: srv.cfi, pct: Math.round(srv.percent * 100) };
            clearTimeout(resumeTimer);
            resumeTimer = setTimeout(() => (resume = null), RESUME_OFFER_MS);
        } catch {}
    }

    function acceptResume() {
        if (!resume) return;
        rendition?.display(resume.cfi);
        resume = null;
    }

    function openPlace(place: string) {
        closePanel();
        rendition?.display(place);
    }

    function queueSave(cfi: string | null, pct: number) {
        clearTimeout(saveTimer);
        saveTimer = setTimeout(() => {
            api.bookProgress({ ol_key: olKey, cfi, percent: pct }).catch((e) => {
                console.error('[reader] progress not saved', e);
            });
        }, SAVE_DELAY_MS);
    }

    function next() {
        rendition?.next();
    }
    function prev() {
        rendition?.prev();
    }

    /** Changes settings that only restyle the text. */
    function restyle(next: Partial<Settings>) {
        change(next);
        applyThemes();
    }

    /** Changes settings that need the text laid out again. */
    async function relayout(next: Partial<Settings>) {
        change(next);
        await tick();
        await remount();
    }

    function exit() {
        void goto(bookHref(olKey), { replace: true });
    }

    function onTap(x: number) {
        if (mode !== 'epub' || panel) return;
        if (pendingSel) return clearSel();
        const zone = tapZone(x);
        if (settings.flow === 'scrolled' || zone === 'middle') bars = !bars;
        else if (zone === 'left') prev();
        else next();
    }

    onDestroy(() => {
        clearTimeout(resumeTimer);
        try {
            rendition?.destroy();
        } catch {}
        try {
            book?.destroy();
        } catch {}
    });

    const title = $derived(detail?.book.title ?? t('reader.loading'));
    const margins = $derived(MARGINS[settings.margin]);
    const pagesLeft = $derived(Math.max(0, pagesInCh - pageInCh));
    const minsLeft = $derived(Math.max(1, Math.round((pagesLeft * settings.spp) / 60)));
    const bookmarkHere = $derived(marks.find((mark) => mark.kind === 'bookmark' && mark.cfi === lastCfi));
    const left = $derived.by(() => {
        if (settings.flow !== 'paginated' || pagesInCh <= 1 || pagesLeft === 0) return '';
        return settings.prog === 'time' ? t('reader.left.time', { n: minsLeft }) : plural('reader.left', pagesLeft);
    });
    const sortedMarks = $derived.by(() => {
        if (!EpubCFI) return marks;
        const cmp = new EpubCFI();
        return [...marks].sort((a, b) => {
            try {
                return cmp.compare(a.cfi, b.cfi);
            } catch {
                return 0;
            }
        });
    });
</script>

<svelte:window onkeydown={onKey} />
<svelte:document {onvisibilitychange} />

<ReaderFrame
    {title}
    subtitle={chapter}
    theme={mode === 'epub' ? settings.theme : 'dark'}
    bars={bars || mode !== 'epub'}
    progress={mode === 'epub' ? percent : null}
    loading={loading && (loadPct ? t('reader.loading_share', { n: loadPct }) : true)}
    error={err}
    onBack={exit}
    {onTap}
>
    {#if mode === 'pdf' && !loading && !err}
        <iframe src={api.bookFileUrl(olKey)} {title}></iframe>
    {:else if mode === 'other' && !loading && !err}
        <div class="unsupported">
            <p>{t('reader.unsupported', { format: detail?.book.ext ?? '' })}</p>
            <a class="pw-btn is-go" href={api.bookDownloadUrl(olKey)} download>{t('books.action.download')}</a>
        </div>
    {/if}
    <div
        bind:this={host}
        class="text"
        data-theme={settings.theme}
        class:off={mode !== 'epub' || loading || !!err}
        style:max-width="{margins.width}px"
        style:padding-inline="{margins.pad}px"
    ></div>

    {#snippet tools()}
        {#if mode === 'epub' && !loading}
            <button
                class="pw-tool"
                onclick={toggleBookmark}
                aria-pressed={!!bookmarkHere}
                aria-label={t('reader.bookmark')}
                title={t('reader.bookmark')}
            >
                <Icon name="bookmark" class="w-5 h-5" />
            </button>
            <button
                class="pw-tool"
                onclick={() => (panel = 'contents')}
                aria-label={t('reader.contents')}
                title={t('reader.contents')}
            >
                <Icon name="contents" class="w-5 h-5" />
            </button>
            <button
                class="pw-tool"
                onclick={() => (panel = 'settings')}
                aria-label={t('reader.settings')}
                title={t('reader.settings')}
            >
                <Icon name="type" class="w-5 h-5" />
            </button>
        {/if}
    {/snippet}

    {#snippet bottom()}
        {#if mode === 'epub'}
            <button class="pw-tool" onclick={prev} aria-label={t('reader.previous')} title={t('reader.previous')}>
                <Icon name="chevron-left" class="w-5 h-5" strokeWidth={2} />
            </button>
            <p class="place">
                {Math.round(percent * 100)}%{#if left}<span>&nbsp;· {left}</span>{/if}
            </p>
            <button class="pw-tool" onclick={next} aria-label={t('reader.next')} title={t('reader.next')}>
                <Icon name="chevron-right" class="w-5 h-5" strokeWidth={2} />
            </button>
        {/if}
    {/snippet}

    {#snippet overlay()}
        {#if pendingSel}
            <div class="float">
                <HighlightDots onPick={addHighlight} />
                <button class="pw-tool" onclick={clearSel} aria-label={t('common.cancel')} title={t('common.cancel')}>
                    <Icon name="close" class="w-[18px] h-[18px]" strokeWidth={2} />
                </button>
            </div>
        {:else if resume}
            <div class="float">
                <button class="pw-btn is-go" onclick={acceptResume}>{t('reader.resume', { n: resume.pct })}</button>
            </div>
        {/if}
        {#if panel === 'contents'}
            <FloatPanel title={t('reader.contents')} onClose={closePanel}>
                <BookContents
                    toc={tocList}
                    current={curHref}
                    marks={sortedMarks}
                    onOpen={openPlace}
                    onDelete={deleteMark}
                />
            </FloatPanel>
        {:else if panel === 'mark' && editMark}
            {@const mark = editMark}
            <FloatPanel title={t('reader.highlight')} onClose={closePanel}>
                <MarkEditor
                    {mark}
                    onColour={(colour) => recolour(mark, colour)}
                    onSave={(note) => saveNote(mark, note)}
                    onDelete={() => deleteMark(mark)}
                />
            </FloatPanel>
        {:else if panel === 'settings'}
            <FloatPanel title={t('reader.settings')} onClose={closePanel}>
                <Stepper
                    label={t('reader.font_size')}
                    value={settings.fontSize}
                    unit="%"
                    {...FONT_SIZE}
                    onChange={(fontSize) => restyle({ fontSize })}
                />
                <Segments
                    label={t('reader.theme_label')}
                    options={THEME_OPTIONS}
                    value={settings.theme}
                    onChange={(theme) => restyle({ theme })}
                />
                <Segments
                    label={t('reader.font')}
                    options={FAMILY_OPTIONS}
                    value={settings.family}
                    onChange={(family) => restyle({ family })}
                />
                <Segments
                    label={t('reader.spacing')}
                    options={SPACING_OPTIONS}
                    value={settings.lineHeight}
                    onChange={(lineHeight) => restyle({ lineHeight })}
                />
                <Segments
                    label={t('reader.margin')}
                    options={MARGIN_OPTIONS}
                    value={settings.margin}
                    onChange={(margin) => relayout({ margin })}
                />
                <Segments
                    label={t('reader.mode_label')}
                    options={FLOW_OPTIONS}
                    value={settings.flow}
                    onChange={(flow) => relayout({ flow })}
                />
                <Segments
                    label={t('reader.left.label')}
                    options={LEFT_OPTIONS}
                    value={settings.prog}
                    onChange={(prog) => change({ prog })}
                />
            </FloatPanel>
        {/if}
    {/snippet}
</ReaderFrame>

<style>
    .text {
        position: absolute;
        inset: 0;
        margin: 0 auto;
        padding-block: calc(70px + env(safe-area-inset-top)) calc(74px + env(safe-area-inset-bottom));
    }
    .off {
        visibility: hidden;
    }
    iframe {
        position: absolute;
        inset: calc(58px + env(safe-area-inset-top)) 0 0;
        width: 100%;
        height: calc(100% - 58px - env(safe-area-inset-top));
        border: 0;
    }
    .unsupported {
        display: grid;
        justify-items: center;
        gap: 16px;
        padding: 24px;
        color: var(--pw-fg-soft);
        text-align: center;
    }
    p {
        margin: 0;
    }
    .place {
        flex: 1;
        min-width: 0;
        color: var(--pw-fg);
        font-size: 13.5px;
        font-variant-numeric: tabular-nums;
        font-weight: 600;
        text-align: center;
    }
    .place span {
        color: var(--pw-fg-dim);
        font-weight: 400;
    }
    .float {
        position: absolute;
        z-index: 30;
        bottom: calc(82px + env(safe-area-inset-bottom));
        left: 50%;
        display: flex;
        align-items: center;
        gap: 8px;
        padding: 8px 8px 8px 16px;
        border-radius: 12px;
        background: var(--pw-bg);
        box-shadow:
            0 0 0 1px var(--pw-line),
            0 18px 44px -14px rgb(0 0 0 / 0.55);
        translate: -50%;
        animation: pw-fade-up var(--pw-medium) var(--pw-ease);
    }
    .float:has(.pw-btn) {
        padding: 6px;
    }
    .text :global(g.pw-hl) {
        fill-opacity: 0.35;
        mix-blend-mode: multiply;
    }
    .text[data-theme='dark'] :global(g.pw-hl) {
        fill-opacity: 0.42;
        mix-blend-mode: screen;
    }
</style>

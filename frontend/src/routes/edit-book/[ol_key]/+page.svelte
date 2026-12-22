<script lang="ts">
    import { onDestroy, onMount, tick } from 'svelte';
    import { afterNavigate, beforeNavigate, goto } from '$app/navigation';
    import { page } from '$app/state';
    import { version } from '$app/env';
    import { api, HttpError, type EditBlock, type EditChapter, type EditOutline, type EditSeg } from '#lib/api.ts';
    import { t, plural } from '#lib/i18n.svelte.ts';
    import {
        caretAtEdge,
        cloneSegs,
        normalizeSegs,
        pastedParagraphs,
        plainOf,
        readPara,
        renderPara,
        sameSegs,
        selectionIn,
        setSelection,
        sliceSegs,
        textLength,
        toggleFormat,
        wordsOf
    } from '#lib/editorDom.ts';
    import EditHistory from '#lib/components/EditHistory.svelte';
    import BookEditorsSheet from '#lib/components/BookEditorsSheet.svelte';

    type SaveState = 'idle' | 'pending' | 'saving' | 'saved' | 'error' | 'offline' | 'conflict';

    // One paragraph on screen. `key` stays the same for its whole life on the
    // page; its place in the file (src) changes when paragraphs are split or merged.
    type Item = { key: number; block: EditBlock; cur: EditSeg[]; sep: boolean };
    // `sep` in Item: a scene break sits right before it. In Meta: the same, as last saved.
    type Meta = { src: number | null; saved: EditSeg[] | null; orig: EditSeg[] | null; sep: boolean };
    type Snap = { key: number; block: EditBlock; cur: EditSeg[]; sep: boolean }[];
    type Step =
        | { kind: 'text'; key: number; before: EditSeg[]; after: EditSeg[] }
        | { kind: 'doc'; before: Snap; after: Snap; focusBefore: Focus; focusAfter: Focus };
    type Focus = { key: number; offset: number } | null;

    const olKey = $derived(page.params.ol_key ?? '');
    const SAVE_DELAY = 1200;
    const MAX_WAIT = 10000;

    let outline = $state<EditOutline | null>(null);
    let loadErr = $state('');
    let href = $state('');
    let chapter = $state<EditChapter | null>(null);
    let chapterLoading = $state(false);
    let chapterErr = $state('');
    let items = $state.raw<Item[]>([]);
    let words = $state(0);
    let edited = $state<Set<number>>(new Set());
    let saveState = $state<SaveState>('idle');
    let savedAt = $state<Date | null>(null);
    let note = $state('');
    let historyOpen = $state(false);
    let chaptersOpen = $state(false);
    let canUndo = $state(false);
    let canRedo = $state(false);
    let italicOk = $state(false);
    let boldOk = $state(false);
    let monoOk = $state(false);
    let historyKey = $state(0);
    let accessOpen = $state(false);
    let moreOpen = $state(false);
    let root: HTMLElement | undefined = $state();
    const THEME_KEY = 'pw-edit-theme';
    let theme = $state<'dark' | 'light'>(
        typeof localStorage !== 'undefined' && localStorage.getItem(THEME_KEY) === 'light' ? 'light' : 'dark'
    );

    function toggleTheme() {
        theme = theme === 'dark' ? 'light' : 'dark';
        try {
            localStorage.setItem(THEME_KEY, theme);
        } catch {
            // private mode: the choice lasts until the page closes
        }
    }

    // plain variables: these change on every keystroke and must not re-render paragraphs
    let hash = '';
    let fileCount = 0;
    let meta = new Map<number, Meta>();
    let nodes = new Map<number, HTMLElement>();
    let nextKey = 1;
    let undoStack: Step[] = [];
    let redoStack: Step[] = [];
    let burst: Extract<Step, { kind: 'text' }> | null = null;
    let burstTimer: ReturnType<typeof setTimeout> | undefined;
    let saveTimer: ReturnType<typeof setTimeout> | undefined;
    let retryTimer: ReturnType<typeof setTimeout> | undefined;
    let firstDirtyAt = 0;
    let saving = false;
    let again = false;
    let composing = false;
    let keyHandled = false;
    let noteTimer: ReturnType<typeof setTimeout> | undefined;

    const chapterIdx = $derived(outline?.chapters.findIndex((c) => c.href === href) ?? -1);
    const plainOnly = typeof document !== 'undefined' && supportsPlaintextOnly();

    function supportsPlaintextOnly() {
        const d = document.createElement('div');
        d.contentEditable = 'plaintext-only';
        return d.contentEditable === 'plaintext-only';
    }

    function flash(msg: string) {
        note = msg;
        clearTimeout(noteTimer);
        noteTimer = setTimeout(() => (note = ''), 3500);
    }

    // ------------------------------------------------------------ state helpers

    const posOf = (key: number) => items.findIndex((it) => it.key === key);
    const itemOf = (key: number) => items.find((it) => it.key === key);

    const unsaved = (): Meta => ({ src: null, saved: null, orig: null, sep: false });

    /** Paragraphs and scene breaks are the same, in the same order, as in the file. */
    function sameStructure() {
        return (
            items.length === fileCount &&
            items.every((it, k) => {
                const m = meta.get(it.key);
                return m?.src === k && m.sep === it.sep;
            })
        );
    }

    function textDirty(it: Item) {
        const m = meta.get(it.key);
        return !m || m.src == null || !m.saved || !sameSegs(it.block, it.cur, m.saved);
    }

    function isDirty() {
        return !sameStructure() || items.some(textDirty);
    }

    function snap(): Snap {
        return items.map((it) => ({ key: it.key, block: it.block, cur: cloneSegs(it.cur), sep: it.sep }));
    }

    function newBlock(like: EditBlock): EditBlock {
        return { ...like, i: -1, kind: 'rich', segs: [], sep: false };
    }

    function recount() {
        words = items.reduce((n, it) => n + wordsOf(it.cur), 0);
        const e = new Set<number>();
        for (const it of items) {
            const m = meta.get(it.key);
            if (!m?.orig || !sameSegs(it.block, it.cur, m.orig)) e.add(it.key);
        }
        if (e.size !== edited.size || [...e].some((k) => !edited.has(k))) edited = e;
    }

    // ------------------------------------------------------------ loading

    // ?debug=1 shows a panel with what the phone reports when the toolbar is tapped.
    const debug = typeof location !== 'undefined' && new URLSearchParams(location.search).has('debug');
    let dbgLines = $state<string[]>([]);
    let dbgCaret = $state('none');
    function dlog(s: string) {
        if (!debug) return;
        dbgLines = [`${new Date().toTimeString().slice(0, 8)} ${s}`, ...dbgLines].slice(0, 14);
    }
    function dbgWhat(el: EventTarget | null): string {
        if (!(el instanceof Element)) return String(el);
        const b = el.closest('button');
        if (b) return `button "${b.getAttribute('aria-label') ?? b.textContent?.trim()}"${b.disabled ? ' DISABLED' : ''}`;
        const p = el.closest('[contenteditable]');
        if (p) return 'paragraph';
        return `${el.tagName.toLowerCase()}.${[...el.classList].join('.')}`;
    }
    const dbgEnv = debug
        ? `v ${version} | ${
              window.matchMedia('(display-mode: standalone)').matches ? 'home-screen app' : 'browser'
          } | ${innerWidth}x${innerHeight} | ${navigator.userAgent.replace(/^Mozilla\/5\.0 /, '').slice(0, 110)}`
        : '';
    if (debug) {
        for (const ty of ['touchstart', 'touchend', 'click']) {
            document.addEventListener(ty, (e) => {
                const top = e.target instanceof Element && e.target.closest('.pw-ed-bar');
                if (ty === 'click' || top) dlog(`${ty} on ${dbgWhat(e.target)}`);
            }, true);
        }
    }

    // On a phone the keyboard covers the bottom of the screen and iOS scrolls the page up to
    // show the caret, which takes the toolbar at the top out of view. While a paragraph is being
    // edited on a narrow screen, the editing buttons float on the bottom edge of what is visible,
    // which is just above the keyboard.
    let toolsTop = $state<number | null>(null);
    let dbgVv = $state('');
    function placeTools() {
        const vv = window.visualViewport;
        const el = document.activeElement;
        const editing = el instanceof HTMLElement && el.isContentEditable && !!root?.contains(el);
        const narrow = window.matchMedia('(max-width: 640px)').matches;
        toolsTop = vv && editing && narrow ? Math.round(vv.offsetTop + vv.height - 46) : null;
        if (debug && vv) {
            dbgVv = `view ${Math.round(vv.width)}x${Math.round(vv.height)} at ${Math.round(vv.offsetTop)} | page ${document.documentElement.clientHeight} | tools ${toolsTop ?? 'top bar'}`;
        }
    }
    function placeToolsSoon() {
        setTimeout(placeTools, 0);
    }

    onMount(async () => {
        window.visualViewport?.addEventListener('resize', placeTools);
        window.visualViewport?.addEventListener('scroll', placeTools);
        document.addEventListener('focusin', placeTools);
        document.addEventListener('focusout', placeToolsSoon);
        try {
            await api.me();
        } catch {
            goto('/login', { replace: true });
            return;
        }
        try {
            outline = await api.bookEditOutline(olKey);
        } catch (e) {
            loadErr = e instanceof HttpError && e.status === 403 ? t('edit.access.none') : t('edit.load_failed');
            return;
        }
        const want = page.url.searchParams.get('ch');
        const first =
            outline.chapters.find((c) => c.href === want && c.editable) ??
            outline.chapters.find((c) => c.editable && c.words > 0) ??
            outline.chapters.find((c) => c.editable);
        if (first) await openChapter(first.href);
        window.addEventListener('beforeunload', onBeforeUnload);
        window.addEventListener('online', onOnline);
    });

    onDestroy(() => {
        clearTimeout(saveTimer);
        clearTimeout(retryTimer);
        clearTimeout(burstTimer);
        clearTimeout(noteTimer);
        if (typeof window !== 'undefined') {
            window.removeEventListener('beforeunload', onBeforeUnload);
            window.removeEventListener('online', onOnline);
            window.visualViewport?.removeEventListener('resize', placeTools);
            window.visualViewport?.removeEventListener('scroll', placeTools);
            document.removeEventListener('focusin', placeTools);
            document.removeEventListener('focusout', placeToolsSoon);
        }
    });

    beforeNavigate(() => {
        if (isDirty()) void save();
    });

    // The back arrow returns to the book page. When the editor was opened from that
    // page, step back in history instead of pushing a second copy of it, so the book
    // page's own back button then leaves the book instead of landing on it again.
    let cameFromBook = false;
    let entered = false;
    afterNavigate(({ from }) => {
        if (entered) return;
        entered = true;
        cameFromBook = from?.url.pathname === `/book/${olKey}`;
    });

    function backToBook(e: MouseEvent) {
        if (e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
        e.preventDefault();
        if (cameFromBook) history.back();
        else void goto(`/book/${olKey}`, { replace: true });
    }

    function onBeforeUnload(e: BeforeUnloadEvent) {
        if (isDirty() || saving) {
            writeDraft();
            e.preventDefault();
        }
    }

    function onOnline() {
        if (isDirty()) void save();
    }

    const draftKey = (h: string) => `pw-edit-draft2:${olKey}:${h}`;

    function writeDraft() {
        if (!href) return;
        try {
            if (!isDirty()) {
                localStorage.removeItem(draftKey(href));
                return;
            }
            const doc = items.map((it) => ({
                src: meta.get(it.key)?.src ?? null,
                block: it.block,
                cur: it.cur,
                sep: it.sep
            }));
            localStorage.setItem(draftKey(href), JSON.stringify({ hash, doc }));
        } catch {}
    }

    type DraftItem = { src: number | null; block: EditBlock; cur: EditSeg[]; sep?: boolean };

    function readDraft(h: string, base: string): DraftItem[] | null {
        try {
            const raw = localStorage.getItem(draftKey(h));
            if (!raw) return null;
            const d = JSON.parse(raw);
            if (d.hash !== base || !Array.isArray(d.doc)) {
                localStorage.removeItem(draftKey(h));
                return null;
            }
            return d.doc;
        } catch {
            return null;
        }
    }

    async function openChapter(next: string) {
        if (next === href && chapter) {
            chaptersOpen = false;
            return;
        }
        await flush();
        chaptersOpen = false;
        chapterLoading = true;
        chapterErr = '';
        try {
            const ch = await api.bookEditChapter(olKey, next);
            href = next;
            nodes = new Map();
            meta = new Map();
            hash = ch.hash;
            fileCount = ch.blocks.length;
            undoStack = [];
            redoStack = [];
            burst = null;
            canUndo = canRedo = false;
            const list: Item[] = ch.blocks.map((b) => {
                const key = nextKey++;
                meta.set(key, { src: b.i, saved: cloneSegs(b.segs), orig: cloneSegs(b.segs), sep: !!b.sep });
                return { key, block: b, cur: cloneSegs(b.segs), sep: !!b.sep };
            });
            const draft = readDraft(next, ch.hash);
            if (draft && draft.length) {
                const bySrc = new Map(list.map((it) => [meta.get(it.key)!.src, it]));
                items = draft.map((d) => {
                    const known = d.src != null ? bySrc.get(d.src) : undefined;
                    if (known) return { ...known, cur: d.cur, sep: d.sep ?? known.sep };
                    const key = nextKey++;
                    meta.set(key, unsaved());
                    return { key, block: d.block, cur: d.cur, sep: !!d.sep };
                });
                if (isDirty()) flash(t('edit.restored_draft'));
            } else {
                items = list;
            }
            chapter = ch;
            recount();
            saveState = isDirty() ? 'pending' : 'idle';
            const url = new URL(location.href);
            url.searchParams.set('ch', next);
            history.replaceState(history.state, '', url.pathname + url.search);
            await tick();
            root?.scrollTo({ top: 0 });
            if (isDirty()) scheduleSave();
        } catch (e) {
            chapterErr = (e as Error).message || t('edit.load_failed');
        } finally {
            chapterLoading = false;
        }
    }

    async function reloadChapter() {
        const h = href;
        try {
            localStorage.removeItem(draftKey(h));
        } catch {}
        items = [];
        href = '';
        chapter = null;
        await openChapter(h);
    }

    // ------------------------------------------------------------ paragraphs

    function para(node: HTMLElement, it: Item) {
        nodes.set(it.key, node);
        renderPara(node, it.cur);
        return {
            destroy() {
                if (nodes.get(it.key) === node) nodes.delete(it.key);
            }
        };
    }

    function keyOf(target: EventTarget | Node | null): number | null {
        const n = target as Node | null;
        const el = (n && n.nodeType !== 1 ? n.parentElement : (n as HTMLElement | null))?.closest?.(
            '[data-key]'
        ) as HTMLElement | null;
        return el ? Number(el.dataset.key) : null;
    }

    function changed(key: number) {
        recount();
        if (isDirty()) {
            saveState = 'pending';
            scheduleSave();
        } else if (saveState === 'pending') {
            saveState = 'saved';
        }
        writeDraft();
        void key;
    }

    function openBurst(key: number) {
        if (burst && burst.key === key) return;
        closeBurst();
        const it = itemOf(key);
        if (!it) return;
        burst = { kind: 'text', key, before: cloneSegs(it.cur), after: cloneSegs(it.cur) };
    }

    function closeBurst() {
        clearTimeout(burstTimer);
        const it = burst ? itemOf(burst.key) : null;
        if (burst && it && !sameSegs(it.block, burst.before, burst.after)) pushStep(burst);
        burst = null;
        canUndo = undoStack.length > 0;
        canRedo = redoStack.length > 0;
    }

    function pushStep(s: Step) {
        undoStack.push(s);
        if (undoStack.length > 300) undoStack.shift();
        redoStack = [];
        canUndo = true;
        canRedo = false;
    }

    function onBeforeInput(e: InputEvent) {
        const key = keyOf(e.target);
        if (key == null) return;
        switch (e.inputType) {
            case 'insertParagraph':
            case 'insertLineBreak':
                e.preventDefault();
                // Android keyboards skip keydown for Enter, so split here
                if (!keyHandled) split(key, false);
                keyHandled = false;
                return;
            case 'deleteContentBackward':
            case 'deleteContentForward': {
                if (keyHandled) {
                    e.preventDefault();
                    keyHandled = false;
                    return;
                }
                const node = nodes.get(key);
                const off = node ? selectionIn(node) : null;
                const it = itemOf(key);
                if (it && off && off.start === off.end) {
                    if (e.inputType === 'deleteContentBackward' && off.start === 0 && merge(key, -1)) {
                        e.preventDefault();
                        return;
                    }
                    if (e.inputType === 'deleteContentForward' && off.start >= textLength(it.cur) && merge(key, 1)) {
                        e.preventDefault();
                        return;
                    }
                }
                break;
            }
            case 'historyUndo':
                e.preventDefault();
                undo();
                return;
            case 'historyRedo':
                e.preventDefault();
                redo();
                return;
            case 'formatItalic':
            case 'formatBold':
                e.preventDefault();
                format(e.inputType === 'formatItalic' ? 'i' : 'b');
                return;
        }
        if (e.inputType.startsWith('format')) {
            e.preventDefault();
            return;
        }
        openBurst(key);
    }

    function onInput(e: Event) {
        const key = keyOf(e.target);
        if (key == null || composing) return;
        readBack(key);
    }

    function readBack(key: number) {
        const node = nodes.get(key);
        const it = itemOf(key);
        if (!node || !it) return;
        if (!burst || burst.key !== key) openBurst(key);
        it.cur = readPara(node, it.block, it.cur);
        if (burst) burst.after = cloneSegs(it.cur);
        clearTimeout(burstTimer);
        burstTimer = setTimeout(closeBurst, 900);
        canUndo = true;
        changed(key);
    }

    function onCompositionStart() {
        composing = true;
    }

    function onCompositionEnd(e: CompositionEvent) {
        composing = false;
        const key = keyOf(e.target);
        if (key != null) readBack(key);
    }

    /** Paste keeps paragraphs: the first pasted paragraph goes in at the caret, each further
     *  one becomes a paragraph of its own, and the text after the caret ends up after the last.
     *  Italics, bold and monospace come along when the copied content had them. */
    function onPaste(e: ClipboardEvent) {
        const key = keyOf(e.target);
        const it = key != null ? itemOf(key) : null;
        if (key == null || !it) return;
        e.preventDefault();
        const text = e.clipboardData?.getData('text/plain') ?? '';
        const node = nodes.get(key);
        const off = node ? selectionIn(node) : null;
        if (it.block.fx.pre || !editable(it) || !node || !off) {
            openBurst(key);
            document.execCommand('insertText', false, it.block.fx.pre ? text : text.replace(/\s*[\r\n]+\s*/g, ' '));
            return;
        }
        const paras = pastedParagraphs(e.clipboardData?.getData('text/html') ?? '', text);
        if (!paras.length) return;
        closeBurst();
        const head = sliceSegs(it.cur, 0, off.start);
        const tail = sliceSegs(it.cur, off.end);
        const lastLen = textLength(paras[paras.length - 1]);
        if (paras.length === 1) {
            const before = cloneSegs(it.cur);
            it.cur = normalizeSegs([...head, ...paras[0], ...tail]);
            renderPara(node, it.cur);
            setSelection(node, textLength(head) + lastLen);
            pushStep({ kind: 'text', key, before, after: cloneSegs(it.cur) });
            changed(key);
            return;
        }
        const before = snap();
        it.cur = normalizeSegs([...head, ...paras[0]]);
        const fresh: Item[] = paras.slice(1).map((p, k, all) => ({
            key: nextKey++,
            block: newBlock(it.block),
            cur: normalizeSegs(k === all.length - 1 ? [...p, ...tail] : p),
            sep: false
        }));
        for (const f of fresh) meta.set(f.key, unsaved());
        const pos = posOf(key);
        items = [...items.slice(0, pos + 1), ...fresh, ...items.slice(pos + 1)];
        renderPara(node, it.cur);
        const last = fresh[fresh.length - 1];
        tick().then(() => focusAt(last.key, lastLen));
        pushStep({
            kind: 'doc',
            before,
            after: snap(),
            focusBefore: { key, offset: off.start },
            focusAfter: { key: last.key, offset: lastLen }
        });
        changed(key);
    }

    function onDrop(e: DragEvent) {
        e.preventDefault();
    }

    function focusAt(key: number, offset: number) {
        const node = nodes.get(key);
        if (!node) return;
        node.focus();
        setSelection(node, offset);
        node.scrollIntoView({ block: 'nearest' });
    }

    function neighbour(key: number, dir: 1 | -1): Item | null {
        return items[posOf(key) + dir] ?? null;
    }

    // ------------------------------------------------------------ structure

    function editable(it: Item) {
        return it.block.kind === 'rich';
    }

    /** Enter: cut the paragraph at the caret into two. Shift+Enter: line break. */
    function split(key: number, lineBreak: boolean) {
        const it = itemOf(key);
        const node = nodes.get(key);
        if (!it || !node) return;
        if (!editable(it)) {
            flash(t('edit.fixed_format'));
            return;
        }
        const off = selectionIn(node) ?? { start: textLength(it.cur), end: textLength(it.cur) };
        closeBurst();
        if (lineBreak) {
            const before = cloneSegs(it.cur);
            const mid: EditSeg = it.block.fx.pre ? { t: '\n' } : { t: '', br: true };
            it.cur = normalizeSegs([...sliceSegs(it.cur, 0, off.start), mid, ...sliceSegs(it.cur, off.end)]);
            renderPara(node, it.cur);
            setSelection(node, off.start + 1);
            pushStep({ kind: 'text', key, before, after: cloneSegs(it.cur) });
            changed(key);
            return;
        }
        cutInTwo(it, node, off.start, off.end, false);
    }

    /** Text after `end` moves to a new paragraph, with a scene break in between if `sep`.
     *  Anything from `start` to `end` goes. */
    function cutInTwo(it: Item, node: HTMLElement, start: number, end: number, sep: boolean) {
        const before = snap();
        const right = sliceSegs(it.cur, end);
        it.cur = sliceSegs(it.cur, 0, start);
        const fresh: Item = { key: nextKey++, block: newBlock(it.block), cur: right, sep };
        meta.set(fresh.key, unsaved());
        const pos = posOf(it.key);
        items = [...items.slice(0, pos + 1), fresh, ...items.slice(pos + 1)];
        renderPara(node, it.cur);
        tick().then(() => focusAt(fresh.key, 0));
        pushStep({
            kind: 'doc',
            before,
            after: snap(),
            focusBefore: { key: it.key, offset: start },
            focusAfter: { key: fresh.key, offset: 0 }
        });
        changed(it.key);
    }

    /** Put in or take out the scene break before a paragraph. */
    function setBreak(key: number, sep: boolean, focusBefore: Focus, focusAfter: Focus) {
        closeBurst();
        const before = snap();
        items = items.map((x) => (x.key === key ? { ...x, sep } : x));
        pushStep({ kind: 'doc', before, after: snap(), focusBefore, focusAfter });
        changed(key);
    }

    // the same tags as BREAK_OK in epub_edit.rs
    const takesBreak = (it: Item) => /^(p|div|pre|blockquote|h[1-6])$/.test(it.block.tag);

    /** Scene break at the caret: before the paragraph when the caret is at its start, after
     *  it when at its end, otherwise the paragraph is cut in two around the break. Only
     *  letters and digits count, so a caret next to a quote mark or the full stop is at
     *  the edge too. */
    function sceneBreak() {
        const at = caretOrLast();
        const it = at ? itemOf(at.key) : null;
        const node = it ? nodes.get(it.key) : null;
        if (!at || !it || !node) {
            flash(t('edit.hint'));
            return;
        }
        const text = plainOf(it.cur);
        const caret = Math.min(at.end, textLength(it.cur));
        const word = /[\p{L}\p{N}]/u;
        const atStart = !word.test(text.slice(0, caret));
        const atEnd = !atStart && !word.test(text.slice(caret));
        const next = neighbour(it.key, 1);
        const target = atStart ? it : atEnd ? next : null;
        if (!takesBreak(target ?? it) || (atStart && posOf(it.key) === 0)) {
            flash(t('edit.scene_break_where'));
            return;
        }
        if (target) {
            const after = { key: target.key, offset: 0 };
            if (!target.sep) setBreak(target.key, true, { key: it.key, offset: caret }, after);
            tick().then(() => focusAt(after.key, after.offset));
            return;
        }
        if (!editable(it)) {
            flash(t('edit.fixed_format'));
            return;
        }
        closeBurst();
        const cut = atEnd ? textLength(it.cur) : caret;
        cutInTwo(it, node, cut, cut, true);
    }

    /** Join a paragraph with the one before (dir -1) or after (dir 1). A scene break
     *  between the two goes first, and the paragraphs stay apart. */
    function merge(key: number, dir: 1 | -1): boolean {
        const it = itemOf(key);
        const other = neighbour(key, dir);
        if (!it || !other) return false;
        const [keep, drop] = dir === -1 ? [other, it] : [it, other];
        if (drop.sep) {
            const caret = { key, offset: dir === -1 ? 0 : textLength(it.cur) };
            setBreak(drop.key, false, caret, caret);
            return true;
        }
        if (!editable(keep) || !editable(drop)) {
            flash(t('edit.fixed_format'));
            return true;
        }
        closeBurst();
        const before = snap();
        const at = textLength(keep.cur);
        keep.cur = normalizeSegs([...keep.cur, ...drop.cur]);
        items = items.filter((x) => x.key !== drop.key);
        const node = nodes.get(keep.key);
        if (node) renderPara(node, keep.cur);
        tick().then(() => focusAt(keep.key, at));
        pushStep({
            kind: 'doc',
            before,
            after: snap(),
            focusBefore: { key, offset: dir === -1 ? 0 : at },
            focusAfter: { key: keep.key, offset: at }
        });
        changed(keep.key);
        return true;
    }

    async function applySnap(s: Snap, focus: Focus) {
        items = s.map((x) => ({ key: x.key, block: x.block, cur: cloneSegs(x.cur), sep: x.sep }));
        for (const x of items) if (!meta.has(x.key)) meta.set(x.key, unsaved());
        await tick();
        for (const x of items) {
            const node = nodes.get(x.key);
            if (node) renderPara(node, x.cur);
        }
        if (focus) focusAt(focus.key, focus.offset);
        changed(focus?.key ?? 0);
    }

    // ------------------------------------------------------------ keys

    function onKeydown(e: KeyboardEvent) {
        const key = keyOf(e.target);
        if (key == null) return;
        keyHandled = false;
        const mod = e.ctrlKey || e.metaKey;
        const k = e.key.toLowerCase();
        if (mod && k === 'z') {
            e.preventDefault();
            if (e.shiftKey) redo();
            else undo();
            return;
        }
        if (mod && k === 'y') {
            e.preventDefault();
            redo();
            return;
        }
        if (mod && (k === 'i' || k === 'b')) {
            e.preventDefault();
            format(k as 'i' | 'b');
            return;
        }
        if (mod && k === 's') {
            e.preventDefault();
            void save();
            return;
        }
        if (e.isComposing || e.keyCode === 229 || e.altKey || mod) return;
        const node = nodes.get(key)!;
        const it = itemOf(key)!;
        if (e.key === 'Enter') {
            e.preventDefault();
            keyHandled = true;
            split(key, e.shiftKey);
            return;
        }
        const off = selectionIn(node);
        if (!off || off.start !== off.end) return;
        const len = textLength(it.cur);
        if (e.key === 'Backspace' && off.start === 0) {
            if (merge(key, -1)) {
                e.preventDefault();
                keyHandled = true;
            }
            return;
        }
        if (e.key === 'Delete' && off.start >= len) {
            if (merge(key, 1)) {
                e.preventDefault();
                keyHandled = true;
            }
            return;
        }
        if (e.shiftKey) return;
        if ((e.key === 'ArrowDown' && caretAtEdge(node, 'bottom')) || (e.key === 'ArrowRight' && off.start >= len)) {
            const n = neighbour(key, 1);
            if (n) {
                e.preventDefault();
                focusAt(n.key, 0);
            }
        } else if ((e.key === 'ArrowUp' && caretAtEdge(node, 'top')) || (e.key === 'ArrowLeft' && off.start === 0)) {
            const n = neighbour(key, -1);
            if (n) {
                e.preventDefault();
                focusAt(n.key, textLength(n.cur));
            }
        }
    }

    function selectedKey(): number | null {
        const sel = document.getSelection();
        return sel?.anchorNode ? keyOf(sel.anchorNode) : null;
    }

    /** Where the caret or selection last was inside a paragraph. A phone drops the selection
     *  when a toolbar button is tapped, so the format buttons act on this one. */
    let lastSel: { key: number; start: number; end: number } | null = null;

    function onSelectionChange() {
        const key = selectedKey();
        const node = key != null ? nodes.get(key) : undefined;
        const off = node ? selectionIn(node) : null;
        if (key != null && off) lastSel = { key, start: off.start, end: off.end };
        if (debug) dbgCaret = lastSel ? `paragraph ${lastSel.key}, ${lastSel.start}-${lastSel.end}` : 'none';
        const last = lastSel ? itemOf(lastSel.key) : null;
        const ok = !!last && editable(last);
        italicOk = ok && !last!.block.fx.i;
        boldOk = ok && !last!.block.fx.b;
        monoOk = ok && !last!.block.fx.m;
        placeTools();
    }

    /** The word around a caret, as [start, end) offsets into the paragraph's text. A caret just
     *  after closing punctuation or a space (where a phone often puts it) takes the word to its
     *  left. */
    function wordAt(text: string, pos: number): [number, number] {
        const w = /[\p{L}\p{N}'’-]/u;
        let at = pos;
        for (let n = 0; n < 3 && at > 0 && !w.test(text[at - 1]) && !w.test(text[at] ?? '') && text[at - 1] !== '\n'; n++) at--;
        let a = at;
        let b = at;
        while (a > 0 && w.test(text[a - 1])) a--;
        while (b < text.length && w.test(text[b])) b++;
        return [a, b];
    }

    /** Toggle italic, bold or the log-line font ('m') on the selection. With only a caret,
     *  italic and bold take the word under it and the log-line font takes the whole paragraph,
     *  since a log line is a paragraph of its own. */
    function format(mark: 'i' | 'b' | 'm') {
        const liveKey = selectedKey();
        const liveNode = liveKey != null ? nodes.get(liveKey) : undefined;
        const live = liveNode ? selectionIn(liveNode) : null;
        const at = liveKey != null && live ? { key: liveKey, start: live.start, end: live.end } : lastSel;
        dlog(`format ${mark}: live ${live ? `${live.start}-${live.end}` : 'none'}, using ${at ? `${at.start}-${at.end}` : 'nothing'}`);
        if (!at) {
            flash(t('edit.hint'));
            return;
        }
        const key = at.key;
        const it = itemOf(key);
        const node = nodes.get(key);
        if (!it || !node) return dlog('format: paragraph gone');
        if (!editable(it) || it.block.fx[mark]) {
            dlog(`format: fixed (kind ${it.block.kind})`);
            flash(t('edit.fixed_format'));
            return;
        }
        let [start, end] = [at.start, at.end];
        if (start === end) [start, end] = mark === 'm' ? [0, textLength(it.cur)] : wordAt(plainOf(it.cur), start);
        if (end <= start) return dlog('format: no word at the caret');
        closeBurst();
        const before = cloneSegs(it.cur);
        it.cur = toggleFormat(it.cur, start, end, mark);
        dlog(`format ${mark}: applied ${start}-${end}`);
        renderPara(node, it.cur);
        setSelection(node, at.start, at.end);
        pushStep({ kind: 'text', key, before, after: cloneSegs(it.cur) });
        changed(key);
    }

    /** A tap on an editing button. Run the action on the finger lift and cancel the tap, so
     *  the phone neither clears the selection in the text nor sends a click afterwards
     *  (iPhones can drop that click, or move focus out of the paragraph first). */
    function tapped(e: TouchEvent, action: () => void) {
        e.preventDefault();
        if ((e.currentTarget as HTMLButtonElement).disabled) return;
        action();
    }

    function caretOrLast() {
        const key = selectedKey();
        const node = key != null ? nodes.get(key) : undefined;
        const live = node ? selectionIn(node) : null;
        return key != null && live ? { key, start: live.start, end: live.end } : lastSel;
    }

    /** The same as Enter and Shift+Enter, for touch screens. */
    function toolbarBreak(lineBreak: boolean) {
        const at = caretOrLast();
        const node = at ? nodes.get(at.key) : undefined;
        if (!at || !node) {
            flash(t('edit.hint'));
            return;
        }
        node.focus();
        setSelection(node, at.start, at.end);
        split(at.key, lineBreak);
    }

    function pick(action: () => void) {
        moreOpen = false;
        action();
    }

    function closeMore(e: Event) {
        if (!moreOpen) return;
        if (e instanceof KeyboardEvent ? e.key === 'Escape' : !(e.target as Element).closest?.('.pw-ed-more')) {
            moreOpen = false;
        }
    }

    function applyText(key: number, segs: EditSeg[]) {
        const it = itemOf(key);
        if (!it) return;
        it.cur = cloneSegs(segs);
        const node = nodes.get(key);
        if (node) {
            renderPara(node, it.cur);
            focusAt(key, textLength(it.cur));
        }
        changed(key);
    }

    function undo() {
        closeBurst();
        const s = undoStack.pop();
        if (!s) return;
        redoStack.push(s);
        if (s.kind === 'text') applyText(s.key, s.before);
        else void applySnap(s.before, s.focusBefore);
        canUndo = undoStack.length > 0;
        canRedo = true;
    }

    function redo() {
        closeBurst();
        const s = redoStack.pop();
        if (!s) return;
        undoStack.push(s);
        if (s.kind === 'text') applyText(s.key, s.after);
        else void applySnap(s.after, s.focusAfter);
        canUndo = true;
        canRedo = redoStack.length > 0;
    }

    // ------------------------------------------------------------ saving

    function scheduleSave() {
        clearTimeout(saveTimer);
        if (!firstDirtyAt) firstDirtyAt = Date.now();
        const wait = Math.max(0, Math.min(SAVE_DELAY, MAX_WAIT - (Date.now() - firstDirtyAt)));
        saveTimer = setTimeout(() => void save(), wait);
    }

    async function flush() {
        clearTimeout(saveTimer);
        closeBurst();
        if (items.length && isDirty()) await save();
        while (saving) await new Promise((r) => setTimeout(r, 60));
    }

    function templateFor(pos: number): number | null {
        for (let k = pos - 1; k >= 0; k--) {
            const s = meta.get(items[k].key)?.src;
            if (s != null && items[k].block.kind === 'rich') return s;
        }
        for (let k = pos + 1; k < items.length; k++) {
            const s = meta.get(items[k].key)?.src;
            if (s != null && items[k].block.kind === 'rich') return s;
        }
        return null;
    }

    async function save() {
        clearTimeout(saveTimer);
        clearTimeout(retryTimer);
        if (!href || saveState === 'conflict' || !isDirty()) return;
        if (saving) {
            again = true;
            return;
        }
        saving = true;
        firstDirtyAt = 0;
        const sentHref = href;
        const structural = !sameStructure();
        const sent = items.map((it) => ({ key: it.key, segs: cloneSegs(it.cur) }));
        const body = structural
            ? {
                  href: sentHref,
                  base: hash,
                  doc: items.map((it, pos) => {
                      const src = meta.get(it.key)?.src ?? null;
                      return { src, tpl: src ?? templateFor(pos), segs: cloneSegs(it.cur), sep: it.sep };
                  })
              }
            : {
                  href: sentHref,
                  base: hash,
                  paras: items.filter(textDirty).map((it) => ({ i: meta.get(it.key)!.src!, segs: cloneSegs(it.cur) }))
              };
        saveState = 'saving';
        try {
            const res = await api.bookEditSave(olKey, body);
            if (sentHref !== href) return;
            hash = res.hash;
            if (structural && res.blocks) {
                const sentKeys = new Set(sent.map((s) => s.key));
                for (const [k, m] of meta) if (!sentKeys.has(k)) m.src = null;
                sent.forEach((s, k) => {
                    const m = meta.get(s.key) ?? unsaved();
                    m.src = k;
                    m.sep = !!res.blocks![k].sep;
                    m.saved = cloneSegs(res.blocks![k].segs);
                    meta.set(s.key, m);
                });
                fileCount = res.blocks.length;
                const byKey = new Map(sent.map((s, k) => [s.key, res.blocks![k]]));
                items = items.map((it) => {
                    const b = byKey.get(it.key);
                    return b ? { ...it, block: b } : it;
                });
            } else {
                for (const s of sent) {
                    const m = meta.get(s.key);
                    if (m && m.src != null) m.saved = s.segs;
                }
            }
            savedAt = new Date(res.saved_at);
            saveState = isDirty() ? 'pending' : 'saved';
            if (res.changed || res.revision === null) historyKey++;
            recount();
            writeDraft();
            if (isDirty()) scheduleSave();
        } catch (e) {
            if (e instanceof HttpError && e.status === 409) {
                saveState = 'conflict';
                writeDraft();
            } else if (e instanceof HttpError && e.status === 422) {
                saveState = 'error';
                flash(e.message);
            } else {
                saveState = navigator.onLine ? 'error' : 'offline';
                retryTimer = setTimeout(() => void save(), 4000);
            }
        } finally {
            saving = false;
            if (again) {
                again = false;
                if (isDirty()) scheduleSave();
            }
        }
    }

    function stateLabel(s: SaveState): string {
        switch (s) {
            case 'saving':
                return t('edit.state.saving');
            case 'pending':
                return t('edit.state.pending');
            case 'saved':
                return t('edit.state.saved');
            case 'error':
                return t('edit.state.error');
            case 'offline':
                return t('edit.state.offline');
            case 'conflict':
                return t('edit.state.conflict');
            default:
                return '';
        }
    }

    function clock(d: Date | null) {
        if (!d) return '';
        return d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
    }

    async function afterRestore() {
        const h = href;
        try {
            localStorage.removeItem(draftKey(h));
        } catch {}
        items = [];
        href = '';
        chapter = null;
        try {
            outline = await api.bookEditOutline(olKey);
        } catch {}
        await openChapter(h);
    }

    function isHeading(b: EditBlock) {
        return /^h[1-6]$/.test(b.tag);
    }

    function chunkClass(b: EditBlock) {
        return [
            'pw-ed-para',
            isHeading(b) ? 'is-heading' : '',
            b.fx.m ? 'is-mono' : '',
            b.fx.pre ? 'is-pre' : '',
            b.fx.i ? 'is-italic' : '',
            b.fx.b ? 'is-bold' : '',
            b.tag === 'blockquote' ? 'is-quote' : '',
            b.tag === 'li' ? 'is-li' : ''
        ]
            .filter(Boolean)
            .join(' ');
    }
</script>

<svelte:head><title>{outline ? `${outline.title} - edit` : 'edit'} - pleasewatch</title></svelte:head>
<svelte:document onselectionchange={onSelectionChange} onpointerdown={closeMore} onkeydown={closeMore} />

<div class="pw-ed" class:history-open={historyOpen} data-theme={theme} bind:this={root}>
    <header class="pw-ed-bar" class:tools-afloat={toolsTop != null}>
        <a class="pw-ed-icon" href={`/book/${olKey}`} onclick={backToBook} aria-label={t('edit.back')} title={t('edit.back')}>
            <svg
                width="18"
                height="18"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"><polyline points="15 18 9 12 15 6" /></svg
            >
        </a>
        <button class="pw-ed-where" onclick={() => (chaptersOpen = !chaptersOpen)} aria-expanded={chaptersOpen}>
            <span class="pw-ed-book">{outline?.title ?? ''}</span>
            <span class="pw-ed-chapter">{chapter?.title ?? ''}</span>
            <svg
                class="pw-ed-caret"
                width="14"
                height="14"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"><polyline points="6 9 12 15 18 9" /></svg
            >
        </button>

        <div class="pw-ed-tools" class:is-hidden={!outline}>
            <span class="pw-ed-state" data-state={saveState} aria-live="polite">
                {#if saveState === 'saved' && savedAt}
                    {t('edit.state.saved')} {clock(savedAt)}
                {:else}
                    {stateLabel(saveState)}
                {/if}
            </span>
            {#if saveState === 'conflict'}
                <button class="pw-ed-text-btn" onclick={reloadChapter}>{t('edit.reload')}</button>
            {/if}
            <div
                class="pw-ed-edit-tools"
                class:is-afloat={toolsTop != null}
                style:top={toolsTop != null ? `${toolsTop}px` : null}
            >
                <button
                    class="pw-ed-icon"
                    onmousedown={(e) => e.preventDefault()}
                    ontouchend={(e) => tapped(e, () => toolbarBreak(false))}
                    onclick={() => toolbarBreak(false)}
                    aria-label={t('edit.new_paragraph')}
                    title={`${t('edit.new_paragraph')} (Enter)`}
                >
                    <svg
                        width="16"
                        height="16"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                        ><path d="M13 4v16" /><path d="M17 4v16" /><path d="M19 4H9.5a4.5 4.5 0 0 0 0 9H13" /></svg
                    >
                </button>
                <button
                    class="pw-ed-icon"
                    onmousedown={(e) => e.preventDefault()}
                    ontouchend={(e) => tapped(e, () => toolbarBreak(true))}
                    onclick={() => toolbarBreak(true)}
                    aria-label={t('edit.line_break')}
                    title={`${t('edit.line_break')} (Shift+Enter)`}
                >
                    <svg
                        width="16"
                        height="16"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                        ><polyline points="9 10 4 15 9 20" /><path d="M20 4v7a4 4 0 0 1-4 4H4" /></svg
                    >
                </button>
                <span class="pw-ed-divider" aria-hidden="true"></span>
                <button
                    class="pw-ed-icon"
                    onmousedown={(e) => e.preventDefault()}
                    ontouchend={(e) => tapped(e, () => format('b'))}
                    onclick={() => format('b')}
                    disabled={!boldOk}
                    aria-label={t('edit.bold')}
                    title={`${t('edit.bold')} (Ctrl+B)`}
                >
                    <svg
                        width="16"
                        height="16"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2.5"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                        ><path d="M7 4h6.5a4 4 0 0 1 0 8H7z" /><path d="M7 12h7.5a4 4 0 0 1 0 8H7z" /></svg
                    >
                </button>
                <button
                    class="pw-ed-icon"
                    onmousedown={(e) => e.preventDefault()}
                    ontouchend={(e) => tapped(e, () => format('i'))}
                    onclick={() => format('i')}
                    disabled={!italicOk}
                    aria-label={t('edit.italic')}
                    title={`${t('edit.italic')} (Ctrl+I)`}
                >
                    <svg
                        width="16"
                        height="16"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                        ><line x1="19" y1="4" x2="10" y2="4" /><line x1="14" y1="20" x2="5" y2="20" /><line
                            x1="15"
                            y1="4"
                            x2="9"
                            y2="20"
                        /></svg
                    >
                </button>
                <div class="pw-ed-more">
                    <button
                        class="pw-ed-icon"
                        class:on={moreOpen}
                        onmousedown={(e) => e.preventDefault()}
                        ontouchend={(e) => tapped(e, () => (moreOpen = !moreOpen))}
                        onclick={() => (moreOpen = !moreOpen)}
                        aria-expanded={moreOpen}
                        aria-label={t('edit.more')}
                        title={t('edit.more')}
                    >
                        <svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor"
                            ><circle cx="5" cy="12" r="1.8" /><circle cx="12" cy="12" r="1.8" /><circle
                                cx="19"
                                cy="12"
                                r="1.8"
                            /></svg
                        >
                    </button>
                    {#if moreOpen}
                        <div class="pw-ed-more-menu">
                            <button
                                onmousedown={(e) => e.preventDefault()}
                                ontouchend={(e) => tapped(e, () => pick(() => format('m')))}
                                onclick={() => pick(() => format('m'))}
                                disabled={!monoOk}
                            >
                                <svg
                                    width="16"
                                    height="16"
                                    viewBox="0 0 24 24"
                                    fill="none"
                                    stroke="currentColor"
                                    stroke-width="2"
                                    stroke-linecap="round"
                                    stroke-linejoin="round"
                                    ><polyline points="5 8 9 12 5 16" /><line x1="12" y1="17" x2="19" y2="17" /></svg
                                >
                                <span>{t('edit.log_line')}</span>
                            </button>
                            <button
                                onmousedown={(e) => e.preventDefault()}
                                ontouchend={(e) => tapped(e, () => pick(sceneBreak))}
                                onclick={() => pick(sceneBreak)}
                            >
                                <svg
                                    width="18"
                                    height="18"
                                    viewBox="0 0 24 24"
                                    fill="none"
                                    stroke="currentColor"
                                    stroke-width="1.6"
                                    stroke-linecap="round"
                                    stroke-linejoin="round"
                                    ><path d="M4 9v6M1.4 10.5l5.2 3M6.6 10.5l-5.2 3" /><path
                                        d="M12 9v6M9.4 10.5l5.2 3M14.6 10.5l-5.2 3"
                                    /><path d="M20 9v6M17.4 10.5l5.2 3M22.6 10.5l-5.2 3" /></svg
                                >
                                <span>{t('edit.scene_break')}</span>
                            </button>
                        </div>
                    {/if}
                </div>
                <button
                    class="pw-ed-icon"
                    onclick={undo}
                    disabled={!canUndo}
                    aria-label={t('edit.undo')}
                    title={`${t('edit.undo')} (Ctrl+Z)`}
                >
                    <svg
                        width="16"
                        height="16"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                        ><path d="M9 14 4 9l5-5" /><path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11" /></svg
                    >
                </button>
                <button
                    class="pw-ed-icon pw-ed-redo"
                    onclick={redo}
                    disabled={!canRedo}
                    aria-label={t('edit.redo')}
                    title={`${t('edit.redo')} (Ctrl+Shift+Z)`}
                >
                    <svg
                        width="16"
                        height="16"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                        ><path d="m15 14 5-5-5-5" /><path d="M20 9H9.5a5.5 5.5 0 0 0 0 11H13" /></svg
                    >
                </button>
            </div>
            <button
                class="pw-ed-icon"
                class:on={historyOpen}
                onclick={() => (historyOpen = !historyOpen)}
                aria-label={t('edit.history')}
                title={t('edit.history')}
                aria-pressed={historyOpen}
            >
                <svg
                    width="17"
                    height="17"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="2"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    ><path d="M3 12a9 9 0 1 0 3-6.7L3 8" /><polyline points="3 3 3 8 8 8" /><polyline
                        points="12 7 12 12 15 14"
                    /></svg
                >
            </button>
            <button
                class="pw-ed-icon"
                onclick={toggleTheme}
                aria-label={theme === 'dark' ? t('edit.theme_light') : t('edit.theme_dark')}
                title={theme === 'dark' ? t('edit.theme_light') : t('edit.theme_dark')}
            >
                {#if theme === 'dark'}
                    <svg
                        width="17"
                        height="17"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                        ><circle cx="12" cy="12" r="4" /><path
                            d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41"
                        /></svg
                    >
                {:else}
                    <svg
                        width="17"
                        height="17"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2"
                        stroke-linecap="round"
                        stroke-linejoin="round"><path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z" /></svg
                    >
                {/if}
            </button>
            {#if outline?.is_admin}
                <button
                    class="pw-ed-icon"
                    class:on={accessOpen}
                    onclick={() => (accessOpen = true)}
                    aria-label={t('edit.access.title')}
                    title={t('edit.access.title')}
                >
                    <svg
                        width="17"
                        height="17"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                        ><path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" /><circle cx="9" cy="7" r="4" /><path
                            d="M22 21v-2a4 4 0 0 0-3-3.87"
                        /><path d="M16 3.13a4 4 0 0 1 0 7.75" /></svg
                    >
                </button>
            {/if}
        </div>
    </header>

    {#if accessOpen}
        <BookEditorsSheet {olKey} onClose={() => (accessOpen = false)} />
    {/if}

    {#if loadErr}
        <p class="pw-ed-empty">{loadErr}</p>
    {:else if outline}
        <div class="pw-ed-body">
            <nav class="pw-ed-toc" class:open={chaptersOpen} aria-label={t('edit.chapters')}>
                <div class="pw-ed-toc-head">{t('edit.chapters')}</div>
                <ol>
                    {#each outline.chapters as c, k (c.href)}
                        <li>
                            <button
                                class="pw-ed-toc-row"
                                class:is-current={c.href === href}
                                disabled={!c.editable}
                                title={c.editable ? '' : (c.reason ?? t('edit.not_editable'))}
                                onclick={() => openChapter(c.href)}
                            >
                                <span class="pw-ed-toc-n">{k + 1}</span>
                                <span class="pw-ed-toc-title">{c.title}</span>
                                {#if c.editable}
                                    <span class="pw-ed-toc-words">{c.href === href ? words : c.words}</span>
                                {/if}
                            </button>
                        </li>
                    {/each}
                </ol>
            </nav>
            {#if chaptersOpen}
                <button class="pw-ed-scrim" aria-label="close" onclick={() => (chaptersOpen = false)}></button>
            {/if}

            <main class="pw-ed-main">
                {#if chapterErr}
                    <p class="pw-ed-empty">{chapterErr}</p>
                {:else if !chapter && chapterLoading}
                    <div class="pw-ed-skeleton" aria-label={t('edit.loading')}>
                        {#each [92, 100, 86, 97, 64, 99, 90] as w}
                            <span style:width={`${w}%`}></span>
                        {/each}
                    </div>
                {:else if chapter}
                    {#key href}
                        <!-- events bubble up from the paragraph textboxes inside -->
                        <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
                        <article
                            class="pw-ed-page"
                            class:is-busy={chapterLoading}
                            onbeforeinput={onBeforeInput}
                            oninput={onInput}
                            onkeydown={onKeydown}
                            onpaste={onPaste}
                            ondrop={onDrop}
                            oncompositionstart={onCompositionStart}
                            oncompositionend={onCompositionEnd}
                        >
                            {#if items.length === 0}
                                <p class="pw-ed-empty">{t('edit.empty_chapter')}</p>
                            {/if}
                            {#each items as it, pos (it.key)}
                                {#if it.sep}
                                    <div class="pw-ed-sep">
                                        <span aria-hidden="true">* * *</span>
                                        <button
                                            class="pw-ed-sep-x"
                                            onclick={() => setBreak(it.key, false, null, null)}
                                            aria-label={t('edit.scene_break_remove')}
                                            title={t('edit.scene_break_remove')}
                                        >
                                            <svg
                                                width="14"
                                                height="14"
                                                viewBox="0 0 24 24"
                                                fill="none"
                                                stroke="currentColor"
                                                stroke-width="2"
                                                stroke-linecap="round"
                                                stroke-linejoin="round"><path d="M18 6 6 18M6 6l12 12" /></svg
                                            >
                                        </button>
                                    </div>
                                {/if}
                                <div class="pw-ed-row" class:is-edited={edited.has(it.key)}>
                                    <div
                                        class={chunkClass(it.block)}
                                        data-key={it.key}
                                        contenteditable={plainOnly ? 'plaintext-only' : 'true'}
                                        role="textbox"
                                        tabindex="0"
                                        aria-multiline="true"
                                        aria-label={t('edit.hist.paragraph', { n: pos + 1 })}
                                        spellcheck="true"
                                        use:para={it}
                                    ></div>
                                </div>
                            {/each}
                        </article>
                    {/key}
                    <footer class="pw-ed-foot">
                        <span>{plural('edit.words', words)}</span>
                        {#if chapterIdx >= 0 && outline.chapters[chapterIdx + 1]?.editable}
                            <button
                                class="pw-ed-next"
                                onclick={() => openChapter(outline!.chapters[chapterIdx + 1].href)}
                            >
                                {outline.chapters[chapterIdx + 1].title}
                                <svg
                                    width="14"
                                    height="14"
                                    viewBox="0 0 24 24"
                                    fill="none"
                                    stroke="currentColor"
                                    stroke-width="2"
                                    stroke-linecap="round"
                                    stroke-linejoin="round"><polyline points="9 18 15 12 9 6" /></svg
                                >
                            </button>
                        {/if}
                    </footer>
                {/if}
            </main>

            {#if historyOpen}
                <EditHistory
                    {olKey}
                    isAdmin={outline.is_admin}
                    reloadKey={historyKey}
                    currentHref={href}
                    onClose={() => (historyOpen = false)}
                    onRestored={afterRestore}
                    onOpenChapter={(h) => openChapter(h)}
                />
            {/if}
        </div>
    {/if}

    {#if note}
        <div class="pw-ed-note" role="status">{note}</div>
    {/if}
    {#if debug}
        <div class="pw-ed-debug" aria-hidden="true">
            <div>{dbgEnv}</div>
            <div>{dbgVv}</div>
            <div>caret: {dbgCaret} | B {boldOk ? 'on' : 'off'} I {italicOk ? 'on' : 'off'} log {monoOk ? 'on' : 'off'}</div>
            {#each dbgLines as l, i (i)}<div>{l}</div>{/each}
        </div>
    {/if}
</div>

<style>
    .pw-ed {
        --ed-serif: 'Iowan Old Style', 'Palatino Linotype', Palatino, 'Book Antiqua', Georgia, serif;
        --ed-mono: ui-monospace, 'SF Mono', 'Cascadia Mono', Menlo, Consolas, monospace;
        /* colours: the light theme below swaps these and the app's --pw-* ones */
        --ed-ink: 255 255 255;
        --ed-fg-rgb: 236 236 239;
        --ed-text: #d9d9dc;
        --ed-strong: #ececef;
        --ed-soft: #c9c9cd;
        --ed-hi: #fff;
        --ed-panel: #0b0c0f;
        --ed-raised: #16171c;
        --ed-bar-bg: rgba(7, 8, 10, 0.92);
        --ed-mono-text: #b9c7b9;
        --ed-accent-text: oklch(0.82 0.09 252);
        --ed-warn: #f0b76a;
        --ed-danger: #f87171;
        --ed-del: #f2a7a7;
        --ed-del-bg: rgba(239, 68, 68, 0.14);
        --ed-ins: #b6e3c3;
        --ed-ins-bg: rgba(74, 222, 128, 0.13);
        --ed-shadow: rgba(0, 0, 0, 0.5);
        color-scheme: dark;
        --ed-safe-top: env(safe-area-inset-top, 0px);
        --ed-bar: calc(56px + var(--ed-safe-top));
        /* the page scrolls inside this box: the app's body has overflow-x hidden,
           which stops position: sticky working against the window */
        position: fixed;
        inset: 0;
        overflow-y: auto;
        overscroll-behavior: contain;
        background: var(--pw-bg);
        color: var(--pw-fg);
        scrollbar-color: rgb(var(--ed-ink) / 0.14) transparent;
    }
    .pw-ed[data-theme='light'] {
        --pw-bg: #f6f3ec;
        --pw-fg: #1f1d1a;
        --pw-fg-dim: rgba(40, 36, 30, 0.64);
        --pw-fg-faint: rgba(40, 36, 30, 0.44);
        --pw-line: rgba(40, 32, 20, 0.13);
        --pw-line-soft: rgba(40, 32, 20, 0.09);
        --pw-surface: rgba(40, 32, 20, 0.03);
        --pw-accent: oklch(0.55 0.14 252);
        --ed-ink: 40 32 20;
        --ed-fg-rgb: 31 29 26;
        --ed-text: #2b2824;
        --ed-strong: #17150f;
        --ed-soft: #46423b;
        --ed-hi: #000;
        --ed-panel: #efebe2;
        --ed-raised: #fffdf8;
        --ed-bar-bg: rgba(246, 243, 236, 0.92);
        --ed-mono-text: #33573a;
        --ed-accent-text: oklch(0.45 0.14 252);
        --ed-warn: #9a5300;
        --ed-danger: #c02626;
        --ed-del: #9f2525;
        --ed-del-bg: rgba(220, 38, 38, 0.11);
        --ed-ins: #1b6534;
        --ed-ins-bg: rgba(22, 163, 74, 0.14);
        --ed-shadow: rgba(60, 45, 20, 0.16);
        color-scheme: light;
    }
    .pw-ed ::selection {
        background: color-mix(in oklch, var(--pw-accent) 38%, transparent);
        color: var(--ed-hi);
    }

    .pw-ed-bar {
        position: sticky;
        top: 0;
        z-index: 40;
        display: flex;
        align-items: center;
        gap: 6px;
        /* --ed-bar includes the notch / status bar height, padding keeps the
           buttons below it */
        height: var(--ed-bar);
        padding: env(safe-area-inset-top, 0px) calc(12px + env(safe-area-inset-right, 0px)) 0
            calc(12px + env(safe-area-inset-left, 0px));
        background: var(--ed-bar-bg);
        backdrop-filter: blur(10px);
        border-bottom: 1px solid var(--pw-line);
    }
    .pw-ed-icon {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        flex: none;
        width: 36px;
        height: 36px;
        border-radius: 8px;
        border: 0;
        background: transparent;
        color: rgb(var(--ed-fg-rgb) / 0.8);
        cursor: pointer;
        transition:
            background 0.15s ease,
            color 0.15s ease;
    }
    .pw-ed-icon:hover:not(:disabled) {
        background: rgb(var(--ed-ink) / 0.07);
        color: var(--ed-hi);
    }
    .pw-ed-icon:disabled {
        opacity: 0.3;
        cursor: default;
    }
    .pw-ed-icon.on {
        background: color-mix(in oklch, var(--pw-accent) 22%, transparent);
        color: var(--ed-accent-text);
    }
    .pw-ed-icon:focus-visible,
    .pw-ed-sep-x:focus-visible,
    .pw-ed-more-menu button:focus-visible,
    .pw-ed-where:focus-visible,
    .pw-ed-toc-row:focus-visible,
    .pw-ed-next:focus-visible,
    .pw-ed-text-btn:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: 2px;
    }

    .pw-ed-where {
        display: flex;
        align-items: baseline;
        gap: 10px;
        min-width: 0;
        flex: 1 1 auto;
        padding: 6px 8px;
        border: 0;
        border-radius: 8px;
        background: transparent;
        color: inherit;
        text-align: left;
        cursor: default;
    }
    .pw-ed-book {
        font-family: 'Barlow Condensed', 'Arial Narrow', system-ui, sans-serif;
        font-weight: 600;
        font-size: 19px;
        letter-spacing: 0.01em;
        white-space: nowrap;
        overflow: hidden;
        text-overflow: ellipsis;
        max-width: 40%;
    }
    .pw-ed-chapter {
        font-size: 13px;
        color: var(--pw-fg-dim);
        white-space: nowrap;
        overflow: hidden;
        text-overflow: ellipsis;
    }
    .pw-ed-caret {
        display: none;
        flex: none;
        align-self: center;
        color: var(--pw-fg-dim);
    }

    .pw-ed-tools {
        display: flex;
        align-items: center;
        gap: 2px;
        flex: none;
    }
    .pw-ed-tools.is-hidden {
        visibility: hidden;
    }
    .pw-ed-edit-tools {
        display: flex;
        align-items: center;
        gap: 2px;
    }
    .pw-ed-more {
        position: relative;
        flex: none;
    }
    .pw-ed-more-menu {
        position: absolute;
        top: calc(100% + 6px);
        right: 0;
        z-index: 70;
        width: max-content;
        max-width: calc(100vw - 16px);
        padding: 4px;
        border-radius: 10px;
        border: 1px solid var(--pw-line);
        background: var(--ed-raised);
        box-shadow: 0 8px 28px var(--ed-shadow);
    }
    .pw-ed-edit-tools.is-afloat .pw-ed-more-menu {
        top: auto;
        bottom: calc(100% + 6px);
    }
    .pw-ed-more-menu button {
        display: flex;
        align-items: center;
        gap: 12px;
        width: 100%;
        min-height: 40px;
        padding: 0 12px;
        border: 0;
        border-radius: 7px;
        background: transparent;
        color: rgb(var(--ed-fg-rgb) / 0.9);
        font-size: 14px;
        text-align: left;
        cursor: pointer;
    }
    .pw-ed-more-menu button:disabled {
        opacity: 0.4;
        cursor: default;
    }
    .pw-ed-more-menu button:hover:not(:disabled) {
        background: rgb(var(--ed-ink) / 0.07);
    }
    .pw-ed-more-menu svg {
        flex: none;
        width: 18px;
    }
    @media (hover: none) {
        .pw-ed-more-menu button {
            min-height: 48px;
            font-size: 16px;
        }
    }
    .pw-ed-divider {
        width: 1px;
        height: 18px;
        margin: 0 4px;
        background: var(--pw-line);
    }
    .pw-ed-state {
        font-size: 12px;
        color: var(--pw-fg-faint);
        margin-right: 8px;
        white-space: nowrap;
        font-variant-numeric: tabular-nums;
        transition: color 0.2s ease;
    }
    .pw-ed-state[data-state='saving'],
    .pw-ed-state[data-state='pending'] {
        color: var(--pw-fg-dim);
    }
    .pw-ed-state[data-state='error'],
    .pw-ed-state[data-state='offline'],
    .pw-ed-state[data-state='conflict'] {
        color: var(--ed-warn);
    }
    .pw-ed-text-btn {
        height: 30px;
        padding: 0 10px;
        margin-right: 6px;
        border-radius: 7px;
        border: 1px solid color-mix(in srgb, var(--ed-warn) 35%, transparent);
        background: transparent;
        color: var(--ed-warn);
        font-size: 12px;
        cursor: pointer;
    }

    .pw-ed-body {
        display: grid;
        grid-template-columns: 248px minmax(0, 1fr);
        align-items: start;
    }
    .history-open .pw-ed-body {
        grid-template-columns: 248px minmax(0, 1fr) 380px;
    }

    .pw-ed-toc {
        position: sticky;
        top: var(--ed-bar);
        max-height: calc(100dvh - var(--ed-bar));
        overflow-y: auto;
        padding: 20px 10px 40px 14px;
        border-right: 1px solid var(--pw-line-soft);
        scrollbar-width: thin;
        scrollbar-color: rgb(var(--ed-ink) / 0.12) transparent;
    }
    .pw-ed-toc-head {
        font-family: 'Barlow Condensed', 'Arial Narrow', system-ui, sans-serif;
        font-weight: 600;
        font-size: 15px;
        letter-spacing: 0.02em;
        color: var(--pw-fg-dim);
        padding: 0 8px 10px;
    }
    .pw-ed-toc ol {
        list-style: none;
        margin: 0;
        padding: 0;
    }
    .pw-ed-toc-row {
        display: grid;
        grid-template-columns: 22px minmax(0, 1fr) auto;
        align-items: baseline;
        gap: 6px;
        width: 100%;
        min-height: 36px;
        padding: 8px 8px;
        border: 0;
        border-radius: 8px;
        background: transparent;
        color: rgb(var(--ed-fg-rgb) / 0.78);
        font-size: 13.5px;
        line-height: 1.35;
        text-align: left;
        cursor: pointer;
        transition: background 0.12s ease;
    }
    .pw-ed-toc-row:hover:not(:disabled) {
        background: rgb(var(--ed-ink) / 0.05);
    }
    .pw-ed-toc-row.is-current {
        background: color-mix(in oklch, var(--pw-accent) 16%, transparent);
        color: var(--ed-hi);
    }
    .pw-ed-toc-row:disabled {
        color: var(--pw-fg-faint);
        cursor: default;
    }
    .pw-ed-toc-n,
    .pw-ed-toc-words {
        font-size: 11px;
        color: var(--pw-fg-faint);
        font-variant-numeric: tabular-nums;
    }
    .pw-ed-toc-row.is-current .pw-ed-toc-n {
        color: var(--ed-accent-text);
    }
    .pw-ed-toc-title {
        overflow: hidden;
        text-overflow: ellipsis;
        display: -webkit-box;
        -webkit-line-clamp: 2;
        line-clamp: 2;
        -webkit-box-orient: vertical;
    }
    .pw-ed-scrim {
        display: none;
    }

    .pw-ed-main {
        min-width: 0;
        padding: 56px calc(32px + env(safe-area-inset-right, 0px)) calc(120px + env(safe-area-inset-bottom, 0px))
            calc(32px + env(safe-area-inset-left, 0px));
    }
    .pw-ed-page {
        max-width: 66ch;
        margin: 0 auto;
        font-family: var(--ed-serif);
        font-size: 19px;
        line-height: 1.65;
        color: var(--ed-text);
        transition: opacity 0.15s ease;
    }
    .pw-ed-page.is-busy {
        opacity: 0.4;
        pointer-events: none;
    }
    .pw-ed-sep {
        position: relative;
        margin: 1.4em 0 1.2em;
        text-align: center;
        letter-spacing: 0.3em;
        color: var(--pw-fg-faint);
        user-select: none;
    }
    .pw-ed-sep-x {
        position: absolute;
        right: -10px;
        top: 50%;
        display: inline-flex;
        align-items: center;
        justify-content: center;
        width: 40px;
        height: 40px;
        margin-top: -20px;
        border: 0;
        border-radius: 8px;
        background: transparent;
        color: var(--pw-fg-dim);
        cursor: pointer;
        transition:
            opacity 0.15s ease,
            background 0.15s ease;
    }
    .pw-ed-sep-x:hover {
        background: rgb(var(--ed-ink) / 0.07);
        color: var(--ed-hi);
    }
    @media (hover: hover) {
        .pw-ed-sep-x {
            opacity: 0;
        }
        .pw-ed-sep:hover .pw-ed-sep-x,
        .pw-ed-sep-x:focus-visible {
            opacity: 1;
        }
    }
    .pw-ed-sep + .pw-ed-row {
        margin-top: 0;
    }
    .pw-ed-row {
        position: relative;
    }
    .pw-ed-row.is-edited::before {
        content: '';
        position: absolute;
        left: -22px;
        top: 0.72em;
        width: 6px;
        height: 6px;
        border-radius: 50%;
        background: var(--pw-accent);
    }
    .pw-ed-para {
        margin: 0 -10px;
        padding: 2px 10px;
        border-radius: 6px;
        outline: none;
        white-space: pre-wrap;
        overflow-wrap: break-word;
        caret-color: var(--ed-accent-text);
        transition: background 0.15s ease;
        min-height: 1.65em;
    }
    .pw-ed-row + .pw-ed-row {
        margin-top: 0.55em;
    }
    .pw-ed-para:hover {
        background: rgb(var(--ed-ink) / 0.025);
    }
    .pw-ed-para:focus {
        background: rgb(var(--ed-ink) / 0.045);
    }
    .pw-ed-para.is-heading {
        font-family: var(--ed-serif);
        font-size: 1.45em;
        line-height: 1.3;
        font-weight: 600;
        color: var(--ed-strong);
        text-indent: 0;
        margin-top: 0.4em;
        margin-bottom: 1em;
    }
    .pw-ed-row:first-child .pw-ed-para.is-heading {
        margin-top: 0;
    }
    .pw-ed-para.is-mono {
        font-family: var(--ed-mono);
        font-size: 0.8em;
        line-height: 1.6;
        letter-spacing: 0;
        color: var(--ed-mono-text);
        text-indent: 0;
        margin-top: 0.35em;
        margin-bottom: 0.35em;
    }
    .pw-ed-para.is-italic {
        font-style: italic;
    }
    .pw-ed-para.is-bold {
        font-weight: 600;
    }
    .pw-ed-para.is-quote {
        padding-left: 1.6em;
        color: var(--ed-soft);
    }
    .pw-ed-para.is-li {
        padding-left: 1.6em;
        text-indent: 0;
    }
    .pw-ed-para :global(.pw-ed-i) {
        font-style: italic;
    }
    .pw-ed-para :global(.pw-ed-b) {
        font-weight: 600;
    }
    .pw-ed-para :global(.pw-ed-m) {
        font-family: var(--ed-mono);
        font-size: 0.85em;
    }
    .pw-ed-para :global(.pw-ed-ro) {
        color: var(--pw-fg-dim);
    }
    .pw-ed-para :global(.pw-ed-chip) {
        display: inline-block;
        padding: 0 6px;
        margin: 0 2px;
        border-radius: 4px;
        background: rgb(var(--ed-ink) / 0.07);
        color: var(--pw-fg-dim);
        font-family: ui-sans-serif, system-ui, sans-serif;
        font-size: 0.7em;
        line-height: 1.6;
        text-indent: 0;
        vertical-align: 0.1em;
        user-select: none;
    }

    .pw-ed-foot {
        max-width: 66ch;
        margin: 56px auto 0;
        padding-top: 18px;
        border-top: 1px solid var(--pw-line-soft);
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 16px;
        font-size: 13px;
        color: var(--pw-fg-faint);
        font-variant-numeric: tabular-nums;
    }
    .pw-ed-next {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        min-height: 36px;
        padding: 0 12px;
        border-radius: 8px;
        border: 1px solid var(--pw-line);
        background: rgb(var(--ed-ink) / 0.04);
        color: rgb(var(--ed-fg-rgb) / 0.85);
        font-size: 13px;
        cursor: pointer;
        max-width: 60%;
        overflow: hidden;
        white-space: nowrap;
        text-overflow: ellipsis;
    }
    .pw-ed-next:hover {
        background: rgb(var(--ed-ink) / 0.08);
    }

    .pw-ed-empty {
        max-width: 66ch;
        margin: 80px auto;
        padding: 0 24px;
        color: var(--pw-fg-dim);
        font-size: 15px;
        text-align: center;
    }
    .pw-ed-skeleton {
        max-width: 66ch;
        margin: 0 auto;
        display: flex;
        flex-direction: column;
        gap: 14px;
    }
    .pw-ed-skeleton span {
        display: block;
        height: 14px;
        border-radius: 4px;
        background: rgb(var(--ed-ink) / 0.05);
        animation: pw-pulse 1.6s ease-in-out infinite;
    }

    .pw-ed-note {
        position: fixed;
        left: 50%;
        bottom: calc(24px + env(safe-area-inset-bottom));
        transform: translateX(-50%);
        z-index: 80;
        max-width: min(92vw, 520px);
        padding: 10px 16px;
        border-radius: 10px;
        background: var(--ed-raised);
        border: 1px solid var(--pw-line);
        box-shadow: 0 8px 28px var(--ed-shadow);
        font-size: 13px;
        color: rgb(var(--ed-fg-rgb) / 0.9);
        animation: pw-fade-up 0.2s cubic-bezier(0.2, 0.7, 0.2, 1);
    }

    @media (max-width: 1180px) {
        .history-open .pw-ed-body {
            grid-template-columns: 220px minmax(0, 1fr);
        }
    }

    @media (max-width: 900px) {
        .pw-ed-body,
        .history-open .pw-ed-body {
            display: block;
        }
        .pw-ed-where {
            cursor: pointer;
            flex-direction: column;
            gap: 0;
            align-items: flex-start;
            position: relative;
            padding-right: 22px;
        }
        .pw-ed-book {
            max-width: 100%;
            font-size: 16px;
            line-height: 1.15;
        }
        .pw-ed-chapter {
            max-width: 100%;
            font-size: 12px;
        }
        .pw-ed-caret {
            display: block;
            position: absolute;
            right: 4px;
            top: 50%;
            transform: translateY(-50%);
        }
        .pw-ed-state {
            margin-right: 2px;
            max-width: 92px;
            overflow: hidden;
            text-overflow: ellipsis;
        }
        .pw-ed-icon {
            width: 40px;
            height: 40px;
        }
        .pw-ed-toc {
            position: fixed;
            top: var(--ed-bar);
            left: 0;
            right: 0;
            z-index: 35;
            max-height: min(70dvh, 560px);
            background: var(--ed-panel);
            border-right: 0;
            border-bottom: 1px solid var(--pw-line);
            box-shadow: 0 18px 40px var(--ed-shadow);
            transform: translateY(-8px);
            opacity: 0;
            visibility: hidden;
            transition:
                transform 0.18s cubic-bezier(0.2, 0.7, 0.2, 1),
                opacity 0.18s ease,
                visibility 0s linear 0.18s;
        }
        .pw-ed-toc.open {
            transform: none;
            opacity: 1;
            visibility: visible;
            transition:
                transform 0.18s cubic-bezier(0.2, 0.7, 0.2, 1),
                opacity 0.18s ease;
        }
        .pw-ed-toc-row {
            min-height: 44px;
            font-size: 15px;
        }
        .pw-ed-scrim {
            display: block;
            position: fixed;
            inset: var(--ed-bar) 0 0;
            z-index: 30;
            border: 0;
            background: rgba(0, 0, 0, 0.5);
        }
        .pw-ed-main {
            padding: 28px calc(20px + env(safe-area-inset-right, 0px)) calc(96px + env(safe-area-inset-bottom, 0px))
                calc(20px + env(safe-area-inset-left, 0px));
        }
        .pw-ed-page {
            font-size: 18px;
            line-height: 1.6;
        }
        .pw-ed-row.is-edited::before {
            left: -13px;
            width: 5px;
            height: 5px;
        }
        .pw-ed-para {
            margin: 0 -6px;
            padding: 2px 6px;
        }
    }

    @media (max-width: 640px) {
        .pw-ed {
            --ed-bar: calc(104px + var(--ed-safe-top));
        }
        .pw-ed-bar {
            flex-wrap: wrap;
            height: var(--ed-bar);
            padding: var(--ed-safe-top) calc(6px + env(safe-area-inset-right, 0px)) 0
                calc(6px + env(safe-area-inset-left, 0px));
            gap: 2px;
            align-content: flex-start;
        }
        .pw-ed-bar > .pw-ed-icon:first-child,
        .pw-ed-where {
            margin-top: 8px;
        }
        .pw-ed-tools {
            flex: 1 1 auto;
            justify-content: flex-end;
            margin-top: 8px;
            min-width: 0;
        }
        .pw-ed-where {
            flex: 1 1 0;
        }
        .pw-ed-edit-tools {
            order: 10;
            position: absolute;
            left: 0;
            right: 0;
            bottom: 0;
            height: 46px;
            justify-content: space-around;
            border-top: 1px solid var(--pw-line-soft);
            padding: 0 4px;
        }
        .pw-ed-bar {
            position: sticky;
        }
        .pw-ed-divider {
            display: none;
        }
        /* the menu lines up with the screen edge, not the button */
        .pw-ed-more {
            position: static;
        }
        .pw-ed-more-menu {
            right: 8px;
        }
        /* backdrop-filter would make the floating buttons position against the bar */
        .pw-ed-bar.tools-afloat {
            backdrop-filter: none;
            background: var(--pw-bg);
        }
        .pw-ed-edit-tools.is-afloat {
            position: fixed;
            bottom: auto;
            left: 0;
            right: 0;
            height: 46px;
            z-index: 60;
            background: var(--ed-panel);
            border-top: 1px solid var(--pw-line);
            box-shadow: 0 -4px 12px var(--ed-shadow);
        }
        .pw-ed-state {
            max-width: 84px;
            font-size: 11px;
            overflow: hidden;
            text-overflow: ellipsis;
        }
    }

    @media (prefers-reduced-motion: reduce) {
        .pw-ed-skeleton span {
            animation: none;
        }
        .pw-ed-toc,
        .pw-ed-toc.open,
        .pw-ed-note {
            transition: none;
            animation: none;
        }
    }
    .pw-ed-debug {
        position: fixed;
        left: 0;
        right: 0;
        bottom: 0;
        z-index: 200;
        max-height: 42vh;
        overflow: hidden;
        padding: 6px 8px calc(6px + env(safe-area-inset-bottom, 0px));
        background: rgba(0, 0, 0, 0.88);
        color: #9ef0a8;
        font: 11px/1.35 ui-monospace, Menlo, monospace;
        white-space: pre-wrap;
        word-break: break-all;
        pointer-events: none;
    }
</style>

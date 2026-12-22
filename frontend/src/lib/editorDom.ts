import type { EditBlock, EditSeg } from './api';

const isText = (s: EditSeg) => !s.br && s.x == null;

export function cloneSegs(segs: EditSeg[]): EditSeg[] {
    return segs.map((s) => ({ ...s }));
}

/** Same merge rules as the server, so dirty checks agree with it. */
export function normalizeSegs(segs: EditSeg[]): EditSeg[] {
    const out: EditSeg[] = [];
    for (const s of segs) {
        if (isText(s) && !s.t) continue;
        const last = out[out.length - 1];
        if (
            last &&
            isText(s) &&
            isText(last) &&
            !s.ro &&
            !last.ro &&
            !!s.i === !!last.i &&
            !!s.b === !!last.b &&
            !!s.m === !!last.m
        ) {
            last.t += s.t;
            continue;
        }
        out.push({ ...s });
    }
    return out;
}

function key(s: EditSeg): string {
    return `${s.br ? 'br' : ''}|${s.x ?? ''}|${s.i ? 1 : 0}${s.b ? 1 : 0}${s.m ? 1 : 0}|${s.t ?? ''}`;
}

export function sameSegs(block: EditBlock, a: EditSeg[], b: EditSeg[]): boolean {
    if (block.kind === 'runs') return a.length === b.length && a.every((s, k) => s.t === b[k].t);
    const x = normalizeSegs(a);
    const y = normalizeSegs(b);
    return x.length === y.length && x.every((s, k) => key(s) === key(y[k]));
}

export function plainOf(segs: EditSeg[]): string {
    return segs.map((s) => (s.br ? '\n' : s.x != null ? '' : s.t)).join('');
}

export function wordsOf(segs: EditSeg[]): number {
    const p = plainOf(segs).trim();
    return p ? p.split(/\s+/).length : 0;
}

export function renderPara(node: HTMLElement, segs: EditSeg[]) {
    const kids: Node[] = [];
    segs.forEach((s, k) => {
        if (s.br) {
            const br = document.createElement('br');
            br.dataset.br = '1';
            kids.push(br);
            return;
        }
        const span = document.createElement('span');
        span.dataset.k = String(k);
        if (s.x != null) {
            span.className = 'pw-ed-chip';
            span.contentEditable = 'false';
            span.textContent = s.x;
        } else {
            const cls = [s.i && 'pw-ed-i', s.b && 'pw-ed-b', s.m && 'pw-ed-m', s.ro && 'pw-ed-ro'].filter(Boolean);
            if (cls.length) span.className = cls.join(' ');
            if (s.ro) span.contentEditable = 'false';
            span.textContent = s.t;
        }
        kids.push(span);
    });
    // a line break at the very end needs a filler or the empty line can't show
    if (segs.length && segs[segs.length - 1].br) kids.push(document.createElement('br'));
    node.replaceChildren(...kids);
}

function segIndex(n: Node, root: HTMLElement): number | null {
    let el: Node | null = n.nodeType === Node.ELEMENT_NODE ? n : n.parentNode;
    while (el && el !== root) {
        if (el instanceof HTMLElement && el.dataset.k != null) return Number(el.dataset.k);
        el = el.parentNode;
    }
    return null;
}

/** Read a paragraph back from the DOM after the browser edited it. */
export function readPara(node: HTMLElement, block: EditBlock, shape: EditSeg[]): EditSeg[] {
    if (block.kind === 'runs') {
        const out = shape.map((s) => (isText(s) && !s.ro ? { ...s, t: '' } : { ...s }));
        const first = out.findIndex((s) => isText(s) && !s.ro);
        let last = first;
        const walk = (n: Node) => {
            for (const c of Array.from(n.childNodes)) {
                if (c.nodeType === Node.TEXT_NODE) {
                    const k = segIndex(c, node);
                    const target = k != null && out[k] && isText(out[k]) && !out[k].ro ? k : last;
                    if (target != null && target >= 0) {
                        out[target].t += c.textContent ?? '';
                        last = target;
                    }
                } else if (c instanceof HTMLElement && c.contentEditable !== 'false') {
                    walk(c);
                }
            }
        };
        walk(node);
        return out;
    }

    const out: EditSeg[] = [];
    const walk = (n: Node, i: boolean, b: boolean) => {
        const kids = Array.from(n.childNodes);
        kids.forEach((c, idx) => {
            if (c.nodeType === Node.TEXT_NODE) {
                if (c.textContent) out.push({ t: c.textContent, i, b });
                return;
            }
            if (!(c instanceof HTMLElement)) return;
            if (c.tagName === 'BR') {
                const filler = !c.dataset.br && n === node && idx === kids.length - 1;
                if (!filler && c.dataset.br) out.push({ t: '', br: true });
                return;
            }
            const tag = c.tagName;
            walk(
                c,
                i || c.classList.contains('pw-ed-i') || tag === 'I' || tag === 'EM',
                b || c.classList.contains('pw-ed-b') || tag === 'B' || tag === 'STRONG'
            );
        });
    };
    walk(node, false, false);
    return normalizeSegs(out).map((s) => {
        const c: EditSeg = { t: s.t };
        if (s.br) c.br = true;
        if (s.i) c.i = true;
        if (s.b) c.b = true;
        return c;
    });
}

function fragLength(n: Node): number {
    let len = 0;
    const walk = (x: Node) => {
        for (const c of Array.from(x.childNodes)) {
            if (c.nodeType === Node.TEXT_NODE) len += c.textContent?.length ?? 0;
            else if (c instanceof HTMLElement) {
                if (c.tagName === 'BR') len += c.dataset.br ? 1 : 0;
                else if (!c.classList.contains('pw-ed-chip')) walk(c);
            }
        }
    };
    walk(n);
    return len;
}

/** Selection as character offsets inside one paragraph, or null. */
export function selectionIn(node: HTMLElement): { start: number; end: number } | null {
    const sel = window.getSelection();
    if (!sel || sel.rangeCount === 0) return null;
    const r = sel.getRangeAt(0);
    if (!node.contains(r.startContainer) || !node.contains(r.endContainer)) return null;
    const pre = document.createRange();
    pre.selectNodeContents(node);
    pre.setEnd(r.startContainer, r.startOffset);
    const start = fragLength(pre.cloneContents());
    const len = fragLength(r.cloneContents());
    return { start, end: start + len };
}

function locate(node: HTMLElement, pos: number): [Node, number] {
    let left = pos;
    let lastText: Text | null = null;
    const walker = document.createTreeWalker(node, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT, {
        acceptNode: (n) =>
            n instanceof HTMLElement && n.classList.contains('pw-ed-chip')
                ? NodeFilter.FILTER_REJECT
                : NodeFilter.FILTER_ACCEPT
    });
    for (let n = walker.nextNode(); n; n = walker.nextNode()) {
        if (n.nodeType === Node.TEXT_NODE) {
            const t = n as Text;
            if (left <= t.length) return [t, left];
            left -= t.length;
            lastText = t;
        } else if (n instanceof HTMLElement && n.tagName === 'BR' && n.dataset.br) {
            if (left === 0) {
                const p = n.parentNode!;
                return [p, Array.prototype.indexOf.call(p.childNodes, n)];
            }
            left -= 1;
        }
    }
    if (lastText) return [lastText, lastText.length];
    return [node, node.childNodes.length];
}

export function setSelection(node: HTMLElement, start: number, end = start) {
    const sel = window.getSelection();
    if (!sel) return;
    const r = document.createRange();
    const [a, ao] = locate(node, start);
    const [b, bo] = locate(node, end);
    r.setStart(a, ao);
    r.setEnd(b, bo);
    sel.removeAllRanges();
    sel.addRange(r);
}

export function textLength(segs: EditSeg[]): number {
    return segs.reduce((n, s) => n + (s.br ? 1 : s.x != null ? 0 : s.t.length), 0);
}

/** The part of a rich paragraph between two text offsets (line breaks count as 1). */
export function sliceSegs(segs: EditSeg[], start: number, end = Infinity): EditSeg[] {
    const out: EditSeg[] = [];
    let pos = 0;
    for (const s of segs) {
        const len = s.br ? 1 : s.x != null ? 0 : s.t.length;
        const a = pos;
        const b = pos + len;
        pos = b;
        if (len === 0 || b <= start || a >= end) continue;
        if (s.br) {
            out.push({ ...s });
            continue;
        }
        out.push({ ...s, t: s.t.slice(Math.max(start, a) - a, Math.min(end, b) - a) });
    }
    return normalizeSegs(out);
}

/** Flip italic or bold over [start, end) of a rich paragraph. */
export function toggleFormat(segs: EditSeg[], start: number, end: number, mark: 'i' | 'b' | 'm'): EditSeg[] {
    if (end <= start) return segs;
    const pieces: { s: EditSeg; inside: boolean }[] = [];
    let pos = 0;
    for (const s of segs) {
        const len = s.br ? 1 : s.t.length;
        const a = pos;
        const b = pos + len;
        pos = b;
        if (s.br || b <= start || a >= end) {
            pieces.push({ s: { ...s }, inside: !s.br && a >= start && b <= end && len > 0 });
            continue;
        }
        const cut1 = Math.max(start, a) - a;
        const cut2 = Math.min(end, b) - a;
        if (cut1 > 0) pieces.push({ s: { ...s, t: s.t.slice(0, cut1) }, inside: false });
        pieces.push({ s: { ...s, t: s.t.slice(cut1, cut2) }, inside: true });
        if (cut2 < len) pieces.push({ s: { ...s, t: s.t.slice(cut2) }, inside: false });
    }
    const sel = pieces.filter((p) => p.inside && !p.s.br);
    const on = !sel.every((p) => p.s[mark]);
    for (const p of sel) {
        if (on) p.s[mark] = true;
        else delete p.s[mark];
    }
    return normalizeSegs(pieces.map((p) => p.s));
}

/** Is the caret on the first or last visual line of the paragraph? */
export function caretAtEdge(node: HTMLElement, edge: 'top' | 'bottom'): boolean {
    const sel = window.getSelection();
    if (!sel || sel.rangeCount === 0 || !sel.isCollapsed) return false;
    const r = sel.getRangeAt(0).cloneRange();
    let rect = r.getClientRects()[0] ?? r.getBoundingClientRect();
    if (!rect || (rect.top === 0 && rect.bottom === 0)) {
        const off = selectionIn(node);
        if (!off) return false;
        return edge === 'top' ? off.start === 0 : off.start >= fragLength(node);
    }
    const box = node.getBoundingClientRect();
    const lh = parseFloat(getComputedStyle(node).lineHeight) || 24;
    return edge === 'top' ? rect.top - box.top < lh * 0.9 : box.bottom - rect.bottom < lh * 0.9;
}

const PASTE_BLOCKS = new Set(['P', 'DIV', 'H1', 'H2', 'H3', 'H4', 'H5', 'H6', 'LI', 'BLOCKQUOTE', 'PRE', 'SECTION', 'ARTICLE', 'TR']);

/** Pasted content as paragraphs of segments. HTML (from a web page or another book) keeps its
 *  paragraphs, italics, bold and monospace; plain text splits on blank lines, and single line
 *  breaks inside a paragraph (as a PDF gives at every line end) become spaces. */
export function pastedParagraphs(html: string, text: string): EditSeg[][] {
    if (html && typeof DOMParser !== 'undefined') {
        const body = new DOMParser().parseFromString(html, 'text/html').body;
        const out: EditSeg[][] = [];
        let cur: EditSeg[] = [];
        const flush = () => {
            const segs = normalizeSegs(cur);
            while (segs.length && segs[0].br) segs.shift();
            while (segs.length && segs[segs.length - 1].br) segs.pop();
            if (segs[0] && !segs[0].br) segs[0].t = segs[0].t.trimStart();
            const end = segs[segs.length - 1];
            if (end && !end.br) end.t = end.t.trimEnd();
            const kept = normalizeSegs(segs);
            if (kept.some((s) => s.br || s.t.trim())) out.push(kept);
            cur = [];
        };
        type Marks = { i: boolean; b: boolean; m: boolean };
        const walk = (n: Node, f: Marks) => {
            if (n.nodeType === Node.TEXT_NODE) {
                const t = (n.textContent ?? '').replace(/\s+/g, ' ');
                if (t) cur.push({ t, ...(f.i ? { i: true } : {}), ...(f.b ? { b: true } : {}), ...(f.m ? { m: true } : {}) });
                return;
            }
            if (!(n instanceof Element)) return;
            const tag = n.tagName;
            if (tag === 'STYLE' || tag === 'SCRIPT' || tag === 'HEAD' || tag === 'TITLE') return;
            if (tag === 'BR') {
                cur.push({ t: '', br: true });
                return;
            }
            const st = (n.getAttribute('style') ?? '').toLowerCase();
            const cls = ` ${n.getAttribute('class') ?? ''} `;
            const g: Marks = {
                i: f.i || /^(EM|I|CITE)$/.test(tag) || /font-style:\s*(italic|oblique)/.test(st),
                b: f.b || /^(STRONG|B)$/.test(tag) || /font-weight:\s*(bold|[6-9]00)/.test(st),
                m: f.m || /^(CODE|TT|KBD|SAMP|PRE)$/.test(tag) || /font-family:[^;]*mono/.test(st) || cls.includes(' feed ')
            };
            const block = PASTE_BLOCKS.has(tag);
            if (block) flush();
            for (const c of n.childNodes) walk(c, g);
            if (block) flush();
        };
        walk(body, { i: false, b: false, m: false });
        flush();
        if (out.length) return out;
    }
    return text
        .split(/\r?\n[ \t]*\r?\n/)
        .map((p) => p.replace(/\s*[\r\n]+\s*/g, ' ').trim())
        .filter(Boolean)
        .map((t) => [{ t }]);
}

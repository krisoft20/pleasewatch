export type DiffPart = { kind: 'eq' | 'del' | 'ins'; text: string };

const TOKEN = /\s+|[\p{L}\p{N}'’-]+|[^\s\p{L}\p{N}]/gu;

function tokens(s: string): string[] {
    return s.match(TOKEN) ?? [];
}

/** Word level diff of two paragraphs (LCS over word, space and punctuation tokens). */
export function wordDiff(a: string, b: string): DiffPart[] {
    const x = tokens(a);
    const y = tokens(b);
    let pre = 0;
    while (pre < x.length && pre < y.length && x[pre] === y[pre]) pre++;
    let suf = 0;
    while (suf < x.length - pre && suf < y.length - pre && x[x.length - 1 - suf] === y[y.length - 1 - suf]) suf++;
    const xs = x.slice(pre, x.length - suf);
    const ys = y.slice(pre, y.length - suf);

    const n = xs.length;
    const m = ys.length;
    const out: DiffPart[] = [];
    const push = (kind: DiffPart['kind'], text: string) => {
        const last = out[out.length - 1];
        if (last && last.kind === kind) last.text += text;
        else out.push({ kind, text });
    };
    if (pre) push('eq', x.slice(0, pre).join(''));

    if (n * m > 400_000) {
        push('del', xs.join(''));
        push('ins', ys.join(''));
    } else {
        const w = m + 1;
        const t = new Uint16Array((n + 1) * w);
        for (let i = n - 1; i >= 0; i--) {
            for (let j = m - 1; j >= 0; j--) {
                t[i * w + j] =
                    xs[i] === ys[j] ? t[(i + 1) * w + j + 1] + 1 : Math.max(t[(i + 1) * w + j], t[i * w + j + 1]);
            }
        }
        let i = 0;
        let j = 0;
        while (i < n && j < m) {
            if (xs[i] === ys[j]) {
                push('eq', xs[i]);
                i++;
                j++;
            } else if (t[(i + 1) * w + j] >= t[i * w + j + 1]) {
                push('del', xs[i++]);
            } else {
                push('ins', ys[j++]);
            }
        }
        while (i < n) push('del', xs[i++]);
        while (j < m) push('ins', ys[j++]);
    }
    if (suf) push('eq', x.slice(x.length - suf).join(''));
    return fold(out);
}

// "a b c" -> "a x c" reads better than a, del b, ins x, c when only a space sits between changes
function fold(parts: DiffPart[]): DiffPart[] {
    const out: DiffPart[] = [];
    let k = 0;
    while (k < parts.length) {
        if (parts[k].kind === 'eq') {
            out.push({ ...parts[k++] });
            continue;
        }
        let del = '';
        let ins = '';
        while (k < parts.length) {
            const p = parts[k];
            if (p.kind === 'del') del += p.text;
            else if (p.kind === 'ins') ins += p.text;
            else if (/^\s+$/.test(p.text) && k + 1 < parts.length && parts[k + 1].kind !== 'eq') {
                del += p.text;
                ins += p.text;
            } else break;
            k++;
        }
        if (del) out.push({ kind: 'del', text: del });
        if (ins) out.push({ kind: 'ins', text: ins });
    }
    return out;
}

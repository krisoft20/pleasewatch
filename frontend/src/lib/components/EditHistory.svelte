<script lang="ts">
    import { api, type RevisionChange, type RevisionRow } from '#lib/api.ts';
    import { explain } from '#lib/errors.ts';
    import { bookEditsUrl } from '#lib/books.ts';
    import { fmtDateTime } from '#lib/format.ts';
    import { plural, t } from '#lib/i18n.svelte.ts';
    import { ask, tellError } from '#lib/notices.svelte.ts';
    import { wordDiff } from '#lib/wordDiff.ts';
    import Icon from './Icon.svelte';

    type Props = {
        olKey: string;
        isAdmin: boolean;
        reloadKey: number;
        currentHref: string;
        onClose: () => void;
        onRestored: () => void | Promise<void>;
        onOpenChapter: (href: string) => void;
    };

    let { olKey, isAdmin, reloadKey, currentHref, onClose, onRestored, onOpenChapter }: Props = $props();

    let rows = $state<RevisionRow[]>([]);
    let loading = $state(true);
    let err = $state('');
    let open = $state<number | null>(null);
    let details = $state<Record<number, RevisionChange[]>>({});
    let busy = $state(false);

    const unmerged = $derived(rows.filter((r) => !r.revision.merged_at && r.revision.changes > 0).length);
    const oldestRestorable = $derived(rows.findLast((r) => r.restorable_before)?.revision.id ?? null);
    // chain flags only go from true to false down the list, so this is the one break
    const breakAt = $derived(rows.findIndex((r) => !r.current && !r.restorable));

    $effect(() => {
        void reloadKey;
        void load();
    });

    async function load() {
        try {
            rows = await api.bookRevisions(olKey);
            err = '';
            if (open != null) {
                const id = open;
                details = { ...details, [id]: (await api.bookRevision(olKey, id)).changes };
            }
        } catch (e) {
            err = explain(e, t('edit.history.failed'));
        } finally {
            loading = false;
        }
    }

    async function toggle(id: number) {
        if (open === id) {
            open = null;
            return;
        }
        open = id;
        if (!details[id]) {
            try {
                const d = await api.bookRevision(olKey, id);
                details = { ...details, [id]: d.changes };
            } catch (e) {
                err = explain(e, t('edit.history.failed'));
            }
        }
    }

    async function restore(id: number, before: boolean) {
        const agreed = await ask({
            title: t(before ? 'edit.hist.confirm_before' : 'edit.hist.confirm'),
            body: t('edit.hist.confirm.body'),
            action: t('edit.hist.yes')
        });
        if (!agreed) return;
        busy = true;
        try {
            await api.bookRevisionRestore(olKey, id, before);
            open = null;
            await load();
            await onRestored();
        } catch (e) {
            tellError(e, t('common.save_failed'));
        } finally {
            busy = false;
        }
    }

    async function markMerged() {
        busy = true;
        try {
            await api.bookEditsMerged(olKey, { until: new Date().toISOString() });
            await load();
        } catch (e) {
            tellError(e, t('common.save_failed'));
        } finally {
            busy = false;
        }
    }

    function title(r: RevisionRow): string {
        const v = r.revision;
        if (v.kind === 'restore') return t('edit.hist.kind.restore');
        if (v.kind === 'restore_before') return t('edit.hist.kind.restore_before');
        return v.chapter_title || v.chapter_href || '';
    }

    function grouped(changes: RevisionChange[]) {
        const out: { href: string; title: string; items: RevisionChange[] }[] = [];
        for (const c of changes) {
            let g = out.find((x) => x.href === c.chapter_href);
            if (!g) {
                g = { href: c.chapter_href, title: c.chapter_title ?? c.chapter_href, items: [] };
                out.push(g);
            }
            g.items.push(c);
        }
        return out;
    }
</script>

<aside class="pw-hist" aria-label={t('edit.history')}>
    <div class="pw-hist-head">
        <h2>{t('edit.history')}</h2>
        <button class="pw-tool" onclick={onClose} aria-label={t('common.close')} title={t('common.close')}>
            <Icon name="close" class="w-[18px] h-[18px]" strokeWidth={2} />
        </button>
    </div>

    {#if isAdmin && unmerged > 0}
        <div class="pw-hist-merge">
            <span>{plural('edit.hist.unmerged', unmerged)}</span>
            <div class="pw-hist-merge-row">
                <a class="pw-btn" href={bookEditsUrl(olKey)} download>{t('edit.hist.export')}</a>
                <button class="pw-btn" disabled={busy} onclick={markMerged}>{t('edit.hist.mark_merged')}</button>
            </div>
        </div>
    {/if}

    {#if err}
        <p class="pw-hist-err">{err}</p>
    {/if}

    <div class="pw-hist-list">
        {#if loading}
            {#each [0, 1, 2] as _}
                <div class="pw-hist-skel"></div>
            {/each}
        {:else if rows.length === 0}
            <p class="pw-hist-empty">{t('edit.hist.empty')}</p>
        {:else}
            {#each rows as r, k (r.revision.id)}
                {@const v = r.revision}
                {#if k === breakAt}
                    <p class="pw-hist-break">{t('edit.hist.replaced')}</p>
                {/if}
                <div class="pw-hist-item" class:is-open={open === v.id}>
                    <button class="pw-hist-row" onclick={() => toggle(v.id)} aria-expanded={open === v.id}>
                        <span class="pw-hist-line1">
                            <span class="pw-hist-who">{v.username ?? t('edit.hist.someone')}</span>
                            <span class="pw-hist-when">{fmtDateTime(v.updated_at)}</span>
                        </span>
                        <span class="pw-hist-line2">
                            <span class="pw-hist-what">{title(r)}</span>
                            <span class="pw-hist-count">{plural('edit.hist.paras', v.changes)}</span>
                            {#if r.current}<span class="pw-tag is-current">{t('edit.hist.current')}</span>{/if}
                            {#if isAdmin && v.merged_at}<span class="pw-tag">{t('edit.hist.merged')}</span>{/if}
                        </span>
                    </button>

                    {#if open === v.id}
                        <div class="pw-hist-detail">
                            {#if !details[v.id]}
                                <div class="pw-hist-skel small"></div>
                            {:else}
                                {#each grouped(details[v.id]) as g (g.href)}
                                    {#if g.href !== currentHref || v.kind !== 'edit'}
                                        <button class="pw-hist-chapter" onclick={() => onOpenChapter(g.href)}
                                            >{g.title}</button
                                        >
                                    {/if}
                                    {#each g.items as c (c.para_index)}
                                        <div class="pw-hist-change">
                                            <div class="pw-hist-pn">
                                                {t('edit.hist.paragraph', { n: c.para_index + 1 })}
                                            </div>
                                            <p class="pw-hist-diff">
                                                {#each wordDiff(c.old_plain, c.new_plain) as part}
                                                    {#if part.kind === 'eq'}{part.text}{:else if part.kind === 'del'}<del
                                                            >{part.text}</del
                                                        >{:else}<ins>{part.text}</ins>{/if}
                                                {/each}
                                            </p>
                                            {#if c.old_plain === c.new_plain && c.old_text !== c.new_text}
                                                <p class="pw-hist-fmt">{c.old_text} → {c.new_text}</p>
                                            {/if}
                                        </div>
                                    {/each}
                                {/each}
                            {/if}

                            <div class="pw-hist-actions">
                                {#if r.restorable}
                                    <button class="pw-btn" disabled={busy} onclick={() => restore(v.id, false)}>
                                        {t('edit.hist.restore')}
                                    </button>
                                {/if}
                                {#if r.restorable_before && oldestRestorable === v.id}
                                    <button class="pw-btn" disabled={busy} onclick={() => restore(v.id, true)}>
                                        {t('edit.hist.restore_before')}
                                    </button>
                                {/if}
                            </div>
                        </div>
                    {/if}
                </div>
            {/each}
        {/if}
    </div>
</aside>

<style>
    .pw-hist {
        position: sticky;
        top: var(--ed-bar, 56px);
        height: calc(100dvh - var(--ed-bar, 56px));
        display: flex;
        flex-direction: column;
        background: var(--pw-deep);
        border-left: 1px solid var(--pw-line);
        animation: pw-hist-in 0.2s cubic-bezier(0.2, 0.7, 0.2, 1);
    }
    @keyframes pw-hist-in {
        from {
            opacity: 0;
            transform: translateX(12px);
        }
    }
    .pw-hist-head {
        display: flex;
        align-items: center;
        justify-content: space-between;
        padding: 16px 12px 10px 18px;
    }
    h2 {
        margin: 0;
        font-size: 17px;
        font-weight: 600;
        letter-spacing: -0.02em;
    }
    .pw-hist-merge {
        margin: 0 12px 10px;
        padding: 10px 12px;
        border-radius: 10px;
        background: color-mix(in oklch, var(--pw-accent) 10%, transparent);
        display: flex;
        flex-direction: column;
        gap: 8px;
        font-size: 13px;
        color: var(--pw-fg-soft);
    }
    .pw-hist-merge-row {
        display: flex;
        flex-wrap: wrap;
        gap: 8px;
    }
    .pw-hist-err {
        margin: 0 18px 10px;
        font-size: 13px;
        color: var(--ed-warn);
    }
    .pw-hist-list {
        flex: 1;
        overflow-y: auto;
        padding: 0 8px 24px;
        scrollbar-width: thin;
        scrollbar-color: rgb(var(--ed-ink) / 0.12) transparent;
    }
    .pw-hist-empty {
        padding: 12px 10px;
        font-size: 13px;
        line-height: 1.5;
        color: var(--pw-fg-dim);
    }
    .pw-hist-break {
        margin: 10px 10px 6px;
        font-size: 12.5px;
        color: var(--pw-fg-faint);
    }
    .pw-hist-item {
        border-radius: 10px;
        transition: background 0.12s ease;
    }
    .pw-hist-item.is-open {
        background: rgb(var(--ed-ink) / 0.035);
    }
    .pw-hist-row {
        display: flex;
        flex-direction: column;
        gap: 3px;
        width: 100%;
        padding: 10px 10px;
        border: 0;
        border-radius: 10px;
        background: transparent;
        color: inherit;
        text-align: left;
        cursor: pointer;
    }
    .pw-hist-row:hover {
        background: rgb(var(--ed-ink) / 0.04);
    }
    .pw-hist-row:focus-visible,
    .pw-hist-chapter:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: 2px;
    }
    .pw-hist-line1,
    .pw-hist-line2 {
        display: flex;
        align-items: baseline;
        gap: 8px;
        min-width: 0;
    }
    .pw-hist-who {
        font-size: 13.5px;
        font-weight: 600;
        color: var(--pw-fg);
    }
    .pw-hist-when {
        margin-left: auto;
        font-size: 13px;
        color: var(--pw-fg-faint);
        font-variant-numeric: tabular-nums;
        white-space: nowrap;
    }
    .pw-hist-what {
        font-size: 12.5px;
        color: var(--pw-fg-dim);
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        min-width: 0;
    }
    .pw-hist-count {
        flex: none;
        font-size: 13px;
        color: var(--pw-fg-faint);
    }
    .is-current {
        background: color-mix(in oklab, var(--pw-accent) 20%, transparent);
        color: var(--pw-accent);
    }
    .pw-hist-detail {
        padding: 2px 10px 12px;
    }
    .pw-hist-chapter {
        display: block;
        margin: 6px 0 2px;
        padding: 0;
        border: 0;
        background: none;
        color: var(--pw-accent);
        font-size: 13px;
        text-decoration: underline;
        text-underline-offset: 3px;
        cursor: pointer;
    }
    .pw-hist-change + .pw-hist-change {
        margin-top: 10px;
    }
    .pw-hist-pn {
        font-size: 12.5px;
        color: var(--pw-fg-faint);
        margin-bottom: 2px;
        font-variant-numeric: tabular-nums;
    }
    .pw-hist-diff {
        margin: 0;
        font-family: 'Iowan Old Style', 'Palatino Linotype', Palatino, Georgia, serif;
        font-size: 14.5px;
        line-height: 1.55;
        color: var(--pw-fg-soft);
        white-space: pre-wrap;
        overflow-wrap: break-word;
    }
    .pw-hist-diff del {
        color: var(--ed-del);
        background: var(--ed-del-bg);
        text-decoration: line-through;
        text-decoration-color: color-mix(in srgb, var(--ed-del) 80%, transparent);
        border-radius: 3px;
    }
    .pw-hist-diff :global(del + ins) {
        margin-left: 3px;
    }
    .pw-hist-diff ins {
        color: var(--ed-ins);
        background: var(--ed-ins-bg);
        text-decoration: underline;
        text-decoration-color: color-mix(in srgb, var(--ed-ins) 60%, transparent);
        text-underline-offset: 3px;
        border-radius: 3px;
    }
    .pw-hist-fmt {
        margin: 4px 0 0;
        font-size: 13px;
        color: var(--pw-fg-dim);
        overflow-wrap: anywhere;
    }
    .pw-hist-actions {
        display: flex;
        flex-wrap: wrap;
        gap: 8px;
        margin-top: 14px;
    }
    .pw-hist-skel {
        height: 52px;
        margin: 4px 2px;
        border-radius: 10px;
        background: rgb(var(--ed-ink) / 0.04);
        animation: pw-pulse 1.6s ease-in-out infinite;
    }
    .pw-hist-skel.small {
        height: 40px;
    }

    @media (max-width: 1180px) {
        .pw-hist {
            position: fixed;
            top: var(--ed-bar, 56px);
            right: 0;
            bottom: 0;
            width: min(400px, 100vw);
            height: auto;
            z-index: 45;
            box-shadow: -18px 0 40px var(--ed-shadow);
        }
    }
    @media (max-width: 900px) {
        .pw-hist {
            width: 100vw;
            border-left: 0;
            padding-bottom: env(safe-area-inset-bottom);
        }
        .pw-hist-row {
            min-height: 52px;
        }
    }
    @media (prefers-reduced-motion: reduce) {
        .pw-hist,
        .pw-hist-skel {
            animation: none;
        }
    }
</style>

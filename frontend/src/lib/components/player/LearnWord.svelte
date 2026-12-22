<script lang="ts">
    import { t } from '#lib/i18n.svelte.ts';
    import { learn } from '#lib/learn.svelte.ts';
    import type { LearnLookup, LearnMeaning, WordStatus } from '#lib/api.ts';
    import Icon from '../Icon.svelte';

    /** Most dictionary senses listed before "more". */
    const SENSES_SHOWN = 3;
    /** Words of a meaning copied onto a flashcard. */
    const CARD_MEANING_PARTS = 4;
    /** Part of speech the dictionary gives when it has none. */
    const UNKNOWN_POS = 'unknown';

    let {
        lang,
        gloss,
        word,
        isMobile,
        onSpeak,
        onSave,
        onClose
    }: {
        lang: string;
        gloss: string;
        word: string;
        isMobile: boolean;
        onSpeak: (text: string) => void;
        /** makes a flashcard for the lemma from the current line */
        onSave: (lemma: string, headword: string, meaning: string) => Promise<void>;
        onClose: () => void;
    } = $props();

    let found = $state<LearnLookup | null>(null);
    let failed = $state<string | null>(null);
    let saving = $state(false);
    let saved = $state(false);
    let showAll = $state(false);

    $effect(() => {
        const w = word;
        found = null;
        failed = null;
        saved = false;
        showAll = false;
        learn
            .lookup(lang, w, gloss)
            .then((r) => {
                if (w === word) found = r;
            })
            .catch((e) => {
                if (w !== word) return;
                failed = e?.status === 503 ? t('learn.dict_building') : t('learn.dict_error');
            });
    });

    const first = $derived<LearnMeaning | null>(found?.meanings[0] ?? null);
    const compound = $derived(found?.compound ?? null);
    /** what the header shows: the compound, or the first meaning */
    const head = $derived(compound ?? first);
    const lemma = $derived(compound?.lemma ?? first?.lemma ?? learn.lemmaOf(lang, word) ?? word.toLowerCase());
    const status = $derived.by(() => {
        learn.version;
        return learn.statusOfLemma(lang, lemma);
    });

    /** A label from i18n for a dictionary tag or part of speech, or the raw value. */
    function label(kind: 'tag' | 'pos', key: string): string {
        const k = `learn.${kind}.${key}`;
        const v = t(k);
        return v === k ? key : v;
    }

    function formNote(tags: string[][]): string {
        return tags.map((group) => group.map((g) => label('tag', g)).join(' ')).join(' / ');
    }

    function meaningText(m: LearnMeaning): string {
        if (m.glosses.length > 0) return m.glosses.slice(0, CARD_MEANING_PARTS).join('; ');
        const tr = [...new Set(m.senses.flatMap((s) => s.translations))];
        return tr.slice(0, CARD_MEANING_PARTS).join(', ');
    }

    /** "das Haus · die Häuser" */
    function headwordOf(m: { lemma: string; article: string | null; plural: string | null }): string {
        const head = m.article ? `${m.article} ${m.lemma}` : m.lemma;
        return m.plural ? `${head} · ${m.plural}` : head;
    }

    async function setStatus(s: WordStatus) {
        await learn.setStatus(lang, lemma, status === s ? 'new' : s);
    }

    async function save() {
        if (saving || saved) return;
        saving = true;
        try {
            const meaning = compound
                ? compound.parts.map((p) => p.gloss ?? p.lemma).join(' + ')
                : first
                  ? meaningText(first)
                  : '';
            await onSave(lemma, head ? headwordOf({ ...head, lemma }) : lemma, meaning);
            await learn.setStatus(lang, lemma, 'learning', false);
            saved = true;
        } finally {
            saving = false;
        }
    }
</script>

<div
    class="learn-word {isMobile ? 'is-mobile' : ''}"
    role="dialog"
    aria-label={word}
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={() => {}}
>
    <div class="flex items-start gap-2">
        <div class="min-w-0 flex-1">
            <div class="flex items-baseline gap-2 flex-wrap">
                <span class="lemma">
                    {#if head?.article}<span class="dim">{head.article}</span>{/if}
                    {lemma}
                </span>
                {#if head?.plural}<span class="dim">· {head.plural}</span>{/if}
                {#if !compound && first?.ipa}<span class="dim">{first.ipa}</span>{/if}
            </div>
            {#if compound}
                <div class="dim">
                    {t('learn.compound')}: <span class="mark">{compound.parts.map((p) => p.lemma).join(' + ')}</span>
                </div>
            {:else if first}
                <div class="dim">
                    {#if first.pos !== UNKNOWN_POS}{label('pos', first.pos)}{/if}{#each first.tags as tag}, {label(
                            'tag',
                            tag
                        )}{/each}
                    {#if first.form_tags.length > 0 && (found?.base ?? word).toLowerCase() !== lemma.toLowerCase()}
                        <span class="mark"> · {found?.base ?? word}: {formNote(first.form_tags)}</span>
                    {/if}
                    {#if found?.expanded}
                        <span class="mark"> · {t('learn.short_for', { word, full: found.expanded })}</span>
                    {/if}
                </div>
            {/if}
        </div>
        <button class="pw-mini" onclick={() => onSpeak(lemma)} aria-label={t('learn.listen')} title={t('learn.listen')}>
            <Icon name="volume-high" class="w-4 h-4" />
        </button>
        <button class="pw-mini" onclick={onClose} aria-label={t('learn.close')} title={t('learn.close')}>
            <Icon name="close" class="w-4 h-4" />
        </button>
    </div>

    <div class="learn-body">
        {#if failed}
            <p class="dim">{failed}</p>
        {:else if !found}
            <Icon name="spinner" class="w-4 h-4 animate-spin dim" />
        {:else if found.meanings.length === 0 && !compound}
            <p class="dim">{t('learn.not_found')}</p>
        {:else}
            {#if compound}
                <ul class="learn-parts">
                    {#each compound.parts as p}
                        <li>
                            <span class="bright">{p.lemma}</span>
                            {#if p.gloss}<span class="dim">{p.gloss}</span>{/if}
                        </li>
                    {/each}
                </ul>
            {/if}
            {#each compound ? (showAll ? found.meanings : []) : showAll ? found.meanings : found.meanings.slice(0, 1) as m, mi}
                {#if mi > 0 || compound}
                    <div class="dim gap">
                        {#if m.article}{m.article}{/if}
                        {m.lemma}{#if m.pos !== UNKNOWN_POS}
                            · {label('pos', m.pos)}{/if}
                    </div>
                {/if}
                {#if m.glosses.length > 0}
                    <p class="means">{m.glosses.slice(0, showAll ? undefined : SENSES_SHOWN).join('; ')}</p>
                {/if}
                {#if m.senses.length > 0 && (m.glosses.length === 0 || showAll)}
                    <ol class="learn-senses">
                        {#each m.senses.slice(0, showAll ? undefined : SENSES_SHOWN) as s}
                            <li>
                                {#if s.translations.length > 0}<span class="bright">{s.translations.join(', ')}</span>
                                    <span class="dim">·</span>{/if}
                                <span class="dim">{s.definition}</span>
                            </li>
                        {/each}
                    </ol>
                {/if}
            {/each}
            {#if !showAll && (found.meanings.length > 1 || (compound && found.meanings.length > 0) || found.meanings.some((m) => m.senses.length > (m.glosses.length === 0 ? SENSES_SHOWN : 0) || m.glosses.length > SENSES_SHOWN))}
                <button class="link" onclick={() => (showAll = true)}>{t('learn.more')}</button>
            {/if}
        {/if}
    </div>

    <div class="flex items-center gap-1.5 mt-2.5">
        <button class="pw-btn is-go" onclick={save} disabled={saving || saved || !!failed}>
            {#if saving}<Icon name="spinner" class="w-3.5 h-3.5 animate-spin" />{/if}
            {saved ? t('learn.saved') : t('learn.save')}
        </button>
        <button class="pw-btn" class:is-on={status === 'known'} onclick={() => setStatus('known')}
            >{t('learn.known')}</button
        >
        <button class="pw-btn" class:is-on={status === 'ignored'} onclick={() => setStatus('ignored')}
            >{t('learn.ignore')}</button
        >
        {#if saved}
            <a class="link ml-auto" href="/learn">{t('learn.review_link')}</a>
        {/if}
    </div>
    {#if learn.status?.attribution}
        <p class="source">{learn.status.attribution}</p>
    {/if}
</div>

<style>
    .learn-word {
        position: absolute;
        z-index: 40;
        bottom: calc(100% + 12px);
        left: 50%;
        width: min(440px, 92vw);
        max-height: 50vh;
        padding: 14px 16px;
        overflow-y: auto;
        border-radius: 14px;
        background: var(--pw-bg);
        box-shadow:
            0 0 0 1px var(--pw-line),
            0 24px 60px -18px rgb(0 0 0 / 0.6);
        color: var(--pw-fg-soft);
        font-size: 13.5px;
        line-height: 1.45;
        text-align: left;
        transform: translateX(-50%);
        pointer-events: auto;
    }
    .learn-word.is-mobile {
        position: fixed;
        right: 0;
        bottom: 0;
        left: 0;
        width: auto;
        max-height: 60vh;
        padding-bottom: max(16px, env(safe-area-inset-bottom));
        border-radius: 16px 16px 0 0;
        transform: none;
    }
    .lemma {
        color: var(--pw-fg);
        font-size: 19px;
        font-weight: 600;
        letter-spacing: -0.01em;
    }
    .lemma .dim {
        font-weight: 400;
    }
    .dim {
        color: var(--pw-fg-dim);
    }
    .bright {
        color: var(--pw-fg);
    }
    .mark,
    .link {
        color: var(--pw-accent);
    }
    .link {
        padding: 4px 0;
    }
    .link:hover {
        text-decoration: underline;
    }
    .gap {
        margin-top: 8px;
    }
    .means {
        color: var(--pw-fg);
        font-size: 15px;
    }
    .source {
        margin-top: 10px;
        color: var(--pw-fg-faint);
        font-size: 12px;
    }
    .learn-body {
        margin-top: 8px;
    }
    .learn-parts li {
        display: flex;
        gap: 8px;
    }
    .learn-senses {
        margin-top: 4px;
        padding-left: 18px;
        list-style: decimal;
    }
    .learn-senses li + li {
        margin-top: 2px;
    }
    .pw-btn {
        height: 36px;
        padding: 0 13px;
        font-size: 13.5px;
    }
    .pw-btn.is-on {
        background: var(--pw-up3);
        color: var(--pw-accent);
    }
    .pw-btn:disabled {
        opacity: 0.6;
    }
</style>

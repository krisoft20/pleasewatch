<script lang="ts">
    import { t } from '#lib/i18n.ts';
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
                failed = e?.status === 503 ? $t('learn.dict_building') : $t('learn.dict_error');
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
        const v = $t(k);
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
                <span class="text-[17px] font-semibold text-white">
                    {#if head?.article}<span class="text-gray-400 font-normal">{head.article}</span>{/if}
                    {lemma}
                </span>
                {#if head?.plural}<span class="text-[12px] text-gray-400">· {head.plural}</span>{/if}
                {#if !compound && first?.ipa}<span class="text-[12px] text-gray-500">{first.ipa}</span>{/if}
            </div>
            {#if compound}
                <div class="text-[11px] text-gray-400 mt-0.5">
                    {$t('learn.compound')}: <span class="text-primary-300">{compound.parts.map((p) => p.lemma).join(' + ')}</span>
                </div>
            {:else if first}
                <div class="text-[11px] text-gray-400 mt-0.5">
                    {#if first.pos !== UNKNOWN_POS}{label('pos', first.pos)}{/if}{#each first.tags as tag}, {label('tag', tag)}{/each}
                    {#if first.form_tags.length > 0 && (found?.base ?? word).toLowerCase() !== lemma.toLowerCase()}
                        <span class="text-primary-300"> · {found?.base ?? word}: {formNote(first.form_tags)}</span>
                    {/if}
                    {#if found?.expanded}
                        <span class="text-primary-300"> · {$t('learn.short_for', { word, full: found.expanded })}</span>
                    {/if}
                </div>
            {/if}
        </div>
        <button class="learn-icon" onclick={() => onSpeak(lemma)} aria-label={$t('learn.listen')} title={$t('learn.listen')}>
            <Icon name="volume-high" class="w-4 h-4" />
        </button>
        <button class="learn-icon" onclick={onClose} aria-label={$t('learn.close')} title={$t('learn.close')}>
            <Icon name="close" class="w-4 h-4" />
        </button>
    </div>

    <div class="learn-body">
        {#if failed}
            <p class="text-[12px] text-gray-400">{failed}</p>
        {:else if !found}
            <Icon name="spinner" class="w-4 h-4 animate-spin text-gray-500" />
        {:else if found.meanings.length === 0 && !compound}
            <p class="text-[12px] text-gray-400">{$t('learn.not_found')}</p>
        {:else}
            {#if compound}
                <ul class="learn-parts">
                    {#each compound.parts as p}
                        <li>
                            <span class="text-white">{p.lemma}</span>
                            {#if p.gloss}<span class="text-gray-400">{p.gloss}</span>{/if}
                        </li>
                    {/each}
                </ul>
            {/if}
            {#each compound ? (showAll ? found.meanings : []) : showAll ? found.meanings : found.meanings.slice(0, 1) as m, mi}
                {#if mi > 0 || compound}
                    <div class="text-[11px] text-gray-500 mt-2">
                        {#if m.article}{m.article}{/if} {m.lemma}{#if m.pos !== UNKNOWN_POS} · {label('pos', m.pos)}{/if}
                    </div>
                {/if}
                {#if m.glosses.length > 0}
                    <p class="text-[13px] text-white leading-snug">{m.glosses.slice(0, showAll ? undefined : SENSES_SHOWN).join('; ')}</p>
                {/if}
                {#if m.senses.length > 0 && (m.glosses.length === 0 || showAll)}
                    <ol class="learn-senses">
                        {#each m.senses.slice(0, showAll ? undefined : SENSES_SHOWN) as s}
                            <li>
                                {#if s.translations.length > 0}<span class="text-white">{s.translations.join(', ')}</span>
                                    <span class="text-gray-500">·</span>{/if}
                                <span class="text-gray-400">{s.definition}</span>
                            </li>
                        {/each}
                    </ol>
                {/if}
            {/each}
            {#if !showAll && (found.meanings.length > 1 || (compound && found.meanings.length > 0) || found.meanings.some((m) => m.senses.length > (m.glosses.length === 0 ? SENSES_SHOWN : 0) || m.glosses.length > SENSES_SHOWN))}
                <button class="text-[11px] text-primary-400 hover:text-primary-300 mt-1" onclick={() => (showAll = true)}
                    >{$t('learn.more')}</button
                >
            {/if}
        {/if}
    </div>

    <div class="flex items-center gap-1.5 mt-2.5">
        <button class="learn-btn is-primary" onclick={save} disabled={saving || saved || !!failed}>
            {#if saving}<Icon name="spinner" class="w-3.5 h-3.5 animate-spin" />{/if}
            {saved ? $t('learn.saved') : $t('learn.save')}
        </button>
        <button class="learn-btn" class:is-on={status === 'known'} onclick={() => setStatus('known')}>{$t('learn.known')}</button>
        <button class="learn-btn" class:is-on={status === 'ignored'} onclick={() => setStatus('ignored')}
            >{$t('learn.ignore')}</button
        >
        {#if saved}
            <a class="ml-auto text-[11px] text-primary-400 hover:text-primary-300" href="/learn">{$t('learn.review_link')}</a>
        {/if}
    </div>
    {#if learn.status?.attribution}
        <p class="text-[9.5px] text-gray-600 mt-2">{learn.status.attribution}</p>
    {/if}
</div>

<style>
    .learn-word {
        position: absolute;
        left: 50%;
        bottom: calc(100% + 12px);
        transform: translateX(-50%);
        width: min(420px, 92vw);
        max-height: 50vh;
        overflow-y: auto;
        padding: 12px 14px;
        border-radius: 14px;
        background: rgba(12, 12, 14, 0.94);
        border: 1px solid rgba(255, 255, 255, 0.08);
        box-shadow: 0 12px 40px rgba(0, 0, 0, 0.5);
        text-align: left;
        pointer-events: auto;
        z-index: 40;
        backdrop-filter: blur(8px);
    }
    .learn-word.is-mobile {
        position: fixed;
        left: 0;
        right: 0;
        bottom: 0;
        transform: none;
        width: auto;
        max-height: 60vh;
        border-radius: 16px 16px 0 0;
        padding-bottom: max(14px, env(safe-area-inset-bottom));
    }
    .learn-body {
        margin-top: 8px;
    }
    .learn-parts {
        font-size: 12.5px;
        line-height: 1.45;
    }
    .learn-parts li {
        display: flex;
        gap: 0.5rem;
    }
    .learn-senses {
        list-style: decimal;
        padding-left: 1.1rem;
        margin-top: 4px;
        font-size: 12px;
        line-height: 1.4;
    }
    .learn-senses li + li {
        margin-top: 2px;
    }
    .learn-icon {
        padding: 6px;
        border-radius: 8px;
        color: rgb(156 163 175);
    }
    .learn-icon:hover {
        color: white;
        background: rgba(255, 255, 255, 0.08);
    }
    .learn-btn {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        min-height: 32px;
        padding: 0 12px;
        border-radius: 9px;
        font-size: 12px;
        color: rgb(209 213 219);
        background: rgba(255, 255, 255, 0.07);
    }
    .learn-btn:hover:not(:disabled) {
        background: rgba(255, 255, 255, 0.13);
        color: white;
    }
    .learn-btn.is-on {
        background: rgba(255, 255, 255, 0.18);
        color: white;
    }
    .learn-btn.is-primary {
        background: var(--color-primary-600, #2563eb);
        color: white;
    }
    .learn-btn:disabled {
        opacity: 0.6;
    }
</style>

<script lang="ts">
    import { onMount } from 'svelte';
    import { api, type LearnCard } from '#lib/api.ts';
    import { learn } from '#lib/learn.svelte.ts';
    import { t, lang as uiLang } from '#lib/i18n.ts';
    import Icon from '#lib/components/Icon.svelte';

    type Rating = 1 | 2 | 3 | 4;
    const RATINGS: { rating: Rating; key: string }[] = [
        { rating: 1, key: 'learn.again' },
        { rating: 2, key: 'learn.hard' },
        { rating: 3, key: 'learn.good' },
        { rating: 4, key: 'learn.easy' }
    ];
    /** Interval units for the answer buttons, largest first. */
    const UNITS: [Intl.RelativeTimeFormatUnit, number][] = [
        ['year', 365 * 86400],
        ['month', 30 * 86400],
        ['day', 86400],
        ['hour', 3600],
        ['minute', 60]
    ];

    let lang = $state<string | null>(null);
    let tab = $state<'review' | 'words'>('review');
    let due = $state<LearnCard[]>([]);
    let all = $state<LearnCard[]>([]);
    let loaded = $state(false);
    let revealed = $state(false);
    let busy = $state(false);
    let audioEl = $state<HTMLAudioElement | null>(null);

    const current = $derived(due[0] ?? null);
    const locale = $derived($uiLang.toLowerCase());

    onMount(async () => {
        const status = await learn.ensureStatus();
        lang = status?.langs[0] ?? null;
        await reload();
    });

    async function reload() {
        if (!lang) {
            loaded = true;
            return;
        }
        [due, all] = await Promise.all([api.learnCards(lang, true), api.learnCards(lang, false)]);
        revealed = false;
        loaded = true;
    }

    /** "in 10 min", "in 3 days" for an interval in seconds. */
    function inTime(secs: number): string {
        const fmt = new Intl.RelativeTimeFormat(locale, { numeric: 'auto', style: 'short' });
        for (const [unit, size] of UNITS) {
            if (secs >= size) return fmt.format(Math.round(secs / size), unit);
        }
        return fmt.format(1, 'minute');
    }

    const nextDue = $derived.by(() => {
        if (all.length === 0) return null;
        const soonest = Math.min(...all.map((c) => Date.parse(c.due)));
        return inTime(Math.max(0, (soonest - Date.now()) / 1000));
    });

    /** The sentence split around the saved word, so it can be marked. */
    function marked(card: LearnCard): [string, string, string] {
        const i = card.sentence.toLowerCase().indexOf(card.word.toLowerCase());
        if (i < 0) return [card.sentence, '', ''];
        return [card.sentence.slice(0, i), card.sentence.slice(i, i + card.word.length), card.sentence.slice(i + card.word.length)];
    }

    function sceneUrl(card: LearnCard): string | null {
        if (!card.media_id) return null;
        const q = new URLSearchParams();
        if (card.episode_id) q.set('ep', card.episode_id);
        if (card.start != null) q.set('t', String(Math.floor(card.start)));
        return `/watch/${encodeURIComponent(card.media_id)}?${q}`;
    }

    function play() {
        if (!audioEl) return;
        audioEl.currentTime = 0;
        audioEl.play().catch(() => {});
    }

    async function rate(rating: Rating) {
        if (!current || busy) return;
        busy = true;
        try {
            await api.learnReview(current.id, rating);
            await reload();
        } finally {
            busy = false;
        }
    }

    async function remove(card: LearnCard) {
        await api.learnDeleteCard(card.id);
        await reload();
    }

    function onKeydown(e: KeyboardEvent) {
        if (tab !== 'review' || !current || e.target instanceof HTMLInputElement) return;
        if (!revealed && (e.key === ' ' || e.key === 'Enter')) {
            e.preventDefault();
            revealed = true;
        } else if (revealed && ['1', '2', '3', '4'].includes(e.key)) {
            e.preventDefault();
            rate(Number(e.key) as Rating);
        } else if (e.key === 'p') {
            play();
        }
    }
</script>

<svelte:head><title>{$t('learn.page_title')} - pleasewatch</title></svelte:head>
<svelte:window onkeydown={onKeydown} />

<div class="learn-page">
    <header class="learn-head">
        <a href="/" class="learn-back" aria-label="pleasewatch"><Icon name="chevron-left" class="w-5 h-5" /></a>
        <h1>{$t('learn.page_title')}</h1>
        <nav class="learn-tabs">
            <button class:is-on={tab === 'review'} onclick={() => (tab = 'review')}>
                {$t('learn.tab_review')}
                {#if due.length > 0}<span class="learn-count">{due.length}</span>{/if}
            </button>
            <button class:is-on={tab === 'words'} onclick={() => (tab = 'words')}>
                {$t('learn.tab_words')}
                {#if all.length > 0}<span class="learn-count is-dim">{all.length}</span>{/if}
            </button>
        </nav>
    </header>

    {#if !loaded}
        <Icon name="spinner" class="w-5 h-5 animate-spin text-gray-500 mx-auto mt-16" />
    {:else if all.length === 0}
        <p class="learn-note">{$t('learn.empty')}</p>
    {:else if tab === 'review'}
        {#if current}
            {@const [before, word, after] = marked(current)}
            <article class="learn-card">
                {#if current.has_image}
                    <img class="learn-still" src={api.learnCardImageUrl(current.id)} alt="" />
                {/if}
                {#if current.has_audio}
                    {#key current.id}
                        <audio bind:this={audioEl} src={api.learnCardAudioUrl(current.id)} autoplay preload="auto"></audio>
                    {/key}
                {/if}
                <p class="learn-sentence">{before}<mark>{word}</mark>{after}</p>
                {#if current.has_audio}
                    <button class="learn-play" onclick={play}>
                        <Icon name="volume-high" class="w-4 h-4" />{$t('learn.play_line')}
                    </button>
                {/if}

                {#if revealed}
                    <div class="learn-answer">
                        <p class="learn-lemma">{current.headword ?? current.lemma}</p>
                        {#if current.meaning}<p class="learn-meaning">{current.meaning}</p>{/if}
                        {#if current.translation}<p class="learn-translation">{current.translation}</p>{/if}
                        {#if sceneUrl(current)}
                            <a class="learn-scene" href={sceneUrl(current)}>{$t('learn.to_scene')}</a>
                        {/if}
                    </div>
                    <div class="learn-rate">
                        {#each RATINGS as r, i}
                            <button class="learn-rate-btn r{r.rating}" disabled={busy} onclick={() => rate(r.rating)}>
                                <span>{$t(r.key)}</span>
                                <small>{inTime(current.intervals[i])}</small>
                            </button>
                        {/each}
                    </div>
                {:else}
                    <button class="pw-btn learn-show" onclick={() => (revealed = true)}>{$t('learn.show_answer')}</button>
                {/if}
            </article>
        {:else}
            <p class="learn-note">{nextDue ? $t('learn.none_due', { when: nextDue }) : $t('learn.done')}</p>
        {/if}
    {:else}
        <ul class="learn-list">
            {#each all as card (card.id)}
                <li>
                    <div class="min-w-0 flex-1">
                        <p class="learn-list-word">
                            {card.headword ?? card.lemma}
                            {#if card.meaning}<span>· {card.meaning}</span>{/if}
                        </p>
                        <p class="learn-list-sentence">{card.sentence}</p>
                    </div>
                    {#if sceneUrl(card)}
                        <a class="learn-icon" href={sceneUrl(card)} title={$t('learn.to_scene')} aria-label={$t('learn.to_scene')}>
                            <Icon name="play" class="w-4 h-4" />
                        </a>
                    {/if}
                    <button class="learn-icon" onclick={() => remove(card)} title={$t('learn.delete')} aria-label={$t('learn.delete')}>
                        <Icon name="trash" class="w-4 h-4" />
                    </button>
                </li>
            {/each}
        </ul>
    {/if}
</div>

<style>
    .learn-page {
        max-width: 620px;
        margin: 0 auto;
        padding: 20px 16px 64px;
        min-height: 100dvh;
    }
    .learn-head {
        display: flex;
        align-items: center;
        gap: 10px;
        flex-wrap: wrap;
        margin-bottom: 20px;
    }
    .learn-head h1 {
        font-size: 20px;
        font-weight: 650;
        margin-right: auto;
    }
    .learn-back {
        padding: 6px;
        border-radius: 8px;
        color: var(--pw-fg-dim);
    }
    .learn-back:hover {
        color: var(--pw-fg);
        background: var(--pw-surface);
    }
    .learn-tabs {
        display: flex;
        gap: 4px;
        padding: 3px;
        border: 1px solid var(--pw-line);
        border-radius: 10px;
    }
    .learn-tabs button {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        padding: 6px 12px;
        border-radius: 7px;
        font-size: 13px;
        color: var(--pw-fg-dim);
    }
    .learn-tabs button.is-on {
        background: rgba(255, 255, 255, 0.08);
        color: var(--pw-fg);
    }
    .learn-count {
        font-size: 11px;
        padding: 0 6px;
        border-radius: 99px;
        background: var(--pw-accent);
        color: white;
    }
    .learn-count.is-dim {
        background: rgba(255, 255, 255, 0.1);
        color: var(--pw-fg-dim);
    }
    .learn-note {
        margin-top: 48px;
        text-align: center;
        color: var(--pw-fg-dim);
        font-size: 14px;
        line-height: 1.5;
    }
    .learn-card {
        border: 1px solid var(--pw-line);
        background: var(--pw-surface);
        border-radius: 16px;
        padding: 16px;
    }
    .learn-still {
        width: 100%;
        border-radius: 10px;
        margin-bottom: 14px;
        background: #000;
    }
    .learn-sentence {
        font-size: 20px;
        line-height: 1.4;
        font-weight: 600;
    }
    .learn-sentence mark {
        background: none;
        color: #ffd666;
        text-decoration: underline;
        text-underline-offset: 0.2em;
    }
    .learn-play {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        margin-top: 10px;
        font-size: 12.5px;
        color: var(--pw-fg-dim);
    }
    .learn-play:hover {
        color: var(--pw-fg);
    }
    .learn-show {
        margin-top: 18px;
        width: 100%;
    }
    .learn-answer {
        margin-top: 16px;
        padding-top: 14px;
        border-top: 1px solid var(--pw-line);
    }
    .learn-lemma {
        font-size: 17px;
        font-weight: 650;
    }
    .learn-meaning {
        margin-top: 2px;
        font-size: 14.5px;
    }
    .learn-translation {
        margin-top: 8px;
        font-size: 13.5px;
        color: var(--pw-fg-dim);
    }
    .learn-scene {
        display: inline-block;
        margin-top: 8px;
        font-size: 12.5px;
        color: var(--pw-accent);
    }
    .learn-rate {
        display: grid;
        grid-template-columns: repeat(4, 1fr);
        gap: 6px;
        margin-top: 16px;
    }
    .learn-rate-btn {
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 1px;
        padding: 9px 4px;
        border-radius: 10px;
        font-size: 13px;
        background: rgba(255, 255, 255, 0.07);
    }
    .learn-rate-btn small {
        font-size: 11px;
        color: var(--pw-fg-dim);
    }
    .learn-rate-btn:hover:not(:disabled) {
        background: rgba(255, 255, 255, 0.13);
    }
    .learn-rate-btn.r1 span {
        color: #ff8a8a;
    }
    .learn-rate-btn.r3 span {
        color: #8fd18f;
    }
    .learn-list {
        display: flex;
        flex-direction: column;
    }
    .learn-list li {
        display: flex;
        align-items: center;
        gap: 6px;
        padding: 10px 2px;
        border-bottom: 1px solid var(--pw-line-soft);
    }
    .learn-list-word {
        font-size: 14.5px;
        font-weight: 600;
    }
    .learn-list-word span {
        font-weight: 400;
        color: var(--pw-fg-dim);
    }
    .learn-list-sentence {
        font-size: 12.5px;
        color: var(--pw-fg-faint);
        white-space: nowrap;
        overflow: hidden;
        text-overflow: ellipsis;
    }
    .learn-icon {
        padding: 8px;
        border-radius: 8px;
        color: var(--pw-fg-faint);
    }
    .learn-icon:hover {
        color: var(--pw-fg);
        background: var(--pw-surface);
    }
</style>

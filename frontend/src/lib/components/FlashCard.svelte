<script lang="ts">
    import { fly } from 'svelte/transition';
    import { api, type LearnCard } from '#lib/api.ts';
    import { inTime, RATINGS, sceneHref, splitAtWord, type Rating } from '#lib/flashcards.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { MOTION } from '#lib/motion.ts';
    import Icon from './Icon.svelte';

    let { card, onRate }: { card: LearnCard; onRate: (rating: Rating) => Promise<void> } = $props();

    let revealed = $state(false);
    let busy = $state(false);
    let audio = $state<HTMLAudioElement>();

    const [before, word, after] = $derived(splitAtWord(card));
    const scene = $derived(sceneHref(card));

    function play() {
        if (!audio) return;
        audio.currentTime = 0;
        audio.play().catch((e) => console.error('[learn] audio failed', e));
    }

    async function rate(rating: Rating) {
        if (busy) return;
        busy = true;
        try {
            await onRate(rating);
        } finally {
            busy = false;
        }
    }

    function onkeydown(event: KeyboardEvent) {
        if (event.target instanceof HTMLInputElement || event.metaKey || event.ctrlKey || event.altKey) return;
        const onButton = event.target instanceof HTMLButtonElement || event.target instanceof HTMLAnchorElement;
        if (!revealed && !onButton && (event.key === ' ' || event.key === 'Enter')) {
            event.preventDefault();
            revealed = true;
            return;
        }
        const answer = RATINGS.find(({ rating }) => String(rating) === event.key);
        if (revealed && answer) void rate(answer.rating);
        else if (event.key === 'p') play();
    }
</script>

<svelte:window {onkeydown} />

<article in:fly={{ x: MOTION.rise * 3, duration: MOTION.medium }}>
    {#if card.has_image}<img src={api.learnCardImageUrl(card.id)} alt="" />{/if}
    {#if card.has_audio}
        <audio bind:this={audio} src={api.learnCardAudioUrl(card.id)} autoplay preload="auto"></audio>
    {/if}
    <div class="body">
        <p class="sentence" lang={card.lang}>{before}<mark>{word}</mark>{after}</p>
        <p class="links">
            {#if card.has_audio}
                <button onclick={play}><Icon name="volume-high" class="w-4 h-4" />{t('learn.play_line')}</button>
            {/if}
            {#if scene}<a href={scene}><Icon name="film" class="w-4 h-4" />{t('learn.to_scene')}</a>{/if}
        </p>
        {#if revealed}
            <div class="answer" in:fly={{ y: MOTION.rise, duration: MOTION.medium }}>
                <h2>{card.headword ?? card.lemma}</h2>
                {#if card.meaning}<p>{card.meaning}</p>{/if}
                {#if card.translation}<small>{card.translation}</small>{/if}
            </div>
        {/if}
    </div>
    <footer>
        {#if revealed}
            {#each RATINGS as { rating, label }, i (rating)}
                <button class="rate r{rating}" disabled={busy} onclick={() => rate(rating)}>
                    {t(label)}<small>{inTime(card.intervals[i])}</small>
                </button>
            {/each}
        {:else}
            <button class="pw-btn is-go" onclick={() => (revealed = true)}>{t('learn.show_answer')}</button>
        {/if}
    </footer>
</article>

<style>
    article {
        overflow: hidden;
        border-radius: 14px;
        background: var(--pw-up);
    }
    img {
        display: block;
        width: 100%;
        aspect-ratio: 16 / 9;
        object-fit: cover;
        background: var(--pw-deep);
    }
    .body {
        padding: 22px 24px 20px;
    }
    p {
        margin: 0;
    }
    .sentence {
        font-size: clamp(21px, 3.4vw, 26px);
        font-weight: 600;
        line-height: 1.35;
        letter-spacing: -0.02em;
        text-wrap: balance;
    }
    mark {
        background: none;
        color: var(--pw-star);
    }
    .links {
        display: flex;
        flex-wrap: wrap;
        gap: 6px 20px;
        margin-top: 12px;
    }
    .links > * {
        display: inline-flex;
        align-items: center;
        gap: 7px;
        padding: 4px 0;
        border: 0;
        background: none;
        color: var(--pw-fg-dim);
        font: inherit;
        font-size: 13.5px;
        font-weight: 500;
        text-decoration: none;
        cursor: pointer;
    }
    .links > :hover {
        color: var(--pw-fg);
    }
    .answer {
        margin-top: 18px;
        padding-top: 18px;
        border-top: 1px solid var(--pw-line);
        font-size: 15.5px;
        line-height: 1.5;
    }
    h2 {
        margin: 0 0 2px;
        font-size: 19px;
        font-weight: 600;
        letter-spacing: -0.02em;
    }
    small {
        color: var(--pw-fg-dim);
        font-size: 14px;
    }
    footer {
        display: flex;
        gap: 6px;
        padding: 14px;
        background: var(--pw-deep);
    }
    .rate {
        --tone: var(--pw-accent);
        display: grid;
        flex: 1;
        gap: 1px;
        justify-items: center;
        min-width: 0;
        padding: 9px 4px;
        border: 0;
        border-radius: 8px;
        background: color-mix(in oklch, var(--tone) 16%, var(--pw-up));
        color: var(--pw-fg);
        font: inherit;
        font-size: 14px;
        font-weight: 600;
        cursor: pointer;
        transition: background var(--pw-fast);
    }
    .rate small {
        font-size: 12px;
        font-weight: 500;
    }
    .rate:hover:not(:disabled) {
        background: color-mix(in oklch, var(--tone) 30%, var(--pw-up));
    }
    .r1 {
        --tone: var(--pw-danger);
    }
    .r2 {
        --tone: var(--pw-star);
    }
    .r3 {
        --tone: var(--pw-ok);
    }
    button:focus-visible,
    a:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: 2px;
    }
</style>

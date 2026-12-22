<script lang="ts">
    import { onMount } from 'svelte';
    import { flip } from 'svelte/animate';
    import { api, type LearnCard } from '#lib/api.ts';
    import ChipGroup from '#lib/components/ChipGroup.svelte';
    import EmptyState from '#lib/components/EmptyState.svelte';
    import FindField from '#lib/components/FindField.svelte';
    import FlashCard from '#lib/components/FlashCard.svelte';
    import Icon from '#lib/components/Icon.svelte';
    import TopBar from '#lib/components/TopBar.svelte';
    import { inTime, sceneHref, untilNext, type Rating } from '#lib/flashcards.ts';
    import { plural, t } from '#lib/i18n.svelte.ts';
    import { learn } from '#lib/learn.svelte.ts';
    import { MOTION } from '#lib/motion.ts';
    import { ask, tellError } from '#lib/notices.svelte.ts';
    import { refresher } from '#lib/refresher.svelte.ts';

    let tab = $state<'review' | 'words'>('review');
    let due = $state<LearnCard[]>([]);
    let all = $state<LearnCard[]>([]);
    let loading = $state(true);
    let query = $state('');

    const shown = $derived.by(() => {
        const wanted = query.trim().toLowerCase();
        return all.filter((card) =>
            [card.headword, card.lemma, card.word, card.meaning, card.sentence].some((text) =>
                text?.toLowerCase().includes(wanted)
            )
        );
    });

    async function load() {
        try {
            const lang = (await learn.ensureStatus())?.langs[0];
            if (lang) [due, all] = await Promise.all([api.learnCards(lang, true), api.learnCards(lang, false)]);
        } catch (e) {
            tellError(e, t('common.load_failed'));
        } finally {
            loading = false;
        }
    }

    onMount(load);
    $effect(() => refresher.onRefresh(load));

    async function rate(card: LearnCard, rating: Rating) {
        try {
            await api.learnReview(card.id, rating);
            await load();
        } catch (e) {
            tellError(e, t('common.save_failed'));
        }
    }

    async function remove(card: LearnCard) {
        const agreed = await ask({
            title: t('learn.delete_confirm', { word: card.headword ?? card.lemma }),
            action: t('common.delete'),
            danger: true
        });
        if (!agreed) return;
        try {
            await api.learnDeleteCard(card.id);
            await load();
        } catch (e) {
            tellError(e, t('common.save_failed'));
        }
    }
</script>

<svelte:head><title>{t('learn.page_title')} - pleasewatch</title></svelte:head>

<TopBar back />
<main class="pw-page">
    <div class="pw-section pw-section-tight">
        <h1>{t('learn.page_title')}</h1>
        {#if loading}
            <EmptyState loading />
        {:else if all.length === 0}
            <EmptyState icon="cards" title={t('learn.none')} body={t('learn.empty')} />
        {:else}
            <div class="pw-list-head">
                <ChipGroup
                    bind:value={tab}
                    label={t('learn.page_title')}
                    options={[
                        { value: 'review', label: t('learn.tab_review'), count: due.length },
                        { value: 'words', label: t('learn.tab_words'), count: all.length }
                    ]}
                />
                {#if tab === 'words'}
                    <span class="pw-list-tools"><FindField bind:value={query} label={t('learn.search')} /></span>
                {/if}
            </div>
            {#if tab === 'words'}
                {#if shown.length === 0}<EmptyState icon="search" title={t('common.none_match')} />{/if}
                <ul class="pw-rows">
                    {#each shown as card (card.id)}
                        {@const scene = sceneHref(card)}
                        <li animate:flip={{ duration: MOTION.medium }}>
                            <span class="text">
                                <b class="pw-cut">
                                    {card.headword ?? card.lemma}
                                    {#if card.meaning}<em>{card.meaning}</em>{/if}
                                </b>
                                <small class="pw-cut" lang={card.lang}>{card.sentence}</small>
                            </span>
                            {#if scene}
                                <a
                                    class="pw-mini"
                                    href={scene}
                                    aria-label={t('learn.to_scene')}
                                    title={t('learn.to_scene')}
                                >
                                    <Icon name="play" class="w-4 h-4" />
                                </a>
                            {/if}
                            <button
                                class="pw-mini is-danger"
                                onclick={() => remove(card)}
                                aria-label={t('common.delete')}
                                title={t('common.delete')}
                            >
                                <Icon name="trash" class="w-[18px] h-[18px]" />
                            </button>
                        </li>
                    {/each}
                </ul>
            {:else if due.length > 0}
                <div class="review">
                    {#key due[0].id}<FlashCard card={due[0]} onRate={(rating) => rate(due[0], rating)} />{/key}
                    <p>{plural('learn.left', due.length)}</p>
                </div>
            {:else}
                <EmptyState
                    icon="cards"
                    title={t('learn.done')}
                    body={t('learn.next', { when: inTime(untilNext(all)) })}
                />
            {/if}
        {/if}
    </div>
</main>

<style>
    h1 {
        margin: 6px 0 18px;
        font-size: 28px;
        font-weight: 600;
        letter-spacing: -0.035em;
    }
    .review {
        max-width: 620px;
        margin: 8px auto 0;
    }
    .review p {
        margin: 14px 0 0;
        color: var(--pw-fg-dim);
        font-size: 13.5px;
        text-align: center;
    }
    .text {
        flex: 1;
        min-width: 0;
        font-size: 14.5px;
        line-height: 1.45;
    }
    b {
        font-weight: 600;
    }
    em {
        margin-left: 8px;
        color: var(--pw-fg-soft);
        font-style: normal;
        font-weight: 400;
    }
    small {
        color: var(--pw-fg-dim);
        font-size: 13px;
    }
</style>

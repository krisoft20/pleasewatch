<script lang="ts">
    import type { User } from '#lib/api.ts';
    import { wholePercent } from '#lib/books.ts';
    import { bookShelf } from '#lib/bookShelf.svelte.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import Icon from './Icon.svelte';
    import YearInReview from './YearInReview.svelte';

    let { user }: { user: User } = $props();

    /** Greeting from the given hour on. */
    const HOURS: [from: number, key: string][] = [
        [22, 'late'],
        [17, 'evening'],
        [12, 'afternoon'],
        [6, 'morning'],
        [0, 'late']
    ];
    const JUST_STARTED = 5;
    const NEARLY_DONE = 75;

    let yearOpen = $state(false);

    const hour = new Date().getHours();
    const greeting = HOURS.find(([from]) => hour >= from)![1];

    const line = $derived.by(() => {
        const [first, second] = [...bookShelf.reading].sort((a, b) => (b.percent ?? 0) - (a.percent ?? 0));
        if (!first)
            return bookShelf.want.length > 0
                ? t('books.greet.waiting', { n: bookShelf.want.length })
                : t('books.greet.empty');
        const percent = wholePercent(first.percent);
        const words = { title: first.title, percent, n: bookShelf.reading.length };
        if (second) return t('books.greet.many', words);
        const stage = percent < JUST_STARTED ? 'start' : percent >= NEARLY_DONE ? 'finish' : 'middle';
        return t(`books.greet.single.${stage}`, words);
    });
</script>

<header>
    <div>
        <h1>{t(`books.greet.${greeting}`)}, <span>{user.username}</span></h1>
        <p>{line}</p>
    </div>
    {#if bookShelf.readYear > 0}
        <button class="pw-btn" onclick={() => (yearOpen = true)}>
            <Icon name="star" class="w-[18px] h-[18px]" />
            {t('books.greet.year_pill', { year: bookShelf.year, n: bookShelf.readYear })}
        </button>
    {/if}
</header>

{#if yearOpen}<YearInReview onClose={() => (yearOpen = false)} />{/if}

<style>
    header {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        justify-content: space-between;
        gap: 14px 24px;
        margin: 6px 0 26px;
    }
    h1 {
        margin: 0;
        font-size: 26px;
        font-weight: 650;
        letter-spacing: -0.025em;
    }
    h1 span {
        color: var(--pw-accent);
    }
    p {
        max-width: 60ch;
        margin: 4px 0 0;
        color: var(--pw-fg-dim);
        font-size: 14.5px;
    }
</style>

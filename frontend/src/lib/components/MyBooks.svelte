<script lang="ts">
    import type { BookShelfItem } from '#lib/api.ts';
    import { bookCover, bookReading } from '#lib/books.ts';
    import { bookShelf } from '#lib/bookShelf.svelte.ts';
    import { locale, parseTime } from '#lib/format.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import CoverShelf from './CoverShelf.svelte';
    import Dialog from './Dialog.svelte';
    import Icon from './Icon.svelte';
    import ReadingShelf from './ReadingShelf.svelte';

    const GOAL = { first: 12, max: 999 };
    const RING = 2 * Math.PI * 26;
    /** Shortest bar that is still visible, in percent of the chart. */
    const BAR_MIN = 12;

    let goalOpen = $state(false);
    let draft = $state(GOAL.first);

    const reached = $derived(bookShelf.goal ? Math.min(1, bookShelf.readYear / bookShelf.goal) : 0);
    const pages = $derived(bookShelf.readThisYear.reduce((sum, item) => sum + (item.pages ?? 0), 0));

    const months = $derived.by(() => {
        const names = new Intl.DateTimeFormat(locale(), { month: 'narrow' });
        const counts = Array.from({ length: 12 }, (_, i) => ({
            name: names.format(new Date(bookShelf.year, i, 1)),
            n: 0
        }));
        for (const item of bookShelf.readThisYear) counts[parseTime(item.finished_at)!.getMonth()].n++;
        return counts;
    });
    const most = $derived(Math.max(1, ...months.map((month) => month.n)));

    /** Finished books grouped by the month in which reading ended. */
    const history = $derived.by(() => {
        const names = new Intl.DateTimeFormat(locale(), { month: 'long', year: 'numeric' });
        const groups = new Map<string, BookShelfItem[]>();
        for (const item of bookShelf.read) {
            const date = parseTime(item.finished_at);
            const label = date ? names.format(date) : t('books.my.no_date');
            groups.set(label, [...(groups.get(label) ?? []), item]);
        }
        return [...groups];
    });

    function openGoal() {
        draft = bookShelf.goal ?? GOAL.first;
        goalOpen = true;
    }

    async function saveGoal() {
        goalOpen = false;
        try {
            await bookShelf.setGoal(draft);
        } catch (e) {
            console.error('[books] goal save failed', e);
        }
    }
</script>

<section class="year">
    <button class="goal" onclick={openGoal}>
        <svg viewBox="0 0 64 64" aria-hidden="true">
            <circle cx="32" cy="32" r="26" />
            <circle
                class="done"
                cx="32"
                cy="32"
                r="26"
                stroke-dasharray={RING}
                stroke-dashoffset={RING * (1 - reached)}
            />
            <text x="32" y="38" text-anchor="middle">{bookShelf.readYear}</text>
        </svg>
        <span>
            <b>{t('books.goal.title')} {bookShelf.year}</b>
            <small>
                {bookShelf.goal
                    ? t('books.goal.of', { n: bookShelf.readYear, goal: bookShelf.goal })
                    : t('books.goal.set')}
            </small>
        </span>
        <Icon name="pencil" class="w-4 h-4" />
    </button>
    <dl>
        {#each [['books.stats.year', bookShelf.readYear], ['books.stats.pages', pages], ['books.stats.alltime', bookShelf.readTotal]] as const as [label, value] (label)}
            <div>
                <dd>{value.toLocaleString(locale())}</dd>
                <dt>{t(label)}</dt>
            </div>
        {/each}
    </dl>
    {#if bookShelf.readThisYear.length > 0}
        <div class="chart" aria-hidden="true">
            {#each months as month, i (i)}
                <span title={String(month.n)}>
                    <i class:none={month.n === 0} style:height="{Math.max(BAR_MIN, (month.n / most) * 100)}%"></i>
                    {month.name}
                </span>
            {/each}
        </div>
    {/if}
</section>

<ReadingShelf title={t('books.my.reading')} items={bookShelf.reading.map(bookReading)} />
<CoverShelf title={t('books.my.toread')} icon="book" count items={bookShelf.want.map(bookCover)} />
{#each history as [label, items] (label)}
    <CoverShelf title={label} icon="book" count items={items.map((item) => ({ ...bookCover(item), done: true }))} />
{/each}

{#if goalOpen}
    <Dialog title={t('books.goal.title')} width={360} onClose={() => (goalOpen = false)}>
        <div class="step">
            <button class="pw-sq" onclick={() => draft--} disabled={draft <= 0} aria-label={t('common.less')}>−</button>
            <input type="number" min="0" max={GOAL.max} bind:value={draft} aria-label={t('books.goal.title')} />
            <button class="pw-sq" onclick={() => draft++} disabled={draft >= GOAL.max} aria-label={t('common.more')}>
                <Icon name="plus" class="w-4 h-4" strokeWidth={2} />
            </button>
        </div>
        {#snippet footer()}
            <button class="pw-btn is-go" onclick={saveGoal}>{t('common.save')}</button>
            <button class="pw-btn" onclick={() => (goalOpen = false)}>{t('common.cancel')}</button>
        {/snippet}
    </Dialog>
{/if}

<style>
    .year {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 20px 40px;
        margin-bottom: 30px;
    }
    .goal {
        display: flex;
        align-items: center;
        gap: 14px;
        padding: 10px 16px 10px 10px;
        border: 0;
        border-radius: 12px;
        background: var(--pw-up);
        color: inherit;
        font: inherit;
        text-align: left;
        cursor: pointer;
    }
    .goal:hover {
        background: var(--pw-up2);
    }
    .goal:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: 2px;
    }
    .goal > :global(svg:last-child) {
        color: var(--pw-fg-faint);
    }
    .goal > svg:first-child {
        width: 60px;
    }
    circle {
        fill: none;
        stroke: var(--pw-up3);
        stroke-width: 5;
    }
    .done {
        rotate: -90deg;
        stroke: var(--pw-accent);
        stroke-linecap: round;
        transform-origin: center;
        transition: stroke-dashoffset var(--pw-slow) var(--pw-ease);
    }
    text {
        fill: var(--pw-fg);
        font-size: 18px;
        font-weight: 650;
    }
    b,
    small {
        display: block;
    }
    b {
        font-size: 14.5px;
        font-weight: 600;
    }
    small {
        color: var(--pw-fg-dim);
        font-size: 13px;
    }
    dl {
        display: flex;
        gap: 32px;
        margin: 0;
    }
    dl div {
        display: flex;
        flex-direction: column;
    }
    dd {
        margin: 0;
        font-size: 22px;
        font-weight: 650;
        font-variant-numeric: tabular-nums;
        letter-spacing: -0.02em;
    }
    dt {
        color: var(--pw-fg-dim);
        font-size: 13px;
    }
    .chart {
        display: flex;
        gap: 6px;
        height: 72px;
        margin-left: auto;
    }
    .chart span {
        display: flex;
        flex-direction: column;
        justify-content: flex-end;
        width: 16px;
        color: var(--pw-fg-faint);
        font-size: 11.5px;
        text-align: center;
    }
    .chart i {
        display: block;
        margin-bottom: 4px;
        border-radius: 3px;
        background: var(--pw-accent);
    }
    .chart .none {
        background: var(--pw-up2);
    }
    .step {
        display: flex;
        align-items: center;
        justify-content: center;
        gap: 14px;
        padding: 14px 0 8px;
    }
    .step button {
        background: var(--pw-up2);
        font-size: 20px;
    }
    input {
        width: 96px;
        border: 0;
        background: none;
        color: inherit;
        font: inherit;
        font-size: 40px;
        font-weight: 650;
        text-align: center;
        appearance: textfield;
    }
    input::-webkit-inner-spin-button {
        display: none;
    }
    input:focus-visible {
        border-radius: 8px;
        outline: 2px solid var(--pw-accent);
    }
    @media (max-width: 640px) {
        .chart {
            width: 100%;
            justify-content: space-between;
        }
        dl {
            width: 100%;
            justify-content: space-between;
        }
    }
</style>

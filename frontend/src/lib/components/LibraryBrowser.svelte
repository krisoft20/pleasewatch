<script lang="ts">
    import { page } from '$app/state';
    import { flip } from 'svelte/animate';
    import type { Media } from '#lib/api.ts';
    import { downloads } from '#lib/downloads.svelte.ts';
    import { fmtDuration } from '#lib/duration.ts';
    import { i18n, t } from '#lib/i18n.svelte.ts';
    import { library } from '#lib/library.svelte.ts';
    import { COVER, libraryView as view, SORTS } from '#lib/libraryView.svelte.ts';
    import { kindOf, titleHref } from '#lib/mediaKind.ts';
    import { MOTION } from '#lib/motion.ts';
    import { currentKind } from '#lib/nav.ts';
    import { desk, panelFits } from '#lib/viewport.svelte.ts';
    import Cover from './Cover.svelte';
    import DetailsPanel from './DetailsPanel.svelte';
    import Icon from './Icon.svelte';
    import KindChips from './KindChips.svelte';
    import SelectMenu from './SelectMenu.svelte';
    import type { Snippet } from 'svelte';

    let {
        progress,
        startWith,
        onRemove,
        onWatched,
        children
    }: {
        progress: Record<string, number>;
        /** Title shown in the panel before anything is picked. */
        startWith?: string;
        onRemove?: (item: Media) => void;
        /** Called after an episode is marked in the panel. */
        onWatched?: () => void;
        children?: Snippet;
    } = $props();

    /** Longer lists change order without animation. */
    const FLIP_MAX = 150;
    /** Covers in the first screen, loaded right away. */
    const EAGER = 18;

    let pickedId = $state<string | null>(null);
    let grid = $state<HTMLElement>();

    const kind = $derived(currentKind(page.url));
    const rows = $derived.by(() => {
        const list = kind ? library.items.filter((item) => kindOf(item) === kind) : [...library.items];
        if (view.sort === 'name') list.sort((a, b) => a.title.localeCompare(b.title, i18n.lang.toLowerCase()));
        if (view.sort === 'year') list.sort((a, b) => (b.year ?? 0) - (a.year ?? 0));
        return list;
    });
    const picked = $derived(
        rows.find((item) => item.id === pickedId) ?? rows.find((item) => item.id === startWith) ?? rows[0]
    );
    const panel = $derived(panelFits.current && view.panel && !!picked);

    const added = $derived(new Intl.DateTimeFormat(i18n.lang.toLowerCase(), { day: 'numeric', month: 'short' }));

    function href(item: Media): string {
        return titleHref(item.media_type, item.tmdb_id ?? item.id);
    }

    function addedOn(item: Media): string {
        const date = new Date(item.added_at.includes('T') ? item.added_at : `${item.added_at.replace(' ', 'T')}Z`);
        return Number.isNaN(date.getTime()) ? '' : added.format(date);
    }

    /** First click fills the panel, the second one opens the page. */
    function pick(event: MouseEvent, item: Media) {
        const newTab = event.ctrlKey || event.metaKey || event.shiftKey || event.altKey;
        if (!panel || newTab || item.id === picked?.id) return;
        event.preventDefault();
        pickedId = item.id;
    }

    /** Marking an episode can change `startWith`, and the panel stays on the same title. */
    function keepPicked() {
        pickedId = picked?.id ?? null;
        onWatched?.();
    }

    function move(event: KeyboardEvent) {
        const links = [...(grid?.querySelectorAll<HTMLElement>('a[data-title]') ?? [])];
        const at = links.indexOf(event.target as HTMLElement);
        if (at < 0) return;
        const top = links[0].getBoundingClientRect().top;
        const columns = links.findIndex((link) => link.getBoundingClientRect().top > top);
        const row = columns > 0 ? columns : links.length;
        const step = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: row, ArrowUp: -row }[event.key];
        const target = step ? links[at + step] : undefined;
        if (!target) return;
        event.preventDefault();
        target.focus();
        if (panel) pickedId = rows[at + step!].id;
    }
</script>

{#snippet remove(item: Media)}
    {#if onRemove}
        <button class="remove" onclick={() => onRemove(item)} aria-label={t('lib.remove')} title={t('lib.remove')}>
            <Icon name="close" class="w-3 h-3" strokeWidth={2.6} />
        </button>
    {/if}
{/snippet}

<div class="shell" class:with-panel={panel}>
    <div class="main">
        {#if !desk.current}<KindChips counts={library.counts} />{/if}

        {@render children?.()}

        <header>
            <h2 class="pw-h2">{t('tab.library')}</h2>
            {#if desk.current && !view.list}
                <input
                    class="pw-range"
                    type="range"
                    min={COVER.min}
                    max={COVER.max}
                    step={COVER.step}
                    bind:value={view.cover}
                    aria-label={t('lib.cover_size')}
                    title={t('lib.cover_size')}
                />
            {/if}
            <SelectMenu
                bind:value={view.sort}
                label={t('lib.sort')}
                options={SORTS.map((sort) => ({ value: sort, label: t(`lib.sort.${sort}`) }))}
            />
            <div class="two">
                <button
                    class="pw-sq"
                    aria-pressed={!view.list}
                    onclick={() => (view.list = false)}
                    aria-label={t('lib.view.grid')}
                    title={t('lib.view.grid')}
                >
                    <Icon name="grid" class="w-5 h-5" />
                </button>
                <button
                    class="pw-sq"
                    aria-pressed={view.list}
                    onclick={() => (view.list = true)}
                    aria-label={t('lib.view.list')}
                    title={t('lib.view.list')}
                >
                    <Icon name="list-lines" class="w-5 h-5" />
                </button>
            </div>
            {#if panelFits.current}
                <button
                    class="pw-sq"
                    aria-pressed={view.panel}
                    onclick={() => (view.panel = !view.panel)}
                    aria-label={t('lib.panel')}
                    title={t('lib.panel')}
                >
                    <Icon name="panel-right" class="w-5 h-5" />
                </button>
            {/if}
        </header>

        {#if rows.length === 0}
            <p class="empty">{t('collection.filter.empty_title')}</p>
        {:else}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div bind:this={grid} class={view.list ? 'list' : 'grid'} style:--cover="{view.cover}px" onkeydown={move}>
                {#if view.list}
                    <div class="cols">
                        <span></span><span>{t('lib.col.title')}</span><span>{t('media.year')}</span>
                        <span>{t('lib.col.kind')}</span><span>{t('media.length')}</span><span>{t('lib.col.added')}</span
                        >
                    </div>
                {/if}
                {#each rows as item, i (item.id)}
                    {@const current = panel && item.id === picked?.id}
                    <div
                        class="item"
                        class:current
                        class:first={i < EAGER}
                        style:--i={i < EAGER ? i : null}
                        animate:flip={{ duration: rows.length > FLIP_MAX ? 0 : MOTION.medium }}
                    >
                        <a
                            href={href(item)}
                            data-title
                            aria-current={current ? 'true' : undefined}
                            onclick={(event) => pick(event, item)}
                        >
                            <Cover
                                src={item.poster_url}
                                pct={progress[item.id] ?? 0}
                                download={downloads.byTitle.get(item.id)}
                                eager={i < EAGER}
                            />
                            {#if view.list}
                                <b class="pw-cut">{item.title}</b>
                                <span class="y">{item.year ?? ''}</span>
                                <span class="k">{t(`collection.kind.${kindOf(item)}`)}</span>
                                <span class="l">{fmtDuration(item.duration)}</span>
                                <span class="d">{addedOn(item)}</span>
                            {:else}
                                <b class="pw-cut">{item.title}</b>
                                {#if item.activity_label}
                                    <small class="pw-cut new">{t('lib.new_episode', { ep: item.activity_label })}</small
                                    >
                                {:else}
                                    <small>{item.year ?? ''}</small>
                                {/if}
                            {/if}
                        </a>
                        {@render remove(item)}
                    </div>
                {/each}
            </div>
        {/if}
    </div>

    {#if panel && picked}
        <DetailsPanel item={picked} onclose={() => (view.panel = false)} onWatched={keepPicked} />
    {/if}
</div>

<style>
    .shell {
        padding: 0 var(--pw-gutter) 48px;
    }
    .with-panel {
        display: grid;
        grid-template-columns: minmax(0, 1fr) var(--pw-panel-w);
        align-items: start;
        gap: 24px;
        padding-right: 18px;
    }
    .main {
        min-width: 0;
    }
    header {
        display: flex;
        align-items: center;
        gap: 8px;
        margin: 6px 0 14px;
    }
    header h2 {
        margin-right: auto;
    }
    input[type='range'] {
        width: 110px;
        margin-right: 6px;
    }
    .two {
        display: flex;
        overflow: hidden;
        border-radius: 8px;
    }
    .two .pw-sq {
        border-radius: 0;
    }
    .grid {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(var(--cover), 1fr));
        gap: 20px 12px;
    }
    .item {
        position: relative;
        min-width: 0;
        /* Off-screen rows of a long library are not laid out */
        content-visibility: auto;
        contain-intrinsic-size: auto 240px;
    }
    /* Room for the enlarged cover, which would be cut at the edge of the item */
    .grid .item {
        margin: -8px;
        padding: 8px;
    }
    .grid .remove {
        top: 14px;
        right: 14px;
    }
    a {
        display: block;
        color: inherit;
        text-decoration: none;
    }
    a:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: -2px;
        border-radius: 7px;
    }
    .grid b {
        margin-top: 8px;
        font-size: 13px;
        font-weight: 550;
        line-height: 1.35;
    }
    small {
        display: block;
        color: var(--pw-fg-dim);
        font-size: 12.5px;
    }
    .new {
        color: var(--pw-accent);
    }
    .first {
        animation: pw-fade-up var(--pw-slow) var(--pw-ease) backwards;
        animation-delay: calc(var(--i) * 18ms);
    }
    .grid a :global(.cover) {
        transition:
            scale var(--pw-medium) var(--pw-ease),
            box-shadow var(--pw-medium);
    }
    .grid a:hover :global(.cover) {
        box-shadow: 0 14px 28px -10px rgb(0 0 0 / 0.75);
        scale: 1.035;
    }
    .grid a:active :global(.cover) {
        scale: 0.985;
    }
    .grid .current :global(.cover)::after {
        position: absolute;
        border-radius: inherit;
        box-shadow: var(--pw-picked);
        content: '';
        inset: 0;
    }
    .remove {
        position: absolute;
        top: 6px;
        right: 6px;
        display: grid;
        width: 26px;
        height: 26px;
        padding: 0;
        place-items: center;
        border: 0;
        border-radius: 7px;
        background: rgb(17 18 20 / 0.8);
        color: #fff;
        cursor: pointer;
        opacity: 0;
    }
    .item:hover .remove,
    .remove:focus-visible {
        opacity: 1;
    }
    .remove:hover {
        background: var(--pw-danger);
        color: var(--pw-on-accent);
    }
    .list a,
    .cols {
        display: grid;
        grid-template-columns: 34px minmax(0, 3fr) 48px 60px 104px 64px;
        align-items: center;
        gap: 14px;
        padding: 5px 40px 5px 10px;
        border-radius: 7px;
        font-size: 14px;
    }
    .list .item {
        contain-intrinsic-size: auto 61px;
    }
    .list,
    .cols {
        margin-inline: -10px;
    }
    .cols {
        margin-inline: 0;
        padding-block: 0 8px;
        color: var(--pw-fg-dim);
        font-size: 12.5px;
    }
    .list a > span:not(:first-child) {
        white-space: nowrap;
        color: var(--pw-fg-dim);
        font-size: 13px;
    }
    .list b {
        font-weight: 550;
    }
    .list a:hover {
        background: var(--pw-up);
    }
    .list .current a {
        background: var(--pw-up2);
    }
    .list .remove {
        top: calc(50% - 13px);
        right: 8px;
    }
    .empty {
        padding: 40px 0;
        color: var(--pw-fg-dim);
    }
    @media (hover: none) {
        .remove {
            display: none;
        }
    }
    /* Phone layout, see viewport.svelte.ts */
    :global(.pw-app:not(.has-side)) .grid {
        grid-template-columns: repeat(auto-fill, minmax(min(104px, 30%), 1fr));
        gap: 16px 10px;
    }
    :global(.pw-app:not(.has-side)) header {
        margin-top: 14px;
    }
    :global(.pw-app:not(.has-side)) .list a {
        grid-template-columns: 34px minmax(0, 1fr) auto;
        padding-right: 10px;
    }
    :global(.pw-app:not(.has-side)) :is(.cols, .y, .l, .d) {
        display: none;
    }
</style>

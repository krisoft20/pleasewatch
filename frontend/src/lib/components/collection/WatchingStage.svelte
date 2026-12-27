<script lang="ts">
    import type { CollectionItem, ContinueItem } from '#lib/api.ts';
    import Icon from '#lib/components/Icon.svelte';
    import { collectionKey } from '#lib/collection.ts';
    import { continueLines } from '#lib/continueText.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { titleHref } from '#lib/mediaKind.ts';
    import { percent, watchHref } from '#lib/resume.ts';
    import { spoilers } from '#lib/spoilers.svelte.ts';

    /** Titles in progress. The ones with a saved position open the player. */
    let { items, positions }: { items: CollectionItem[]; positions: ContinueItem[] } = $props();

    type Size = 'full' | 'big' | 'wide' | 'one';
    const COLUMNS = 4;
    /** Tiles that fill the grid without holes for a small number of titles. */
    const FEW: Record<number, Size[]> = {
        1: ['full'],
        2: ['big', 'big'],
        3: ['big', 'wide', 'wide'],
        4: ['big', 'wide', 'one', 'one']
    };
    /** Titles in the first block: a big tile and four small ones. */
    const BLOCK = 5;
    /** Starts for larger numbers, by the titles left over in the last row. The rest are small tiles. */
    const MANY: Size[][] = [
        ['big'],
        ['big', 'wide', 'one', 'one', 'wide', 'wide'],
        ['big', 'one', 'one', 'one', 'one', 'wide', 'wide'],
        ['big', 'one', 'one', 'one', 'one', 'wide', 'one', 'one']
    ];
    const sizes = $derived(FEW[items.length] ?? MANY[(items.length - BLOCK) % COLUMNS]);

    /** Started titles first, in the order they were watched. */
    const cards = $derived(
        items
            .map((item) => ({ item, at: positions.findIndex((one) => one.tmdb_id === item.tmdb_id) }))
            .sort((a, b) => (a.at < 0 ? Infinity : a.at) - (b.at < 0 ? Infinity : b.at) || 0)
            .map(({ item, at }) => ({ item, saved: positions[at] }))
    );
</script>

<section>
    <h2 class="pw-h2">{t('collection.watching')}<span class="pw-count">{items.length}</span></h2>
    <div class="tiles">
        {#each cards as { item, saved }, i (collectionKey(item))}
            {@const picture = item.backdrop_url ?? spoilers.still(saved) ?? item.poster_url}
            <a
                class="tile {sizes[i] ?? 'one'}"
                style:--i={i}
                href={saved ? watchHref(saved.media_id, saved.episode_id) : titleHref(item.kind, item.tmdb_id)}
            >
                {#if picture}<img src={picture} alt="" decoding="async" />{/if}
                <span class="play"><Icon name={saved ? 'play' : 'chevron-right'} class="w-4 h-4" /></span>
                <b class="pw-cut">{item.title}</b>
                <small class="pw-cut">{saved ? continueLines(saved).join(' · ') : (item.year ?? '')}</small>
                {#if saved && saved.position > 0}
                    <span class="pw-progress"><i style:width="{percent(saved.position, saved.duration)}%"></i></span>
                {/if}
            </a>
        {/each}
    </div>
</section>

<style>
    h2 {
        display: flex;
        align-items: baseline;
        gap: 10px;
        margin-bottom: 14px;
    }
    .tiles {
        display: grid;
        grid-auto-rows: clamp(140px, 13vw, 190px);
        grid-template-columns: repeat(4, minmax(0, 1fr));
        gap: 12px;
    }
    .full {
        grid-column: span 4;
        grid-row: span 2;
    }
    .big {
        grid-column: span 2;
        grid-row: span 2;
    }
    .wide {
        grid-column: span 2;
    }
    .tile {
        position: relative;
        display: flex;
        flex-direction: column;
        justify-content: flex-end;
        padding: 16px;
        overflow: hidden;
        border-radius: 12px;
        background: var(--pw-up);
        color: #fff;
        text-decoration: none;
        isolation: isolate;
        animation: pw-fade-up var(--pw-slow) var(--pw-ease) backwards;
        animation-delay: calc(var(--i) * 50ms);
    }
    .tile::before {
        position: absolute;
        z-index: -1;
        background: linear-gradient(to top, rgb(17 18 20 / 0.92), rgb(17 18 20 / 0.1) 65%);
        content: '';
        inset: 0;
    }
    img {
        position: absolute;
        z-index: -2;
        width: 100%;
        height: 100%;
        object-fit: cover;
        object-position: center 25%;
        transition: scale var(--pw-slow) var(--pw-ease);
        inset: 0;
    }
    .tile:hover img {
        scale: 1.05;
    }
    .tile:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: 2px;
    }
    b {
        font-size: 15px;
        font-weight: 650;
        letter-spacing: -0.01em;
    }
    :is(.big, .full) b {
        font-size: clamp(22px, 2.2vw, 32px);
        letter-spacing: -0.025em;
    }
    small {
        margin-top: 2px;
        color: rgb(255 255 255 / 0.78);
        font-size: 13px;
    }
    .play {
        position: absolute;
        top: 14px;
        right: 14px;
        display: grid;
        width: 36px;
        height: 36px;
        place-items: center;
        border-radius: 50%;
        background: var(--pw-accent);
        color: var(--pw-on-accent);
        opacity: 0;
        scale: 0.7;
        transition:
            opacity var(--pw-fast),
            scale var(--pw-medium) var(--pw-ease);
    }
    .tile:is(:hover, :focus-visible) .play {
        opacity: 1;
        scale: 1;
    }

    /* Phone layout, see viewport.svelte.ts */
    :global(.pw-app:not(.has-side)) {
        .tiles {
            grid-auto-rows: 116px;
            grid-template-columns: repeat(2, minmax(0, 1fr));
            gap: 8px;
        }
        .full {
            grid-column: span 2;
        }
        .tile {
            padding: 12px;
        }
    }
</style>

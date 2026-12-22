<script lang="ts" module>
    import type { IconName } from './Icon.svelte';

    export type ShelfItem = {
        key: string;
        href: string;
        title: string;
        sub?: string | null;
        /** Rating from 0 to 10, drawn with a star. */
        score?: number | null;
        /** Short green word next to the line under the title. */
        mark?: string;
        cover: string | null | undefined;
        badge?: string;
        pct?: number;
        done?: boolean;
        current?: boolean;
        /** The address leads to another site. */
        external?: boolean;
    };
</script>

<script lang="ts">
    import { t } from '#lib/i18n.svelte.ts';
    import Cover from './Cover.svelte';
    import Icon from './Icon.svelte';
    import Scroller from './Scroller.svelte';

    let {
        title,
        href,
        note = '',
        items,
        icon = 'film',
        layout = 'grid',
        width = 132,
        count = false,
        onRemove
    }: {
        title: string;
        /** Page with the whole list, linked from the heading. */
        href?: string;
        note?: string;
        items: ShelfItem[];
        icon?: IconName;
        layout?: 'grid' | 'row';
        /** Width of a cover in a row, and the smallest width in a grid. */
        width?: number;
        count?: boolean;
        onRemove?: (item: ShelfItem) => void;
    } = $props();

    /** Covers visible without scrolling, loaded right away. */
    const EAGER = 8;
</script>

{#snippet card(item: ShelfItem, i: number)}
    <a
        href={item.href}
        style:width={layout === 'row' ? `${width}px` : undefined}
        aria-current={item.current ? 'page' : undefined}
        target={item.external ? '_blank' : undefined}
        rel={item.external ? 'noopener noreferrer' : undefined}
        title={item.title}
    >
        <Cover
            src={item.cover}
            {icon}
            name={item.title}
            pct={item.pct}
            badge={item.badge}
            done={item.done}
            eager={i < EAGER}
        />
        <b class="pw-cut">{item.title}</b>
        {#if item.sub || item.mark || item.score}
            <small class="pw-cut"
                >{item.sub ?? ''}{#if item.score}<i class="score">★ {item.score.toFixed(1)}</i>{/if}{#if item.mark}<span
                        >{item.mark}</span
                    >{/if}</small
            >
        {/if}
    </a>
{/snippet}

{#if items.length > 0}
    <section class="pw-shelf">
        <div class="pw-row-head">
            <h2 class="pw-h2">
                {#if href}<a class="all" {href}
                        >{title}<Icon name="chevron-right" class="w-4 h-4" strokeWidth={2.4} /></a
                    >{:else}{title}{/if}
                {#if note}<span class="pw-count">{note}</span>{:else if count}<span class="pw-count"
                        >{items.length}</span
                    >{/if}
            </h2>
        </div>
        {#if layout === 'row'}
            <Scroller>
                {#each items as item, i (item.key)}{@render card(item, i)}{/each}
            </Scroller>
        {:else}
            <div class="grid" style:--min="{width}px">
                {#each items as item, i (item.key)}
                    <div class="cell" style:--i={Math.min(i, EAGER * 2)}>
                        {@render card(item, i)}
                        {#if onRemove}
                            <button
                                onclick={() => onRemove(item)}
                                aria-label={t('shelf.remove', { title: item.title })}
                                title={t('shelf.remove', { title: item.title })}
                            >
                                <Icon name="trash" class="w-4 h-4" />
                            </button>
                        {/if}
                    </div>
                {/each}
            </div>
        {/if}
    </section>
{/if}

<style>
    .score {
        margin-left: 7px;
        color: var(--pw-star);
        font-style: normal;
    }
    .all {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        color: inherit;
        text-decoration: none;
    }
    .all :global(svg) {
        color: var(--pw-fg-faint);
        transition: translate var(--pw-fast) var(--pw-ease);
    }
    .all:hover :global(svg) {
        translate: 3px;
    }
    .grid {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(min(var(--min), 29%), 1fr));
        gap: 20px 12px;
    }
    .cell {
        position: relative;
        min-width: 0;
        animation: pw-fade-up var(--pw-slow) var(--pw-ease) backwards;
        animation-delay: calc(var(--i) * 18ms);
    }
    button {
        position: absolute;
        top: 6px;
        right: 6px;
        display: grid;
        width: 30px;
        height: 30px;
        padding: 0;
        place-items: center;
        border: 0;
        border-radius: 7px;
        background: rgb(17 18 20 / 0.8);
        color: #fff;
        cursor: pointer;
        opacity: 0;
        transition:
            opacity var(--pw-fast),
            background var(--pw-fast);
    }
    .cell:hover button,
    button:focus-visible {
        opacity: 1;
    }
    button:hover {
        color: var(--pw-danger);
    }
    button:focus-visible,
    .all:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: 2px;
    }
    @media (hover: none) {
        button {
            opacity: 1;
        }
    }
</style>

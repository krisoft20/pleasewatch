<script lang="ts">
    import type { TmdbSearchItem } from '#lib/api.ts';
    import Icon from '#lib/components/Icon.svelte';
    import Scroller from '#lib/components/Scroller.svelte';
    import { itemHref, itemKey, itemKind } from '#lib/discover.ts';

    let { title, items }: { title: string; items: TmdbSearchItem[] } = $props();
</script>

{#if items.length > 0}
    <section class="pw-shelf">
        <div class="pw-row-head"><h2 class="pw-h2">{title}</h2></div>
        <Scroller class="wide-row">
            {#each items as item (itemKey(item))}
                <a class="wide" href={itemHref(item)}>
                    {#if item.backdrop_url}<img src={item.backdrop_url} alt="" loading="lazy" decoding="async" />{/if}
                    {#if item.vote_average}
                        <span class="score"
                            ><Icon name="star" class="w-3 h-3" solid />{item.vote_average.toFixed(1)}</span
                        >
                    {/if}
                    <b class="pw-cut">{item.title}</b>
                    <small>{[item.year, itemKind(item)].filter(Boolean).join(' · ')}</small>
                </a>
            {/each}
        </Scroller>
    </section>
{/if}

<style>
    section :global(.wide-row > *) {
        width: min(300px, 74vw) !important;
    }
    .wide.wide {
        position: relative;
        display: flex;
        flex-direction: column;
        justify-content: flex-end;
        aspect-ratio: 16 / 9;
        padding: 14px;
        overflow: hidden;
        border-radius: 10px;
        background: var(--pw-up2);
        color: #fff;
        isolation: isolate;
    }
    .wide::before {
        position: absolute;
        z-index: -1;
        background: linear-gradient(to top, rgb(17 18 20 / 0.9), transparent 62%);
        content: '';
        inset: 0;
    }
    img {
        position: absolute;
        z-index: -2;
        width: 100%;
        height: 100%;
        object-fit: cover;
        transition: scale var(--pw-slow) var(--pw-ease);
        inset: 0;
    }
    .wide:hover img {
        scale: 1.06;
    }
    .wide.wide > b {
        margin: 0;
        font-size: 15.5px;
        font-weight: 650;
    }
    .wide.wide > small {
        color: rgb(255 255 255 / 0.75);
    }
    .score {
        position: absolute;
        top: 10px;
        right: 10px;
        display: flex;
        align-items: center;
        gap: 5px;
        padding: 4px 8px;
        border-radius: 6px;
        background: rgb(17 18 20 / 0.8);
        color: var(--pw-star);
        font-size: 12.5px;
        font-weight: 600;
        font-variant-numeric: tabular-nums;
    }
</style>

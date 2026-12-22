<script lang="ts">
    import type { TmdbSearchItem } from '#lib/api.ts';
    import Cover from '#lib/components/Cover.svelte';
    import Scroller from '#lib/components/Scroller.svelte';
    import { itemHref, itemKey, toCover } from '#lib/discover.ts';
    import { t } from '#lib/i18n.svelte.ts';

    let { items }: { items: TmdbSearchItem[] } = $props();

    const PLACES = 10;
</script>

<section class="pw-shelf">
    <div class="pw-row-head"><h2 class="pw-h2">{t('discover.top_ten')}</h2></div>
    <Scroller class="top-ten">
        {#each items.slice(0, PLACES) as item, i (itemKey(item))}
            <a class="place" href={itemHref(item)} title={item.title} aria-label="{i + 1}. {item.title}">
                <span class="nr" class:wide={i + 1 >= PLACES} aria-hidden="true">{i + 1}</span>
                <span class="card"><Cover src={item.poster_url} badge={toCover(item).badge} eager /></span>
            </a>
        {/each}
    </Scroller>
</section>

<style>
    section :global(.top-ten > *) {
        width: auto !important;
    }
    section :global(.top-ten) {
        gap: 14px;
    }
    .place.place {
        display: flex;
        flex: none;
        align-items: flex-end;
    }
    /* The number stands behind the cover */
    .nr {
        margin-right: -16px;
        color: var(--pw-bg);
        font-size: 168px;
        font-weight: 750;
        line-height: 0.76;
        letter-spacing: -0.08em;
        -webkit-text-stroke: 4px #5b5f6b;
        paint-order: stroke fill;
        transition:
            color var(--pw-medium),
            -webkit-text-stroke-color var(--pw-medium);
    }
    .wide {
        margin-right: -6px;
        letter-spacing: -0.12em;
    }
    .place:hover .nr {
        color: var(--pw-active-fg);
        -webkit-text-stroke-color: var(--pw-accent);
    }
    .card {
        position: relative;
        width: 134px;
    }
    @media (max-width: 640px) {
        .nr {
            font-size: 128px;
        }
        .card {
            width: 108px;
        }
    }
</style>

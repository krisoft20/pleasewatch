<script lang="ts">
    import type { CollectionItem } from '#lib/api.ts';
    import Cover from '#lib/components/Cover.svelte';
    import { byYear, collectionKey, finishedOn } from '#lib/collection.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { titleHref } from '#lib/mediaKind.ts';
    import PinButton from './PinButton.svelte';

    /** Everything finished, standing on shelves, one part for each year. */
    let {
        items,
        busyKey,
        onPin
    }: { items: CollectionItem[]; busyKey: string | null; onPin: (item: CollectionItem) => void } = $props();
</script>

<section>
    <h2 class="pw-h2">{t('collection.completed')}<span class="pw-count">{items.length}</span></h2>
    {#each byYear(items) as { year, items: list } (year)}
        <div class="year">
            {#if year}<h3>{year}<span>{list.length}</span></h3>{/if}
            <div class="wall">
                {#each list as item (collectionKey(item))}
                    <article>
                        <div class="stand">
                            <a href={titleHref(item.kind, item.tmdb_id)} aria-label={item.title}>
                                <Cover src={item.poster_url} name={item.title} />
                            </a>
                            <PinButton {item} busy={busyKey !== null} {onPin} />
                        </div>
                        <div class="ledge"></div>
                        <b class="pw-cut">{item.title}</b>
                        <small>{finishedOn(item)}</small>
                    </article>
                {/each}
            </div>
        </div>
    {/each}
</section>

<style>
    h2 {
        display: flex;
        align-items: baseline;
        gap: 10px;
    }
    .year {
        margin-top: 18px;
    }
    h3 {
        display: flex;
        align-items: baseline;
        gap: 9px;
        margin: 0 0 14px;
        color: var(--pw-fg-soft);
        font-size: 15px;
        font-weight: 600;
        font-variant-numeric: tabular-nums;
    }
    h3 span {
        color: var(--pw-fg-dim);
        font-size: 13px;
        font-weight: 500;
    }
    /* No gap between columns, so the ledges join into one shelf. Both ends are cut off in line with the covers. */
    .wall {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(min(148px, 33.3%), 1fr));
        gap: 26px 0;
        margin-inline: -9px;
        clip-path: inset(-20px 9px);
    }
    article {
        position: relative;
        min-width: 0;
    }
    .stand {
        position: relative;
        margin-inline: 9px;
        transition: translate var(--pw-medium) var(--pw-ease);
    }
    .stand:hover {
        translate: 0 -7px;
    }
    .stand a {
        display: block;
        border-radius: 6px;
        box-shadow: 0 10px 14px -8px rgb(0 0 0 / 0.8);
    }
    .stand a:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: 2px;
    }
    .ledge {
        position: relative;
        height: 9px;
        margin-bottom: 9px;
        background: linear-gradient(to bottom, #565a64, var(--pw-up3) 2px, var(--pw-up));
    }
    article:last-child .ledge::after {
        position: absolute;
        top: 0;
        bottom: 0;
        left: 100%;
        width: 100vw;
        background: inherit;
        content: '';
    }
    b,
    small {
        display: block;
        padding-inline: 10px;
    }
    b {
        font-size: 13px;
        font-weight: 550;
    }
    small {
        color: var(--pw-fg-dim);
        font-size: 12.5px;
    }
</style>

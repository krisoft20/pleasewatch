<script lang="ts">
    import type { CollectionItem } from '#lib/api.ts';
    import Cover from '#lib/components/Cover.svelte';
    import Icon from '#lib/components/Icon.svelte';
    import { byRecent, collectionKey, finishedOn, SHOWCASE_MAX } from '#lib/collection.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { titleHref } from '#lib/mediaKind.ts';
    import { tilt } from '#lib/tilt.ts';
    import PinButton from './PinButton.svelte';

    /** Finished titles on a lit glass shelf: the pinned ones, then the latest ones in the places left. */
    let {
        items,
        busyKey,
        onPin
    }: { items: CollectionItem[]; busyKey: string | null; onPin: (item: CollectionItem) => void } = $props();

    const shown = $derived(
        [...items].sort((a, b) => Number(b.showcased) - Number(a.showcased) || byRecent(a, b)).slice(0, SHOWCASE_MAX)
    );
    const empty = $derived(SHOWCASE_MAX - shown.length);
    const pinned = $derived(items.filter((item) => item.showcased).length);
</script>

<section class="case">
    <header>
        <h2>{t('collection.showcase.title')}</h2>
        <p>{t('collection.showcase.hint', { n: pinned, max: SHOWCASE_MAX })}</p>
    </header>
    <div class="shelf">
        {#each shown as item, i (collectionKey(item))}
            <article style:--i={i}>
                <div class="stand" use:tilt>
                    <div class="card">
                        <a href={titleHref(item.kind, item.tmdb_id)} aria-label={item.title}>
                            <Cover src={item.poster_url} name={item.title} eager />
                        </a>
                        <PinButton {item} busy={busyKey !== null} {onPin} />
                    </div>
                </div>
                <div class="plate">
                    <b class="pw-cut">{item.title}</b>
                    <small>{finishedOn(item)}</small>
                </div>
            </article>
        {/each}
        {#each { length: empty }, i (i)}
            <article class="free" aria-hidden="true">
                <div class="stand"><span><Icon name="trophy" class="w-8 h-8" /></span></div>
                <div class="plate"></div>
            </article>
        {/each}
    </div>
</section>

<style>
    .case {
        --glass: rgb(255 255 255 / 0.09);
        position: relative;
        padding: 26px 32px 24px;
        overflow: hidden;
        border-radius: 18px;
        background:
            radial-gradient(60% 75% at 50% -8%, rgb(255 226 170 / 0.24), transparent 70%),
            linear-gradient(to bottom, #24231f, #131416 78%);
        box-shadow: inset 0 0 0 1px var(--glass);
    }
    header {
        display: flex;
        flex-wrap: wrap;
        align-items: baseline;
        gap: 4px 14px;
    }
    h2 {
        margin: 0;
        color: #fff;
        font-size: 22px;
        font-weight: 650;
        letter-spacing: -0.025em;
    }
    header p {
        margin: 0;
        color: var(--pw-fg-dim);
        font-size: 13.5px;
    }
    .shelf {
        position: relative;
        display: grid;
        grid-template-columns: repeat(5, minmax(0, 190px));
        justify-content: space-evenly;
        gap: 24px;
        margin-top: 30px;
    }
    article {
        display: grid;
        min-width: 0;
        grid-template-rows: 1fr auto;
        animation: pw-fade-up var(--pw-slow) var(--pw-ease) backwards;
        animation-delay: calc(var(--i, 0) * 90ms);
    }
    .stand {
        position: relative;
        z-index: 1;
        perspective: 900px;
    }
    .card {
        position: relative;
        border-radius: 8px;
        box-shadow: 0 26px 34px -18px rgb(0 0 0 / 0.95);
        transform: rotateX(var(--rx, 0deg)) rotateY(var(--ry, 0deg));
        transition: transform var(--pw-medium) var(--pw-ease);
        -webkit-box-reflect: below 9px linear-gradient(transparent 91%, rgb(0 0 0 / 0.34));
    }
    a {
        position: relative;
        display: block;
        overflow: hidden;
        border-radius: 8px;
    }
    /* Edge of light, and a glare that moves with the mouse */
    a::after {
        position: absolute;
        border-radius: inherit;
        background: radial-gradient(circle at var(--mx, 50%) var(--my, -30%), rgb(255 240 210 / 0.42), transparent 55%);
        box-shadow:
            inset 0 1px 0 rgb(255 240 210 / 0.6),
            inset 0 0 0 1px rgb(255 255 255 / 0.12);
        content: '';
        inset: 0;
        pointer-events: none;
    }
    a:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: 3px;
    }
    /* Glass shelf under the covers. The parts join into one line across the case. */
    .plate {
        position: relative;
        margin-top: 8px;
        padding: 24px 2px 0;
        text-align: center;
    }
    .shelf::before {
        position: absolute;
        right: -32px;
        bottom: 46px;
        left: -32px;
        height: 12px;
        background: linear-gradient(
            to bottom,
            rgb(255 244 220 / 0.5),
            rgb(255 255 255 / 0.1) 2px,
            rgb(255 255 255 / 0.03)
        );
        content: '';
    }
    b {
        height: 20px;
        color: #fff;
        font-size: 14px;
        font-weight: 600;
        line-height: 20px;
    }
    small {
        display: block;
        height: 18px;
        color: var(--pw-star);
        font-size: 12.5px;
        line-height: 18px;
    }
    .free .stand {
        display: grid;
        aspect-ratio: 2 / 3;
        border: 1.5px dashed rgb(255 255 255 / 0.13);
        border-radius: 8px;
        color: rgb(255 255 255 / 0.18);
        place-items: center;
    }
    .free .plate {
        height: 62px;
    }

    /* Phone layout, see viewport.svelte.ts */
    :global(.pw-app:not(.has-side)) {
        .case {
            padding: 20px 0 18px;
        }
        header {
            padding-inline: 18px;
        }
        .shelf {
            grid-template-columns: none;
            grid-auto-columns: 138px;
            grid-auto-flow: column;
            justify-content: start;
            gap: 16px;
            margin-top: 0;
            padding: 22px 18px 0;
            overflow-x: auto;
            scrollbar-width: none;
        }
        .shelf::before {
            display: none;
        }
        /* The row scrolls here, so each part has its own piece of the shelf */
        .plate::before {
            position: absolute;
            top: 0;
            right: -8px;
            left: -8px;
            height: 10px;
            background: linear-gradient(to bottom, rgb(255 244 220 / 0.5), rgb(255 255 255 / 0.1) 2px, transparent);
            content: '';
        }
    }
</style>

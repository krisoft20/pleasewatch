<script lang="ts">
    import type { TmdbSearchItem } from '#lib/api.ts';
    import Scroller from '#lib/components/Scroller.svelte';
    import { genreHue, type Genre } from '#lib/discover.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { discoverHref } from '#lib/nav.ts';

    /** Pictures come from `pool`: a title of the genre, each one used once. */
    let { genres, pool }: { genres: Genre[]; pool: TmdbSearchItem[] } = $props();

    const tiles = $derived.by(() => {
        const used = new Set<TmdbSearchItem>();
        return genres.map((genre) => {
            const item = pool.find((one) => one.backdrop_url && !used.has(one) && one.genre_ids?.includes(genre.id));
            if (item) used.add(item);
            return { ...genre, picture: item?.backdrop_url };
        });
    });
</script>

{#if tiles.length > 0}
    <section class="pw-shelf">
        <div class="pw-row-head"><h2 class="pw-h2">{t('discover.genres')}</h2></div>
        <Scroller class="genre-tiles">
            {#each tiles as tile (tile.id)}
                <a class="tile" href={discoverHref({ genre: tile.id })} style:--hue={genreHue(tile.id)}>
                    {#if tile.picture}<img src={tile.picture} alt="" loading="lazy" decoding="async" />{/if}
                    <span>{tile.name}</span>
                </a>
            {/each}
        </Scroller>
    </section>
{/if}

<style>
    section :global(.genre-tiles) {
        display: grid;
        grid-auto-columns: 200px;
        grid-auto-flow: column;
        grid-template-rows: repeat(2, 96px);
        gap: 10px;
    }
    section :global(.genre-tiles > *) {
        width: auto !important;
    }
    .tile.tile {
        position: relative;
        display: flex;
        align-items: flex-end;
        padding: 12px 14px;
        overflow: hidden;
        border-radius: 10px;
        background: oklch(0.42 0.1 var(--hue));
        color: #fff;
        font-size: 15.5px;
        font-weight: 650;
        letter-spacing: -0.01em;
        isolation: isolate;
    }
    .tile::before {
        position: absolute;
        z-index: -1;
        background: linear-gradient(
            20deg,
            oklch(0.36 0.11 var(--hue) / 0.96) 25%,
            oklch(0.42 0.12 var(--hue) / 0.55) 60%,
            oklch(0.5 0.12 var(--hue) / 0.15)
        );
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
    .tile:hover img {
        scale: 1.08;
    }
    @media (max-width: 640px) {
        section :global(.genre-tiles) {
            grid-auto-columns: 158px;
            grid-template-rows: repeat(2, 78px);
        }
    }
</style>

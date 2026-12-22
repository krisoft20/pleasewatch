<script lang="ts">
    import type { TmdbSearchItem } from '#lib/api.ts';
    import Icon from '#lib/components/Icon.svelte';
    import { t } from '#lib/i18n.svelte.ts';
    import { titleHref } from '#lib/mediaKind.ts';

    let { items }: { items: TmdbSearchItem[] } = $props();

    const SLIDES = 5;
    const SLIDE_MS = 6000;

    const heroItems = $derived(items.filter((i) => !!i.backdrop_url).slice(0, SLIDES));
    let idx = $state(0);

    $effect(() => {
        if (heroItems.length <= 1) return;
        /** Also restarts the wait after a slide is picked by hand. */
        const current = idx;
        const timer = setTimeout(() => (idx = (current + 1) % heroItems.length), SLIDE_MS);
        return () => clearTimeout(timer);
    });
</script>

{#if heroItems.length > 0}
    {@const hero = heroItems[idx]}
    <div class="pw-dh">
        {#key idx}
            <img class="pw-dh-img" src={hero.backdrop_url} alt="" fetchpriority="high" decoding="async" />
        {/key}
        <div class="pw-dh-grad-y"></div>
        <div class="pw-dh-grad-x"></div>

        <div class="pw-dh-content">
            <h1 class="pw-dh-title">{hero.title}</h1>
            <div class="pw-dh-meta">
                {#if hero.year}<span>{hero.year}</span>{/if}
                {#if hero.vote_average}
                    <span class="pw-dh-rating">★ {hero.vote_average.toFixed(1)}</span>
                {/if}
                <span class="pw-dh-chip">{t(`collection.kind.${hero.media_type === 'tv' ? 'tv' : 'movie'}`)}</span>
            </div>
            {#if hero.overview}
                <p class="pw-dh-overview">{hero.overview}</p>
            {/if}
            <a class="pw-btn is-go" href={titleHref(hero.media_type, hero.tmdb_id)}>
                {t('media.open')}<Icon name="chevron-right" class="w-4 h-4" strokeWidth={2.4} />
            </a>
        </div>

        {#if heroItems.length > 1}
            <div class="pw-dh-dots">
                {#each heroItems as _, i}
                    <button
                        type="button"
                        class="pw-dh-dot"
                        class:is-active={i === idx}
                        onclick={() => (idx = i)}
                        aria-label="{i + 1} / {heroItems.length}"
                    ></button>
                {/each}
            </div>
        {/if}
    </div>
{/if}

<style>
    .pw-dh {
        position: relative;
        width: 100%;
        height: clamp(360px, 52vw, 580px);
        overflow: hidden;
        background: #000;
        margin-bottom: 16px;
    }
    .pw-dh-img {
        position: absolute;
        inset: 0;
        width: 100%;
        height: 100%;
        object-fit: cover;
        object-position: center 20%;
        animation: pw-dh-in 0.9s ease-out;
    }
    @keyframes pw-dh-in {
        from {
            opacity: 0;
            transform: scale(1.04);
        }
        to {
            opacity: 1;
            transform: scale(1);
        }
    }
    .pw-dh-grad-y {
        position: absolute;
        inset: 0;
        background: linear-gradient(to top, var(--pw-bg) 0%, rgb(23 24 27 / 0.5) 45%, rgb(23 24 27 / 0.2) 100%);
        pointer-events: none;
    }
    .pw-dh-grad-x {
        position: absolute;
        inset: 0;
        background: linear-gradient(
            to right,
            rgb(23 24 27 / 0.92) 0%,
            rgb(23 24 27 / 0.55) 35%,
            rgb(23 24 27 / 0.15) 65%,
            transparent 100%
        );
        pointer-events: none;
    }
    .pw-dh-content {
        position: absolute;
        left: 0;
        right: 0;
        bottom: 56px;
        padding: 0 var(--pw-gutter);
        z-index: 2;
    }
    .pw-dh-title {
        font-size: clamp(28px, 4vw, 52px);
        font-weight: 650;
        color: #fff;
        margin: 0 0 10px;
        letter-spacing: -0.02em;
        line-height: 1.05;
        max-width: 48%;
        text-shadow: 0 2px 18px rgba(0, 0, 0, 0.55);
    }
    @media (max-width: 900px) {
        .pw-dh-title {
            max-width: 85%;
        }
    }

    .pw-dh-meta {
        display: flex;
        align-items: center;
        gap: 10px;
        font-size: 13px;
        color: rgba(232, 232, 234, 0.85);
        margin-bottom: 12px;
    }
    .pw-dh-rating {
        color: #f5c542;
    }
    .pw-dh-chip {
        background: rgba(255, 255, 255, 0.12);
        padding: 2px 8px;
        border-radius: 4px;
        font-size: 11px;
        color: rgba(232, 232, 234, 0.9);
    }

    .pw-dh-overview {
        font-size: 14.5px;
        color: rgba(232, 232, 234, 0.82);
        line-height: 1.55;
        max-width: 44%;
        margin: 0 0 18px;
        display: -webkit-box;
        -webkit-line-clamp: 3;
        line-clamp: 3;
        -webkit-box-orient: vertical;
        overflow: hidden;
    }
    @media (max-width: 900px) {
        .pw-dh-overview {
            max-width: 85%;
            -webkit-line-clamp: 2;
            line-clamp: 2;
        }
    }

    .pw-dh-dots {
        position: absolute;
        bottom: 22px;
        right: var(--pw-gutter);
        display: flex;
        gap: 6px;
        z-index: 3;
    }
    .pw-dh-dot {
        width: 6px;
        height: 6px;
        border-radius: 999px;
        background: rgba(255, 255, 255, 0.32);
        border: none;
        cursor: pointer;
        padding: 0;
        transition:
            background 0.15s ease,
            width 0.2s ease;
    }
    .pw-dh-dot:hover {
        background: rgba(255, 255, 255, 0.55);
    }
    .pw-dh-dot.is-active {
        background: #fff;
        width: 24px;
    }
</style>

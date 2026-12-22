<script lang="ts">
    import { fade } from 'svelte/transition';
    import { prefersReducedMotion } from 'svelte/motion';
    import type { TmdbSearchItem } from '#lib/api.ts';
    import Icon from '#lib/components/Icon.svelte';
    import { inLibrary, itemHref, itemKey, itemKind } from '#lib/discover.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { MOTION } from '#lib/motion.ts';

    /** `items` take turns on the stage, `pool` is what the dice button draws from. */
    let { items, pool }: { items: TmdbSearchItem[]; pool: TmdbSearchItem[] } = $props();

    const SLIDES = 5;
    const SLIDE_MS = 8000;

    const slides = $derived(items.filter((item) => item.backdrop_url).slice(0, SLIDES));
    let at = $state(0);
    let drawn = $state.raw<TmdbSearchItem | null>(null);
    let held = $state(false);

    const shown = $derived(drawn ?? slides[at]);
    const moving = $derived(!held && !drawn && slides.length > 1 && !prefersReducedMotion.current);

    $effect(() => {
        if (!moving) return;
        const next = (at + 1) % slides.length;
        const timer = setTimeout(() => (at = next), SLIDE_MS);
        return () => clearTimeout(timer);
    });

    function pick(index: number) {
        drawn = null;
        at = index;
    }

    function draw() {
        const left = pool.filter((item) => item.backdrop_url && item !== shown);
        drawn = left[Math.floor(Math.random() * left.length)] ?? null;
    }
</script>

{#if shown}
    <section
        class="stage"
        role="group"
        aria-label={t('discover.trending')}
        onmouseenter={() => (held = true)}
        onmouseleave={() => (held = false)}
        onfocusin={() => (held = true)}
        onfocusout={() => (held = false)}
    >
        <div class="picture">
            {#key itemKey(shown)}
                <img
                    src={shown.backdrop_url}
                    alt=""
                    fetchpriority="high"
                    decoding="async"
                    in:fade={{ duration: MOTION.medium * 2 }}
                    out:fade={{ duration: MOTION.medium * 2, delay: MOTION.medium }}
                />
            {/key}
        </div>

        <div class="about">
            {#key itemKey(shown)}
                <div class="words">
                    <h1>{shown.title}</h1>
                    <p class="facts">
                        {#if shown.vote_average}
                            <span class="pw-tag is-toned" style:--tone="var(--pw-star)">
                                <Icon name="star" class="w-3 h-3" solid />{shown.vote_average.toFixed(1)}
                            </span>
                        {/if}
                        {#if inLibrary(shown)}
                            <span class="pw-tag is-toned" style:--tone="var(--pw-ok)">
                                <Icon name="check-alt" class="w-3 h-3" strokeWidth={3} />{t('media.in_library')}
                            </span>
                        {/if}
                        <span>{[shown.year, itemKind(shown)].filter(Boolean).join(' · ')}</span>
                    </p>
                    {#if shown.overview}<p class="story">{shown.overview}</p>{/if}
                </div>
            {/key}
            <div class="actions">
                <a class="pw-btn is-go" href={itemHref(shown)}>
                    {t('media.open')}<Icon name="chevron-right" class="w-4 h-4" strokeWidth={2.4} />
                </a>
                <button class="pw-btn draw" onclick={draw}>
                    <Icon name="dice" class="w-5 h-5" solid />{t('discover.draw')}
                </button>
            </div>
        </div>

        <ul>
            {#each slides as slide, i (itemKey(slide))}
                {@const on = !drawn && i === at}
                <li>
                    <button class:on aria-pressed={on} onclick={() => pick(i)} aria-label={slide.title}>
                        <img src={slide.backdrop_url} alt="" loading="lazy" decoding="async" />
                        <span class="pw-cut">{slide.title}</span>
                        {#if on && moving}<i style:animation-duration="{SLIDE_MS}ms"></i>{/if}
                    </button>
                </li>
            {/each}
        </ul>
    </section>
{/if}

<style>
    .stage {
        position: relative;
        display: grid;
        grid-template-columns: minmax(0, 1fr) 210px;
        align-items: end;
        gap: 32px;
        min-height: clamp(400px, 40vw, 540px);
        padding: 32px;
        overflow: hidden;
        border-radius: 16px;
        background: var(--pw-up);
        isolation: isolate;
    }
    .picture {
        position: absolute;
        z-index: -1;
        inset: 0;
    }
    .picture img {
        position: absolute;
        width: 100%;
        height: 100%;
        object-fit: cover;
        object-position: center 22%;
        inset: 0;
    }
    .picture::after {
        position: absolute;
        background:
            linear-gradient(to right, rgb(17 18 20 / 0.92), rgb(17 18 20 / 0.5) 42%, transparent 68%),
            linear-gradient(to top, rgb(17 18 20 / 0.85), transparent 55%);
        content: '';
        inset: 0;
    }
    .about {
        max-width: 560px;
    }
    .words {
        animation: pw-fade-up var(--pw-slow) var(--pw-ease) backwards;
    }
    h1 {
        margin: 0 0 14px;
        color: #fff;
        font-size: clamp(30px, 3.6vw, 52px);
        font-weight: 680;
        line-height: 1.04;
        letter-spacing: -0.03em;
        text-wrap: balance;
    }
    .facts {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 8px;
        margin: 0 0 14px;
        color: var(--pw-fg);
        font-size: 14px;
    }
    .facts .pw-tag {
        /* The tag lies on a photo */
        background: color-mix(in oklch, var(--tone) 24%, rgb(17 18 20 / 0.8));
    }
    .story {
        display: -webkit-box;
        margin: 0;
        overflow: hidden;
        -webkit-box-orient: vertical;
        color: var(--pw-fg);
        font-size: 15px;
        line-height: 1.55;
        line-clamp: 3;
        -webkit-line-clamp: 3;
    }
    .actions {
        display: flex;
        gap: 10px;
        margin-top: 22px;
    }
    .draw {
        background: rgb(255 255 255 / 0.14);
    }
    .draw:hover {
        background: rgb(255 255 255 / 0.24);
    }
    .draw :global(svg) {
        transition: rotate var(--pw-slow) var(--pw-ease);
    }
    .draw:hover :global(svg) {
        rotate: 180deg;
    }
    ul {
        display: grid;
        gap: 8px;
        margin: 0;
        padding: 0;
        list-style: none;
    }
    li button {
        position: relative;
        display: flex;
        align-items: flex-end;
        width: 100%;
        height: 62px;
        padding: 8px 10px;
        overflow: hidden;
        border: 0;
        border-radius: 9px;
        color: #fff;
        font: inherit;
        font-size: 12.5px;
        font-weight: 600;
        text-align: left;
        cursor: pointer;
        isolation: isolate;
        filter: brightness(0.72);
        transition:
            filter var(--pw-fast),
            translate var(--pw-medium) var(--pw-ease);
    }
    li button::before {
        position: absolute;
        z-index: -1;
        background: linear-gradient(to top, rgb(17 18 20 / 0.88), rgb(17 18 20 / 0.15));
        content: '';
        inset: 0;
    }
    li img {
        position: absolute;
        z-index: -2;
        width: 100%;
        height: 100%;
        object-fit: cover;
        inset: 0;
    }
    li button:hover {
        filter: none;
    }
    li .on {
        box-shadow: inset 0 0 0 2px var(--pw-accent);
        filter: none;
        translate: -10px;
    }
    li button:focus-visible {
        outline: 2px solid #fff;
        outline-offset: 2px;
    }
    li i {
        position: absolute;
        bottom: 0;
        left: 0;
        width: 100%;
        height: 3px;
        background: var(--pw-accent);
        transform-origin: 0 50%;
        animation: fill linear forwards;
    }
    @keyframes fill {
        from {
            transform: scaleX(0);
        }
    }

    /* Phone layout, see viewport.svelte.ts */
    :global(.pw-app:not(.has-side)) {
        .stage {
            grid-template-columns: minmax(0, 1fr);
            gap: 18px;
            align-content: end;
            min-height: 500px;
            padding: 18px;
        }
        .picture::after {
            background: linear-gradient(to top, rgb(17 18 20 / 0.96) 22%, rgb(17 18 20 / 0.55) 55%, transparent 85%);
        }
        .story {
            font-size: 14px;
            line-clamp: 2;
            -webkit-line-clamp: 2;
        }
        ul {
            grid-template-columns: repeat(5, 1fr);
            gap: 6px;
        }
        li button {
            height: 44px;
            border-radius: 7px;
        }
        li span {
            display: none;
        }
        li .on {
            translate: 0 -4px;
        }
    }
</style>

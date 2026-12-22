<script lang="ts" module>
    import type { IconName } from './Icon.svelte';

    export type Fact = { label: string; value: string | null | undefined; onclick?: () => void };
    export type TitleLink = { name: string; href: string };
</script>

<script lang="ts">
    import type { Snippet } from 'svelte';
    import { t } from '#lib/i18n.svelte.ts';
    import { bookCoverSrc } from '#lib/bookCover.ts';
    import Cover from './Cover.svelte';

    let {
        title,
        poster,
        backdrop,
        icon = 'film',
        done = false,
        overview = null,
        facts = [],
        links = [],
        progress = null,
        note = '',
        actions
    }: {
        title: string;
        poster: string | null | undefined;
        /** Wide picture. Without it the cover is blurred across the top. */
        backdrop?: string | null;
        icon?: IconName;
        done?: boolean;
        overview?: string | null;
        /** Rows on the right side. Empty values are left out. */
        facts?: Fact[];
        /** Pages about the title on other sites. */
        links?: TitleLink[];
        progress?: { pct: number; label: string } | null;
        note?: string;
        actions?: Snippet;
    } = $props();

    /** A longer synopsis is cut, with a button that shows the rest. */
    const SYNOPSIS_MAX = 320;

    let expanded = $state(false);

    const long = $derived((overview?.length ?? 0) > SYNOPSIS_MAX);
    const synopsis = $derived(long && !expanded ? `${overview!.slice(0, SYNOPSIS_MAX).trimEnd()}…` : overview);
    const rows = $derived(facts.filter((fact) => fact.value));

    $effect(() => {
        void title;
        expanded = false;
    });
</script>

<div class="banner" class:soft={!backdrop && poster} class:plain={!backdrop && !poster}>
    {#if backdrop || poster}<img src={backdrop || bookCoverSrc(poster!)} alt="" />{/if}
</div>

<div class="about">
    <div class="poster"><Cover src={poster} {icon} name={title} {done} eager /></div>

    <div class="text">
        <h1>{title}</h1>
        {#if synopsis}
            <p class="synopsis">
                {synopsis}
                {#if long}
                    <button class="more" onclick={() => (expanded = !expanded)}>
                        {expanded ? t('media.show_less') : t('media.read_more')}
                    </button>
                {/if}
            </p>
        {/if}
        {#if progress}
            <div class="reading">
                <span class="line"><i style:width="{progress.pct}%"></i></span>
                <small>{progress.label}</small>
            </div>
        {/if}
        {#if actions}<div class="actions">{@render actions()}</div>{/if}
        {#if note}<div class="pw-v1-subs-note">{note}</div>{/if}
    </div>

    <dl>
        {#each rows as fact (fact.label)}
            <dt>{fact.label}</dt>
            <dd>
                {#if fact.onclick}<button class="more" onclick={fact.onclick}>{fact.value}</button
                    >{:else}{fact.value}{/if}
            </dd>
        {/each}
        {#if links.length > 0}
            <dt>{t('media.pages')}</dt>
            <dd class="pages">
                {#each links as link (link.name)}
                    <a href={link.href} target="_blank" rel="noopener noreferrer">{link.name}</a>
                {/each}
            </dd>
        {/if}
    </dl>
</div>

<style>
    .banner {
        height: clamp(220px, 38vh, 420px);
        overflow: hidden;
        background: var(--pw-up);
    }
    .banner.plain {
        height: 120px;
        background: none;
    }
    .banner img {
        display: block;
        width: 100%;
        height: 100%;
        object-fit: cover;
        object-position: 50% 14%;
        animation: arrive 1.1s var(--pw-ease);
    }
    .banner.soft {
        height: 190px;
        mask-image: linear-gradient(#000 30%, transparent);
    }
    .banner.soft img {
        object-position: 50% 30%;
        filter: blur(34px) saturate(1.25) brightness(0.6);
        scale: 1.25;
        animation: none;
    }
    .reading {
        max-width: 420px;
        margin-top: 18px;
        color: var(--pw-fg-dim);
        font-size: 13px;
        font-variant-numeric: tabular-nums;
    }
    .line {
        display: block;
        height: 5px;
        margin-bottom: 7px;
        overflow: hidden;
        border-radius: 3px;
        background: var(--pw-up3);
    }
    .line i {
        display: block;
        height: 100%;
        border-radius: inherit;
        background: var(--pw-accent);
        transition: width var(--pw-slow) var(--pw-ease);
    }
    @keyframes arrive {
        from {
            opacity: 0;
            scale: 1.05;
        }
    }
    .poster,
    .text,
    dl {
        animation: pw-fade-up var(--pw-slow) var(--pw-ease) backwards;
    }
    .text {
        animation-delay: 60ms;
    }
    dl {
        animation-delay: 120ms;
    }
    .about {
        display: grid;
        grid-template-columns: 168px minmax(0, 1fr) 250px;
        align-items: start;
        gap: 28px;
        padding: 24px var(--pw-gutter) 0;
    }
    .poster {
        position: relative;
        margin-top: -96px;
        border-radius: 6px;
        box-shadow: 0 16px 34px -10px rgb(0 0 0 / 0.7);
    }
    h1 {
        margin: 0;
        font-size: 40px;
        font-weight: 650;
        line-height: 1.05;
        letter-spacing: -0.035em;
        overflow-wrap: anywhere;
        text-wrap: balance;
    }
    .synopsis {
        max-width: 62ch;
        margin: 12px 0 0;
        font-size: 16px;
        line-height: 1.5;
    }
    .more {
        padding: 0;
        border: 0;
        background: none;
        color: var(--pw-accent);
        font: inherit;
        font-weight: 550;
        text-align: left;
        cursor: pointer;
    }
    .actions {
        display: flex;
        flex-wrap: wrap;
        gap: 8px;
        margin-top: 20px;
    }
    dl {
        display: grid;
        grid-template-columns: auto minmax(0, 1fr);
        gap: 7px 16px;
        margin: 0;
        font-size: 13.5px;
    }
    dt {
        color: var(--pw-fg-dim);
    }
    dd {
        margin: 0;
    }
    .pages {
        display: flex;
        flex-wrap: wrap;
        gap: 4px 12px;
    }
    .pages a {
        color: inherit;
        text-decoration: underline 1px var(--pw-fg-faint);
        text-underline-offset: 3px;
    }
    .pages a:hover {
        text-decoration-color: currentColor;
    }
    .more:focus-visible,
    .pages a:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: 2px;
        border-radius: 3px;
    }

    @media (max-width: 1380px) {
        .about {
            grid-template-columns: 140px minmax(0, 1fr);
        }
        dl {
            grid-column: 1 / -1;
            grid-template-columns: repeat(2, auto minmax(0, 1fr));
        }
    }

    /* Phone layout, see viewport.svelte.ts */
    :global(.pw-app:not(.has-side)) {
        .banner {
            height: 56vw;
            max-height: 380px;
        }
        .banner.soft {
            height: 150px;
        }
        .banner.plain {
            height: 80px;
        }
        .about {
            grid-template-columns: 104px minmax(0, 1fr);
            align-items: end;
            gap: 14px 16px;
            padding-top: 16px;
        }
        .poster {
            margin-top: -70px;
        }
        .text {
            display: contents;
        }
        h1 {
            font-size: 28px;
        }
        .synopsis,
        .reading,
        .actions,
        .text > :global(.pw-v1-subs-note),
        dl {
            grid-column: 1 / -1;
            margin-top: 0;
        }
        .actions > :global(.is-go) {
            flex: 1 0 100%;
            height: 48px;
        }
        dl {
            grid-template-columns: auto minmax(0, 1fr);
        }
    }
</style>

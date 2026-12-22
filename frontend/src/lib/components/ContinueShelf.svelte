<script lang="ts">
    import { api, type ContinueItem } from '#lib/api.ts';
    import { continueLines } from '#lib/continueText.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { percent, watchHref } from '#lib/resume.ts';
    import Icon from './Icon.svelte';
    import Scroller from './Scroller.svelte';

    let { items = $bindable<ContinueItem[]>([]) }: { items: ContinueItem[] } = $props();

    const HOVER_MS = 200;
    /** Start of the file requested on hover, so playback begins sooner. */
    const WARMUP_RANGE = 'bytes=0-65535';
    const warmed = new Set<string>();
    let hoverTimer: ReturnType<typeof setTimeout> | undefined;

    function hoverStart(item: ContinueItem) {
        clearTimeout(hoverTimer);
        const url = `/api/stream/${item.episode_id ?? item.media_id}`;
        if (warmed.has(url)) return;
        hoverTimer = setTimeout(() => {
            warmed.add(url);
            fetch(url, { headers: { Range: WARMUP_RANGE }, credentials: 'include' }).catch(() => warmed.delete(url));
        }, HOVER_MS);
    }

    async function dismiss(item: ContinueItem) {
        const before = items;
        items = items.filter((other) => other.media_id !== item.media_id);
        try {
            await api.dismissContinue(item.media_id);
        } catch {
            items = before;
        }
    }

    function still(item: ContinueItem): string {
        if (item.position === 0 && item.episode_still_url) return item.episode_still_url;
        return api.thumbUrl(item.episode_id ?? item.media_id, item.position);
    }
</script>

{#if items.length > 0}
    <section>
        <h2 class="pw-h2">{t('shelves.continue')}</h2>
        <Scroller class="cw-row">
            {#each items as item (item.media_id)}
                {@const backup = item.episode_still_url ?? item.poster_url}
                <div class="card">
                    <a
                        href={watchHref(item.media_id, item.episode_id)}
                        onmouseenter={() => hoverStart(item)}
                        onmouseleave={() => clearTimeout(hoverTimer)}
                    >
                        <span class="still" style:background-image={backup ? `url('${backup}')` : undefined}>
                            <img
                                src={still(item)}
                                alt=""
                                decoding="async"
                                onerror={(e) => ((e.currentTarget as HTMLElement).hidden = true)}
                            />
                            <span class="play"><Icon name="play" class="w-4 h-4" /></span>
                            {#if item.position > 0}
                                <span class="pw-progress"
                                    ><i style:width="{percent(item.position, item.duration)}%"></i></span
                                >
                            {/if}
                        </span>
                        <span class="text">
                            <b class="pw-cut">{item.media_title}</b>
                            {#each continueLines(item) as line (line)}
                                <small class="pw-cut">{line}</small>
                            {/each}
                        </span>
                    </a>
                    <button onclick={() => dismiss(item)} aria-label={t('cw.dismiss')} title={t('cw.dismiss')}>
                        <Icon name="close" class="w-3 h-3" strokeWidth={2.4} />
                    </button>
                </div>
            {/each}
        </Scroller>
    </section>
{/if}

<style>
    section {
        margin-bottom: 26px;
    }
    h2 {
        margin: 6px 0 14px;
    }
    section :global(.cw-row) {
        display: grid;
        grid-auto-columns: min(330px, 86vw);
        grid-auto-flow: column;
        gap: 10px;
    }
    .card {
        --still-w: 142px;
        --still-h: 80px;
        position: relative;
        /* The column sets the width, also on phones, where other rows have narrow cards */
        width: auto !important;
        border-radius: 8px;
        background: var(--pw-up);
    }
    .card:hover {
        background: var(--pw-up2);
    }
    a {
        display: grid;
        grid-template-columns: var(--still-w) minmax(0, 1fr);
        align-items: center;
        gap: 12px;
        padding-right: 12px;
        border-radius: 8px;
        color: inherit;
        text-decoration: none;
    }
    a:focus-visible,
    button:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: -2px;
    }
    .still {
        position: relative;
        height: var(--still-h);
        overflow: hidden;
        border-radius: 8px 0 0 8px;
        background: var(--pw-up2) center / cover;
    }
    img {
        width: 100%;
        height: 100%;
        object-fit: cover;
    }
    /* A small sign in the corner, so the picture stays clear. On hover it grows in the middle. */
    .play {
        --size: 36px;
        --left: 6px;
        --bottom: 9px;
        position: absolute;
        bottom: var(--bottom);
        left: var(--left);
        display: grid;
        width: var(--size);
        height: var(--size);
        place-items: center;
        border-radius: 50%;
        background: rgb(17 18 20 / 0.6);
        color: #fff;
        scale: 0.6;
        transform-origin: 0 100%;
        transition:
            translate var(--pw-medium) var(--pw-ease),
            scale var(--pw-medium) var(--pw-ease),
            background var(--pw-fast),
            color var(--pw-fast);
    }
    a:hover .play,
    a:focus-visible .play {
        background: var(--pw-accent);
        color: var(--pw-on-accent);
        scale: 1;
        translate: calc((var(--still-w) - var(--size)) / 2 - var(--left))
            calc(var(--bottom) - (var(--still-h) - var(--size)) / 2);
    }
    .text {
        min-width: 0;
        font-size: 14px;
        line-height: 1.4;
    }
    b {
        font-weight: 600;
    }
    small {
        display: block;
        color: var(--pw-fg-dim);
        font-size: 12.5px;
    }
    button {
        position: absolute;
        top: 4px;
        right: 4px;
        display: grid;
        width: 24px;
        height: 24px;
        padding: 0;
        place-items: center;
        border: 0;
        border-radius: 6px;
        background: var(--pw-up2);
        color: var(--pw-fg-dim);
        cursor: pointer;
        opacity: 0;
    }
    .card:hover button,
    button:focus-visible {
        opacity: 1;
    }
    button:hover {
        background: var(--pw-up3);
        color: #fff;
    }
    @media (hover: none) {
        button {
            background: none;
            opacity: 1;
        }
        a {
            padding-right: 30px;
        }
    }
</style>

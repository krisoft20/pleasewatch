<script lang="ts">
    import type { WatchProgress } from '#lib/api.ts';
    import { fmtDuration } from '#lib/duration.ts';
    import { episodeTone, TONES, type EpisodeState } from '#lib/episodeTone.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { percent } from '#lib/resume.ts';
    import { spoilers } from '#lib/spoilers.svelte.ts';
    import { secondsLeft } from '#lib/watched.ts';
    import Icon from './Icon.svelte';
    import WatchedButton from './WatchedButton.svelte';

    let {
        index = 0,
        number,
        title,
        overview = null,
        still = null,
        duration = null,
        href = null,
        status,
        progress = null,
        next = false,
        loadPercent = null,
        downloadStats = '',
        airs = null,
        canManage = false,
        onWatched,
        onRemove,
        onCancel,
        onDownload
    }: {
        /** Position in the list, used to delay the entrance. */
        index?: number;
        number: number;
        title: string;
        overview?: string | null;
        still?: string | null;
        /** Length in seconds. */
        duration?: number | null;
        /** Player address, set when the file is ready. */
        href?: string | null;
        status: EpisodeState;
        progress?: WatchProgress | null;
        /** Marks the episode started by the Watch button. */
        next?: boolean;
        /** Percent of the download or of the work on the file, null when not known. */
        loadPercent?: number | null;
        downloadStats?: string;
        airs?: string | null;
        canManage?: boolean;
        onWatched?: () => void;
        onRemove?: () => void;
        onCancel?: () => void;
        onDownload?: () => void;
    } = $props();

    const veiled = $derived(spoilers.covers(progress));
    const watched = $derived(progress?.completed === true);
    const left = $derived(secondsLeft(progress));
    const tone = $derived(episodeTone(status, watched, !!airs));
    const icon = $derived(TONES[tone].icon);
    /** Share of the bar at the bottom of the picture, null without a bar. */
    const bar = $derived(
        tone === 'loading' ? loadPercent : left > 0 ? percent(progress!.position, progress!.duration) : null
    );
    /** The state in its own colour. A downloaded episode nobody has started has none. */
    const word = $derived.by(() => {
        if (tone === 'loading') return t(`dl.${status}`);
        if (tone === 'soon') return airs;
        if (tone === 'missing') return t('player.episode_missing');
        if (left > 0) return t('cw.left', { t: fmtDuration(left) });
        if (next) return t('cw.next_up');
        return watched ? t('player.watched') : '';
    });
    const fact = $derived(status === 'downloading' ? downloadStats : left > 0 ? '' : fmtDuration(duration));
</script>

<div
    class="ep {tone}"
    class:next
    class:veiled
    style:--i={index}
    style:--tone={next ? TONES.ready.color : TONES[tone].color}
    title={veiled ? undefined : overview}
>
    <div class="still">
        {#if still}<img src={still} alt="" loading="lazy" decoding="async" />{:else}<span class="nr">{number}</span
            >{/if}
        {#if tone === 'loading' && loadPercent !== null}
            <span class="pct">{loadPercent}%</span>
        {:else if icon}
            <span class="sign"><Icon name={icon} class="w-5 h-5" strokeWidth={2} /></span>
        {/if}
        {#if bar !== null}<span class="pw-progress"><i style:width="{bar}%"></i></span>{/if}
    </div>
    <div class="words">
        {#if href}
            <a class="name pw-cut" {href} data-sveltekit-replacestate>{number}. {title}</a>
        {:else if status === 'missing'}
            <button
                class="name pw-cut"
                onclick={onDownload}
                aria-label="{t('media.download_episode')}: {number}. {title}">{number}. {title}</button
            >
        {:else}
            <span class="name pw-cut">{number}. {title}</span>
        {/if}
        <small class="pw-cut">
            {#if word}<b>{word}</b>{/if}{#if word && fact}<span>&nbsp;·&nbsp;</span>{/if}{fact}
        </small>
    </div>
    {#if status === 'ready'}
        <span class="corner end"><WatchedButton {watched} {title} onclick={() => onWatched?.()} /></span>
        {#if canManage}
            <button
                class="corner quiet"
                onclick={onRemove}
                aria-label="{t('media.remove_file')}: {title}"
                title={t('media.remove_file')}
            >
                <Icon name="trash" class="w-4 h-4" strokeWidth={1.8} />
            </button>
        {/if}
    {:else if status === 'downloading' && canManage}
        <button
            class="corner end"
            onclick={onCancel}
            aria-label="{t('media.cancel_download')}: {title}"
            title={t('media.cancel_download')}
        >
            <Icon name="close" class="w-4 h-4" strokeWidth={2} />
        </button>
    {/if}
</div>

<style>
    .ep {
        position: relative;
        min-width: 0;
        content-visibility: auto;
        contain-intrinsic-size: auto 170px;
        animation: pw-fade-up var(--pw-medium) var(--pw-ease) backwards;
        animation-delay: calc(min(var(--i), 16) * 14ms);
    }
    .still {
        position: relative;
        display: grid;
        aspect-ratio: 16 / 9;
        place-items: center;
        overflow: hidden;
        border-radius: 8px;
        background: var(--pw-up);
    }
    .still > :not(.pw-progress) {
        grid-area: 1 / 1;
    }
    img {
        display: block;
        width: 100%;
        height: 100%;
        object-fit: cover;
        transition:
            scale var(--pw-slow) var(--pw-ease),
            filter var(--pw-slow),
            opacity var(--pw-medium);
    }
    .ep:hover img {
        scale: 1.05;
    }
    :is(.veiled, .veiled:hover) img {
        filter: var(--pw-veil);
        scale: 1.3;
    }
    .veiled:is(.missing, .soon) img {
        filter: grayscale(1) var(--pw-veil);
    }
    .nr {
        color: var(--pw-up3);
        font-size: 44px;
        font-weight: 650;
        font-variant-numeric: tabular-nums;
    }
    /* Full colour means ready to watch */
    .watched img {
        opacity: 0.38;
    }
    .watched:hover img {
        opacity: 0.7;
    }
    :is(.missing, .soon) img {
        filter: grayscale(1);
        opacity: 0.28;
    }
    .loading img {
        opacity: 0.38;
    }
    .next .still::after {
        position: absolute;
        border-radius: inherit;
        box-shadow: var(--pw-picked);
        content: '';
        inset: 0;
    }

    /* Above the frame of the next episode */
    .next .pw-progress {
        z-index: 1;
        right: 6px;
        bottom: 6px;
        left: 6px;
    }
    .sign {
        display: grid;
        width: 40px;
        height: 40px;
        place-items: center;
        border-radius: 50%;
        transition:
            opacity var(--pw-fast),
            background var(--pw-fast),
            scale var(--pw-medium) var(--pw-ease);
    }
    :is(.watched, .ready) .sign {
        background: var(--pw-accent);
        color: var(--pw-on-accent);
        opacity: 0;
        scale: 0.7;
    }
    :is(.watched, .ready):is(:hover, :focus-within) .sign {
        opacity: 1;
        scale: 1;
    }
    :is(.missing, .soon) .sign {
        background: rgb(17 18 20 / 0.72);
        color: var(--tone);
    }
    .missing:hover .sign {
        background: var(--tone);
        color: var(--pw-on-accent);
        scale: 1.08;
    }
    .pct {
        font-size: 20px;
        font-weight: 650;
        font-variant-numeric: tabular-nums;
    }

    .words {
        margin-top: 8px;
        line-height: 1.4;
    }
    .name {
        display: block;
        width: 100%;
        padding: 0;
        border: 0;
        background: none;
        color: inherit;
        font: inherit;
        font-size: 14px;
        font-weight: 550;
        text-align: left;
        text-decoration: none;
    }
    /* The whole card can be clicked */
    :is(a, button).name {
        cursor: pointer;
    }
    :is(a, button).name::after {
        position: absolute;
        border-radius: 8px;
        content: '';
        inset: 0;
    }
    .name:focus-visible {
        outline: none;
    }
    .name:focus-visible::after {
        outline: 2px solid var(--pw-accent);
        outline-offset: -2px;
    }
    .ep:not(.ready) .name {
        color: var(--pw-fg-dim);
    }
    .ep.next .name {
        color: var(--pw-active-fg);
    }
    small {
        display: block;
        color: var(--pw-fg-dim);
        font-size: 12.5px;
        font-variant-numeric: tabular-nums;
    }
    small b {
        color: var(--tone);
        font-weight: 550;
    }

    .corner {
        position: absolute;
        top: 6px;
        left: 6px;
        display: grid;
        width: 32px;
        height: 32px;
        padding: 0;
        place-items: center;
        border: 0;
        border-radius: 50%;
        background: rgb(17 18 20 / 0.72);
        color: #fff;
        --ring: #fff;
    }
    .corner.end {
        right: 6px;
        left: auto;
    }
    button.corner {
        cursor: pointer;
        transition:
            opacity var(--pw-fast),
            color var(--pw-fast);
    }
    button.corner:hover {
        color: var(--pw-danger);
    }
    button.corner:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: 2px;
    }
    .quiet {
        opacity: 0;
    }
    .ep:hover .quiet,
    .quiet:focus-visible {
        opacity: 1;
    }

    /* Phone layout, see viewport.svelte.ts */
    :global(.pw-app:not(.has-side)) {
        /* Room for a finger around the round buttons */
        .corner {
            top: 2px;
            left: 2px;
            width: 44px;
            height: 44px;
            background: radial-gradient(circle, rgb(17 18 20 / 0.72) 15px, transparent 16px);
            --size: 44px;
        }
        .corner.end {
            right: 2px;
            left: auto;
        }
        /* Deleting one file is left to wider screens, a season can be deleted here */
        .quiet {
            display: none;
        }
    }
</style>

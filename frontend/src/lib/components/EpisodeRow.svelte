<script lang="ts">
    import { fmtDuration } from '#lib/duration.ts';
    import { episodeTone, TONES, type EpisodeState } from '#lib/episodeTone.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { percent } from '#lib/resume.ts';
    import Icon from './Icon.svelte';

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
        downloadPercent = 0,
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
        progress?: { position: number; duration: number; completed: boolean } | null;
        /** Marks the episode started by the Watch button. */
        next?: boolean;
        downloadPercent?: number;
        downloadStats?: string;
        airs?: string | null;
        canManage?: boolean;
        onWatched?: () => void;
        onRemove?: () => void;
        onCancel?: () => void;
        onDownload?: () => void;
    } = $props();

    /** Positions outside these limits count as not started or nearly finished. */
    const STARTED_AFTER_S = 5;
    const NEARLY_DONE_PCT = 95;

    const watched = $derived(progress?.completed === true);
    const pct = $derived(progress ? percent(progress.position, progress.duration) : 0);
    const started = $derived(!watched && !!progress && progress.position > STARTED_AFTER_S && pct < NEARLY_DONE_PCT);
    const tone = $derived(episodeTone(status, watched, !!airs));
    /** On the coloured tag: the state, or the exact number when there is one. */
    const word = $derived(
        status === 'processing'
            ? t('dl.processing')
            : status === 'downloading'
              ? `${downloadPercent}%`
              : tone === 'soon'
                ? airs
                : started
                  ? t('cw.left', { t: fmtDuration(progress!.duration - progress!.position) })
                  : t(TONES[tone].label)
    );
    /** After the tag: transfer speed or length, then the synopsis. */
    const facts = $derived([status === 'downloading' ? downloadStats : fmtDuration(duration), overview]);

    let justTicked = $state(false);

    function tick() {
        justTicked = !watched;
        onWatched?.();
    }
</script>

{#snippet picture()}
    {#if still}<img src={still} alt="" loading="lazy" decoding="async" />{/if}
    {#if status === 'ready'}<span class="play"><Icon name="play" class="w-5 h-5" /></span>{/if}
    {#if watched}<span class="done"><Icon name="check-alt" class="w-3 h-3" strokeWidth={3.4} /></span>{/if}
    {#if status === 'downloading'}
        <span class="pw-progress"><i style:width="{downloadPercent}%"></i></span>
    {:else if started}
        <span class="pw-progress"><i style:width="{pct}%"></i></span>
    {/if}
{/snippet}

{#snippet words()}
    <b class="pw-cut">{title}</b>
    <small title={overview}>
        <span class="pw-tag is-toned"><Icon name={TONES[tone].icon} class="w-3 h-3" strokeWidth={3} />{word}</span>
        <span class="pw-cut">{facts.filter(Boolean).join(' · ')}</span>
    </small>
{/snippet}

<div class="ep {tone}" class:next style:--i={index} style:--tone={TONES[tone].color}>
    <span class="nr">{number}</span>
    {#if href}
        <a class="go" {href} data-sveltekit-replacestate>
            <span class="still">{@render picture()}</span>
            <span class="words">{@render words()}</span>
        </a>
    {:else}
        <div class="go">
            <span class="still">{@render picture()}</span>
            <span class="words">{@render words()}</span>
        </div>
    {/if}
    <span class="tools">
        {#if status === 'ready'}
            {#if canManage}
                <button
                    class="quiet"
                    onclick={onRemove}
                    aria-label={t('media.remove_file')}
                    title={t('media.remove_file')}
                >
                    <Icon name="trash" class="w-4 h-4" strokeWidth={1.8} />
                </button>
            {/if}
            <button
                class="tick"
                class:pop={justTicked}
                aria-pressed={watched}
                onclick={tick}
                aria-label={watched ? t('media.mark_unwatched') : t('media.mark_watched')}
                title={watched ? t('media.mark_unwatched') : t('media.mark_watched')}
            >
                <Icon name={watched ? 'check-alt' : 'eye'} class="w-[18px] h-[18px]" strokeWidth={2.4} />
            </button>
        {:else if status === 'downloading' && canManage}
            <button onclick={onCancel} aria-label={t('media.cancel_download')} title={t('media.cancel_download')}>
                <Icon name="close" class="w-4 h-4" strokeWidth={2} />
            </button>
        {:else if status === 'missing'}
            <button
                class:quiet={tone === 'soon'}
                class:get={tone === 'missing'}
                onclick={onDownload}
                aria-label={t('media.download_episode')}
                title={t('media.download_episode')}
            >
                <Icon name="download" class="w-[18px] h-[18px]" strokeWidth={1.8} />
            </button>
        {/if}
    </span>
</div>

<style>
    .ep {
        display: flex;
        align-items: center;
        gap: 10px;
        min-width: 0;
        padding: 5px 8px;
        border-radius: 8px;
        font-size: 14px;
        content-visibility: auto;
        contain-intrinsic-size: auto 62px;
        animation: pw-fade-up var(--pw-medium) var(--pw-ease) backwards;
        animation-delay: calc(min(var(--i), 16) * 14ms);
        transition: background var(--pw-fast);
    }
    .ep:hover {
        background: var(--pw-up);
    }
    .nr {
        flex: none;
        width: 20px;
        color: var(--pw-fg-dim);
        font-size: 13px;
        font-variant-numeric: tabular-nums;
        text-align: right;
    }
    .go {
        display: grid;
        grid-template-columns: 92px minmax(0, 1fr);
        align-items: center;
        flex: 1;
        gap: 12px;
        min-width: 0;
        border-radius: 6px;
        color: inherit;
        text-decoration: none;
    }
    .still {
        position: relative;
        aspect-ratio: 16 / 9;
        overflow: hidden;
        border-radius: 5px;
        background: var(--pw-up);
    }
    .ep:hover .still {
        background: var(--pw-up2);
    }
    img {
        display: block;
        width: 100%;
        height: 100%;
        object-fit: cover;
        transition: scale var(--pw-slow) var(--pw-ease);
    }
    .go:hover img {
        scale: 1.06;
    }
    .play {
        position: absolute;
        inset: 0;
        display: grid;
        width: 32px;
        height: 32px;
        margin: auto;
        place-items: center;
        border-radius: 50%;
        background: var(--pw-accent);
        color: var(--pw-on-accent);
        opacity: 0;
        scale: 0.7;
        transition:
            opacity var(--pw-fast),
            scale var(--pw-medium) var(--pw-ease);
    }
    .ep:hover .play,
    .go:focus-visible .play {
        opacity: 1;
        scale: 1;
    }
    .words {
        min-width: 0;
        line-height: 1.4;
    }
    b {
        font-weight: 550;
    }
    small {
        display: flex;
        align-items: center;
        gap: 8px;
        margin-top: 4px;
        color: var(--pw-fg-dim);
        font-size: 12.5px;
    }
    .next b {
        color: var(--pw-active-fg);
    }
    /* Only what can be played keeps the full picture and a bright title */
    .ep:not(.ready) b {
        color: var(--pw-fg-soft);
        font-weight: 500;
    }
    .watched img {
        opacity: 0.55;
    }
    :is(.missing, .soon) img {
        filter: grayscale(1);
        opacity: 0.45;
    }
    .done {
        position: absolute;
        right: 5px;
        bottom: 5px;
        display: grid;
        width: 18px;
        height: 18px;
        place-items: center;
        border-radius: 50%;
        background: var(--pw-ok);
        color: var(--pw-on-accent);
    }
    .tools {
        display: flex;
        flex: none;
    }
    button {
        display: grid;
        width: 32px;
        height: 32px;
        padding: 0;
        place-items: center;
        border: 0;
        border-radius: 50%;
        background: none;
        color: var(--pw-fg-faint);
        cursor: pointer;
        transition:
            background var(--pw-fast),
            color var(--pw-fast),
            opacity var(--pw-fast);
    }
    button:hover {
        background: var(--pw-up2);
        color: #fff;
    }
    .tick[aria-pressed='true'],
    .get {
        color: var(--tone);
    }
    .pop {
        animation: pop 0.42s var(--pw-ease);
    }
    @keyframes pop {
        40% {
            background: color-mix(in oklch, var(--pw-ok) 30%, transparent);
            scale: 1.35;
        }
    }
    .quiet {
        opacity: 0;
    }
    .ep:hover .quiet,
    .quiet:focus-visible {
        opacity: 1;
    }
    .quiet:hover {
        color: var(--pw-danger);
    }
    .go:focus-visible,
    button:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: 2px;
    }
    @media (hover: none) {
        .quiet {
            opacity: 1;
        }
    }

    /* Phone layout, see viewport.svelte.ts */
    :global(.pw-app:not(.has-side)) {
        button {
            width: 44px;
            height: 44px;
        }
        /* Deleting one file is left to wider screens, a season can be deleted here */
        .tools:has(.tick) .quiet {
            display: none;
        }
    }
</style>

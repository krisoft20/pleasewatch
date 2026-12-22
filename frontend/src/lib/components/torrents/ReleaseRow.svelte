<script lang="ts">
    import type { TorrentOption } from '#lib/api.ts';
    import Icon from '#lib/components/Icon.svelte';
    import { fmtBytes } from '#lib/format.ts';
    import { plural, t } from '#lib/i18n.svelte.ts';
    import { qualityTone, seedsTone } from '#lib/torrents.ts';

    let {
        release,
        huge,
        busy,
        disabled,
        error = '',
        onPick
    }: {
        release: TorrentOption;
        /** Set for a file much larger than usual. */
        huge: boolean;
        busy: boolean;
        disabled: boolean;
        error?: string;
        onPick: () => void;
    } = $props();

    const TAGS_SHOWN = 4;

    const facts = $derived(
        [...release.audio, release.subtitle_info, ...release.tags.slice(0, TAGS_SHOWN), release.provider].filter(
            Boolean
        )
    );
</script>

<li>
    <div class="what">
        <b>{release.title}</b>
        <p>
            {#if release.quality}
                <span class="pw-tag is-toned" style:--tone={qualityTone(release.quality)}>{release.quality}</span>
            {/if}
            {#if release.video_codec}
                <span class="pw-tag is-toned" style:--tone="var(--pw-loading)">{release.video_codec}</span>
            {/if}
            {#if release.release_group}
                <span class="pw-tag is-toned" style:--tone="var(--pw-group)">{release.release_group}</span>
            {/if}
            <span>{facts.join(' · ')}</span>
        </p>
        {#if error}<p class="pw-error" role="alert">{error}</p>{/if}
    </div>
    <div class="size">
        <b class:huge>{release.size > 0 ? fmtBytes(release.size) : t('torrents.size_unknown')}</b>
        <span class="seeds" style:--tone={seedsTone(release.seeds)}>{plural('torrents.seeds', release.seeds)}</span>
    </div>
    <button class="pw-btn get" {disabled} onclick={onPick} title={t('torrents.get')} aria-label={t('torrents.get')}>
        <Icon name={busy ? 'hourglass' : 'download'} class="w-[18px] h-[18px]" />
        <span>{busy ? t('common.wait') : error ? t('common.retry') : t('torrents.get')}</span>
    </button>
</li>

<style>
    li {
        display: grid;
        grid-template-columns: minmax(0, 1fr) auto auto;
        align-items: center;
        gap: 6px 18px;
        padding: 11px 12px;
        border-radius: 10px;
        background: var(--pw-bg);
        content-visibility: auto;
        contain-intrinsic-size: auto 68px;
    }
    li:hover {
        background: var(--pw-up2);
    }
    .what {
        min-width: 0;
    }
    .what b {
        display: block;
        font-size: 14px;
        font-weight: 500;
        line-height: 1.4;
        overflow-wrap: anywhere;
    }
    .what p {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 5px 7px;
        margin: 6px 0 0;
        color: var(--pw-fg-dim);
        font-size: 13px;
        line-height: 1.4;
    }
    .size {
        display: grid;
        justify-items: end;
        gap: 2px;
        color: var(--pw-fg-dim);
        font-size: 13px;
        font-variant-numeric: tabular-nums;
        white-space: nowrap;
    }
    .size b {
        color: var(--pw-fg);
        font-size: 14px;
        font-weight: 600;
    }
    .size .huge {
        color: var(--pw-star);
    }
    .seeds {
        color: var(--tone);
        font-weight: 500;
    }
    .get {
        background: var(--pw-active);
        color: var(--pw-active-fg);
    }
    li:hover .get:not(:disabled),
    .get:focus-visible {
        background: var(--pw-accent);
        color: var(--pw-on-accent);
    }
    @media (max-width: 640px) {
        li {
            grid-template-columns: minmax(0, 1fr) auto;
        }
        .what {
            grid-column: 1 / -1;
        }
        .size {
            display: flex;
            align-items: baseline;
            gap: 12px;
        }
    }
</style>

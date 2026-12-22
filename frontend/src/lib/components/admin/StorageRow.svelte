<script lang="ts">
    import { slide } from 'svelte/transition';
    import type { StorageMediaItem } from '#lib/api.ts';
    import Cover from '#lib/components/Cover.svelte';
    import Icon from '#lib/components/Icon.svelte';
    import { fmtBytes } from '#lib/format.ts';
    import { plural, t } from '#lib/i18n.svelte.ts';
    import { titleHref } from '#lib/mediaKind.ts';
    import { MOTION } from '#lib/motion.ts';

    let {
        item,
        open,
        onToggle,
        onRemove
    }: { item: StorageMediaItem; open: boolean; onToggle: () => void; onRemove: () => void } = $props();

    const facts = $derived(
        [
            item.year,
            item.media_type === 'tv' && t('media.episodes_of', { n: item.episode_ready, total: item.episode_total }),
            item.has_files ? plural('admin.files', item.files) : t('admin.storage.no_files')
        ]
            .filter(Boolean)
            .join(' · ')
    );
    const parts = $derived([
        { key: 'video', bytes: item.video_bytes, files: item.video_files },
        { key: 'audio', bytes: item.audio_bytes, files: item.audio_files },
        { key: 'subtitles', bytes: item.subtitle_bytes, files: item.subtitle_files },
        {
            key: 'other',
            bytes: Math.max(0, item.bytes - item.video_bytes - item.audio_bytes - item.subtitle_bytes),
            files: Math.max(0, item.files - item.video_files - item.audio_files - item.subtitle_files)
        }
    ]);
</script>

<li>
    <button class="line" aria-expanded={open} onclick={onToggle}>
        <span class="cover"><Cover src={item.poster_url} /></span>
        <span class="text">
            <b class="pw-cut">{item.title}</b>
            <small class="pw-cut">{facts}</small>
        </span>
        <strong>{item.has_files ? fmtBytes(item.bytes) : ''}</strong>
        <Icon name="chevron-down" class="arrow" strokeWidth={2} />
    </button>
    {#if open}
        <div class="more" transition:slide={{ duration: MOTION.medium }}>
            <dl>
                {#each parts.filter((part) => part.files > 0) as part (part.key)}
                    <div>
                        <dt>{t(`admin.bucket.${part.key}`)}</dt>
                        <dd>{fmtBytes(part.bytes)}<small>{plural('admin.files', part.files)}</small></dd>
                    </div>
                {/each}
            </dl>
            <code>{item.relative_path}</code>
            <p>
                <a class="pw-btn" href={titleHref(item.media_type, item.tmdb_id ?? item.id)}>
                    {t('admin.storage.open')}
                </a>
                <button class="pw-btn is-danger" onclick={onRemove}>
                    <Icon name="trash" class="w-[18px] h-[18px]" />{t('admin.storage.delete')}
                </button>
            </p>
        </div>
    {/if}
</li>

<style>
    li {
        display: block;
        padding: 0;
        overflow: hidden;
    }
    .line {
        display: flex;
        align-items: center;
        gap: 14px;
        width: 100%;
        padding: 8px 14px 8px 8px;
        border: 0;
        background: none;
        color: inherit;
        font: inherit;
        text-align: left;
        cursor: pointer;
    }
    .line:hover {
        background: var(--pw-up2);
    }
    .line:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: -2px;
    }
    .cover {
        flex: none;
        width: 34px;
    }
    .text {
        flex: 1;
        min-width: 0;
        font-size: 14px;
        line-height: 1.4;
    }
    b,
    strong {
        font-weight: 600;
    }
    strong {
        font-size: 14px;
        font-variant-numeric: tabular-nums;
    }
    small {
        color: var(--pw-fg-dim);
        font-size: 12.5px;
    }
    .line :global(.arrow) {
        width: 16px;
        height: 16px;
        color: var(--pw-fg-faint);
        transition: rotate var(--pw-medium) var(--pw-ease);
    }
    [aria-expanded='true'] :global(.arrow) {
        rotate: 180deg;
    }
    .more {
        padding: 6px 14px 14px 56px;
    }
    dl {
        display: flex;
        flex-wrap: wrap;
        gap: 10px 30px;
        margin: 0;
    }
    dt {
        color: var(--pw-fg-dim);
        font-size: 12.5px;
    }
    dd {
        margin: 0;
        font-size: 14px;
        font-weight: 600;
    }
    dd small {
        margin-left: 7px;
        font-weight: 500;
    }
    code {
        display: block;
        margin: 12px 0;
        color: var(--pw-fg-dim);
        font-size: 12.5px;
        overflow-wrap: anywhere;
    }
    p {
        display: flex;
        flex-wrap: wrap;
        gap: 8px;
        margin: 0;
    }
    @media (max-width: 640px) {
        .more {
            padding-left: 14px;
        }
    }
</style>

<script lang="ts">
    import { bookCoverSrc, retryBookCover, validateBookCover } from '#lib/bookCover.ts';
    import { shelfPoster } from '#lib/mediaKind.ts';
    import type { TitleDownload } from '#lib/downloads.svelte.ts';
    import Icon, { type IconName } from './Icon.svelte';

    let {
        src,
        icon = 'film',
        name = '',
        pct = 0,
        download,
        badge = '',
        done = false,
        eager = false
    }: {
        src: string | null | undefined;
        /** Drawn when there is no picture. */
        icon?: IconName;
        /** Written under that icon. */
        name?: string;
        pct?: number;
        download?: TitleDownload;
        badge?: string;
        /** Finished titles have a coloured frame. */
        done?: boolean;
        eager?: boolean;
    } = $props();

    const bar = $derived(download ? download.percent : pct);
</script>

<span class="cover" class:pw-plat-frame={done}>
    <span class="none"
        ><Icon name={icon} class="w-1/3 h-auto" strokeWidth={1.3} />{#if name}<i>{name}</i>{/if}</span
    >
    {#if src}
        {#key src}
            <img
                src={shelfPoster(bookCoverSrc(src))}
                alt=""
                loading={eager ? 'eager' : 'lazy'}
                fetchpriority={eager ? 'high' : 'low'}
                decoding="async"
                onload={(event) => validateBookCover(event, src)}
                onerror={(event) => retryBookCover(event, src)}
            />
        {/key}
    {/if}
    {#if download}
        <span class="dl">
            {#if download.phase === 'waiting'}
                <Icon name="clock" class="w-6 h-6" strokeWidth={1.8} />
            {:else}
                <b>{download.percent}%</b>
            {/if}
        </span>
    {/if}
    {#if badge}<span class="badge">{badge}</span>{/if}
    {#if done}<span class="pw-plat"><Icon name="check-alt" class="w-3 h-3" strokeWidth={3.4} /></span>{/if}
    {#if download || pct > 0}<span class="pw-progress"><i style:width="{bar}%"></i></span>{/if}
</span>

<style>
    .cover {
        position: relative;
        display: block;
        aspect-ratio: 2 / 3;
        overflow: hidden;
        border-radius: 6px;
        background: var(--pw-up);
    }
    img {
        position: relative;
        display: block;
        width: 100%;
        height: 100%;
        object-fit: cover;
    }
    img:global([hidden]) {
        display: none;
    }
    .none {
        position: absolute;
        display: grid;
        align-content: center;
        justify-items: center;
        gap: 10px;
        padding: 10px;
        color: var(--pw-up3);
        inset: 0;
    }
    .none i {
        display: -webkit-box;
        overflow: hidden;
        -webkit-box-orient: vertical;
        color: var(--pw-fg-faint);
        font-size: 12px;
        font-style: normal;
        line-clamp: 3;
        -webkit-line-clamp: 3;
        text-align: center;
    }
    .dl {
        position: absolute;
        display: grid;
        place-items: center;
        container-type: inline-size;
        background: rgb(17 18 20 / 0.64);
        color: #fff;
        inset: 0;
    }
    .dl b {
        font-size: 20px;
        font-weight: 650;
        font-variant-numeric: tabular-nums;
    }
    /* No room on the small covers of the list, the bar is enough there */
    @container (width < 60px) {
        .dl > :global(*) {
            display: none;
        }
    }
    .badge {
        position: absolute;
        top: 7px;
        left: 7px;
        max-width: calc(100% - 14px);
        padding: 3px 7px;
        overflow: hidden;
        border-radius: 5px;
        background: rgb(17 18 20 / 0.78);
        color: #fff;
        font-size: 11.5px;
        font-weight: 550;
        font-variant-numeric: tabular-nums;
        text-overflow: ellipsis;
        white-space: nowrap;
    }
</style>

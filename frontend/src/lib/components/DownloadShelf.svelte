<script lang="ts">
    import { flip } from 'svelte/animate';
    import { fly } from 'svelte/transition';
    import { api, type User } from '#lib/api.ts';
    import { downloads, type TitleDownload } from '#lib/downloads.svelte.ts';
    import { episodeCode } from '#lib/episodeCode.ts';
    import { plural, t } from '#lib/i18n.svelte.ts';
    import { library } from '#lib/library.svelte.ts';
    import { titleHref } from '#lib/mediaKind.ts';
    import { MOTION } from '#lib/motion.ts';
    import { tellError } from '#lib/notices.svelte.ts';
    import { askCancelDownload } from '#lib/questions.ts';
    import { fmtSpeed } from '#lib/speed.ts';
    import Cover from './Cover.svelte';
    import Icon from './Icon.svelte';

    let { user }: { user: User } = $props();

    const rows = $derived(
        [...downloads.byTitle.values()].map((download) => ({
            ...download,
            item: library.items.find((item) => item.id === download.mediaId)
        }))
    );
    const speed = $derived(rows.reduce((sum, row) => sum + row.speed, 0));

    /** Which part of a show is being downloaded, for example "S02E03" or "10 episodes". */
    function scope(download: TitleDownload): string {
        const wanted = download.parts.flatMap((part) => part.episodes.filter((episode) => episode.wanted));
        if (wanted.length === 0) return '';
        if (wanted.length === 1) return episodeCode(wanted[0].season, wanted[0].episode);
        return plural('media.episodes', wanted.length);
    }

    function state(download: TitleDownload): string {
        return download.phase === 'downloading' ? fmtSpeed(download.speed) : t(`dl.${download.phase}`);
    }

    async function cancel(download: TitleDownload) {
        if (!(await askCancelDownload())) return;
        for (const part of download.parts) {
            try {
                await api.cancelDownload(part.download_id);
                downloads.forget(part.download_id);
            } catch (e) {
                tellError(e, t('media.error.cancel'));
            }
        }
    }
</script>

{#if rows.length > 0}
    <section in:fly={{ y: -MOTION.rise, duration: MOTION.medium }}>
        <h2 class="pw-h2">
            {t('dl.title')}
            {#if speed > 0}<small>{fmtSpeed(speed)}</small>{/if}
        </h2>
        <ul>
            {#each rows as row (row.mediaId)}
                <li
                    animate:flip={{ duration: MOTION.medium }}
                    in:fly={{ y: MOTION.rise, duration: MOTION.medium }}
                    class:moving={row.phase === 'downloading'}
                >
                    <svelte:element
                        this={row.item ? 'a' : 'div'}
                        class="go"
                        href={row.item && titleHref(row.item.media_type, row.item.tmdb_id ?? row.item.id)}
                    >
                        <Cover src={row.item?.poster_url} eager />
                        <span class="text">
                            <b class="pw-cut">{row.item?.title ?? row.parts[0].title}</b>
                            <small class="pw-cut">{[scope(row), state(row)].filter(Boolean).join(' · ')}</small>
                            <span
                                class="bar"
                                role="progressbar"
                                aria-valuenow={row.percent}
                                aria-valuemin="0"
                                aria-valuemax="100"
                                aria-label={t('dl.title')}
                            >
                                <i style:width="{row.percent}%"></i>
                            </span>
                        </span>
                        <span class="pct">{row.percent}%</span>
                    </svelte:element>
                    {#if user.role === 'admin' || row.item?.added_by === user.id}
                        <button
                            onclick={() => cancel(row)}
                            aria-label={t('media.cancel_download')}
                            title={t('media.cancel_download')}
                        >
                            <Icon name="close" class="w-4 h-4" strokeWidth={2} />
                        </button>
                    {/if}
                </li>
            {/each}
        </ul>
    </section>
{/if}

<style>
    section {
        margin-bottom: 26px;
    }
    h2 {
        display: flex;
        align-items: baseline;
        gap: 10px;
        margin: 6px 0 14px;
    }
    h2 small {
        font-weight: 450;
    }
    ul {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(min(100%, 320px), 1fr));
        gap: 10px;
        margin: 0;
        padding: 0;
        list-style: none;
    }
    li {
        display: flex;
        align-items: center;
        min-width: 0;
        padding-right: 8px;
        border-radius: 8px;
        background: var(--pw-up);
        transition: background var(--pw-fast);
    }
    li:hover {
        background: var(--pw-up2);
    }
    .go {
        display: grid;
        grid-template-columns: 46px minmax(0, 1fr) auto;
        align-items: center;
        flex: 1;
        gap: 14px;
        min-width: 0;
        padding: 8px 6px 8px 8px;
        border-radius: 8px;
        color: inherit;
        text-decoration: none;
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
        color: var(--pw-fg-dim);
        font-size: 12.5px;
        font-variant-numeric: tabular-nums;
    }
    .bar {
        display: block;
        height: 5px;
        margin-top: 8px;
        overflow: hidden;
        border-radius: 3px;
        background: var(--pw-up3);
    }
    .bar i {
        position: relative;
        display: block;
        height: 100%;
        overflow: hidden;
        border-radius: inherit;
        background: var(--pw-accent);
        transition: width 0.9s var(--pw-ease);
    }
    /* Light running along the bar while data arrives */
    .moving .bar i::after {
        position: absolute;
        background: linear-gradient(90deg, transparent, rgb(255 255 255 / 0.55), transparent);
        animation: run 1.6s ease-in-out infinite;
        content: '';
        inset: 0;
    }
    @keyframes run {
        from {
            translate: -100%;
        }
        to {
            translate: 100%;
        }
    }
    .pct {
        min-width: 4ch;
        font-size: 15px;
        font-weight: 600;
        font-variant-numeric: tabular-nums;
        text-align: right;
    }
    button {
        display: grid;
        flex: none;
        width: 34px;
        height: 34px;
        padding: 0;
        place-items: center;
        border: 0;
        border-radius: 7px;
        background: none;
        color: var(--pw-fg-dim);
        cursor: pointer;
    }
    button:hover {
        background: var(--pw-up3);
        color: var(--pw-danger);
    }
    .go:focus-visible,
    button:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: -2px;
    }
</style>

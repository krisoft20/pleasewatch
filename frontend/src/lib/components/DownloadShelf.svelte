<script lang="ts">
    import { untrack } from 'svelte';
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
    import { Sorter } from '#lib/sorter.svelte.ts';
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

    let list = $state<HTMLElement>();
    let said = $state('');
    const sorter = new Sorter({ keys: () => rows.map((row) => row.mediaId), onSort: reorder });
    const total = $derived(rows.length);

    /** A title that starts or ends during a drag changes the places, so the drag ends too. */
    $effect(() => {
        void total;
        untrack(() => sorter.cancel());
    });

    const nameOf = (row: (typeof rows)[number]) => row.item?.title ?? row.parts[0].title ?? '';

    async function reorder(ids: string[]) {
        said = '';
        try {
            await downloads.reorder(ids);
            said = t('dl.moved');
        } catch (e) {
            tellError(e, t('dl.error.order'));
        }
    }

    /** Which part of a show is being downloaded, for example "S02E03" or "10 episodes". */
    function scope(download: TitleDownload): string {
        const wanted = download.parts.flatMap((part) => part.episodes.filter((episode) => episode.wanted));
        if (wanted.length === 0) return '';
        if (wanted.length === 1) return episodeCode(wanted[0].season, wanted[0].episode);
        return plural('media.episodes', wanted.length);
    }

    function doing(download: TitleDownload): string {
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
        <ul bind:this={list} class:sorting={sorter.active}>
            {#each rows as row, i (row.mediaId)}
                <li
                    animate:flip={{ duration: MOTION.medium }}
                    in:fly={{ y: MOTION.rise, duration: MOTION.medium }}
                    class:moving={row.phase === 'downloading'}
                    class:held={sorter.active === row.mediaId}
                    class:landing={sorter.landing}
                    style:translate={sorter.translate(row.mediaId)}
                >
                    {#if total > 1}
                        <button
                            class="grip"
                            onpointerdown={(e) => list && sorter.start(e, row.mediaId, list)}
                            onkeydown={(e) => sorter.key(e, row.mediaId)}
                            aria-label={t('dl.move', { title: nameOf(row), n: i + 1, total })}
                            title={t('dl.move_hint')}
                        >
                            <Icon name="grip" class="w-5 h-5" />
                            <span>{sorter.place(row.mediaId, i)}</span>
                        </button>
                    {/if}
                    <svelte:element
                        this={row.item ? 'a' : 'div'}
                        class="go"
                        href={row.item && titleHref(row.item.media_type, row.item.tmdb_id ?? row.item.id)}
                    >
                        <Cover src={row.item?.poster_url} eager />
                        <span class="text">
                            <b class="pw-cut">{nameOf(row)}</b>
                            <small class="pw-cut">{[scope(row), doing(row)].filter(Boolean).join(' · ')}</small>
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
                            class="stop"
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
        <p class="said" role="status">{said}</p>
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
    /* For screen readers only */
    .said {
        position: absolute;
        width: 1px;
        height: 1px;
        margin: 0;
        overflow: hidden;
        clip-path: inset(50%);
    }
    /* Only during a drag: after the drop the elements are already in their new places */
    .sorting li {
        transition: translate var(--pw-medium) var(--pw-ease);
    }
    .sorting .held {
        position: relative;
        z-index: 1;
        background: var(--pw-up3);
        box-shadow: 0 14px 30px rgb(0 0 0 / 0.5);
        cursor: grabbing;
        transition: none;
    }
    .sorting .held.landing {
        transition: translate var(--pw-medium) var(--pw-ease);
    }
    .grip {
        width: 32px;
        height: 100%;
        align-content: center;
        gap: 1px;
        color: var(--pw-fg-dim);
        cursor: grab;
        touch-action: none;
        user-select: none;
        -webkit-touch-callout: none;
    }
    .grip span {
        font-size: 12px;
        font-weight: 600;
        line-height: 1;
        font-variant-numeric: tabular-nums;
    }
    .grip:hover {
        color: var(--pw-fg);
    }
    .held .grip {
        color: var(--pw-active-fg);
        cursor: grabbing;
    }
    .grip + .go {
        padding-left: 0;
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
        padding: 0;
        place-items: center;
        border: 0;
        border-radius: 7px;
        background: none;
        color: var(--pw-fg-dim);
        cursor: pointer;
    }
    .stop {
        width: 34px;
        height: 34px;
    }
    .stop:hover {
        background: var(--pw-up3);
        color: var(--pw-danger);
    }
    .go:focus-visible,
    button:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: -2px;
    }
</style>

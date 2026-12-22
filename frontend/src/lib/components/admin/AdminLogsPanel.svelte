<script lang="ts">
    import { onMount, tick } from 'svelte';
    import ChipGroup from '#lib/components/ChipGroup.svelte';
    import FindField from '#lib/components/FindField.svelte';
    import Icon from '#lib/components/Icon.svelte';
    import { t } from '#lib/i18n.svelte.ts';
    import { LogFeed } from '#lib/logFeed.svelte.ts';

    const ALL = '';
    const FULL_TURN = 360;
    /** Distance from the bottom, in pixels, at which new lines are still followed. */
    const NEAR_END = 40;

    const feed = new LogFeed();
    let query = $state('');
    let tag = $state(ALL);
    let follow = $state(true);
    let view = $state<HTMLElement>();

    onMount(() => feed.start());

    const tags = $derived.by(() => {
        const counts = new Map<string, number>();
        for (const entry of feed.entries) counts.set(entry.tag, (counts.get(entry.tag) ?? 0) + 1);
        return [...counts].sort(([a], [b]) => a.localeCompare(b));
    });
    const shown = $derived.by(() => {
        const wanted = query.trim().toLowerCase();
        return feed.entries.filter(
            (entry) =>
                (tag === ALL || entry.tag === tag) &&
                (entry.msg.toLowerCase().includes(wanted) || entry.tag.toLowerCase().includes(wanted))
        );
    });

    $effect(() => {
        void shown;
        if (follow) void tick().then(toEnd);
    });

    function toEnd() {
        if (view) view.scrollTop = view.scrollHeight;
    }

    function onscroll() {
        if (view) follow = view.scrollHeight - view.scrollTop - view.clientHeight < NEAR_END;
    }

    /** A steady color for each tag. */
    function hueOf(name: string): number {
        let hash = 0;
        for (const char of name) hash = ((hash << 5) - hash + char.charCodeAt(0)) | 0;
        return Math.abs(hash) % FULL_TURN;
    }
</script>

<div class="pw-list-head">
    <FindField wide bind:value={query} label={t('admin.logs.search')} />
    <span class="pw-list-tools">
        <button class="pw-btn" aria-pressed={feed.paused} onclick={() => (feed.paused = !feed.paused)}>
            <Icon name={feed.paused ? 'play' : 'pause'} class="w-[18px] h-[18px]" />
            {t(feed.paused ? 'admin.logs.resume' : 'admin.logs.pause')}
        </button>
        <button class="pw-btn" onclick={() => feed.clear()} disabled={feed.entries.length === 0}>
            <Icon name="trash" class="w-[18px] h-[18px]" />{t('admin.logs.clear')}
        </button>
    </span>
</div>

{#if tags.length > 1}
    <div class="tags">
        <ChipGroup
            bind:value={tag}
            label={t('admin.logs.source')}
            options={[
                { value: ALL, label: t('live.filter.all'), count: feed.entries.length },
                ...tags.map(([name, count]) => ({ value: name, label: name, count }))
            ]}
        />
    </div>
{/if}

<div class="frame">
    <div class="view" bind:this={view} {onscroll}>
        {#each shown as entry (entry.seq)}
            <p class:error={entry.level === 'error'}>
                <time>{entry.ts}</time>
                <b style:--hue={hueOf(entry.tag)}>{entry.tag}</b>
                <span>{entry.msg}</span>
            </p>
        {:else}
            <p class="none">
                {feed.entries.length > 0
                    ? t('common.none_match')
                    : t(feed.connected ? 'admin.logs.none' : 'admin.logs.connecting')}
            </p>
        {/each}
    </div>
    {#if !follow}
        <button
            class="pw-btn end"
            onclick={() => {
                follow = true;
                toEnd();
            }}
        >
            <Icon name="chevron-down" class="w-4 h-4" strokeWidth={2.2} />{t('admin.logs.newest')}
        </button>
    {/if}
</div>

<style>
    .tags {
        margin-bottom: 14px;
    }
    .frame {
        position: relative;
    }
    .view {
        height: max(320px, calc(100dvh - 270px));
        padding: 12px 16px;
        overflow: auto;
        border-radius: 10px;
        background: var(--pw-deep);
        font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
        font-size: 12.5px;
        line-height: 1.65;
    }
    p {
        display: flex;
        gap: 12px;
        margin: 0;
        color: var(--pw-fg-soft);
    }
    time {
        flex: none;
        color: var(--pw-fg-faint);
    }
    b {
        flex: none;
        min-width: 72px;
        color: oklch(0.8 0.11 var(--hue));
        font-weight: 500;
    }
    span {
        overflow-wrap: anywhere;
    }
    .error span {
        color: var(--pw-danger);
    }
    .none {
        color: var(--pw-fg-dim);
    }
    .end {
        position: absolute;
        right: 16px;
        bottom: 16px;
        box-shadow: 0 10px 26px -8px rgb(0 0 0 / 0.7);
    }
    @media (max-width: 640px) {
        p {
            flex-wrap: wrap;
            gap: 0 10px;
            padding: 5px 0;
        }
        b {
            min-width: 0;
        }
        .view span {
            flex-basis: 100%;
        }
    }
</style>

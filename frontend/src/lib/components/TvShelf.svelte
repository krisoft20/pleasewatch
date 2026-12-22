<script lang="ts">
    import { onMount } from 'svelte';
    import { api, type TvChannel } from '#lib/api.ts';
    import { locale } from '#lib/format.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { loadPlayer, preloadLive } from '#lib/lazyPlayer.ts';
    import { refresher } from '#lib/refresher.svelte.ts';
    import { StreamSession } from '#lib/streamSession.svelte.ts';
    import ChipGroup from './ChipGroup.svelte';
    import EmptyState from './EmptyState.svelte';
    import FindField from './FindField.svelte';
    import Icon from './Icon.svelte';

    /** Lists that are still being checked are asked for again after this time. */
    const POLL_MS = 10_000;
    const ALL = 'all';
    /** Country codes of the source that differ from the standard ones. */
    const REGION: Record<string, string> = { uk: 'GB' };
    /** List of public channels the addresses come from. */
    const SOURCE_NAME = 'iptv-org';

    let channels = $state<TvChannel[]>([]);
    let pending = $state<string[]>([]);
    let loading = $state(true);
    let failed = $state(false);
    let country = $state('pl');
    let group = $state(ALL);
    let q = $state('');

    const stream = new StreamSession<TvChannel>({
        open: async (channel) => ({ url: (await api.tvPlay(channel.id)).master_url }),
        explain: (channel) => t('tv.error', { name: channel.name }),
        retries: 3,
        gapMs: 4000
    });

    async function load() {
        try {
            ({ channels, pending } = await api.tvChannels());
            failed = false;
            const known = channels.some((channel) => channel.country === country) || pending.includes(country);
            if (!known && channels.length > 0) country = channels[0].country;
        } catch (e) {
            console.error('[tv] channels failed', e);
            failed = true;
        } finally {
            loading = false;
        }
    }

    onMount(() => {
        preloadLive();
        void load();
        const poll = setInterval(() => pending.length > 0 && !stream.current && load(), POLL_MS);
        return () => clearInterval(poll);
    });
    $effect(() => refresher.onRefresh(load));

    function countryName(code: string): string {
        const region = REGION[code] ?? code.toUpperCase();
        return new Intl.DisplayNames(locale(), { type: 'region', fallback: 'code' }).of(region) ?? region;
    }

    function groupsOf(channel: TvChannel): string[] {
        const names = (channel.group ?? '')
            .split(';')
            .map((name) => name.trim())
            .filter(Boolean);
        return names.length > 0 ? names : [t('tv.other')];
    }

    /** Translated name of a group. Names outside the usual list stay as they are. */
    function groupName(name: string): string {
        const key = `tv.group.${name.toLowerCase()}`;
        const text = t(key);
        return text === key ? name : text;
    }

    function countBy(values: string[]): [string, number][] {
        const counts = new Map<string, number>();
        for (const value of values) counts.set(value, (counts.get(value) ?? 0) + 1);
        return [...counts].sort((a, b) => b[1] - a[1]);
    }

    const countries = $derived([
        ...countBy(channels.map((channel) => channel.country)).map(([value, count]) => ({
            value,
            count,
            label: countryName(value)
        })),
        ...pending
            .filter((code) => !channels.some((channel) => channel.country === code))
            .map((value) => ({ value, count: null, label: `${countryName(value)}…` }))
    ]);
    const inCountry = $derived(channels.filter((channel) => channel.country === country));
    const groups = $derived(countBy(inCountry.flatMap(groupsOf)));
    const shown = $derived.by(() => {
        const needle = q.trim().toLowerCase();
        return inCountry.filter(
            (channel) =>
                (group === ALL || groupsOf(channel).includes(group)) && channel.name.toLowerCase().includes(needle)
        );
    });
    /** Every channel once, under its first group. Channels without a group are last. */
    const sections = $derived(
        (group === ALL ? groups.map(([name]) => name) : [group])
            .map((name) => ({
                name,
                channels: group === ALL ? shown.filter((channel) => groupsOf(channel)[0] === name) : shown
            }))
            .filter((section) => section.channels.length > 0)
            .sort((a, b) => Number(a.name === t('tv.other')) - Number(b.name === t('tv.other')))
    );
</script>

<div class="pw-section pw-section-tight">
    <div class="pw-list-head">
        <ChipGroup bind:value={country} label={t('tv.country')} options={countries} onChange={() => (group = ALL)} />
        <span class="pw-list-tools"><FindField bind:value={q} label={t('tv.search')} /></span>
    </div>
    {#if groups.length > 1}
        <div class="pw-list-head">
            <ChipGroup
                bind:value={group}
                label={t('tv.group')}
                options={[
                    { value: ALL, label: t('live.filter.all'), count: inCountry.length },
                    ...groups.map(([value, count]) => ({ value, count, label: groupName(value) }))
                ]}
            />
        </div>
    {/if}

    {#if stream.error}<p class="pw-error" role="status">{stream.error}</p>{/if}

    {#if loading}
        <EmptyState loading />
    {:else if failed && channels.length === 0}
        <EmptyState icon="tv" title={t('tv.failed')} body={t('common.try_again')} />
    {:else if inCountry.length === 0 && pending.length > 0}
        <EmptyState icon="tv" title={t('tv.pending')} body={t('tv.pending.body')} />
    {:else if shown.length === 0}
        <EmptyState icon="tv" title={t('tv.empty')} />
    {/if}

    {#each sections as section (section.name)}
        <section>
            <h2 class="pw-h2">{groupName(section.name)}<span class="pw-count">{section.channels.length}</span></h2>
            <div class="channels">
                {#each section.channels as channel (channel.id)}
                    <button
                        class:opening={stream.opening === channel.id}
                        disabled={stream.opening !== null}
                        onclick={() => stream.open(channel)}
                    >
                        <span class="logo">
                            {#if channel.logo}
                                <img
                                    src={channel.logo.replace(/^http:/, 'https:')}
                                    alt=""
                                    loading="lazy"
                                    referrerpolicy="no-referrer"
                                    onerror={(e) => ((e.currentTarget as HTMLElement).hidden = true)}
                                />
                            {/if}
                            <Icon name="tv" class="w-6 h-6" />
                        </span>
                        <b class="pw-cut">{channel.name}</b>
                        <span class="go"><Icon name="play" class="w-3.5 h-3.5" /></span>
                    </button>
                {/each}
            </div>
        </section>
    {/each}
</div>

{#if stream.current}
    {#await loadPlayer() then { default: Player }}
        <Player
            src={stream.current.url}
            title={stream.current.item.name}
            onBack={stream.close}
            onStreamError={stream.reopen}
            live
            sourceName={SOURCE_NAME}
        />
    {/await}
{/if}

<style>
    section {
        margin-bottom: 30px;
    }
    h2 {
        display: flex;
        align-items: baseline;
        gap: 10px;
        margin: 6px 0 12px;
    }
    .channels {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(min(100%, 220px), 1fr));
        gap: 8px;
    }
    .channels button {
        display: flex;
        align-items: center;
        gap: 12px;
        min-width: 0;
        padding: 8px 12px 8px 8px;
        border: 0;
        border-radius: 10px;
        background: var(--pw-up);
        color: inherit;
        font: inherit;
        font-size: 14.5px;
        text-align: left;
        cursor: pointer;
        transition:
            background var(--pw-fast),
            scale var(--pw-fast) var(--pw-ease);
    }
    .channels button:hover {
        background: var(--pw-up2);
    }
    .channels button:active {
        scale: 0.98;
    }
    .channels button:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: 2px;
    }
    .channels button:disabled:not(.opening) {
        opacity: 0.5;
    }
    b {
        flex: 1;
        min-width: 0;
        font-weight: 600;
    }
    .logo {
        position: relative;
        display: grid;
        flex: none;
        width: 60px;
        height: 42px;
        place-items: center;
        overflow: hidden;
        border-radius: 7px;
        background: var(--pw-up2);
        color: var(--pw-fg-faint);
    }
    .logo img {
        position: absolute;
        z-index: 1;
        width: 100%;
        height: 100%;
        padding: 6px;
        background: var(--pw-up2);
        inset: 0;
        object-fit: contain;
    }
    .go {
        color: var(--pw-accent);
        opacity: 0;
        transition: opacity var(--pw-fast);
    }
    button:hover .go,
    .opening .go {
        opacity: 1;
    }
    .opening .go {
        animation: beat 0.9s ease-in-out infinite;
    }
    @keyframes beat {
        50% {
            opacity: 0.25;
        }
    }
</style>

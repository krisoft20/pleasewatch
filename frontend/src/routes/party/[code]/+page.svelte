<script lang="ts">
    import { onMount } from 'svelte';
    import { goto } from '$app/navigation';
    import { page } from '$app/state';
    import { api, type MediaSubtitle, type PartyInfo } from '#lib/api.ts';
    import EntryPage from '#lib/components/EntryPage.svelte';
    import Player from '#lib/components/Player.svelte';
    import PlayerWait from '#lib/components/player/PlayerWait.svelte';
    import { episodeCode } from '#lib/episodeCode.ts';
    import { plural, t } from '#lib/i18n.svelte.ts';
    import { joinSession, leaveSession, setRemoteCallbacks, watchTogether } from '#lib/stores/watchTogether.ts';
    import { progressSaver } from '#lib/watchProgress.ts';

    const NAME_KEY = 'party-name';

    const code = $derived(page.params.code ?? '');

    let info = $state<PartyInfo | null>(null);
    let subs = $state<MediaSubtitle[]>([]);
    let name = $state('');
    let joined = $state(false);
    let loading = $state(true);
    let error = $state('');

    async function load() {
        info = await api.partyInfo(code);
        subs = await api.partySubs(code).catch(() => subs);
    }

    onMount(async () => {
        try {
            await load();
        } catch {
            error = t('party.error.gone');
            loading = false;
            return;
        }
        const me = await api.me().catch(() => null);
        name = me?.username ?? localStorage.getItem(NAME_KEY) ?? '';
        loading = false;
        if (me?.username) join();
    });

    function join(event?: SubmitEvent) {
        event?.preventDefault();
        const shown = name.trim() || t('party.guest');
        localStorage.setItem(NAME_KEY, shown);
        joinSession(code, shown, false);
        joined = true;
        setRemoteCallbacks({
            onEpisodeSwitch: () => load().catch((e) => console.error('[party] the new episode could not be loaded', e))
        });
    }

    const onProgress = progressSaver(() => info && { media_id: info.media_id, episode_id: info.episode_id });

    function back() {
        leaveSession();
        if (history.length > 1) history.back();
        else goto('/');
    }

    const episode = $derived(
        info?.episode_season != null && info.episode_number != null
            ? episodeCode(info.episode_season, info.episode_number)
            : null
    );
    const playerLabel = $derived(episode && [episode, info?.episode_title].filter(Boolean).join(' - '));
    const pageTitle = $derived([episode, info?.media_title ?? t('party.title')].filter(Boolean).join(' - '));
</script>

<svelte:head><title>{pageTitle} - pleasewatch</title></svelte:head>

{#if loading || error}
    <PlayerWait {error} onBack={back} />
{:else if info && !joined}
    <EntryPage title={info.media_title} lead={playerLabel ?? t('party.title')}>
        <form onsubmit={join}>
            <label class="pw-field">
                <span>{t('party.name')}</span>
                <!-- svelte-ignore a11y_autofocus -->
                <input bind:value={name} placeholder={t('party.guest')} autofocus spellcheck="false" />
            </label>
            <button class="pw-btn is-go">{t('party.join')}</button>
        </form>
        {#snippet foot()}{plural('player.watching', info?.participants ?? 0)}{/snippet}
    </EntryPage>
{:else if info && !$watchTogether.synced}
    <PlayerWait onBack={back} />
{:else if info}
    {#key info.stream_id}
        <Player
            src={`/api/party/${code}/stream?ep=${info.stream_id}`}
            title={info.media_title}
            episodeLabel={playerLabel}
            mediaId={info.stream_id}
            showMediaId={info.media_id}
            posterUrl={info.poster_url ?? null}
            subtitles={subs}
            resumePosition={$watchTogether.syncedTime}
            subUrlBuilder={(sub) => `/api/party/${code}/subs/${sub.id}`}
            partyMode={true}
            onBack={back}
            {onProgress}
        />
    {/key}
{/if}

<style>
    form {
        display: grid;
        justify-items: start;
        gap: 18px;
    }
    label {
        width: 100%;
    }
</style>

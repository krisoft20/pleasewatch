<script lang="ts">
    import { api, type AutoNext, type Episode } from '#lib/api.ts';
    import { clickOutside } from '#lib/dismiss.ts';
    import { episodeCode } from '#lib/episodeCode.ts';
    import { explain } from '#lib/errors.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { refresher } from '#lib/refresher.svelte.ts';
    import { spoilers } from '#lib/spoilers.svelte.ts';
    import Icon from './Icon.svelte';
    import ToggleRow from './player/ToggleRow.svelte';

    let {
        mediaId,
        episodes,
        airing
    }: {
        /** null for a title outside the library: nothing can be downloaded automatically yet. */
        mediaId: string | null;
        episodes: Episode[];
        /** Premiere date as text, null for a past one. */
        airing: (date: string | null | undefined) => string | null;
    } = $props();

    const POLL_MS = 2000;

    let open = $state(false);
    let saved = $state<AutoNext | null>(null);
    let error = $state('');
    let busy = $state(false);

    const on = $derived(saved?.on ?? false);
    const status = $derived.by(() => {
        const next = saved?.next;
        if (error) return error;
        if (saved?.checking) return t('auto_next.checking');
        if (!on || !next) return t('auto_next.about');
        const code = episodeCode(next.season, next.episode);
        const stored = episodes.some((e) => e.season === next.season && e.episode === next.episode && e.file_path);
        if (stored) return t('auto_next.ready', { code });
        if (next.outcome !== 'waiting') return t(`auto_next.${next.outcome}`, { code });
        const when = airing(next.air_date);
        return when ? t('auto_next.waiting', { code, when }) : t('auto_next.no_date', { code });
    });

    $effect(() => {
        const id = mediaId;
        saved = null;
        error = '';
        if (!id) return;
        void load(id);
        return refresher.onRefresh(() => load(id));
    });

    $effect(() => {
        const id = mediaId;
        if (!id || !saved?.checking) return;
        const timer = setInterval(() => load(id), POLL_MS);
        return () => clearInterval(timer);
    });

    async function load(id: string) {
        try {
            const found = await api.autoNext(id);
            if (id === mediaId && !busy) saved = found;
        } catch {}
    }

    async function toggle() {
        const [id, before] = [mediaId, saved];
        if (busy || !id || !before) return;
        busy = true;
        error = '';
        saved = { on: !before.on, checking: !before.on, next: null };
        try {
            const found = await api.setAutoNext(id, !before.on);
            if (id === mediaId) saved = found;
        } catch (e) {
            if (id !== mediaId) return;
            saved = before;
            error = explain(e, t('auto_next.error'));
        } finally {
            busy = false;
        }
    }
</script>

<div class="options" use:clickOutside={() => (open = false)}>
    <button
        class="pw-sq"
        class:lit={on || spoilers.hidden}
        aria-expanded={open}
        aria-label={t('media.episode_options')}
        title={t('media.episode_options')}
        onclick={() => (open = !open)}
    >
        <Icon name="sliders" class="w-[18px] h-[18px]" />
    </button>
    {#if open}
        <div class="pw-menu" role="group" aria-label={t('media.episode_options')}>
            {#if mediaId}
                <div aria-live="polite">
                    <ToggleRow
                        icon="download"
                        label={t('auto_next.label')}
                        desc={status}
                        value={on}
                        onChange={toggle}
                    />
                </div>
            {/if}
            <ToggleRow
                icon="eye-off"
                label={t('spoilers.hide')}
                desc={t('spoilers.about')}
                value={spoilers.hidden}
                onChange={() => spoilers.toggle()}
            />
        </div>
    {/if}
</div>

<style>
    .options {
        position: relative;
    }
    .lit {
        color: var(--pw-accent);
    }
    .pw-menu {
        width: 340px;
        padding: 5px;
    }
    .pw-menu :global(.pw-opt:is(:hover, :focus-visible)) {
        background: var(--pw-up2);
    }

    /* Phone layout, see viewport.svelte.ts: as wide as the row of season buttons */
    :global(.pw-app:not(.has-side)) {
        .options {
            position: static;
        }
        .pw-menu {
            left: 0;
            width: auto;
        }
    }
</style>

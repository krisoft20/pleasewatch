<script lang="ts">
    import { api, type AutoNext, type Episode } from '#lib/api.ts';
    import { episodeCode } from '#lib/episodeCode.ts';
    import { explain } from '#lib/errors.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { refresher } from '#lib/refresher.svelte.ts';
    import Switch from './Switch.svelte';

    let {
        mediaId,
        episodes,
        airing
    }: {
        mediaId: string;
        episodes: Episode[];
        /** Premiere date as text, null for a past one. */
        airing: (date: string | null | undefined) => string | null;
    } = $props();

    const POLL_MS = 2000;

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
        void load(id);
        return refresher.onRefresh(() => load(id));
    });

    $effect(() => {
        if (!saved?.checking) return;
        const id = mediaId;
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
        if (busy || !saved) return;
        const [id, before] = [mediaId, saved];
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

<div class="auto-next">
    <button type="button" role="switch" aria-checked={on} aria-describedby="auto-next-status" onclick={toggle}>
        <Switch {on} />
        {t('auto_next.label')}
    </button>
    <p id="auto-next-status" class:error aria-live="polite">{status}</p>
</div>

<style>
    .auto-next {
        display: flex;
        align-items: center;
        gap: 6px 14px;
        min-height: 36px;
        margin-bottom: 16px;
        font-size: 13px;
    }
    button {
        display: flex;
        flex: none;
        align-items: center;
        gap: 10px;
        min-height: 36px;
        font-weight: 600;
        color: var(--pw-fg);
        cursor: pointer;
    }
    p {
        min-width: 0;
        margin: 0;
        color: var(--pw-fg-dim);
    }
    .error {
        color: var(--pw-danger);
    }
    @media (max-width: 640px) {
        .auto-next {
            flex-wrap: wrap;
        }
        p {
            flex-basis: 100%;
            min-height: 2.8em;
            line-height: 1.4;
        }
    }
</style>

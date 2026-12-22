<script lang="ts">
    import { api, type CollectionItem, type CollectionKind, type CollectionStatus } from '#lib/api.ts';
    import { explain } from '#lib/errors.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import type { IconName } from './Icon.svelte';
    import StatusMenu from './StatusMenu.svelte';

    type Props = {
        tmdbId: number;
        kind: CollectionKind;
        title: string;
        year: string | null;
        posterUrl: string | null;
        backdropUrl: string | null;
    };

    const choices: { value: CollectionStatus; label: string; icon: IconName; done?: boolean }[] = [
        { value: 'planned', label: 'collection.planned', icon: 'bookmark' },
        { value: 'in_progress', label: 'collection.in_progress', icon: 'clock' },
        { value: 'completed', label: 'collection.completed', icon: 'check-alt', done: true }
    ];

    let { tmdbId, kind, title, year, posterUrl, backdropUrl }: Props = $props();
    let item = $state<CollectionItem | null>(null);
    let loaded = $state(false);
    let busy = $state(false);
    let open = $state(false);
    let error = $state('');
    let loadToken = 0;

    $effect(() => {
        void load(tmdbId, kind);
    });

    async function load(id: number, mediaKind: CollectionKind) {
        const token = ++loadToken;
        loaded = false;
        item = null;
        open = false;
        error = '';

        try {
            const collection = await api.collectionList();
            if (token !== loadToken) return;
            item =
                collection.find((entry) => entry.tmdb_id === id && entry.kind === mediaKind) ??
                collection.find((entry) => entry.tmdb_id === id && entry.kind !== 'movie' && mediaKind !== 'movie') ??
                null;
        } catch (e) {
            if (token !== loadToken) return;
            error = explain(e, t('collection.error.load'));
        } finally {
            if (token === loadToken) loaded = true;
        }
    }

    async function choose(status: CollectionStatus) {
        if (busy) return;
        if (item?.status === status) {
            open = false;
            return;
        }

        const id = tmdbId;
        const routeKind = kind;
        const mediaKind = item?.kind ?? routeKind;
        busy = true;
        error = '';

        try {
            const saved = item
                ? await api.collectionUpdate(mediaKind, id, { status })
                : await api.collectionSave({
                      tmdb_id: id,
                      kind: mediaKind,
                      title,
                      year,
                      poster_url: posterUrl,
                      backdrop_url: backdropUrl,
                      status
                  });

            if (id !== tmdbId || routeKind !== kind) return;
            item = saved;
            open = false;
        } catch (e) {
            error = explain(e, t('collection.error.update'));
        } finally {
            if (id === tmdbId && routeKind === kind) busy = false;
        }
    }

    async function remove() {
        if (!item || busy) return;
        const id = tmdbId;
        const routeKind = kind;
        busy = true;
        error = '';

        try {
            await api.collectionRemove(item.kind, id);
            if (id !== tmdbId || routeKind !== kind) return;
            item = null;
            open = false;
        } catch (e) {
            error = explain(e, t('collection.control.remove_error'));
        } finally {
            if (id === tmdbId && routeKind === kind) busy = false;
        }
    }
</script>

<StatusMenu
    bind:open
    value={item?.status ?? null}
    options={choices.map((choice) => ({ ...choice, label: t(choice.label) }))}
    placeholder={loaded ? t('collection.control.add') : t('collection.control.loading')}
    label={t('collection.control.status')}
    removeLabel={t('collection.control.remove')}
    busy={!loaded || busy}
    busyLabel={busy ? t('collection.control.saving') : ''}
    {error}
    onChoose={choose}
    onRemove={remove}
/>

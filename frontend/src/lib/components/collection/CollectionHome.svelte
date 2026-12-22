<script lang="ts">
    import { onMount } from 'svelte';
    import { page } from '$app/state';
    import { api, type CollectionItem, type CollectionStatus, type ContinueItem } from '#lib/api.ts';
    import CoverShelf from '#lib/components/CoverShelf.svelte';
    import EmptyState from '#lib/components/EmptyState.svelte';
    import KindChips from '#lib/components/KindChips.svelte';
    import { byRecent, collectionKey, SHOWCASE_MAX } from '#lib/collection.ts';
    import { explain } from '#lib/errors.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { countKinds, titleHref } from '#lib/mediaKind.ts';
    import { currentKind } from '#lib/nav.ts';
    import { desk } from '#lib/viewport.svelte.ts';
    import DisplayCase from './DisplayCase.svelte';
    import FinishedWall from './FinishedWall.svelte';
    import WatchingStage from './WatchingStage.svelte';

    let { positions }: { positions: ContinueItem[] } = $props();

    let items = $state.raw<CollectionItem[]>([]);
    let loaded = $state(false);
    let failed = $state(false);
    let busyKey = $state<string | null>(null);
    let error = $state('');

    onMount(async () => {
        try {
            items = await api.collectionList();
        } catch (e) {
            console.error('[collection] load failed', e);
            failed = true;
        } finally {
            loaded = true;
        }
    });

    const kind = $derived(currentKind(page.url));
    const visible = $derived((kind ? items.filter((item) => item.kind === kind) : [...items]).sort(byRecent));
    const withStatus = (status: CollectionStatus) => visible.filter((item) => item.status === status);
    const watching = $derived(withStatus('in_progress'));
    const planned = $derived(withStatus('planned'));
    const finished = $derived(withStatus('completed'));

    async function pin(item: CollectionItem) {
        if (busyKey) return;
        busyKey = collectionKey(item);
        error = '';
        try {
            const saved = await api.collectionUpdate(item.kind, item.tmdb_id, { showcased: !item.showcased });
            items = items.map((one) => (collectionKey(one) === collectionKey(saved) ? saved : one));
        } catch (e) {
            error = explain(e, t('collection.error.update'));
        } finally {
            busyKey = null;
        }
    }
</script>

{#if !loaded}
    <EmptyState loading />
{:else if failed}
    <EmptyState icon="bookmark" title={t('collection.error.load')} body={t('common.try_again')} />
{:else if items.length === 0}
    <EmptyState icon="trophy" title={t('collection.empty.title')} body={t('collection.empty.body')} />
{:else}
    <div class="pw-section page">
        {#if !desk.current}<KindChips counts={countKinds(items.map((item) => item.kind))} />{/if}
        {#if error}<p class="pw-error" role="alert">{error}</p>{/if}

        {#if visible.length === 0}
            <EmptyState
                icon="trophy"
                title={t('collection.filter.empty_title')}
                body={t('collection.filter.empty_body')}
            />
        {/if}
        {#if watching.length > 0}<WatchingStage items={watching} {positions} />{/if}
        {#if finished.length > 0}<DisplayCase items={finished} {busyKey} onPin={pin} />{/if}
        <CoverShelf
            title={t('collection.planned')}
            layout="row"
            count
            items={planned.map((item) => ({
                key: collectionKey(item),
                href: titleHref(item.kind, item.tmdb_id),
                title: item.title,
                sub: item.year,
                cover: item.poster_url
            }))}
        />
        <!-- A few finished titles all fit in the display case -->
        {#if finished.length > SHOWCASE_MAX}<FinishedWall items={finished} {busyKey} onPin={pin} />{/if}
    </div>
{/if}

<style>
    .page {
        display: grid;
        grid-template-columns: minmax(0, 1fr);
        gap: 34px;
        padding-top: 4px;
        padding-bottom: 72px;
    }
    .page > :global(:is(.pw-kinds, .pw-shelf)) {
        margin-bottom: 0;
    }
</style>

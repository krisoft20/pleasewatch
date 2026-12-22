<script lang="ts">
    import { onMount } from 'svelte';
    import { page } from '$app/state';
    import { api, type CollectionItem, type CollectionStatus } from '#lib/api.ts';
    import { explain } from '#lib/errors.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { countKinds } from '#lib/mediaKind.ts';
    import { currentKind } from '#lib/nav.ts';
    import { desk } from '#lib/viewport.svelte.ts';
    import CollectionCard, { type CollectionCardItem } from './CollectionCard.svelte';
    import EmptyState from './EmptyState.svelte';
    import KindChips from './KindChips.svelte';

    const shelves: { status: CollectionStatus; label: string }[] = [
        { status: 'in_progress', label: 'collection.in_progress' },
        { status: 'planned', label: 'collection.planned' },
        { status: 'completed', label: 'collection.completed' }
    ];

    let items = $state<CollectionCardItem[]>([]);
    let loaded = $state(false);
    let busyKey = $state<string | null>(null);
    let notice = $state('');

    onMount(() => {
        api.collectionList()
            .then((media) => {
                items = media.map(normalizeMedia);
            })
            .catch((e) => {
                console.error('[collection] load failed', e);
                notice = t('collection.error.load');
            })
            .finally(() => (loaded = true));
    });

    const kind = $derived(currentKind(page.url));
    const visible = $derived(kind ? items.filter((item) => item.kind === kind) : items);
    const showcase = $derived(
        [...visible.filter((item) => item.showcased && item.status === 'completed')].sort(byRecent)
    );

    function normalizeMedia(item: CollectionItem): CollectionCardItem {
        return {
            key: `${item.kind}:${item.tmdb_id}`,
            kind: item.kind,
            tmdb_id: item.tmdb_id,
            title: item.title,
            meta: item.year,
            poster_url: item.poster_url,
            status: item.status,
            showcased: item.showcased,
            updated_at: item.updated_at,
            completed_at: item.completed_at
        };
    }

    function byRecent(a: CollectionCardItem, b: CollectionCardItem): number {
        const left = a.completed_at ?? a.updated_at;
        const right = b.completed_at ?? b.updated_at;
        return right.localeCompare(left);
    }

    function rows(status: CollectionStatus): CollectionCardItem[] {
        return visible.filter((item) => item.status === status).sort(byRecent);
    }

    async function toggleShowcase(item: CollectionCardItem) {
        if (busyKey) return;
        busyKey = item.key;
        notice = '';

        try {
            const saved = await api.collectionUpdate(item.kind, item.tmdb_id, {
                showcased: !item.showcased
            });
            items = items.map((row) => (row.key === item.key ? normalizeMedia(saved) : row));
        } catch (e) {
            notice = explain(e, t('collection.error.update'));
        } finally {
            busyKey = null;
        }
    }
</script>

{#snippet grid(rows: CollectionCardItem[])}
    <div class="collection-grid">
        {#each rows as item (item.key)}
            <CollectionCard {item} busy={busyKey === item.key} onShowcase={toggleShowcase} />
        {/each}
    </div>
{/snippet}

{#if !loaded}
    <EmptyState loading />
{:else}
    <main class="pw-section collection">
        <div class="collection-head">
            <h1>{t('collection.title')}<span>{items.length}</span></h1>
        </div>

        {#if !desk.current}<KindChips counts={countKinds(items.map((item) => item.kind))} />{/if}

        {#if notice}
            <div class="collection-notice" role="status">{notice}</div>
        {/if}

        {#if items.length === 0}
            <div class="collection-empty">
                <h2>{t('collection.empty.title')}</h2>
                <p>{t('collection.empty.body')}</p>
            </div>
        {:else if visible.length === 0}
            <div class="collection-empty">
                <h2>{t('collection.filter.empty_title')}</h2>
                <p>{t('collection.filter.empty_body')}</p>
            </div>
        {:else}
            {#if showcase.length > 0}
                <section class="collection-shelf">
                    <div class="pw-row-head">
                        <h2 class="pw-h2">
                            {t('collection.showcase.title')}
                            <span class="pw-count">{showcase.length}/5</span>
                        </h2>
                    </div>
                    {@render grid(showcase)}
                </section>
            {/if}

            {#each shelves as shelf (shelf.status)}
                {@const shelfRows = rows(shelf.status)}
                {#if shelfRows.length > 0}
                    <section class="collection-shelf">
                        <div class="pw-row-head">
                            <h2 class="pw-h2">
                                {t(shelf.label)}
                                <span class="pw-count">{shelfRows.length}</span>
                            </h2>
                        </div>
                        {@render grid(shelfRows)}
                    </section>
                {/if}
            {/each}
        {/if}
    </main>
{/if}

<style>
    .collection {
        padding-top: 10px;
        padding-bottom: 72px;
    }

    .collection-head {
        display: flex;
        align-items: center;
        min-height: 42px;
    }

    .collection-head h1 {
        display: inline-flex;
        align-items: baseline;
        gap: 10px;
        margin: 0;
        color: #f4f4f6;
        font-size: 24px;
        font-weight: 600;
        letter-spacing: -0.025em;
    }

    .collection-head h1 span {
        color: rgba(220, 220, 225, 0.42);
        font-size: 13px;
        font-weight: 500;
        letter-spacing: 0;
    }

    .collection-shelf {
        margin-top: 30px;
    }

    .collection-grid {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(136px, 1fr));
        gap: 20px 12px;
    }

    .collection-notice {
        margin-top: 14px;
        color: #e8cf91;
        font-size: 12px;
    }

    .collection-empty {
        max-width: 460px;
        padding: 52px 0;
    }

    .collection-empty h2 {
        margin: 0;
        color: #e8e8eb;
        font-size: 17px;
        font-weight: 600;
    }

    .collection-empty p {
        margin: 6px 0 0;
        color: rgba(220, 220, 225, 0.46);
        font-size: 13px;
        line-height: 1.5;
    }

    @media (max-width: 640px) {
        .collection {
            padding-top: 4px;
        }

        .collection-head h1 {
            font-size: 23px;
        }

        .collection-grid {
            grid-template-columns: repeat(auto-fill, minmax(min(104px, 30%), 1fr));
            gap: 16px 10px;
        }
    }
</style>

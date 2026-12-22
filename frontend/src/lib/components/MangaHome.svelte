<script lang="ts">
    import { onMount } from 'svelte';
    import { api, type Manga, type MangaContinueItem, type MangaHit, type User } from '#lib/api.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { mangaCover, mangaReading } from '#lib/manga.ts';
    import { askRemoveTitle } from '#lib/questions.ts';
    import { refresher } from '#lib/refresher.svelte.ts';
    import CoverShelf, { type ShelfItem } from './CoverShelf.svelte';
    import EmptyState from './EmptyState.svelte';
    import ReadingShelf from './ReadingShelf.svelte';

    let { user, tab }: { user: User; tab: string } = $props();

    let items = $state<(Manga | MangaHit)[]>([]);
    let started = $state<MangaContinueItem[]>([]);
    let loading = $state(true);

    /** Heading and list of every tab. */
    const LISTS: Record<string, { title: string; load: () => Promise<(Manga | MangaHit)[]> }> = {
        library: { title: 'cat.manga', load: () => api.mangaList() },
        personal: { title: 'tab.personal', load: () => api.mangaList({ mine: true }) },
        discover: { title: 'manga.popular', load: () => api.mangaPopular() }
    };

    async function load() {
        const reading = tab === 'library' ? api.mangaContinue().catch(() => started) : [];
        try {
            [items, started] = await Promise.all([LISTS[tab].load(), reading]);
        } catch (e) {
            console.error('[manga] list failed', e);
        } finally {
            loading = false;
        }
    }

    onMount(load);
    $effect(() => refresher.onRefresh(load));

    async function remove({ key, title }: ShelfItem) {
        if (!(await askRemoveTitle(title))) return;
        try {
            await api.mangaDelete(key);
            items = items.filter((item) => item.md_id !== key);
        } catch (e) {
            console.error('[manga] delete failed', e);
        }
    }

    const canRemove = $derived(tab === 'personal' || (tab === 'library' && user.role === 'admin'));
</script>

{#if loading}
    <EmptyState loading />
{:else if items.length === 0}
    <EmptyState icon="manga" title={t('manga.empty.title')} body={t('manga.empty.body')} />
{:else}
    <div class="pw-section pw-section-tight">
        <ReadingShelf title={t('manga.continue_shelf')} items={started.map(mangaReading)} />
        <CoverShelf
            title={t(LISTS[tab].title)}
            icon="manga"
            count={tab !== 'discover'}
            items={items.map(mangaCover)}
            onRemove={canRemove ? remove : undefined}
        />
    </div>
{/if}

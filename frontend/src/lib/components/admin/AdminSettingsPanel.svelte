<script lang="ts">
    import { onMount } from 'svelte';
    import { api, type AdminSettings } from '#lib/api.ts';
    import EmptyState from '#lib/components/EmptyState.svelte';
    import ServiceList from '#lib/components/services/ServiceList.svelte';
    import VpnCard from '#lib/components/services/VpnCard.svelte';
    import { t } from '#lib/i18n.svelte.ts';
    import { tell, tellError } from '#lib/notices.svelte.ts';
    import { refresher } from '#lib/refresher.svelte.ts';
    import { DOWNLOAD_SERVICES, METADATA_SERVICES } from '#lib/services.ts';

    const GROUPS = [
        { title: 'services.group.metadata', ids: METADATA_SERVICES },
        { title: 'services.group.downloads', ids: DOWNLOAD_SERVICES }
    ];

    let settings = $state<AdminSettings | null>(null);
    let loading = $state(true);

    async function load() {
        try {
            settings = await api.getSettings();
        } catch (e) {
            tellError(e, t('common.load_failed'));
        } finally {
            loading = false;
        }
    }

    onMount(load);
    $effect(() => refresher.onRefresh(load));

    function onSaved(next: AdminSettings) {
        settings = next;
        tell(t('common.saved'));
    }
</script>

{#if loading}
    <EmptyState loading />
{:else if settings}
    {#each GROUPS as group (group.title)}
        <section>
            <h2 class="pw-h2">{t(group.title)}</h2>
            <ServiceList ids={group.ids} {settings} {onSaved} />
        </section>
    {/each}
    <section>
        <h2 class="pw-h2">{t('services.group.network')}</h2>
        <VpnCard />
    </section>
{:else}
    <EmptyState icon="plug" title={t('common.load_failed')} body={t('common.try_again')} />
{/if}

<style>
    section {
        max-width: 820px;
        margin-bottom: 34px;
    }
    h2 {
        margin-bottom: 12px;
    }
</style>

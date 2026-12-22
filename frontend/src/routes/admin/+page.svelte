<script lang="ts">
    import { onMount } from 'svelte';
    import type { Component } from 'svelte';
    import { goto } from '$app/navigation';
    import { page } from '$app/state';
    import { adminCounts } from '#lib/admin.svelte.ts';
    import { api, type User } from '#lib/api.ts';
    import AdminClipsPanel from '#lib/components/admin/AdminClipsPanel.svelte';
    import AdminDashboardPanel from '#lib/components/admin/AdminDashboardPanel.svelte';
    import AdminDownloadsPanel from '#lib/components/admin/AdminDownloadsPanel.svelte';
    import AdminLeaderboardPanel from '#lib/components/admin/AdminLeaderboardPanel.svelte';
    import AdminLogsPanel from '#lib/components/admin/AdminLogsPanel.svelte';
    import AdminSettingsPanel from '#lib/components/admin/AdminSettingsPanel.svelte';
    import AdminStoragePanel from '#lib/components/admin/AdminStoragePanel.svelte';
    import AdminUsersPanel from '#lib/components/admin/AdminUsersPanel.svelte';
    import Icon from '#lib/components/Icon.svelte';
    import TopBar from '#lib/components/TopBar.svelte';
    import { t } from '#lib/i18n.svelte.ts';
    import { ADMIN_TABS, adminHref, currentAdminTab, type AdminTab } from '#lib/nav.ts';
    import { desk } from '#lib/viewport.svelte.ts';

    const PANELS: Record<Exclude<AdminTab, 'users'>, Component> = {
        dashboard: AdminDashboardPanel,
        downloads: AdminDownloadsPanel,
        storage: AdminStoragePanel,
        leaderboard: AdminLeaderboardPanel,
        clips: AdminClipsPanel,
        logs: AdminLogsPanel,
        settings: AdminSettingsPanel
    };

    let me = $state<User | null>(null);
    let sections = $state<HTMLElement>();

    const tab = $derived(currentAdminTab(page.url));
    const Panel = $derived(tab === 'users' ? null : PANELS[tab]);
    const title = $derived(t(`admin.tab.${tab}`));

    onMount(async () => {
        try {
            const user = await api.me();
            if (user.role !== 'admin') return goto('/', { replace: true });
            me = user;
            void adminCounts.refresh();
        } catch {
            void goto('/login', { replace: true });
        }
    });

    /** On phones the open section is scrolled into the row. */
    $effect(() => {
        void tab;
        sections?.querySelector('[aria-current]')?.scrollIntoView({ block: 'nearest', inline: 'center' });
    });
</script>

<svelte:head><title>{title} - pleasewatch</title></svelte:head>

{#if me}
    <TopBar back />
    <main class="pw-page">
        {#if !desk.current}
            <nav bind:this={sections} aria-label={t('admin.title')}>
                {#each ADMIN_TABS as item (item.key)}
                    {@const count = adminCounts.byTab[item.key]}
                    <a
                        class="pw-chip"
                        class:is-active={tab === item.key}
                        href={adminHref(item.key)}
                        aria-current={tab === item.key ? 'page' : undefined}
                    >
                        <Icon name={item.icon} class="w-[18px] h-[18px]" />{t(item.label)}
                        {#if count}<span class="pw-chip-n">{count}</span>{/if}
                    </a>
                {/each}
            </nav>
        {/if}
        <div class="pw-section pw-section-tight">
            <h1>{title}</h1>
            {#key tab}<div class="panel">
                    {#if Panel}<Panel />{:else}<AdminUsersPanel {me} />{/if}
                </div>{/key}
        </div>
    </main>
{/if}

<style>
    nav {
        display: flex;
        gap: 4px;
        padding: 0 var(--pw-gutter) 12px;
        overflow-x: auto;
        scrollbar-width: none;
    }
    nav a {
        text-decoration: none;
    }
    h1 {
        margin: 6px 0 18px;
        font-size: 28px;
        font-weight: 600;
        letter-spacing: -0.035em;
    }
    .panel {
        animation: pw-fade-up var(--pw-medium) var(--pw-ease);
    }
</style>

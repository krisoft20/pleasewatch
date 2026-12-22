<script lang="ts">
    import { api, type User } from '#lib/api.ts';
    import { i18n, t, LANGS } from '#lib/i18n.svelte.ts';
    import Flag from '#lib/components/Flag.svelte';
    import Icon from '#lib/components/Icon.svelte';

    let { user, onclose }: { user: User; onclose: () => void } = $props();

    const isAdmin = $derived(user.role === 'admin');

    async function logout() {
        try {
            await api.logout();
        } catch {}
        // A full load, so nothing from this account stays in memory for the next one
        location.replace('/login');
    }

    function setLanguage(code: (typeof LANGS)[number]['code']) {
        i18n.set(code);
        location.reload();
    }
</script>

<div class="who">
    <b class="pw-cut">{user.username}</b>
    <small class="pw-cut">{user.email}</small>
</div>

<div class="rows">
    <a class="row" href="/learn" onclick={onclose}><Icon name="cards" class="ico" />{t('learn.page_title')}</a>
    {#if isAdmin}
        <a class="row" href="/admin" onclick={onclose}><Icon name="gear" class="ico" />{t('menu.admin')}</a>
    {/if}
    <a class="row" href="/about" onclick={onclose}><Icon name="info" class="ico" />{t('menu.about')}</a>
</div>

<div class="rows" role="group" aria-label={t('menu.language')}>
    {#each LANGS as lang (lang.code)}
        <button class="row" aria-pressed={i18n.lang === lang.code} onclick={() => setLanguage(lang.code)}>
            <span class="flag"><Flag code={lang.country} /></span>
            {lang.name}
            {#if i18n.lang === lang.code}<Icon name="check-alt" class="on" strokeWidth={2.4} />{/if}
        </button>
    {/each}
</div>

<div class="rows">
    <button class="row out" onclick={logout}><Icon name="logout-right" class="ico" />{t('menu.logout')}</button>
</div>

<style>
    /* Icons and flags share one column, names the next one */
    .who,
    .rows {
        padding: 6px;
    }
    .who {
        padding: 14px 16px 10px;
        line-height: 1.4;
    }
    .who b {
        font-size: 15px;
        font-weight: 600;
    }
    .who small {
        color: var(--pw-fg-dim);
        font-size: 13px;
    }
    .rows {
        border-top: 1px solid var(--pw-line);
    }
    .row {
        display: grid;
        grid-template-columns: 20px minmax(0, 1fr) 16px;
        align-items: center;
        gap: 12px;
        width: 100%;
        height: 38px;
        padding: 0 10px;
        border: 0;
        border-radius: 7px;
        background: none;
        color: inherit;
        font: inherit;
        font-size: 14px;
        font-weight: 500;
        line-height: 1;
        text-align: left;
        text-decoration: none;
        cursor: pointer;
        transition: background var(--pw-fast);
    }
    .row:hover {
        background: var(--pw-up2);
    }
    .row:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: -2px;
    }
    .row :global(.ico) {
        width: 20px;
        height: 20px;
        color: var(--pw-fg-dim);
    }
    .row:hover :global(.ico) {
        color: inherit;
    }
    .flag {
        display: grid;
        place-items: center;
    }
    .flag :global(svg) {
        width: 20px;
        height: 14px;
        border-radius: 3px;
    }
    .row :global(.on) {
        width: 16px;
        height: 16px;
        color: var(--pw-accent);
    }
    .out,
    .out :global(.ico) {
        color: var(--pw-danger);
    }
    @media (max-width: 860px) {
        .row {
            height: 46px;
        }
    }
</style>

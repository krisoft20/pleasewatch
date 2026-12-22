<script lang="ts">
    import TopBar from '#lib/components/TopBar.svelte';
    import { t } from '#lib/i18n.svelte.ts';
    import { LICENCE, SOURCE_URL, TMDB_URL } from '#lib/project.ts';
</script>

<svelte:head><title>{t('menu.about')} - pleasewatch</title></svelte:head>

<TopBar back />
<main class="pw-page">
    <div class="pw-section pw-section-tight">
        <h1>pleasewatch</h1>
        <p class="lead">{t('about.lead')}</p>
        <dl>
            <dt>{t('about.source')}</dt>
            <dd><a href={SOURCE_URL} target="_blank" rel="noreferrer">{SOURCE_URL.replace('https://', '')}</a></dd>
            <dt>{t('about.licence')}</dt>
            <dd>{LICENCE}</dd>
        </dl>
        <a class="tmdb" href={TMDB_URL} target="_blank" rel="noreferrer">
            <img src="/tmdb-logo.svg" alt="The Movie Database" />
        </a>
        <!-- Wording required by the TMDB terms of use -->
        <p class="note" lang="en">This product uses the TMDB API but is not endorsed or certified by TMDB.</p>
    </div>
</main>

<style>
    h1 {
        margin: 6px 0 0;
        font-size: 28px;
        font-weight: 600;
        letter-spacing: -0.035em;
    }
    .lead {
        margin: 8px 0 26px;
        color: var(--pw-fg-soft);
        font-size: 15px;
    }
    dl {
        display: grid;
        grid-template-columns: max-content minmax(0, 1fr);
        gap: 10px 28px;
        margin: 0 0 36px;
        font-size: 14.5px;
    }
    dt {
        color: var(--pw-fg-dim);
    }
    dd {
        margin: 0;
        overflow-wrap: anywhere;
    }
    dd a {
        color: var(--pw-accent);
    }
    .tmdb {
        display: inline-block;
    }
    img {
        width: 170px;
        height: auto;
    }
    .note {
        max-width: 46ch;
        margin: 12px 0 0;
        color: var(--pw-fg-dim);
        font-size: 13px;
        line-height: 1.5;
    }
</style>

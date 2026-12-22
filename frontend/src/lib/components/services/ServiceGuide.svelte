<script lang="ts">
    import ChipGroup from '#lib/components/ChipGroup.svelte';
    import CopyCode from '#lib/components/CopyCode.svelte';
    import { t } from '#lib/i18n.svelte.ts';
    import {
        currentShell,
        dockerCommand,
        localUrl,
        passwordCommand,
        PORTS,
        SHELLS,
        type HostedId
    } from '#lib/services.ts';

    let { id }: { id: HostedId } = $props();

    const WINDOWS_SITE: Partial<Record<HostedId, string>> = {
        jackett: 'https://github.com/Jackett/Jackett/releases',
        qbit: 'https://www.qbittorrent.org/download'
    };

    let shell = $state(currentShell());
</script>

<div class="guide">
    {#if id === 'prowlarr'}
        <ol>
            <li>{t('services.guide.prowlarr.login')}</li>
            <li>{t('services.guide.prowlarr.indexers')}</li>
            <li>{t('services.guide.prowlarr.key')}</li>
        </ol>
        <p>{t('services.guide.prowlarr.vpn')} <code>gluetun:8888</code></p>
    {:else}
        <p>{t('services.guide.compose')}</p>
        <ChipGroup bind:value={shell} label={t('services.guide.system')} options={SHELLS} />
        {#if shell !== 'unix'}
            <p>
                {t(`services.guide.${id}.windows`)}
                <a href={WINDOWS_SITE[id]} target="_blank" rel="noreferrer">{t('services.guide.download')}</a>
            </p>
        {/if}
        <ol>
            <li>{t('services.guide.docker')}<CopyCode code={dockerCommand(id, shell)} /></li>
            {#if id === 'qbit'}
                <li>{t('services.guide.qbit.password')}<CopyCode code={passwordCommand(shell)} /></li>
            {/if}
            <li>
                {t(`services.guide.${id}.open`)}
                <a href={localUrl(id)} target="_blank" rel="noreferrer">{localUrl(id)}</a>
            </li>
            <li>{t(`services.guide.${id}.paste`)}</li>
        </ol>
        {#if id === 'jackett'}<p>{t('services.guide.jackett.port', { port: PORTS.jackett })}</p>{/if}
    {/if}
</div>

<style>
    .guide {
        display: grid;
        gap: 12px;
        color: var(--pw-fg-soft);
        font-size: 14px;
        line-height: 1.55;
    }
    p {
        margin: 0;
    }
    ol {
        display: grid;
        gap: 12px;
        margin: 0;
        padding-left: 20px;
        list-style: decimal;
    }
    li::marker {
        color: var(--pw-fg-dim);
    }
    a {
        color: var(--pw-accent);
    }
    code {
        color: var(--pw-fg);
        font-size: 13px;
    }
</style>

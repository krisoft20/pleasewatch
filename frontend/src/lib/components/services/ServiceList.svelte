<script lang="ts">
    import type { AdminSettings } from '#lib/api.ts';
    import Icon from '#lib/components/Icon.svelte';
    import { t } from '#lib/i18n.svelte.ts';
    import { SERVICES, type HostedId, type ServiceId } from '#lib/services.ts';
    import ServiceCard from './ServiceCard.svelte';
    import ServiceForm from './ServiceForm.svelte';
    import ServiceGuide from './ServiceGuide.svelte';

    let {
        ids,
        settings,
        onSaved
    }: { ids: ServiceId[]; settings: AdminSettings; onSaved: (settings: AdminSettings) => void } = $props();
</script>

<ul class="pw-stack">
    {#each ids as id (id)}
        {@const service = SERVICES[id]}
        {@const ready = settings[service.ready]}
        <ServiceCard name={service.name} icon={service.icon} about={t(`services.${id}.about`)} {ready}>
            {#if service.site || (service.panel && ready)}
                <p>
                    {#if service.site}
                        <a href={service.site} target="_blank" rel="noreferrer">
                            <Icon name="key" class="w-4 h-4" />{t('services.get_key')}
                        </a>
                    {/if}
                    {#if service.panel && ready}
                        <a href={service.panel} target="_blank" rel="noreferrer">
                            <Icon name="external-link" class="w-4 h-4" />
                            {t('services.panel', { name: service.name })}
                        </a>
                    {/if}
                </p>
            {/if}
            <ServiceForm {service} {settings} {onSaved} />
            {#if service.guide}
                <details class="pw-fold" open={!ready}>
                    <summary>{t('services.guide')}</summary>
                    <ServiceGuide id={id as HostedId} />
                </details>
            {/if}
        </ServiceCard>
    {/each}
</ul>

<style>
    p {
        display: flex;
        flex-wrap: wrap;
        gap: 8px 20px;
        margin: 0;
    }
    a {
        display: inline-flex;
        align-items: center;
        gap: 7px;
        color: var(--pw-accent);
        font-size: 14px;
        font-weight: 500;
    }
</style>

<script lang="ts">
    import { onMount } from 'svelte';
    import { api, type VpnStatus } from '#lib/api.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { ask, tell, tellError } from '#lib/notices.svelte.ts';
    import ServiceCard from './ServiceCard.svelte';
    import VpnForm from './VpnForm.svelte';

    /** Time the VPN container needs before its state is worth asking for. */
    const START_MS = 4000;

    let status = $state<VpnStatus | null>(null);

    async function load() {
        try {
            status = await api.vpnStatus();
        } catch (e) {
            console.error('[vpn] status failed', e);
        }
    }

    onMount(load);

    function changed(text: string) {
        tell(text);
        setTimeout(load, START_MS);
    }

    async function disable() {
        const agreed = await ask({
            title: t('services.vpn.disable_confirm'),
            body: t('services.vpn.disable_confirm.body'),
            action: t('services.vpn.disable'),
            danger: true
        });
        if (!agreed) return;
        try {
            await api.vpnDisable();
            changed(t('services.vpn.disabled'));
        } catch (e) {
            tellError(e, t('common.save_failed'));
        }
    }
</script>

<ul class="pw-stack">
    <ServiceCard
        name="VPN"
        icon="lock"
        about={t('services.vpn.about')}
        ready={status?.enabled ?? false}
        state={t(status?.enabled ? 'services.vpn.on' : 'services.vpn.off')}
    >
        {#if status?.enabled}
            <dl>
                <dt>{t('services.vpn.provider')}</dt>
                <dd>{status.provider}</dd>
                <dt>{t('services.vpn.country')}</dt>
                <dd>{status.countries || t('services.vpn.any')}</dd>
                <dt>{t('services.vpn.state')}</dt>
                <dd>{status.container_state ?? '?'}</dd>
                <dt>{t('services.vpn.ip')}</dt>
                <dd>{status.public_ip ?? t('services.vpn.checking')}</dd>
            </dl>
            <div><button class="pw-btn is-danger" onclick={disable}>{t('services.vpn.disable')}</button></div>
        {:else}
            <VpnForm onSaved={() => changed(t('services.vpn.enabled'))} />
        {/if}
    </ServiceCard>
</ul>

<style>
    dl {
        display: grid;
        grid-template-columns: max-content minmax(0, 1fr);
        gap: 7px 20px;
        margin: 0;
        font-size: 14px;
    }
    dt {
        color: var(--pw-fg-dim);
    }
    dd {
        margin: 0;
        font-weight: 550;
    }
</style>

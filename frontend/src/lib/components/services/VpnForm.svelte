<script lang="ts">
    import { api } from '#lib/api.ts';
    import SelectMenu from '#lib/components/SelectMenu.svelte';
    import { t } from '#lib/i18n.svelte.ts';
    import { tellError } from '#lib/notices.svelte.ts';
    import { readWireguard, VPN_PROVIDERS, WIREGUARD_EXAMPLE } from '#lib/services.ts';

    let { onSaved }: { onSaved: () => void } = $props();

    const ROWS = 7;

    let provider = $state(VPN_PROVIDERS[0].value);
    let country = $state('');
    let config = $state('');
    let saving = $state(false);
    let invalid = $state(false);

    async function save() {
        const found = readWireguard(config);
        invalid = !found;
        if (!found) return;
        saving = true;
        try {
            await api.vpnSave({
                provider,
                wireguard_private_key: found.key,
                wireguard_addresses: found.addresses,
                countries: country.trim() || undefined
            });
            config = '';
            onSaved();
        } catch (e) {
            tellError(e, t('common.save_failed'));
        } finally {
            saving = false;
        }
    }
</script>

<form
    onsubmit={(e) => {
        e.preventDefault();
        void save();
    }}
>
    <div class="pair">
        <div class="pw-field">
            <span>{t('services.vpn.provider')}</span>
            <SelectMenu
                bind:value={provider}
                label={t('services.vpn.provider')}
                options={VPN_PROVIDERS.map(({ value, label }) => ({
                    value,
                    label: label || t('services.vpn.other')
                }))}
            />
        </div>
        <label class="pw-field">
            <span>{t('services.vpn.country')}</span>
            <input bind:value={country} placeholder="Sweden" autocomplete="off" />
        </label>
    </div>
    <label class="pw-field">
        <span>{t('services.vpn.config')}</span>
        <textarea
            bind:value={config}
            oninput={() => (invalid = false)}
            rows={ROWS}
            placeholder={WIREGUARD_EXAMPLE}
            spellcheck="false"
            aria-invalid={invalid}></textarea>
        <small class:bad={invalid}>{t(invalid ? 'services.vpn.invalid' : 'services.vpn.config.body')}</small>
    </label>
    <button class="pw-btn is-go" disabled={saving || !config.trim()}>
        {saving ? t('common.saving') : t('services.vpn.enable')}
    </button>
</form>

<style>
    form {
        display: grid;
        justify-items: start;
        gap: 14px;
    }
    .pair {
        display: flex;
        flex-wrap: wrap;
        gap: 12px;
    }
    label:last-of-type {
        width: 100%;
    }
    .bad {
        color: var(--pw-danger);
    }
</style>

<script lang="ts">
    import { api, type AdminSettings, type AdminSettingsUpdate } from '#lib/api.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { tellError } from '#lib/notices.svelte.ts';
    import type { Service, ServiceField } from '#lib/services.ts';
    import KeyList from './KeyList.svelte';

    let {
        service,
        settings,
        onSaved
    }: { service: Service; settings: AdminSettings; onSaved: (settings: AdminSettings) => void } = $props();

    let typed = $state<Partial<Record<keyof AdminSettingsUpdate, string>>>({});
    let newKey = $state('');
    let saving = $state(false);

    const main = $derived(service.fields.filter((field) => !field.preset));
    const preset = $derived(service.fields.filter((field) => field.preset));
    const keys = $derived(service.keys);

    const valueOf = (field: ServiceField) => typed[field.key] ?? (field.saved ? settings[field.saved] : '');

    /** Fields with a new value. An empty field leaves the saved value as it is. */
    const changes = $derived.by(() => {
        const body: Partial<AdminSettingsUpdate> = {};
        for (const field of service.fields) {
            const value = typed[field.key]?.trim();
            if (value && !(field.saved && settings[field.saved] === value)) body[field.key] = value;
        }
        if (keys && newKey.trim()) body[keys.add] = newKey.trim();
        return body;
    });
    const changed = $derived(Object.keys(changes).length > 0);

    async function send(body: Partial<AdminSettingsUpdate>) {
        saving = true;
        try {
            const next = await api.updateSettings(body);
            typed = {};
            newKey = '';
            onSaved(next);
        } catch (e) {
            tellError(e, t('common.save_failed'));
        } finally {
            saving = false;
        }
    }
</script>

{#snippet input(field: ServiceField)}
    <label class="pw-field">
        <span>{t(`services.field.${field.label}`)}</span>
        <input
            type={field.stored ? 'password' : 'text'}
            value={valueOf(field)}
            oninput={(e) => (typed[field.key] = e.currentTarget.value)}
            placeholder={field.stored && settings[field.stored] ? t('services.saved') : field.example}
            autocomplete="off"
            spellcheck="false"
        />
    </label>
{/snippet}

<form
    onsubmit={(e) => {
        e.preventDefault();
        if (changed) void send(changes);
    }}
>
    {#if keys && settings[keys.masked].length > 0}
        <KeyList
            masked={settings[keys.masked]}
            full={settings[keys.full]}
            onRemove={(mask) => send({ [keys.remove]: mask })}
        />
    {/if}
    <div class="fields">
        {#each main as field (field.key)}{@render input(field)}{/each}
        {#if keys}
            <label class="pw-field">
                <span>{t('services.field.new_key')}</span>
                <input bind:value={newKey} autocomplete="off" spellcheck="false" />
            </label>
        {/if}
    </div>
    {#if preset.length > 0}
        <details class="pw-fold">
            <summary>{t('services.address')}</summary>
            <p>{t('services.address.body')}</p>
            {#each preset as field (field.key)}{@render input(field)}{/each}
        </details>
    {/if}
    <button class="pw-btn is-go" disabled={!changed || saving}>
        {saving ? t('common.saving') : t(keys ? 'services.key.add' : 'common.save')}
    </button>
</form>

<style>
    form {
        display: grid;
        justify-items: start;
        gap: 14px;
    }
    form > :global(*:not(button)) {
        width: 100%;
    }
    .fields {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(min(100%, 230px), 1fr));
        gap: 12px;
    }
</style>

<script lang="ts" module>
    export type SignField = 'username' | 'email' | 'password';
</script>

<script lang="ts">
    import { explain } from '#lib/errors.ts';
    import { t } from '#lib/i18n.svelte.ts';

    let {
        fields,
        action,
        newAccount = false,
        onSubmit
    }: {
        fields: SignField[];
        action: string;
        newAccount?: boolean;
        onSubmit: (values: Record<SignField, string>) => Promise<unknown>;
    } = $props();

    let values = $state<Record<SignField, string>>({ username: '', email: '', password: '' });
    let busy = $state(false);
    let error = $state('');

    const complete = $derived(fields.every((field) => values[field].trim() !== ''));
    const autocomplete = $derived({
        username: 'username',
        email: 'email',
        password: newAccount ? 'new-password' : 'current-password'
    } as const);

    async function submit(event: SubmitEvent) {
        event.preventDefault();
        if (busy) return;
        busy = true;
        error = '';
        try {
            await onSubmit(values);
        } catch (e) {
            error = explain(e, t('auth.error'));
        } finally {
            busy = false;
        }
    }
</script>

<form onsubmit={submit}>
    {#each fields as field, i (field)}
        <label class="pw-field">
            <span>{t(`auth.${field}`)}</span>
            <!-- svelte-ignore a11y_autofocus -->
            <input
                type={field === 'username' ? 'text' : field}
                name={field}
                bind:value={values[field]}
                autocomplete={autocomplete[field]}
                autofocus={i === 0}
                autocapitalize="none"
                spellcheck="false"
            />
        </label>
    {/each}
    {#if error}<p class="pw-error" role="alert">{error}</p>{/if}
    <button class="pw-btn is-go" disabled={busy || !complete}>{busy ? t('common.wait') : action}</button>
</form>

<style>
    form {
        display: grid;
        justify-items: start;
        gap: 16px;
    }
    label,
    p {
        width: 100%;
        margin: 0;
    }
    button {
        min-width: 140px;
        margin-top: 4px;
    }
</style>

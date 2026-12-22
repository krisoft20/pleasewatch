<script lang="ts">
    import { goto } from '$app/navigation';
    import { api } from '#lib/api.ts';
    import EntryPage from '#lib/components/EntryPage.svelte';
    import SignForm from '#lib/components/SignForm.svelte';
    import { t } from '#lib/i18n.svelte.ts';

    let waiting = $state('');
</script>

{#if waiting}
    <EntryPage title={t('auth.waiting.title')} lead={t('auth.waiting.lead', { name: waiting })}>
        {#snippet foot()}<a href="/login">{t('auth.back')}</a>{/snippet}
        <span></span>
    </EntryPage>
{:else}
    <EntryPage title={t('auth.register.title')} lead={t('auth.register.lead')}>
        <SignForm
            newAccount
            fields={['username', 'email', 'password']}
            action={t('auth.register')}
            onSubmit={async ({ username, email, password }) => {
                const { role } = await api.register(username, email, password);
                /** The first account belongs to the owner and needs no approval. */
                if (role === 'admin') await goto('/login', { replace: true });
                else waiting = username;
            }}
        />
        {#snippet foot()}{t('auth.register.other')} <a href="/login">{t('auth.login')}</a>{/snippet}
    </EntryPage>
{/if}

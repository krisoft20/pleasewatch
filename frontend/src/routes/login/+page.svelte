<script lang="ts">
    import { goto } from '$app/navigation';
    import { api } from '#lib/api.ts';
    import EntryPage from '#lib/components/EntryPage.svelte';
    import SignForm from '#lib/components/SignForm.svelte';
    import { t } from '#lib/i18n.svelte.ts';
</script>

<EntryPage title={t('auth.login.title')} lead={t('auth.login.lead')}>
    <SignForm
        fields={['username', 'password']}
        action={t('auth.login')}
        onSubmit={async ({ username, password }) => {
            await api.login(username, password);
            await goto('/', { replace: true });
        }}
    />
    {#snippet foot()}{t('auth.login.other')} <a href="/register">{t('auth.register')}</a>{/snippet}
</EntryPage>

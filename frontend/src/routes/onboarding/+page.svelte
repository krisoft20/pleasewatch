<script lang="ts">
    import { onMount } from 'svelte';
    import { goto } from '$app/navigation';
    import { api, type AdminSettings } from '#lib/api.ts';
    import EntryPage from '#lib/components/EntryPage.svelte';
    import Icon from '#lib/components/Icon.svelte';
    import ServiceForm from '#lib/components/services/ServiceForm.svelte';
    import ServiceList from '#lib/components/services/ServiceList.svelte';
    import VpnCard from '#lib/components/services/VpnCard.svelte';
    import { t } from '#lib/i18n.svelte.ts';
    import { tell, tellError } from '#lib/notices.svelte.ts';
    import { DOWNLOAD_SERVICES, SERVICES } from '#lib/services.ts';

    const STEPS = ['tmdb', 'extras', 'downloads', 'vpn'] as const;
    const WIDTH = 640;
    /** Answers for the form on the TMDB site: [label, value]. */
    const TMDB_FORM = [
        ['setup.tmdb.name', 'pleasewatch'],
        ['setup.tmdb.url', 'http://localhost'],
        ['setup.tmdb.type', 'Personal'],
        ['setup.tmdb.summary', 'Keep track of what I watch']
    ];

    let settings = $state<AdminSettings | null>(null);
    let at = $state(0);

    const step = $derived(STEPS[at]);
    const last = $derived(at === STEPS.length - 1);
    /** Nothing can be searched without the first key. */
    const blocked = $derived(!settings?.tmdb_ready);

    onMount(async () => {
        try {
            const me = await api.me();
            if (me.role !== 'admin') return goto('/', { replace: true });
        } catch {
            return goto('/login', { replace: true });
        }
        try {
            settings = await api.getSettings();
        } catch (e) {
            tellError(e, t('common.load_failed'));
        }
    });

    function onSaved(next: AdminSettings) {
        settings = next;
        if (step !== 'tmdb') return tell(t('common.saved'));
        if (next.tmdb_ready) at++;
        else tellError(null, t('setup.tmdb.rejected'));
    }

    function next() {
        if (last) void goto('/', { replace: true });
        else at++;
    }
</script>

<EntryPage width={WIDTH} title={t(`setup.${step}`)} lead={t(`setup.${step}.lead`)}>
    <ol class="steps" aria-label={t('setup.steps')}>
        {#each STEPS as key, i (key)}
            <li>
                <button
                    aria-current={i === at ? 'step' : undefined}
                    class:done={i < at}
                    disabled={i > 0 && blocked}
                    onclick={() => (at = i)}
                >
                    {t(`setup.${key}.short`)}
                </button>
            </li>
        {/each}
    </ol>

    {#if settings}
        {#key step}
            <div class="panel">
                {#if step === 'tmdb'}
                    <a class="key" href={SERVICES.tmdb.site} target="_blank" rel="noreferrer">
                        <Icon name="key" class="w-4 h-4" />{t('services.get_key')}
                    </a>
                    <ServiceForm service={SERVICES.tmdb} {settings} {onSaved} />
                    <details class="pw-fold">
                        <summary>{t('setup.tmdb.form')}</summary>
                        <dl>
                            {#each TMDB_FORM as [label, value] (label)}
                                <dt>{t(label)}</dt>
                                <dd>{value}</dd>
                            {/each}
                        </dl>
                    </details>
                {:else if step === 'extras'}
                    <ServiceList ids={['omdb', 'wyzie']} {settings} {onSaved} />
                {:else if step === 'downloads'}
                    <ServiceList ids={DOWNLOAD_SERVICES} {settings} {onSaved} />
                {:else}
                    <VpnCard />
                {/if}
            </div>
        {/key}
        {#if !blocked}
            <p>
                {#if at > 0}<button class="pw-btn" onclick={() => at--}>{t('setup.back')}</button>{/if}
                <button class="pw-btn is-go" onclick={next}>{t(last ? 'setup.finish' : 'setup.next')}</button>
            </p>
        {/if}
    {/if}
    {#snippet foot()}{t('setup.later')}{/snippet}
</EntryPage>

<style>
    .steps {
        display: grid;
        grid-template-columns: repeat(4, 1fr);
        gap: 8px;
        margin: 28px 0 24px;
        padding: 0;
        list-style: none;
    }
    .steps button {
        width: 100%;
        padding: 10px 0 0;
        border: 0;
        border-top: 3px solid var(--pw-up3);
        background: none;
        color: var(--pw-fg-dim);
        font: inherit;
        font-size: 13.5px;
        font-weight: 500;
        text-align: left;
        cursor: pointer;
        transition: border-color var(--pw-medium);
    }
    .steps .done {
        border-color: color-mix(in oklch, var(--pw-accent) 45%, var(--pw-up3));
    }
    .steps [aria-current] {
        border-color: var(--pw-accent);
        color: var(--pw-fg);
    }
    .steps button:disabled {
        cursor: default;
        opacity: 0.55;
    }
    .panel {
        display: grid;
        gap: 16px;
        animation: pw-fade-up var(--pw-medium) var(--pw-ease);
    }
    .panel :global(form) {
        margin-top: 0;
    }
    .key {
        display: inline-flex;
        align-items: center;
        justify-self: start;
        gap: 7px;
        color: var(--pw-accent);
        font-size: 14px;
        font-weight: 500;
    }
    dl {
        display: grid;
        grid-template-columns: max-content minmax(0, 1fr);
        gap: 7px 20px;
        margin: 8px 0 0;
        font-size: 14px;
    }
    dt {
        color: var(--pw-fg-dim);
    }
    dd {
        margin: 0;
    }
    p {
        display: flex;
        gap: 8px;
        margin: 24px 0 0;
    }
</style>

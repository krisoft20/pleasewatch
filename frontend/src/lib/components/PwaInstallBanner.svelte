<script lang="ts">
    import { onMount } from 'svelte';
    import { fly } from 'svelte/transition';
    import { t } from '#lib/i18n.svelte.ts';
    import { MOTION } from '#lib/motion.ts';
    import Icon from './Icon.svelte';

    type InstallPrompt = Event & { prompt: () => void; userChoice: Promise<{ outcome: string }> };

    const HIDDEN_KEY = 'pwa_install_dismissed';
    /** The page is drawn first. */
    const DELAY_MS = 800;

    let mode = $state<'button' | 'ios' | null>(null);
    let prompt: InstallPrompt | null = null;

    const installed = () =>
        matchMedia('(display-mode: standalone)').matches || (navigator as { standalone?: boolean }).standalone === true;
    const isIosSafari = () =>
        /iPhone|iPad|iPod/i.test(navigator.userAgent) && !/CriOS|FxiOS|EdgiOS/i.test(navigator.userAgent);

    onMount(() => {
        if (installed() || localStorage.getItem(HIDDEN_KEY)) return;
        if (isIosSafari()) {
            const timer = setTimeout(() => (mode = 'ios'), DELAY_MS);
            return () => clearTimeout(timer);
        }
        const onPrompt = (e: Event) => {
            e.preventDefault();
            prompt = e as InstallPrompt;
            mode = 'button';
        };
        window.addEventListener('beforeinstallprompt', onPrompt);
        return () => window.removeEventListener('beforeinstallprompt', onPrompt);
    });

    async function install() {
        prompt?.prompt();
        const choice = await prompt?.userChoice;
        prompt = null;
        if (choice?.outcome === 'accepted') dismiss();
    }

    function dismiss() {
        localStorage.setItem(HIDDEN_KEY, '1');
        mode = null;
    }
</script>

{#if mode}
    <aside transition:fly={{ y: -MOTION.rise * 3, duration: MOTION.medium }}>
        <Icon name={mode === 'ios' ? 'share' : 'device'} class="w-6 h-6" />
        <p>
            <b>{t(`install.${mode}.title`)}</b>
            {t(`install.${mode}.body`)}
        </p>
        {#if mode === 'button'}<button class="pw-btn is-go" onclick={install}>{t('install.action')}</button>{/if}
        <button class="pw-mini" onclick={dismiss} aria-label={t('common.close')} title={t('common.close')}>
            <Icon name="close" class="w-4 h-4" strokeWidth={2} />
        </button>
    </aside>
{/if}

<style>
    aside {
        position: fixed;
        z-index: 100;
        top: calc(10px + env(safe-area-inset-top));
        right: 10px;
        display: flex;
        align-items: center;
        gap: 14px;
        width: min(440px, calc(100vw - 20px));
        padding: 12px 10px 12px 16px;
        border-radius: 14px;
        background: var(--pw-up);
        box-shadow: 0 20px 50px -16px rgb(0 0 0 / 0.8);
    }
    aside > :global(svg) {
        flex: none;
        color: var(--pw-accent);
    }
    p {
        flex: 1;
        margin: 0;
        color: var(--pw-fg-dim);
        font-size: 13.5px;
        line-height: 1.4;
    }
    b {
        display: block;
        color: var(--pw-fg);
        font-size: 14.5px;
        font-weight: 600;
    }
</style>

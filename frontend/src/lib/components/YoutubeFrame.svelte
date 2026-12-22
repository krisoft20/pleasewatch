<script lang="ts">
    import { t } from '#lib/i18n.svelte.ts';
    import Icon from './Icon.svelte';
    import YoutubeVideo from './YoutubeVideo.svelte';

    let { id, title, onBack }: { id: string; title: string; onBack: () => void } = $props();
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onBack()} />

<div class="screen">
    <header>
        <button class="pw-tool" onclick={onBack} aria-label={t('common.back')} title={t('common.back')}>
            <Icon name="chevron-left" class="w-5 h-5" strokeWidth={2} />
        </button>
        <h2 class="pw-cut">{title}</h2>
        <span class="pw-tag">{t('live.youtube.badge')}</span>
    </header>
    <YoutubeVideo {id} {title} />
</div>

<style>
    .screen {
        position: fixed;
        z-index: var(--pw-z-screen);
        inset: 0;
        display: grid;
        grid-template-rows: auto 1fr;
        background: #000;
    }
    header {
        display: flex;
        align-items: center;
        gap: 10px;
        padding: 10px 16px 10px 10px;
    }
    h2 {
        flex: 1;
        margin: 0;
        font-size: 16px;
        font-weight: 600;
    }
</style>

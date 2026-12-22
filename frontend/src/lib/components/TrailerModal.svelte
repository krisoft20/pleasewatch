<script lang="ts">
    import { t } from '#lib/i18n.svelte.ts';
    import Dialog from './Dialog.svelte';
    import YoutubeVideo from './YoutubeVideo.svelte';

    let { videoKey, onClose }: { videoKey: string; onClose: () => void } = $props();
</script>

<Dialog title={t('media.trailer')} width={1100} {onClose}>
    <div><YoutubeVideo id={videoKey} title={t('media.trailer')} /></div>
</Dialog>

<style>
    div {
        overflow: hidden;
        aspect-ratio: 16 / 9;
        max-height: calc(100dvh - 140px);
        margin: 0 auto;
        border-radius: 10px;
    }
</style>

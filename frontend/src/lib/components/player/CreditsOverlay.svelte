<script lang="ts">
    import { t } from '#lib/i18n.svelte.ts';
    import CueBar from './CueBar.svelte';
    import CueButton from './CueButton.svelte';

    let {
        hasNext,
        onSkipCredits,
        onNextEpisode,
        onDismiss
    }: {
        hasNext: boolean;
        onSkipCredits: () => void;
        onNextEpisode: () => void;
        onDismiss: () => void;
    } = $props();
</script>

<CueBar {onDismiss}>
    <CueButton icon="skip-fast" label={t('player.skip_credits')} quiet={hasNext} onClick={onSkipCredits} />
    {#if hasNext}<CueButton icon="next-track" label={t('player.next_episode')} onClick={onNextEpisode} />{/if}
</CueBar>

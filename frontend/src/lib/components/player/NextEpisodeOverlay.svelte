<script lang="ts">
    import { episodeCode } from '#lib/episodeCode.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import type { EpisodeRecord } from '#lib/types.ts';
    import CueBar from './CueBar.svelte';
    import CueButton from './CueButton.svelte';

    let {
        episode,
        countdown,
        onPlayNow,
        onCancel
    }: {
        episode: EpisodeRecord;
        countdown: number;
        onPlayNow: () => void;
        onCancel: () => void;
    } = $props();

    // svelte-ignore state_referenced_locally
    const total = Math.max(1, countdown);
</script>

<CueBar onDismiss={onCancel}>
    <CueButton
        icon="next-track"
        label={t('player.next_episode')}
        note={episodeCode(episode.season, episode.episode)}
        progress={(total - countdown + 1) / (total + 1)}
        onClick={onPlayNow}
    />
</CueBar>

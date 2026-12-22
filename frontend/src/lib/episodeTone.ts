import type { IconName } from '#lib/components/Icon.svelte';

/** What is on disk. */
export type EpisodeState = 'ready' | 'processing' | 'downloading' | 'missing';
/** What a viewer can do with an episode: each one has its own colour, icon and word. */
export type EpisodeTone = 'watched' | 'ready' | 'loading' | 'missing' | 'soon';

type ToneLook = { color: string; icon: IconName; label: string; count: string };

/** In the order used by the summary above the list. */
export const TONES: Record<EpisodeTone, ToneLook> = {
    watched: { color: 'var(--pw-ok)', icon: 'check-alt', label: 'ep.watched', count: 'eps.watched' },
    ready: { color: 'var(--pw-active-fg)', icon: 'play', label: 'ep.ready', count: 'eps.ready' },
    loading: { color: 'var(--pw-loading)', icon: 'download', label: 'ep.loading', count: 'ep.loading' },
    missing: { color: 'var(--pw-star)', icon: 'cloud', label: 'player.episode_missing', count: 'eps.missing' },
    soon: { color: 'var(--pw-soon)', icon: 'clock', label: 'eps.soon', count: 'eps.soon' }
};

export function episodeTone(status: EpisodeState, completed: boolean, unaired: boolean): EpisodeTone {
    if (status === 'downloading' || status === 'processing') return 'loading';
    if (completed) return 'watched';
    if (status === 'ready') return 'ready';
    return unaired ? 'soon' : 'missing';
}

export function countTones(tones: EpisodeTone[]): { tone: EpisodeTone; count: number }[] {
    return (Object.keys(TONES) as EpisodeTone[])
        .map((tone) => ({ tone, count: tones.filter((other) => other === tone).length }))
        .filter(({ count }) => count > 0);
}

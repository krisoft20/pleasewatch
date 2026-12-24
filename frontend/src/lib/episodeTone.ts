import type { IconName } from '#lib/components/Icon.svelte';

/** What is on disk. */
export type EpisodeState = 'ready' | 'processing' | 'waiting' | 'downloading' | 'missing';
const LOADING = new Set<EpisodeState>(['downloading', 'waiting', 'processing']);
/** What a viewer can do with an episode. */
export type EpisodeTone = 'watched' | 'ready' | 'loading' | 'missing' | 'soon';

/** Colour of the state, and the icon drawn on the picture. */
export const TONES: Record<EpisodeTone, { color: string; icon: IconName | null }> = {
    watched: { color: 'var(--pw-ok)', icon: 'play' },
    ready: { color: 'var(--pw-active-fg)', icon: 'play' },
    loading: { color: 'var(--pw-loading)', icon: null },
    missing: { color: 'var(--pw-star)', icon: 'download' },
    soon: { color: 'var(--pw-soon)', icon: 'clock' }
};

export function episodeTone(status: EpisodeState, completed: boolean, unaired: boolean): EpisodeTone {
    if (LOADING.has(status)) return 'loading';
    if (completed) return 'watched';
    if (status === 'ready') return 'ready';
    return unaired ? 'soon' : 'missing';
}

/** The player and the library for live streams, loaded apart from the page. */
export const loadPlayer = () => import('#lib/components/Player.svelte');
export const loadHls = () => import('hls.js');

/** Starts both downloads early, so that a channel opens without extra waiting. */
export function preloadLive() {
    for (const load of [loadPlayer, loadHls]) load().catch((e) => console.warn('[player] preload failed', e));
}

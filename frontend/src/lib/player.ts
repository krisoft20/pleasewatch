/** Choices of the player, shared by the controls and the settings panel. Labels are translation keys. */

export type FitMode = 'contain' | 'cover' | 'fill';
export type LayoutMode = 'auto' | 'mobile' | 'desktop';
export type PanelName = 'episodes' | 'subs' | 'settings' | 'source' | 'chat' | 'help';

type Choice<T extends string> = { value: T; label: string; desc: string };

export const FIT_CHOICES: Choice<FitMode>[] = [
    { value: 'contain', label: 'player.fit.contain', desc: 'player.fit.contain.desc' },
    { value: 'cover', label: 'player.fit.cover', desc: 'player.fit.cover.desc' },
    { value: 'fill', label: 'player.fit.fill', desc: 'player.fit.fill.desc' }
];

export const LAYOUT_CHOICES: Choice<LayoutMode>[] = [
    { value: 'auto', label: 'player.layout.auto', desc: 'player.layout.auto.desc' },
    { value: 'mobile', label: 'player.layout.mobile', desc: 'player.layout.mobile.desc' },
    { value: 'desktop', label: 'player.layout.desktop', desc: 'player.layout.desktop.desc' }
];

export const VOLUME_STEP = 0.1;
export const SPEED = { min: 0.25, max: 4, step: 0.05, presets: [0.5, 0.75, 1, 1.25, 1.5, 2] };
/** Change of speed with one key press. */
export const SPEED_KEY_STEP = 0.1;
/** Speed while the space bar or the picture is held. */
export const HOLD_SPEED = 2;
/** The buttons are hidden this long after the start of a hold. */
export const HOLD_CONTROLS_MS = 2000;
/** After a longer break playback starts a little earlier. */
export const BREAK = { afterMs: 2 * 60_000, backSeconds: 5 };
/** Replay with subtitles. `tail`: time for the last line to end. */
export const REPLAY = { seconds: 10, tail: 4 };
/** Two fingers: change of their distance that switches between the whole picture and a full screen. */
export const PINCH = 1.15;
export const SKIP_SECONDS = [1, 2, 3, 4, 5, 10, 15, 20];

export const SUB_SIZES = ['small', 'medium', 'large'].map((value) => ({ value, label: `player.${value}` }));
export const SUB_BACKS = [
    { value: 'transparent', label: 'player.none' },
    { value: 'shadow', label: 'player.shadow' },
    { value: 'box', label: 'player.box' }
];
export const SUB_OPACITIES = ['50', '75', '100'].map((value) => ({ value, label: `${value}%` }));
export const SUB_COLOURS = { white: '#fff', yellow: '#ffd700', cyan: '#0ff', green: '#0f0' };
export const SUB_BOX_COLOURS = {
    black: '#000',
    white: '#fff',
    yellow: '#b49600',
    cyan: '#009696',
    green: '#007800'
};
export const SUB_DELAY = { min: -10, max: 10, step: 0.1 };
export const SUB_RISE = { min: -100, max: 100, step: 10 };

/** Settings kept in the browser. */
export const PLAYER_KEYS = {
    skip: 'player-skip-duration',
    autoNext: 'player-auto-next',
    autoSkipIntro: 'player-auto-skip-intro',
    nativeFullscreen: 'player-ios-native-fs',
    glow: 'player-glow',
    evenSound: 'player-even-sound',
    lastSub: 'player-sub-last-label',
    subSize: 'player-sub-size',
    subColour: 'player-sub-color',
    subBack: 'player-sub-bg',
    subBoxColour: 'player-sub-bg-color',
    subOpacity: 'player-sub-bg-opacity',
    subJoin: 'player-sub-bg-join',
    subDelay: 'player-sub-sync',
    subRise: 'player-sub-y'
};

export function keep(key: string, value: string | number | boolean) {
    try {
        localStorage.setItem(key, String(value));
    } catch (e) {
        console.warn('[player] setting not saved', key, e);
    }
}

export function afterBreak(position: number): number {
    return Math.max(0, position - BREAK.backSeconds);
}

/** "+0.5 s" */
export function fmtDelay(seconds: number): string {
    return `${seconds > 0 ? '+' : ''}${seconds.toFixed(1)} s`;
}

export function fmtSpeed(speed: number): string {
    return `${Number(speed.toFixed(2))}×`;
}

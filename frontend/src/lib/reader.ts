/** Page colours, shared by the manga and the book reader. */
export const READER_THEMES = {
    dark: { page: '#000000', ink: '#d6d6d8' },
    light: { page: '#fafafa', ink: '#202024', accent: '#1c64c4', onAccent: '#ffffff' },
    sepia: { page: '#f4ecd8', ink: '#4a3b2a', accent: '#8a4b16', onAccent: '#ffffff' }
} satisfies Record<string, { page: string; ink: string; accent?: string; onAccent?: string }>;

/** Page of the book editor in its light theme. */
export const EDITOR_PAPER = { page: '#f8f5ee', ink: '#1f1d1a', accent: '#1c64c4', onAccent: '#ffffff' };

export type ReaderTheme = keyof typeof READER_THEMES;

export const THEME_OPTIONS: { value: ReaderTheme; label: string }[] = [
    { value: 'dark', label: 'reader.theme.dark' },
    { value: 'light', label: 'reader.theme.light' },
    { value: 'sepia', label: 'reader.theme.sepia' }
];

/** Marker colours of a highlighted passage. */
export const HIGHLIGHTS: Record<string, string> = {
    yellow: '#ffd600',
    green: '#3ddc84',
    blue: '#58a6ff',
    pink: '#ff6fae'
};
export const DEFAULT_HIGHLIGHT = 'yellow';

export type TapZone = 'left' | 'middle' | 'right';

/** Third of the window a tap landed in. */
export function tapZone(x: number): TapZone {
    const share = x / window.innerWidth;
    if (share < 1 / 3) return 'left';
    return share > 2 / 3 ? 'right' : 'middle';
}

/** Saved settings, or an empty object when there are none or they cannot be read. */
export function loadSettings<T>(key: string): Partial<T> {
    try {
        return JSON.parse(localStorage.getItem(key) ?? '{}') ?? {};
    } catch {
        return {};
    }
}

export function saveSettings(key: string, settings: unknown) {
    try {
        localStorage.setItem(key, JSON.stringify(settings));
    } catch (e) {
        console.warn('[reader] settings not saved', e);
    }
}

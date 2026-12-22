import { t } from '#lib/i18n.svelte.ts';

/** "1h 12m" in the current language. Empty for a missing or zero length. */
export function fmtDuration(seconds: number | null | undefined): string {
    if (!seconds || seconds <= 0) return '';
    const minutes = Math.max(1, Math.round(seconds / 60));
    const h = Math.floor(minutes / 60);
    const m = minutes % 60;
    return [h && t('time.h', { n: h }), m && t('time.m', { n: m })].filter(Boolean).join(' ');
}

/** Place in a video: "1:12" or "1:59:31". */
export function fmtClock(seconds: number): string {
    if (Number.isNaN(seconds)) return '0:00';
    const two = (n: number) => String(Math.floor(n)).padStart(2, '0');
    const minutes = Math.floor((seconds % HOUR) / MINUTE);
    const rest = two(seconds % MINUTE);
    return seconds >= HOUR ? `${Math.floor(seconds / HOUR)}:${two(minutes)}:${rest}` : `${minutes}:${rest}`;
}

const MINUTE = 60;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

/** The two largest units of a long time: "12d 4h", "3h 20m" or "5m". */
export function fmtSpan(seconds: number): string {
    if (seconds < DAY) return fmtDuration(seconds) || t('time.m', { n: 0 });
    const hours = Math.floor((seconds % DAY) / HOUR);
    return [t('time.d', { n: Math.floor(seconds / DAY) }), hours && t('time.h', { n: hours })]
        .filter(Boolean)
        .join(' ');
}

/** Length of a clip, with seconds: "12.5s" or "1m 5s". */
export function fmtSeconds(seconds: number): string {
    if (seconds < MINUTE) return t('time.s', { n: Math.round(seconds * 10) / 10 });
    return [t('time.m', { n: Math.floor(seconds / MINUTE) }), t('time.s', { n: Math.round(seconds % MINUTE) })].join(
        ' '
    );
}

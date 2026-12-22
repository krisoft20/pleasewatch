import { i18n } from '#lib/i18n.svelte.ts';

const BYTE_UNITS = ['B', 'KB', 'MB', 'GB', 'TB'];
const BYTE_STEP = 1024;
/** Values from this one up need no decimals. */
const WHOLE_FROM = 100;

const DAY_MS = 86_400_000;
/** Days after which a date reads better than "3 weeks ago". */
const AGO_MAX_DAYS = 60;
const WEEKS_FROM_DAYS = 14;

export function locale(): string {
    return i18n.lang.toLowerCase();
}

export function fmtBytes(bytes: number | null | undefined): string {
    let value = Math.max(0, bytes ?? 0);
    let unit = 0;
    while (value >= BYTE_STEP && unit < BYTE_UNITS.length - 1) {
        value /= BYTE_STEP;
        unit++;
    }
    return `${value.toFixed(unit === 0 || value >= WHOLE_FROM ? 0 : 1)} ${BYTE_UNITS[unit]}`;
}

/** "1.2k" in the notation of the current language. */
export function fmtCount(n: number): string {
    return new Intl.NumberFormat(locale(), { notation: 'compact', maximumFractionDigits: 1 }).format(n);
}

/** Name of a language code in the current language. Unknown codes are returned as they are. */
export function languageName(code: string): string {
    try {
        return new Intl.DisplayNames(locale(), { type: 'language' }).of(code) ?? code;
    } catch {
        return code;
    }
}

/** Server times without a zone are in UTC. */
export function parseTime(value: string | null | undefined): Date | null {
    if (!value) return null;
    const date = new Date(value.includes(' ') ? value.replace(' ', 'T') + 'Z' : value);
    return Number.isNaN(date.getTime()) ? null : date;
}

export function fmtDay(value: string | null | undefined): string {
    return parseTime(value)?.toLocaleDateString(locale(), { day: 'numeric', month: 'short', year: 'numeric' }) ?? '';
}

export function fmtDateTime(value: string | null | undefined): string {
    return parseTime(value)?.toLocaleString(locale(), { dateStyle: 'medium', timeStyle: 'short' }) ?? '';
}

export function fmtHour(date: Date): string {
    return date.toLocaleTimeString(locale(), { timeStyle: 'short' });
}

/** "yesterday" or "3 days ago", then a plain date for older times. */
export function fmtAgo(value: string | null | undefined): string {
    const date = parseTime(value);
    if (!date) return '';
    const days = Math.floor((Date.now() - date.getTime()) / DAY_MS);
    if (days > AGO_MAX_DAYS) return fmtDay(value);
    const words = new Intl.RelativeTimeFormat(locale(), { numeric: 'auto' });
    return days < WEEKS_FROM_DAYS
        ? words.format(-Math.max(0, days), 'day')
        : words.format(-Math.floor(days / 7), 'week');
}

export function fmtLongDay(value: string | null | undefined): string {
    return parseTime(value)?.toLocaleDateString(locale(), { day: 'numeric', month: 'long', year: 'numeric' }) ?? '';
}

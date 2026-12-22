import type { CollectionItem } from '#lib/api.ts';
import { i18n } from '#lib/i18n.svelte.ts';

/** The server refuses more pinned titles than this. */
export const SHOWCASE_MAX = 5;

export const collectionKey = (item: CollectionItem) => `${item.kind}:${item.tmdb_id}`;

/** SQLite dates have a space in the middle and are in UTC. */
function finishedDate(item: CollectionItem): Date | null {
    const value = item.completed_at;
    if (!value) return null;
    const date = new Date(value.includes('T') ? value : `${value.replace(' ', 'T')}Z`);
    return Number.isNaN(date.getTime()) ? null : date;
}

export function finishedOn(item: CollectionItem): string {
    const date = finishedDate(item);
    return date?.toLocaleDateString(i18n.lang.toLowerCase(), { day: 'numeric', month: 'short', year: 'numeric' }) ?? '';
}

export const byRecent = (a: CollectionItem, b: CollectionItem) =>
    (b.completed_at ?? b.updated_at).localeCompare(a.completed_at ?? a.updated_at);

/** Finished titles by the year they were finished in, the latest first. The year is empty when the date is unknown. */
export function byYear(items: CollectionItem[]): { year: string; items: CollectionItem[] }[] {
    const years = new Map<string, CollectionItem[]>();
    for (const item of [...items].sort(byRecent)) {
        const year = String(finishedDate(item)?.getFullYear() ?? '');
        years.set(year, [...(years.get(year) ?? []), item]);
    }
    return [...years].map(([year, list]) => ({ year, items: list })).sort((a, b) => b.year.localeCompare(a.year));
}

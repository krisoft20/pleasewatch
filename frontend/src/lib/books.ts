import type { Book, BookHit, BookShelfItem } from '#lib/api.ts';
import type { ShelfItem } from '#lib/components/CoverShelf.svelte';
import type { IconName } from '#lib/components/Icon.svelte';
import type { ReadingItem } from '#lib/components/ReadingShelf.svelte';
import { plural, t } from '#lib/i18n.svelte.ts';

export type ShelfStatus = BookShelfItem['status'];

/** Part of a book after which it counts as finished. The last pages are often notes. */
export const FINISHED_FROM = 0.97;

export const SHELF_STATUSES: { value: ShelfStatus; label: string; icon: IconName; done?: boolean }[] = [
    { value: 'want', label: 'books.shelf.want', icon: 'bookmark' },
    { value: 'reading', label: 'books.shelf.reading', icon: 'book' },
    { value: 'read', label: 'books.shelf.read', icon: 'check-alt', done: true }
];

export function bookHref(key: string): string {
    return `/book/${key}`;
}

export function readerHref(key: string): string {
    return `/read-book/${key}`;
}

/** Edits that are not in the master copy yet, as a Markdown file. */
export function bookEditsUrl(key: string): string {
    return `/api/books/${key}/edits?format=md&unmerged=1&dl=1`;
}

export function seriesHref(name: string): string {
    return `/series/${encodeURIComponent(name)}`;
}

/** Names are separated by commas or semicolons. */
export function firstAuthor(authors: string | null | undefined): string {
    return authors?.split(/[,;]/)[0].trim() ?? '';
}

export function wholePercent(share: number | null | undefined): number {
    return Math.round((share ?? 0) * 100);
}

/** "1999–2004", or a single year when both ends are the same or one is unknown. */
export function yearSpan(from: number | null | undefined, to: number | null | undefined): string {
    return [...new Set([from, to].filter(Boolean))].join('–');
}

export function uniqueBooks(books: BookHit[], except: Iterable<string> = []): BookHit[] {
    const seen = new Set(except);
    return books.filter((book) => !seen.has(book.ol_key) && seen.add(book.ol_key));
}

export function bookCover(book: Book | BookHit | BookShelfItem): ShelfItem {
    return {
        key: book.ol_key,
        href: bookHref(book.ol_key),
        title: book.title,
        sub: book.authors,
        cover: book.cover_url
    };
}

/** Books next to others of the same author or series: the year is more useful than the author. */
export function siblingCover(book: BookHit): ShelfItem {
    return {
        ...bookCover(book),
        sub: book.year ? String(book.year) : '',
        mark: book.in_library ? t('media.in_library') : ''
    };
}

export function bookReading(item: BookShelfItem): ReadingItem {
    const pct = wholePercent(item.percent);
    const left = item.pages && item.percent != null ? Math.round(item.pages * (1 - item.percent)) : null;
    return {
        key: item.ol_key,
        href: bookHref(item.ol_key),
        readHref: readerHref(item.ol_key),
        title: item.title,
        cover: item.cover_url,
        lines: [item.authors, [`${pct}%`, left && plural('books.reader.left', left)].filter(Boolean).join(' · ')],
        pct
    };
}

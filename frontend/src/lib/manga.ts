import type { Manga, MangaChapter, MangaContinueItem, MangaHit } from '#lib/api.ts';
import type { ShelfItem } from '#lib/components/CoverShelf.svelte';
import type { ReadingItem } from '#lib/components/ReadingShelf.svelte';
import { t } from '#lib/i18n.svelte.ts';
import { percent } from '#lib/resume.ts';

export type ChapterState = 'current' | 'read' | 'unread';

/** Sites named after part of their address. The first match counts. */
const PUBLISHERS: [part: string, name: string][] = [
    ['mangaplus', 'Manga Plus'],
    ['shonenjump', 'Shonen Jump'],
    ['bookwalker', 'BookWalker'],
    ['mangadex', 'MangaDex'],
    ['webtoons.com', 'Webtoons'],
    ['tappytoon', 'Tappytoon'],
    ['lezhin', 'Lezhin'],
    ['amazon', 'Amazon'],
    ['ebookjapan', 'eBookJapan'],
    ['cdjapan', 'CDJapan'],
    ['kakao', 'KakaoPage'],
    ['naver', 'Naver']
];

/** Chapters outside MangaDex have the source at the start of the id. */
const SOURCES: Record<string, string> = { ck: 'Comick', mk: 'MangaKatana' };

const STATUSES = ['ongoing', 'completed', 'hiatus', 'cancelled'];

export function publisherName(url: string): string {
    const address = url.toLowerCase();
    return PUBLISHERS.find(([part]) => address.includes(part))?.[1] ?? t('manga.official');
}

export function chapterSource(id: string): string {
    return SOURCES[id.split(':')[0]] ?? '';
}

export function statusLabel(status: string | null | undefined): string {
    if (!status) return '';
    return STATUSES.includes(status) ? t(`manga.status.${status}`) : status;
}

/** Special chapters without a number come before the first one. */
export function chapterNumber(chapter: Pick<MangaChapter, 'chapter'>): number {
    const value = parseFloat(chapter.chapter ?? '');
    return Number.isFinite(value) ? value : -1;
}

export function mangaHref(id: string): string {
    return `/manga/${id}`;
}

export function chapterHref(mangaId: string, chapterId: string, page = 0): string {
    return `/read/${chapterId}?md=${mangaId}${page > 0 ? `&page=${page}` : ''}`;
}

export function anilistHref(id: number): string {
    return `https://anilist.co/manga/${id}`;
}

export function mangaCover(item: Manga | MangaHit): ShelfItem {
    return {
        key: item.md_id,
        href: mangaHref(item.md_id),
        title: item.title,
        sub: [item.year, statusLabel(item.status)].filter(Boolean).join(' · '),
        cover: item.cover_url
    };
}

/** Pages are counted from zero on the server. */
export function pageLine(page: number, pages: number): string {
    return t('manga.page_of', { n: page + 1, total: pages });
}

export function mangaReading(item: MangaContinueItem): ReadingItem {
    return {
        key: item.md_id,
        href: mangaHref(item.md_id),
        readHref: chapterHref(item.md_id, item.chapter_id, item.page),
        title: item.title,
        cover: item.cover_url,
        lines: [t('manga.chapter_n', { n: item.chapter ?? '?' }), pageLine(item.page, item.pages)],
        pct: percent(item.page + 1, item.pages)
    };
}

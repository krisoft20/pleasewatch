import type { CollectionKind } from '#lib/api.ts';
import type { Category } from '#lib/category.svelte.ts';
import type { IconName } from '#lib/components/Icon.svelte';
import { KINDS } from '#lib/mediaKind.ts';

export type NavTab = { key: string; label: string; icon: IconName };

const SHELVES: NavTab[] = [
    { key: 'library', label: 'tab.library', icon: 'library' },
    { key: 'personal', label: 'tab.personal', icon: 'bookmark' },
    { key: 'discover', label: 'tab.discover', icon: 'compass' }
];

/** Views of each category. The first one opens when the address names none. */
export const TABS: Record<Category, NavTab[]> = {
    video: SHELVES,
    manga: SHELVES,
    books: SHELVES,
    live: [
        { key: 'live', label: 'live.tab.now', icon: 'sport' },
        { key: 'teams', label: 'live.tab.teams', icon: 'star' },
        { key: 'schedule', label: 'live.tab.schedule', icon: 'calendar' }
    ],
    tv: []
};

export const CATEGORY_ICON: Record<Category, IconName> = {
    video: 'film',
    manga: 'manga',
    books: 'book',
    live: 'sport',
    tv: 'tv'
};

export type AdminTab = 'dashboard' | 'users' | 'downloads' | 'storage' | 'leaderboard' | 'clips' | 'logs' | 'settings';

export const ADMIN_TABS: { key: AdminTab; label: string; icon: IconName }[] = [
    { key: 'dashboard', label: 'admin.tab.dashboard', icon: 'gauge' },
    { key: 'users', label: 'admin.tab.users', icon: 'users' },
    { key: 'downloads', label: 'admin.tab.downloads', icon: 'download' },
    { key: 'storage', label: 'admin.tab.storage', icon: 'disks' },
    { key: 'leaderboard', label: 'admin.tab.leaderboard', icon: 'trophy' },
    { key: 'clips', label: 'admin.tab.clips', icon: 'scissors' },
    { key: 'logs', label: 'admin.tab.logs', icon: 'scroll' },
    { key: 'settings', label: 'admin.tab.settings', icon: 'plug' }
];

export const ADMIN_PATH = '/admin';

type WithQuery = { searchParams: Pick<URLSearchParams, 'get'> };

export function currentTab(category: Category, url: WithQuery): string {
    const tabs = TABS[category];
    const wanted = url.searchParams.get('tab');
    return (tabs.find((tab) => tab.key === wanted) ?? tabs[0])?.key ?? '';
}

export function currentKind(url: WithQuery): CollectionKind | null {
    const wanted = url.searchParams.get('kind');
    return KINDS.find((kind) => kind === wanted) ?? null;
}

export function homeHref(category: Category, tab?: string, kind?: CollectionKind | null): string {
    const params = new URLSearchParams();
    if (tab && tab !== TABS[category][0]?.key) params.set('tab', tab);
    if (kind) params.set('kind', kind);
    return params.size > 0 ? `/?${params}` : '/';
}

/** Orders of the Discover list, also accepted by the server. The first one is used when the address names none. */
export const SORTS = ['popular', 'top', 'new'] as const;
export type DiscoverSort = (typeof SORTS)[number];

export function currentSort(url: WithQuery): DiscoverSort {
    const wanted = url.searchParams.get('sort');
    return SORTS.find((sort) => sort === wanted) ?? SORTS[0];
}

/** TMDB number of the genre picked on the Discover page. */
export function currentGenre(url: WithQuery): number | null {
    return Number(url.searchParams.get('genre')) || null;
}

type DiscoverView = { kind?: CollectionKind | null; genre?: number | null; sort?: DiscoverSort };

export function discoverHref({ kind, genre, sort = SORTS[0] }: DiscoverView): string {
    const params = new URLSearchParams({ tab: 'discover' });
    if (kind) params.set('kind', kind);
    if (genre) params.set('genre', String(genre));
    if (sort !== SORTS[0]) params.set('sort', sort);
    return `/?${params}`;
}

/** Pages of one title, with the category each belongs to. */
const TITLE_PAGES: [path: string, category: Category][] = [
    ['/movie/', 'video'],
    ['/tv/', 'video'],
    ['/manga/', 'manga'],
    ['/book/', 'books'],
    ['/series/', 'books']
];

export const categoryOf = (pathname: string): Category | undefined =>
    TITLE_PAGES.find(([path]) => pathname.startsWith(path))?.[1];

/** Full-screen pages: no side menu and no bottom bar. */
const BARE_PAGES = ['/login', '/register', '/onboarding', '/watch', '/party', '/read', '/edit-book'];

export function isBarePage(pathname: string): boolean {
    return BARE_PAGES.some((path) => pathname.startsWith(path));
}

export function currentAdminTab(url: WithQuery): AdminTab {
    const wanted = url.searchParams.get('tab');
    return ADMIN_TABS.find((tab) => tab.key === wanted)?.key ?? ADMIN_TABS[0].key;
}

export function adminHref(tab: AdminTab): string {
    return tab === ADMIN_TABS[0].key ? ADMIN_PATH : `${ADMIN_PATH}?tab=${tab}`;
}

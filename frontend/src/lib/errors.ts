import { t } from '#lib/i18n.svelte.ts';

/** Message of the error for a book that took too long to open. */
export const OPEN_TIMED_OUT = 'open timed out';

/** Messages of the server, with the text shown for each. */
const KNOWN: Record<string, string> = {
    'invalid credentials': 'auth.error.credentials',
    'username must be 3-32 chars': 'auth.error.username',
    'password must be at least 4 chars': 'auth.error.password',
    'invalid email': 'auth.error.email',
    'username already taken': 'auth.error.taken',
    'too many attempts, try again later': 'auth.error.attempts',
    [OPEN_TIMED_OUT]: 'reader.error.timeout',
    'session not found': 'party.error.gone',
    'showcase is limited to five items': 'collection.error.showcase_full',
    'file too big': 'error.file_too_big',
    'only video files': 'error.not_video',
    'not a video file': 'error.not_video',
    'tmdb not configured': 'error.not_configured',
    'missing tmdb key': 'error.not_configured',
    'qbit not configured': 'error.not_configured',
    'jackett not configured': 'error.not_configured',
    'prowlarr not configured': 'error.not_configured',
    'wyzie key not configured': 'error.not_configured'
};

/** Text for the user: the translation of a known server message, or the fallback. Other messages go to the console. */
export function explain(error: unknown, fallback: string): string {
    const message = error instanceof Error ? error.message : '';
    if (KNOWN[message]) return t(KNOWN[message]);
    console.error(error);
    return fallback;
}

import type { LearnCard } from '#lib/api.ts';
import { locale } from '#lib/format.ts';

export type Rating = 1 | 2 | 3 | 4;

/** Answers in the order of `LearnCard.intervals`. */
export const RATINGS: { rating: Rating; label: string }[] = [
    { rating: 1, label: 'learn.again' },
    { rating: 2, label: 'learn.hard' },
    { rating: 3, label: 'learn.good' },
    { rating: 4, label: 'learn.easy' }
];

/** Units with their length in seconds, largest first. */
const UNITS: [Intl.RelativeTimeFormatUnit, number][] = [
    ['year', 365 * 86400],
    ['month', 30 * 86400],
    ['day', 86400],
    ['hour', 3600],
    ['minute', 60]
];

/** "in 10 min" or "in 3 days" for a time in seconds. */
export function inTime(seconds: number): string {
    const words = new Intl.RelativeTimeFormat(locale(), { numeric: 'auto', style: 'short' });
    const [unit, size] = UNITS.find(([, length]) => seconds >= length) ?? UNITS[UNITS.length - 1];
    return words.format(Math.max(1, Math.round(seconds / size)), unit);
}

/** Seconds until the first card is due. */
export function untilNext(cards: LearnCard[]): number {
    return Math.max(0, (Math.min(...cards.map((card) => Date.parse(card.due))) - Date.now()) / 1000);
}

/** The sentence split around the saved word, so the word can be marked. */
export function splitAtWord({ sentence, word }: LearnCard): [before: string, word: string, after: string] {
    const at = sentence.toLowerCase().indexOf(word.toLowerCase());
    if (at < 0) return [sentence, '', ''];
    return [sentence.slice(0, at), sentence.slice(at, at + word.length), sentence.slice(at + word.length)];
}

/** Address of the scene the sentence was saved from. */
export function sceneHref(card: LearnCard): string | null {
    if (!card.media_id) return null;
    const query = new URLSearchParams();
    if (card.episode_id) query.set('ep', card.episode_id);
    if (card.start != null) query.set('t', String(Math.floor(card.start)));
    return `/watch/${encodeURIComponent(card.media_id)}?${query}`;
}

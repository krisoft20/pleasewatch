import { fmtLongDay, parseTime } from '#lib/format.ts';
import { plural, t } from '#lib/i18n.svelte.ts';

/** Sources give a full date or only a year. */
function yearOf(value: string | null): number | null {
    const year = value?.match(/\d{4}/);
    return year ? Number(year[0]) : null;
}

function yearsBetween(birth: string, end: string | null): number | null {
    const from = parseTime(birth);
    const to = end ? parseTime(end) : new Date();
    const first = yearOf(birth);
    const last = end ? yearOf(end) : new Date().getFullYear();
    if (!first || !last) return null;
    const beforeBirthday = from && to && (to.getMonth() - from.getMonth() || to.getDate() - from.getDate()) < 0 ? 1 : 0;
    return last - first - beforeBirthday;
}

function day(value: string): string {
    return /^\d{4}-\d{2}-\d{2}/.test(value) ? fmtLongDay(value) : value;
}

/** "4 March 1920 – 2 June 1986 · 66 years". Empty when no date is known. */
export function lifeLine(birth: string | null, death: string | null): string {
    if (!birth) return death ? t('person.died', { date: day(death) }) : '';
    const years = yearsBetween(birth, death);
    return [
        death ? `${day(birth)} – ${day(death)}` : t('person.born', { date: day(birth) }),
        years !== null && plural('person.years', years)
    ]
        .filter(Boolean)
        .join(' · ');
}

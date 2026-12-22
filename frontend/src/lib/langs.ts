/** Languages known to the player, by every code subtitle files and APIs use for them. */
interface LangRow {
    /** ISO 639-1 */
    iso1: string;
    /** BCP 47 tag for speech synthesis */
    bcp47: string;
    /** other spellings: ISO 639-2/B and /T, English name */
    codes: string[];
}

const LANG_ROWS: LangRow[] = [
    { iso1: 'en', bcp47: 'en-US', codes: ['eng', 'english'] },
    { iso1: 'pl', bcp47: 'pl-PL', codes: ['pol', 'polish'] },
    { iso1: 'de', bcp47: 'de-DE', codes: ['ger', 'deu', 'german'] },
    { iso1: 'es', bcp47: 'es-ES', codes: ['spa', 'spanish'] },
    { iso1: 'fr', bcp47: 'fr-FR', codes: ['fre', 'fra', 'french'] },
    { iso1: 'it', bcp47: 'it-IT', codes: ['ita', 'italian'] },
    { iso1: 'pt', bcp47: 'pt-PT', codes: ['por', 'portuguese'] }
];

function row(code: string | null | undefined): LangRow | undefined {
    const c = (code ?? '').trim().toLowerCase().split(/[-_]/)[0];
    return LANG_ROWS.find((r) => r.iso1 === c || r.codes.includes(c));
}

/** ISO 639-1 code for any spelling of a known language, else null. */
export function iso1Of(code: string | null | undefined): string | null {
    return row(code)?.iso1 ?? null;
}

/** BCP 47 tag for speech synthesis; unknown codes are passed through. */
export function bcp47Of(code: string): string {
    return row(code)?.bcp47 ?? code;
}

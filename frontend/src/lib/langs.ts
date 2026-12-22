/** Languages known to the player, by every code subtitle files and APIs use for them. */
interface LangRow {
    /** ISO 639-1 */
    iso1: string;
    /** BCP 47 tag for speech synthesis */
    bcp47: string;
    /** other spellings: ISO 639-2/B and /T */
    codes: string[];
}

/** The order is the one of the language lists. */
const LANG_ROWS: LangRow[] = [
    { iso1: 'en', bcp47: 'en-US', codes: ['eng'] },
    { iso1: 'pl', bcp47: 'pl-PL', codes: ['pol'] },
    { iso1: 'de', bcp47: 'de-DE', codes: ['ger', 'deu'] },
    { iso1: 'es', bcp47: 'es-ES', codes: ['spa'] },
    { iso1: 'fr', bcp47: 'fr-FR', codes: ['fre', 'fra'] },
    { iso1: 'it', bcp47: 'it-IT', codes: ['ita'] },
    { iso1: 'pt', bcp47: 'pt-PT', codes: ['por'] },
    { iso1: 'nl', bcp47: 'nl-NL', codes: ['dut', 'nld'] },
    { iso1: 'sv', bcp47: 'sv-SE', codes: ['swe'] },
    { iso1: 'tr', bcp47: 'tr-TR', codes: ['tur'] },
    { iso1: 'ru', bcp47: 'ru-RU', codes: ['rus'] },
    { iso1: 'ar', bcp47: 'ar-SA', codes: ['ara'] },
    { iso1: 'ja', bcp47: 'ja-JP', codes: ['jpn', 'jap'] },
    { iso1: 'ko', bcp47: 'ko-KR', codes: ['kor'] },
    { iso1: 'zh', bcp47: 'zh-CN', codes: ['chi', 'zho'] }
];

/** Languages subtitles can be searched and uploaded in. */
export const SUBTITLE_LANGS = LANG_ROWS.map((r) => r.iso1);

const ENGLISH_NAMES = new Intl.DisplayNames('en', { type: 'language' });

function row(code: string | null | undefined): LangRow | undefined {
    const raw = (code ?? '').trim().toLowerCase();
    const c = raw.split(/[-_]/)[0];
    return LANG_ROWS.find((r) => r.iso1 === c || r.codes.includes(c) || englishName(r.iso1).toLowerCase() === raw);
}

/** ISO 639-1 code for any spelling of a known language, else null. */
export function iso1Of(code: string | null | undefined): string | null {
    return row(code)?.iso1 ?? null;
}

/** BCP 47 tag for speech synthesis; unknown codes are passed through. */
export function bcp47Of(code: string): string {
    return row(code)?.bcp47 ?? code;
}

/** Name used in the labels of saved subtitles, the same in every interface language. */
export function englishName(iso1: string): string {
    return ENGLISH_NAMES.of(iso1) ?? iso1;
}

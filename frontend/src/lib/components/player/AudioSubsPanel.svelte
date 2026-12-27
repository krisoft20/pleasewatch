<script lang="ts">
    import FloatPanel from '#lib/components/FloatPanel.svelte';
    import { fmtCount, languageName } from '#lib/format.ts';
    import { t, UI_LANGS } from '#lib/i18n.svelte.ts';
    import { iso1Of, SUBTITLE_LANGS } from '#lib/langs.ts';
    import { learn } from '#lib/learn.svelte.ts';
    import { ask } from '#lib/notices.svelte.ts';
    import type { MediaSubtitle, SubSearchResult } from '#lib/types.ts';
    import { untrack } from 'svelte';
    import Icon from '../Icon.svelte';
    import MoreRows from './MoreRows.svelte';
    import NavRow from './NavRow.svelte';
    import PickRow from './PickRow.svelte';
    import ToggleRow from './ToggleRow.svelte';

    type AudioTrack = { id: string; label: string; language: string; codec?: string };

    const PAGES = {
        tracks: 'player.audio_and_subs',
        search: 'player.search_subtitles',
        upload: 'player.upload_file',
        language: 'player.sub_language'
    };
    /** Sites behind the short names in search results. */
    const SOURCES: Record<string, string> = {
        charlie: 'OpenSubtitles',
        bravo: 'Subf2m',
        india: 'YIFY',
        foxtrot: 'Jimaku',
        juliet: 'Ajatt-Tools',
        ai: 'AI'
    };
    const OFF = -1;
    /** Score from which a result is a good or a fair match. */
    const GOOD = 50;
    const FAIR = 20;

    let {
        isMobile,
        audioTracks,
        selectedAudioIndex,
        selectedSubIndex,
        secondSubIndex,
        subtitles,
        partyMode,
        syncErr,
        syncing,
        subSearchMode = $bindable(),
        subSearchLang = $bindable(),
        subSearchResults = $bindable(),
        subSearching,
        subSearched = $bindable(),
        subDownloading,
        subUploadFile = $bindable(),
        subUploadLabel = $bindable(),
        subUploadLang = $bindable(),
        subUploading,
        aiTranslating,
        aiTranslateErr,
        onClose,
        onSelectAudio,
        onSelectSubtitle,
        onSelectSecondSubtitle,
        onRunSync,
        onDeleteSubtitle,
        onSearch,
        onDownload,
        onAiTranslate,
        onUpload,
        onOpenFile,
        evenSound = null,
        onEvenSound = () => {},
        learnAvailable = false,
        learnReady = false,
        learnMode = false,
        learnAutoPause = false,
        onLearnMode = () => {},
        onLearnAutoPause = () => {}
    }: {
        isMobile: boolean;
        audioTracks: AudioTrack[];
        selectedAudioIndex: number;
        selectedSubIndex: number;
        secondSubIndex: number;
        subtitles: MediaSubtitle[];
        partyMode: boolean;
        syncErr: string | null;
        syncing: string | null;
        subSearchMode: boolean;
        subSearchLang: string;
        subSearchResults: SubSearchResult[];
        subSearching: boolean;
        subSearched: boolean;
        subDownloading: string | null;
        subUploadFile: File | null;
        subUploadLabel: string;
        subUploadLang: string;
        subUploading: boolean;
        aiTranslating: boolean;
        aiTranslateErr: string | null;
        onClose: () => void;
        onSelectAudio: (idx: number) => void;
        onSelectSubtitle: (idx: number) => void;
        onSelectSecondSubtitle: (idx: number) => void;
        onRunSync: (subId: string) => void;
        onDeleteSubtitle: (subId: string, idx: number) => void;
        onSearch: () => void;
        onDownload: (result: SubSearchResult) => void;
        onAiTranslate: () => void;
        onUpload: () => void;
        onOpenFile: () => void;
        /** null where the browser cannot do it */
        evenSound?: boolean | null;
        onEvenSound?: () => void;
        /** a subtitle track is in a language that can be learned */
        learnAvailable?: boolean;
        /** the selected main track is in such a language */
        learnReady?: boolean;
        learnMode?: boolean;
        learnAutoPause?: boolean;
        onLearnMode?: (on: boolean) => void;
        onLearnAutoPause?: (on: boolean) => void;
    } = $props();

    let pickingLang = $state(false);

    const under = $derived<keyof typeof PAGES>(subSearchMode ? 'search' : subUploadFile ? 'upload' : 'tracks');
    const page = $derived(pickingLang ? 'language' : under);
    const langCode = $derived(under === 'upload' ? subUploadLang : subSearchLang);
    const topLangs = $derived(UI_LANGS.includes(langCode) ? UI_LANGS : [...UI_LANGS, langCode]);
    const otherLangs = $derived(SUBTITLE_LANGS.filter((code) => !topLangs.includes(code)));

    let othersOpen = $state(false);
    /** Tracks in other languages that were picked, so they are not folded away. */
    let pinned = $state.raw<string[]>([]);
    const subRows = $derived(
        subtitles.map((sub, idx) => ({ sub, idx, rank: rankOf(sub) })).sort((a, b) => a.rank - b.rank || a.idx - b.idx)
    );
    const folded = $derived(subRows.filter((row) => row.rank === UI_LANGS.length && !pinned.includes(row.sub.id)));
    /** A list without the first languages, or with one more track, is short enough to show whole. */
    const folds = $derived(folded.length > 1 && folded.length < subRows.length);
    const topRows = $derived(folds ? subRows.filter((row) => !folded.includes(row)) : subRows);

    /** Only while the rest is folded, so a picked row does not jump away from the pointer. */
    $effect(() => {
        if (othersOpen) return;
        const picked = [selectedSubIndex, secondSubIndex].flatMap((idx) => subtitles[idx]?.id ?? []);
        untrack(() => (pinned = [...new Set([...pinned, ...picked])]));
    });
    const learnLangNames = $derived((learn.status?.langs ?? []).map(languageName).join(', '));

    /** Place of the language among the first ones. Some files name it only in the label. */
    function rankOf(sub: MediaSubtitle) {
        const at = UI_LANGS.indexOf(iso1Of(sub.language) ?? iso1Of(splitLabel(sub.label).name) ?? '');
        return at < 0 ? UI_LANGS.length : at;
    }

    function splitLabel(raw: string | null | undefined) {
        const [, name, note = ''] = /^([^(]*?)\s*(\([^)]*\))?\s*$/.exec(raw ?? '') ?? [];
        return { name, note };
    }

    /** "Polish (SDH)" becomes "polski (SDH)". Labels that are not a language name are kept. */
    function trackLabel(raw: string | null | undefined, language: string | null | undefined, fallback: string) {
        const { name, note } = splitLabel(raw);
        const known = iso1Of(name);
        if (raw && name && !known && !/^(unknown|und|undefined)$/i.test(name)) return raw;
        const code = known ?? iso1Of(language);
        return [code ? languageName(code) : fallback, note].filter(Boolean).join(' ');
    }

    function back() {
        if (pickingLang) pickingLang = false;
        else if (subSearchMode) subSearchMode = false;
        else subUploadFile = null;
    }

    function startSearch() {
        subSearchMode = true;
        subSearched = false;
        subSearchResults = [];
        onSearch();
    }

    function pickLang(code: string) {
        pickingLang = false;
        if (under === 'upload') {
            subUploadLang = code;
            return;
        }
        subSearchLang = code;
        onSearch();
    }

    async function remove(sub: MediaSubtitle, idx: number, label: string) {
        const agreed = await ask({
            title: t('player.sub_delete_confirm', { name: label }),
            action: t('common.delete'),
            danger: true
        });
        if (agreed) onDeleteSubtitle(sub.id, idx);
    }

    function levelOf(score: number) {
        return score >= GOOD ? 'good' : score >= FAIR ? 'fair' : 'poor';
    }

    function resultNote(result: SubSearchResult) {
        return [
            SOURCES[(result.source ?? '').toLowerCase()] ?? result.source,
            result.format?.toUpperCase(),
            result.hearing_impaired && t('player.sub_hi'),
            !!result.downloads && t('player.sub_downloads', { n: fmtCount(result.downloads) })
        ]
            .filter(Boolean)
            .join(' · ');
    }
</script>

{#snippet languages(codes: string[])}
    {#each codes as code (code)}
        <PickRow label={languageName(code)} picked={code === langCode} onPick={() => pickLang(code)} />
    {/each}
{/snippet}

{#snippet subRow({ sub, idx }: (typeof subRows)[number])}
    {@const label = trackLabel(sub.label, sub.language, t('player.subtitle_n', { n: idx + 1 }))}
    <PickRow {label} picked={selectedSubIndex === idx} onPick={() => onSelectSubtitle(idx)}>
        {#if selectedSubIndex !== idx}
            <button
                class="pw-mini second"
                aria-pressed={secondSubIndex === idx}
                aria-label={t('player.second_subtitle')}
                title={t('player.second_subtitle')}
                onclick={() => onSelectSecondSubtitle(idx)}>2</button
            >
        {/if}
        {#if !partyMode}
            <button
                class="pw-mini"
                disabled={!!syncing}
                aria-label={t('player.sub_sync')}
                title={t('player.sub_sync')}
                onclick={() => onRunSync(sub.id)}
            >
                <Icon name="sync" class="w-[17px] h-[17px] {syncing === sub.id ? 'animate-spin' : ''}" />
            </button>
            <button
                class="pw-mini is-danger"
                aria-label={t('common.delete')}
                title={t('common.delete')}
                onclick={() => remove(sub, idx, label)}
            >
                <Icon name="trash" class="w-[17px] h-[17px]" />
            </button>
        {/if}
    </PickRow>
{/snippet}

{#snippet tracks()}
    {#if audioTracks.length > 1 || evenSound !== null}
        <section class="pw-opt-group" style:--tone="var(--pw-group)">
            <h3><i><Icon name="headphones" class="w-[18px] h-[18px]" /></i>{t('player.audio')}</h3>
            {#if audioTracks.length > 1}
                {#each audioTracks as track, idx (idx)}
                    <PickRow
                        label={trackLabel(track.label, track.language, t('player.audio_n', { n: idx + 1 }))}
                        picked={selectedAudioIndex === idx}
                        onPick={() => onSelectAudio(idx)}
                    />
                {/each}
            {/if}
            {#if evenSound !== null}
                <ToggleRow
                    icon="volume-high"
                    label={t('player.even_sound')}
                    desc={t('player.even_sound_desc')}
                    value={evenSound}
                    onChange={onEvenSound}
                />
            {/if}
        </section>
    {/if}
    <section class="pw-opt-group" style:--tone="var(--pw-loading)">
        <h3><i><Icon name="subs" class="w-[18px] h-[18px]" /></i>{t('player.subtitles')}</h3>
        <PickRow label={t('player.off')} picked={selectedSubIndex === OFF} onPick={() => onSelectSubtitle(OFF)} />
        {#each topRows as row (row.sub.id)}{@render subRow(row)}{/each}
        {#if folds}
            <MoreRows icon="globe" label={t('player.other_langs')} count={folded.length} bind:open={othersOpen}>
                {#each folded as row (row.sub.id)}{@render subRow(row)}{/each}
            </MoreRows>
        {/if}
        {#if subtitles.length === 0}<p class="pw-opt-note">{t('player.no_subtitles_available')}</p>{/if}
        {#if syncErr && !partyMode}<p class="pw-opt-note bad" role="alert">{t('player.sub_sync_failed')}</p>{/if}
    </section>
    {#if learnAvailable}
        <hr />
        <ToggleRow
            icon="cards"
            label={t('learn.mode')}
            desc={learnReady ? t('learn.mode_desc') : t('learn.pick_track', { langs: learnLangNames })}
            value={learnMode}
            onChange={() => onLearnMode(!learnMode)}
        />
        {#if learnMode && learnReady}
            <ToggleRow
                icon="pause"
                label={t('learn.auto_pause')}
                desc={t('learn.auto_pause_desc')}
                value={learnAutoPause}
                onChange={() => onLearnAutoPause(!learnAutoPause)}
            />
            <p class="pw-opt-note">
                {#if !isMobile}{t('learn.keys')}<br />{/if}
                <a href="/learn">{t('learn.review_link')}</a>
            </p>
        {/if}
    {/if}
{/snippet}

{#snippet search()}
    <NavRow
        icon="globe"
        label={t('player.sub_language')}
        value={languageName(subSearchLang)}
        onClick={() => (pickingLang = true)}
    />
    {#if subSearching}
        <p class="pw-opt-note">{t('player.sub_searching')}</p>
    {:else if subSearchResults.length > 0}
        {#each subSearchResults as result, i (result.url)}
            <button class="pw-opt result" disabled={!!subDownloading} onclick={() => onDownload(result)}>
                <i class="pw-opt-lead" title={t('player.sub_match', { n: result.score })}
                    ><i class={levelOf(result.score)}></i></i
                >
                <span>
                    <b>{result.release || t('player.sub_no_name')}</b>
                    <small>
                        {#if i === 0}<mark>{t('player.sub_best')}</mark>{/if}
                        {resultNote(result)}
                    </small>
                </span>
                <Icon
                    name={subDownloading === result.url ? 'spinner' : 'download'}
                    class="w-[18px] h-[18px] {subDownloading === result.url ? 'animate-spin' : ''}"
                />
            </button>
        {/each}
    {:else if subSearched}
        <p class="pw-opt-note">{t('player.sub_none', { lang: languageName(subSearchLang) })}</p>
        <NavRow
            icon="translate"
            label={aiTranslating ? t('player.sub_translating') : t('player.sub_translate')}
            leads={false}
            onClick={onAiTranslate}
        />
        {#if aiTranslateErr}<p class="pw-opt-note bad" role="alert">{t('player.sub_translate_failed')}</p>{/if}
    {/if}
{/snippet}

{#snippet upload()}
    <p class="pw-opt-note file">{subUploadFile?.name}</p>
    <NavRow
        icon="globe"
        label={t('player.sub_language')}
        value={languageName(subUploadLang)}
        onClick={() => (pickingLang = true)}
    />
    <label class="pw-field">
        <span>{t('player.sub_label')}</span>
        <input type="text" bind:value={subUploadLabel} />
    </label>
{/snippet}

{#snippet footer()}
    {#if page === 'upload'}
        <button class="pw-btn is-go" disabled={subUploading} onclick={onUpload}>
            {subUploading ? t('player.sub_uploading') : t('buttons.upload')}
        </button>
        <button class="pw-btn" onclick={back}>{t('common.cancel')}</button>
    {:else}
        <button class="pw-btn" onclick={startSearch}>
            <Icon name="search" class="w-[17px] h-[17px]" />{t('player.search_subtitles')}
        </button>
        <button class="pw-btn" onclick={onOpenFile}>
            <Icon name="upload" class="w-[17px] h-[17px]" />{t('player.upload_file')}
        </button>
    {/if}
{/snippet}

<FloatPanel
    title={t(PAGES[page])}
    place="bottom"
    rows
    sheet={isMobile}
    onBack={page === 'tracks' ? undefined : back}
    {onClose}
    footer={!partyMode && (page === 'tracks' || page === 'upload') ? footer : undefined}
>
    {#if page === 'language'}
        {@render languages(topLangs)}
        <MoreRows icon="globe" label={t('player.other_langs')} count={otherLangs.length}>
            {@render languages(otherLangs)}
        </MoreRows>
    {:else if page === 'search'}
        {@render search()}
    {:else if page === 'upload'}
        {@render upload()}
    {:else}
        {@render tracks()}
    {/if}
</FloatPanel>

<style>
    hr {
        height: 1px;
        margin: 6px 10px;
        border: 0;
        background: var(--pw-line);
    }
    .second {
        font: inherit;
        font-size: 13px;
        font-weight: 650;
    }
    .second[aria-pressed='true'] {
        background: var(--pw-accent);
        color: var(--pw-on-accent);
    }
    .pw-mini:disabled {
        opacity: 0.5;
        cursor: default;
    }
    .bad {
        color: var(--pw-danger);
    }
    a {
        color: var(--pw-accent);
    }
    .result b {
        overflow-wrap: anywhere;
        font-size: 13.5px;
        line-height: 1.35;
        white-space: normal;
    }
    .pw-opt-lead > i {
        width: 9px;
        height: 9px;
        border-radius: 50%;
        background: var(--pw-fg-faint);
    }
    .pw-opt-lead > .good {
        background: var(--pw-ok);
    }
    .pw-opt-lead > .fair {
        background: var(--pw-star);
    }
    mark {
        margin-right: 4px;
        background: none;
        color: var(--pw-ok);
        font-weight: 600;
    }
    .file {
        overflow-wrap: anywhere;
        color: var(--pw-fg);
    }
    .pw-field {
        padding: 8px 10px;
    }
    .pw-btn {
        font-size: 13.5px;
    }
</style>

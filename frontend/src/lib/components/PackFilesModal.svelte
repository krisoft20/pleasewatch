<script lang="ts">
    import { onMount } from 'svelte';
    import { api, type PackFile } from '#lib/api.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { tellError } from '#lib/notices.svelte.ts';
    import Dialog from './Dialog.svelte';
    import EmptyState from './EmptyState.svelte';

    let { downloadId, title, onClose }: { downloadId: string; title: string; onClose: () => void } = $props();

    let files = $state<PackFile[] | null>(null);
    let failed = $state(false);
    /** The end of a range picked with Shift. */
    let last = -1;

    onMount(async () => {
        try {
            files = await api.packFiles(downloadId);
        } catch (e) {
            failed = true;
            console.error('[pack] files could not be loaded', e);
        }
    });

    const seasons = $derived([...Map.groupBy(files ?? [], (file) => file.season)]);
    const wanted = $derived((files ?? []).filter((file) => file.wanted).length);

    async function toggle(at: number, range: boolean) {
        if (!files) return;
        const want = !files[at].wanted;
        const from = range && last >= 0 ? last : at;
        last = at;
        for (const file of files.slice(Math.min(from, at), Math.max(from, at) + 1)) {
            if (file.wanted === want) continue;
            file.wanted = want;
            try {
                await api.setPackFile(downloadId, file.index, want);
            } catch (e) {
                file.wanted = !want;
                tellError(e, t('common.save_failed'));
                return;
            }
        }
    }
</script>

<Dialog title={t('pack.title')} width={640} {onClose}>
    <p class="pw-cut">{title}</p>
    {#if failed}
        <EmptyState icon="warning" title={t('media.error.load')} />
    {:else if !files}
        <EmptyState loading />
    {:else if files.length === 0}
        <EmptyState icon="episodes" title={t('pack.none')} />
    {:else}
        <p>{t('pack.hint')} <span class="range">{t('pack.range')}</span></p>
        {#each seasons as [season, list] (season)}
            {#if seasons.length > 1}<h3>{t('player.season_n', { n: season })}</h3>{/if}
            <div class="grid" role="group" aria-label={t('player.season_n', { n: season })}>
                {#each list as file (file.index)}
                    <button
                        class:on={file.wanted}
                        aria-pressed={file.wanted}
                        title={file.name}
                        aria-label={t('player.episode_n', { n: file.episode })}
                        onclick={(e) => toggle(files!.indexOf(file), e.shiftKey)}
                    >
                        {file.episode}
                    </button>
                {/each}
            </div>
        {/each}
        <p class="count" aria-live="polite">{t('pack.count', { n: wanted, all: files.length })}</p>
    {/if}
</Dialog>

<style>
    p {
        margin: 0 0 14px;
        color: var(--pw-fg-dim);
        font-size: 14.5px;
        line-height: 1.5;
    }
    .count {
        margin: 16px 0 0;
        color: var(--pw-fg);
        font-weight: 500;
    }
    h3 {
        margin: 18px 0 8px;
        font-size: 15px;
        font-weight: 600;
    }
    .grid {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(40px, 1fr));
        gap: 6px;
    }
    button {
        height: 44px;
        padding: 0;
        border: 0;
        border-radius: 9px;
        background: var(--pw-bg);
        color: var(--pw-fg-faint);
        font: inherit;
        font-size: 14.5px;
        font-weight: 500;
        text-decoration: line-through;
        cursor: pointer;
        transition: background var(--pw-fast);
    }
    button.on {
        background: color-mix(in oklab, var(--pw-accent) 22%, var(--pw-bg));
        color: var(--pw-fg);
        text-decoration: none;
    }
    button:hover {
        background: var(--pw-up3);
    }
    button:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: 2px;
    }
    @media (pointer: coarse) {
        .range {
            display: none;
        }
    }
</style>

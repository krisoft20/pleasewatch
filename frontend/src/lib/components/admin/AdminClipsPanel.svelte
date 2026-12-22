<script lang="ts">
    import { onMount } from 'svelte';
    import { api, type ClipInfo } from '#lib/api.ts';
    import CopyButton from '#lib/components/CopyButton.svelte';
    import EmptyState from '#lib/components/EmptyState.svelte';
    import Icon from '#lib/components/Icon.svelte';
    import { fmtSeconds } from '#lib/duration.ts';
    import { fmtBytes, fmtDateTime } from '#lib/format.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { ask, tellError } from '#lib/notices.svelte.ts';
    import { refresher } from '#lib/refresher.svelte.ts';

    let clips = $state<ClipInfo[]>([]);
    let loading = $state(true);

    async function load() {
        try {
            clips = await api.listClips();
        } catch (e) {
            tellError(e, t('common.load_failed'));
        } finally {
            loading = false;
        }
    }

    onMount(load);
    $effect(() => refresher.onRefresh(load));

    async function remove(clip: ClipInfo) {
        const agreed = await ask({
            title: t('admin.clips.delete_confirm'),
            body: t('admin.clips.delete_confirm.body'),
            action: t('common.delete'),
            danger: true
        });
        if (!agreed) return;
        try {
            await api.deleteClip(clip.id);
            clips = clips.filter((other) => other.id !== clip.id);
        } catch (e) {
            tellError(e, t('common.save_failed'));
        }
    }

    function factsOf(clip: ClipInfo): string {
        return [
            fmtSeconds(clip.end_sec - clip.start_sec),
            clip.file_size && fmtBytes(clip.file_size),
            clip.subtitle_id && t('admin.clips.subs')
        ]
            .filter(Boolean)
            .join(' · ');
    }
</script>

{#if loading}
    <EmptyState loading />
{:else if clips.length === 0}
    <EmptyState icon="scissors" title={t('admin.clips.none')} body={t('admin.clips.none.body')} />
{:else}
    <ul>
        {#each clips as clip (clip.id)}
            <li>
                <video src="/api/clips/{clip.id}" controls preload="metadata"><track kind="captions" /></video>
                <div>
                    <span>
                        <b class="pw-cut">{factsOf(clip)}</b>
                        <small class="pw-cut">{fmtDateTime(clip.created_at)}</small>
                    </span>
                    <CopyButton text="{location.origin}/clip/{clip.id}" label={t('admin.clips.copy')} />
                    <button
                        class="pw-mini is-danger"
                        onclick={() => remove(clip)}
                        aria-label={t('common.delete')}
                        title={t('common.delete')}
                    >
                        <Icon name="trash" class="w-[18px] h-[18px]" />
                    </button>
                </div>
            </li>
        {/each}
    </ul>
{/if}

<style>
    ul {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(min(100%, 280px), 1fr));
        gap: 12px;
        margin: 0;
        padding: 0;
        list-style: none;
    }
    li {
        overflow: hidden;
        border-radius: 10px;
        background: var(--pw-up);
    }
    video {
        display: block;
        width: 100%;
        aspect-ratio: 16 / 9;
        background: #000;
    }
    div {
        display: flex;
        align-items: center;
        gap: 2px;
        padding: 8px 8px 8px 14px;
    }
    span {
        flex: 1;
        min-width: 0;
        font-size: 13.5px;
        line-height: 1.4;
    }
    b {
        font-weight: 600;
    }
    small {
        color: var(--pw-fg-dim);
        font-size: 12.5px;
    }
</style>

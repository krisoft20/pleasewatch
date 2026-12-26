<script lang="ts">
    import { fly } from 'svelte/transition';
    import CopyButton from '#lib/components/CopyButton.svelte';
    import { fmtClock } from '#lib/duration.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import { MOTION } from '#lib/motion.ts';
    import Icon from '../Icon.svelte';
    import Switch from '../Switch.svelte';

    /** Seconds one click moves an end of the clip, also its shortest length. */
    const STEP = 1;

    let {
        clipStart = $bindable(),
        clipEnd = $bindable(),
        subsOn = $bindable(),
        subsLabel,
        clipUrl,
        currentTime,
        duration,
        clipCreating,
        failed,
        onExit,
        onCreate
    }: {
        clipStart: number;
        clipEnd: number;
        subsOn: boolean;
        /** Name of the subtitles on the screen, empty without subtitles. */
        subsLabel: string;
        /** Address of the finished clip, empty until it is made. */
        clipUrl: string;
        currentTime: number;
        duration: number;
        clipCreating: boolean;
        failed: boolean;
        onExit: () => void;
        onCreate: () => void;
    } = $props();

    const setStart = (time: number) => (clipStart = Math.max(0, Math.min(clipEnd - STEP, time)));
    const setEnd = (time: number) => (clipEnd = Math.min(duration, Math.max(clipStart + STEP, time)));
</script>

{#snippet end(name: string, value: number, set: (time: number) => void)}
    <div class="end" role="group" aria-label={name}>
        <span>{name}</span>
        <button class="pw-mini" onclick={() => set(value - STEP)} aria-label={t('player.clip_earlier')}>−</button>
        <button class="time" onclick={() => set(currentTime)} title={t('player.clip_here')}>{fmtClock(value)}</button>
        <button class="pw-mini" onclick={() => set(value + STEP)} aria-label={t('player.clip_later')}>+</button>
    </div>
{/snippet}

<div
    class="clip"
    role="dialog"
    aria-label={t('player.create_clip')}
    transition:fly={{ y: -MOTION.rise, duration: MOTION.medium }}
>
    {#if clipUrl}
        <Icon name="scissors" class="w-[18px] h-[18px]" />
        <code>{clipUrl}</code>
        <CopyButton text={clipUrl} />
    {:else}
        {@render end(t('player.clip_from'), clipStart, setStart)}
        {@render end(t('player.clip_to'), clipEnd, setEnd)}
        {#if subsLabel}
            <button
                class="subs"
                role="switch"
                aria-checked={subsOn}
                title={subsLabel}
                onclick={() => (subsOn = !subsOn)}
            >
                {t('player.subtitles')}<Switch on={subsOn} />
            </button>
        {/if}
        <button class="pw-btn is-go" disabled={clipCreating || clipEnd <= clipStart} onclick={onCreate}>
            {clipCreating ? t('player.clip_making') : t('player.clip_make', { time: fmtClock(clipEnd - clipStart) })}
        </button>
    {/if}
    <button class="pw-mini" onclick={onExit} aria-label={t('common.close')} title={t('common.close')}>
        <Icon name="close" class="w-[17px] h-[17px]" strokeWidth={2} />
    </button>
    {#if failed}<p role="alert">{t('player.clip_failed')}</p>{/if}
</div>

<style>
    .clip {
        position: absolute;
        z-index: 55;
        top: calc(84px + env(safe-area-inset-top));
        left: 50%;
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        justify-content: center;
        gap: 10px 14px;
        width: max-content;
        max-width: calc(100% - 24px);
        padding: 10px 12px 10px 16px;
        border-radius: 14px;
        background: var(--pw-bg);
        box-shadow:
            0 0 0 1px var(--pw-line),
            0 24px 60px -18px rgb(0 0 0 / 0.6);
        color: var(--pw-fg);
        translate: -50% 0;
    }
    .end {
        display: flex;
        align-items: center;
        gap: 2px;
    }
    .end span {
        margin-right: 4px;
        color: var(--pw-fg-dim);
        font-size: 13.5px;
    }
    .end .pw-mini {
        font: inherit;
        font-size: 17px;
    }
    .time {
        min-width: 62px;
        height: 34px;
        padding: 0 8px;
        border: 0;
        border-radius: 8px;
        background: var(--pw-up2);
        color: var(--pw-fg);
        font: inherit;
        font-size: 14px;
        font-weight: 600;
        font-variant-numeric: tabular-nums;
        cursor: pointer;
    }
    .time:hover {
        background: var(--pw-up3);
    }
    .subs {
        display: flex;
        align-items: center;
        gap: 8px;
        height: 34px;
        padding: 0 4px;
        border: 0;
        background: none;
        color: var(--pw-fg-dim);
        font: inherit;
        font-size: 13.5px;
        cursor: pointer;
    }
    .subs[aria-checked='true'] {
        color: var(--pw-fg);
    }
    .pw-btn {
        height: 36px;
    }
    code {
        max-width: 340px;
        overflow: hidden;
        font-size: 13px;
        text-overflow: ellipsis;
        white-space: nowrap;
    }
    p {
        width: 100%;
        margin: 0;
        color: var(--pw-danger);
        font-size: 13.5px;
        text-align: center;
    }
    @media (max-width: 640px) {
        .end {
            justify-content: center;
            width: 100%;
        }
        .end span {
            width: 24px;
        }
    }
</style>

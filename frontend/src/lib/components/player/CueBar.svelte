<script lang="ts">
    import type { Snippet } from 'svelte';
    import { fade, fly } from 'svelte/transition';
    import { t } from '#lib/i18n.svelte.ts';
    import { MOTION } from '#lib/motion.ts';
    import Icon from '../Icon.svelte';

    let { onDismiss, children }: { onDismiss?: () => void; children: Snippet } = $props();
</script>

<!-- Buttons above the timeline: skip the intro, skip the credits, next episode -->
<div class="cues" in:fly={{ y: MOTION.rise * 2, duration: MOTION.medium }} out:fade={{ duration: MOTION.medium }}>
    {@render children()}
    {#if onDismiss}
        <button class="close" onclick={onDismiss} aria-label={t('common.close')} title={t('common.close')}>
            <Icon name="close" class="w-[18px] h-[18px]" strokeWidth={2.2} />
        </button>
    {/if}
</div>

<style>
    .cues {
        position: absolute;
        z-index: 30;
        right: 32px;
        bottom: 124px;
        display: flex;
        align-items: center;
        gap: 8px;
    }
    .close {
        display: grid;
        width: 46px;
        height: 46px;
        place-items: center;
        border: 0;
        border-radius: 10px;
        background: rgb(16 18 20 / 0.78);
        color: var(--pw-fg-soft);
        cursor: pointer;
    }
    .close:hover {
        background: rgb(32 35 39 / 0.92);
        color: var(--pw-fg);
    }
    @media (max-width: 640px) {
        .cues {
            right: 16px;
            bottom: 116px;
        }
    }
</style>

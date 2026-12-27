<script lang="ts">
    import EmptyState from '#lib/components/EmptyState.svelte';
    import { t } from '#lib/i18n.svelte.ts';
    import PlayerRing from './PlayerRing.svelte';

    let { error = '', onBack }: { error?: string; onBack: () => void } = $props();
</script>

<div>
    {#if error}
        <EmptyState icon="film" title={error}>
            <button class="pw-btn" onclick={onBack}>{t('common.back')}</button>
        </EmptyState>
    {:else}
        <PlayerRing />
    {/if}
</div>

<style>
    div {
        position: fixed;
        z-index: var(--pw-z-screen);
        inset: 0;
        display: grid;
        place-items: center;
        background: #000;
    }
</style>

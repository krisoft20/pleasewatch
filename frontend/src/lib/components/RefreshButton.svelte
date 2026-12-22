<script lang="ts">
    import { t } from '#lib/i18n.svelte.ts';
    import { refresher } from '#lib/refresher.svelte.ts';
    import Icon from './Icon.svelte';

    let turning = $state(false);

    function refresh() {
        turning = true;
        void refresher.run();
    }

    /** The arrow stops only after a full turn. */
    function turned() {
        if (!refresher.busy) turning = false;
    }
</script>

<button class:turning onclick={refresh} aria-busy={turning} aria-label={t('nav.refresh')} title={t('nav.refresh')}>
    <span onanimationiteration={turned}><Icon name="refresh" class="w-[18px] h-[18px]" /></span>
</button>

<style>
    button {
        display: grid;
        flex: none;
        width: 32px;
        height: 32px;
        padding: 0;
        place-items: center;
        border: 0;
        border-radius: 8px;
        background: none;
        color: var(--pw-fg-dim);
        cursor: pointer;
        transition:
            background var(--pw-fast),
            color var(--pw-fast);
    }
    button:hover,
    .turning {
        background: var(--pw-up);
        color: #fff;
    }
    .turning {
        color: var(--pw-accent);
    }
    button:focus-visible {
        outline: 2px solid var(--pw-accent);
    }
    span {
        display: grid;
        transition: rotate var(--pw-slow) var(--pw-ease);
    }
    button:hover:not(.turning) span {
        rotate: 45deg;
    }
    .turning span {
        animation: turn 0.75s cubic-bezier(0.45, 0.1, 0.35, 1) infinite;
    }
    @keyframes turn {
        to {
            rotate: 360deg;
        }
    }
    @media (prefers-reduced-motion: reduce) {
        .turning span {
            animation-name: blink;
        }
    }
    @keyframes blink {
        50% {
            opacity: 0.4;
        }
    }
</style>

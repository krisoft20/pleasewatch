<script lang="ts">
    import type { CollectionItem } from '#lib/api.ts';
    import Icon from '#lib/components/Icon.svelte';
    import { t } from '#lib/i18n.svelte.ts';

    /** Puts a finished title in the display case or takes it out. */
    let { item, busy, onPin }: { item: CollectionItem; busy: boolean; onPin: (item: CollectionItem) => void } =
        $props();

    const label = $derived(item.showcased ? t('collection.showcase.remove') : t('collection.showcase.add'));
</script>

<button
    class="pin"
    class:on={item.showcased}
    aria-pressed={item.showcased}
    disabled={busy}
    onclick={() => onPin(item)}
    aria-label={label}
    title={label}
>
    <Icon name="trophy" class="w-4 h-4" solid />
</button>

<style>
    .pin {
        position: absolute;
        z-index: 2;
        top: 8px;
        right: 8px;
        display: grid;
        width: 32px;
        height: 32px;
        padding: 0;
        place-items: center;
        border: 0;
        border-radius: 8px;
        background: rgb(17 18 20 / 0.78);
        color: #fff;
        cursor: pointer;
        opacity: 0;
        transition:
            opacity var(--pw-fast),
            scale var(--pw-medium) var(--pw-ease),
            color var(--pw-fast);
    }
    .on {
        color: var(--pw-star);
    }
    .pin:hover {
        color: var(--pw-star);
        scale: 1.1;
    }
    :global(:hover) > .pin,
    .pin:focus-visible {
        opacity: 1;
    }
    .pin:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: 2px;
    }
    @media (hover: none) {
        .pin {
            opacity: 1;
        }
    }
</style>

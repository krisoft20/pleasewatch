<script lang="ts">
    import type { Snippet } from 'svelte';
    import { t } from '#lib/i18n.svelte.ts';
    import Icon from './Icon.svelte';

    let {
        children,
        class: klass = '',
        tabs = false,
        label,
        row = $bindable()
    }: {
        children: Snippet;
        class?: string;
        /** One line of buttons instead of a shelf: low arrows, visible all the time. */
        tabs?: boolean;
        label?: string;
        row?: HTMLDivElement;
    } = $props();

    /** Part of the visible width moved by one arrow click. */
    const STEP = 0.85;
    /** Leftover pixels that still count as the end of the row. */
    const EDGE_PX = 8;

    let canL = $state(false);
    let canR = $state(false);

    function update() {
        if (!row) return;
        const { scrollLeft, scrollWidth, clientWidth } = row;
        canL = scrollLeft > EDGE_PX;
        canR = scrollLeft + clientWidth < scrollWidth - EDGE_PX;
    }

    function move(direction: number) {
        row?.scrollBy({ left: row.clientWidth * STEP * direction, behavior: 'smooth' });
    }

    $effect(() => {
        if (!row) return;
        const resized = new ResizeObserver(update);
        const changed = new MutationObserver(update);
        resized.observe(row);
        changed.observe(row, { childList: true });
        update();
        return () => {
            resized.disconnect();
            changed.disconnect();
        };
    });
</script>

<div class="pw-scroller" class:is-tabs={tabs}>
    <div class="pw-shelf-fade pw-shelf-fade-left" class:is-visible={canL}></div>
    <div class="pw-shelf-fade pw-shelf-fade-right" class:is-visible={canR}></div>
    <button
        class="pw-shelf-arrow pw-shelf-arrow-left"
        class:is-enabled={canL}
        tabindex={canL ? 0 : -1}
        onclick={() => move(-1)}
        aria-label={t('nav.scroll_left')}
    >
        <Icon name="chevron-left" class="w-3.5 h-3.5" strokeWidth={2.4} />
    </button>
    <button
        class="pw-shelf-arrow pw-shelf-arrow-right"
        class:is-enabled={canR}
        tabindex={canR ? 0 : -1}
        onclick={() => move(1)}
        aria-label={t('nav.scroll_right')}
    >
        <Icon name="chevron-right" class="w-3.5 h-3.5" strokeWidth={2.4} />
    </button>
    <div
        class="{tabs ? '' : 'pw-row-scroll'} {klass}"
        bind:this={row}
        onscroll={update}
        role={label ? 'group' : undefined}
        aria-label={label}
    >
        {@render children()}
    </div>
</div>

<script lang="ts" module>
    export type ReadingItem = {
        key: string;
        /** Page about the title. */
        href: string;
        /** Reader, opened at the last place. */
        readHref: string;
        title: string;
        cover: string | null | undefined;
        /** Lines under the title. */
        lines: (string | null | undefined)[];
        pct: number;
    };
</script>

<script lang="ts">
    import { t } from '#lib/i18n.svelte.ts';
    import Cover from './Cover.svelte';
    import Icon from './Icon.svelte';

    let { title, items }: { title: string; items: ReadingItem[] } = $props();

    const FIRST = 6;
    let all = $state(false);
    const shown = $derived(all ? items : items.slice(0, FIRST));
</script>

{#if items.length > 0}
    <section class="pw-shelf">
        <div class="pw-row-head">
            <h2 class="pw-h2">{title}</h2>
            {#if items.length > FIRST}
                <button class="pw-chip" onclick={() => (all = !all)}>
                    {all ? t('shelf.less') : t('shelf.more', { n: items.length - FIRST })}
                </button>
            {/if}
        </div>
        <ul>
            {#each shown as item (item.key)}
                <li>
                    <a class="go" href={item.readHref}>
                        <Cover src={item.cover} icon="book" eager />
                        <span class="text">
                            <b class="pw-cut">{item.title}</b>
                            {#each item.lines.filter(Boolean) as line (line)}<small class="pw-cut">{line}</small>{/each}
                            <span class="bar"><i style:width="{item.pct}%"></i></span>
                        </span>
                    </a>
                    <a
                        class="info"
                        href={item.href}
                        aria-label={t('shelf.details', { title: item.title })}
                        title={t('shelf.details', { title: item.title })}
                    >
                        <Icon name="info" class="w-[18px] h-[18px]" />
                    </a>
                </li>
            {/each}
        </ul>
    </section>
{/if}

<style>
    ul {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(min(100%, 300px), 1fr));
        gap: 10px;
        margin: 0;
        padding: 0;
        list-style: none;
    }
    li {
        display: flex;
        align-items: center;
        min-width: 0;
        padding-right: 8px;
        border-radius: 8px;
        background: var(--pw-up);
        transition: background var(--pw-fast);
    }
    li:hover {
        background: var(--pw-up2);
    }
    .go {
        display: grid;
        grid-template-columns: 54px minmax(0, 1fr);
        align-items: center;
        flex: 1;
        gap: 14px;
        min-width: 0;
        padding: 8px;
        border-radius: 8px;
        color: inherit;
        text-decoration: none;
    }
    .text {
        min-width: 0;
        font-size: 14px;
        line-height: 1.4;
    }
    b {
        font-weight: 600;
    }
    small {
        color: var(--pw-fg-dim);
        font-size: 12.5px;
        font-variant-numeric: tabular-nums;
    }
    .bar {
        display: block;
        height: 5px;
        margin-top: 8px;
        overflow: hidden;
        border-radius: 3px;
        background: var(--pw-up3);
    }
    .bar i {
        display: block;
        height: 100%;
        border-radius: inherit;
        background: var(--pw-accent);
    }
    .info {
        display: grid;
        flex: none;
        width: 34px;
        height: 34px;
        place-items: center;
        border-radius: 7px;
        color: var(--pw-fg-faint);
    }
    .info:hover {
        background: var(--pw-up3);
        color: var(--pw-fg);
    }
    a:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: -2px;
    }
</style>

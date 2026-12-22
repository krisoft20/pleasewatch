<script lang="ts" module>
    export type TocItem = { href: string; label: string; depth: number };

    /** Address of the file, without the place inside it. */
    export const fileOf = (href: string) => href.split('#')[0];
</script>

<script lang="ts">
    import type { BookMark } from '#lib/api.ts';
    import ChipGroup from '#lib/components/ChipGroup.svelte';
    import Icon from '#lib/components/Icon.svelte';
    import { t } from '#lib/i18n.svelte.ts';
    import { DEFAULT_HIGHLIGHT, HIGHLIGHTS } from '#lib/reader.ts';

    let {
        toc,
        current,
        marks,
        onOpen,
        onDelete
    }: {
        toc: TocItem[];
        current: string;
        marks: BookMark[];
        onOpen: (place: string) => void;
        onDelete: (mark: BookMark) => void;
    } = $props();

    let tab = $state<'chapters' | 'marks'>('chapters');

    function reveal(node: HTMLElement, active: boolean) {
        if (active) node.scrollIntoView({ block: 'center' });
    }
</script>

<ChipGroup
    bind:value={tab}
    label={t('reader.contents')}
    options={[
        { value: 'chapters', label: t('reader.chapters'), count: toc.length },
        { value: 'marks', label: t('reader.marks'), count: marks.length }
    ]}
/>
{#if tab === 'chapters'}
    <ul>
        {#each toc as item, i (i)}
            {@const active = fileOf(item.href) === current}
            <li use:reveal={active}>
                <button
                    class="chapter pw-cut"
                    aria-current={active || undefined}
                    style:--depth={item.depth}
                    onclick={() => onOpen(item.href)}
                >
                    {item.label}
                </button>
            </li>
        {/each}
    </ul>
{:else if marks.length === 0}
    <p>{t('reader.marks.empty')}</p>
{:else}
    <ul>
        {#each marks as mark (mark.id)}
            <li>
                <button class="mark" onclick={() => onOpen(mark.cfi)}>
                    {#if mark.kind === 'bookmark'}
                        <Icon name="bookmark" class="w-4 h-4" />
                    {:else}
                        <i style:background={HIGHLIGHTS[mark.color ?? DEFAULT_HIGHLIGHT]}></i>
                    {/if}
                    <span>
                        {mark.snippet || mark.chapter || t('reader.bookmark')}
                        {#if mark.note}<small>{mark.note}</small>{/if}
                    </span>
                </button>
                <button
                    class="pw-tool"
                    onclick={() => onDelete(mark)}
                    aria-label={t('common.delete')}
                    title={t('common.delete')}
                >
                    <Icon name="trash" class="w-[18px] h-[18px]" />
                </button>
            </li>
        {/each}
    </ul>
{/if}

<style>
    ul {
        margin: 0 -10px;
        padding: 0;
        list-style: none;
    }
    li {
        display: flex;
        align-items: center;
    }
    .chapter,
    .mark {
        flex: 1;
        min-width: 0;
        border: 0;
        border-radius: 8px;
        background: none;
        color: var(--pw-fg-soft);
        font: inherit;
        font-size: 14.5px;
        line-height: 1.4;
        text-align: left;
        cursor: pointer;
    }
    .chapter {
        padding: 9px 10px 9px calc(10px + var(--depth) * 16px);
    }
    .chapter:hover,
    .mark:hover {
        background: var(--pw-up);
    }
    [aria-current] {
        background: var(--pw-up);
        color: var(--pw-accent);
        font-weight: 600;
    }
    .mark {
        display: flex;
        gap: 12px;
        padding: 10px;
    }
    .mark :global(svg) {
        flex: none;
        margin-top: 2px;
        color: var(--pw-accent);
    }
    i {
        flex: none;
        width: 12px;
        height: 12px;
        margin: 4px 2px 0;
        border-radius: 50%;
    }
    .mark span {
        display: -webkit-box;
        overflow: hidden;
        -webkit-box-orient: vertical;
        -webkit-line-clamp: 3;
        line-clamp: 3;
    }
    small {
        display: block;
        color: var(--pw-fg-dim);
        font-size: 13px;
    }
    p {
        margin: 0;
        padding: 8px 0 12px;
        color: var(--pw-fg-dim);
        font-size: 14px;
        line-height: 1.5;
    }
</style>

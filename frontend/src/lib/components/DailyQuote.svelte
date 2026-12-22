<script lang="ts">
    import { onMount } from 'svelte';
    import { api, type DailyQuote } from '#lib/api.ts';
    import { readerHref } from '#lib/books.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import Cover from './Cover.svelte';
    import Icon from './Icon.svelte';

    let quote = $state<DailyQuote | null>(null);

    onMount(async () => {
        quote = await api.bookDaily().catch(() => null);
    });
</script>

{#if quote}
    <a href="{readerHref(quote.ol_key)}?cfi={encodeURIComponent(quote.cfi)}">
        <span class="cover"><Cover src={quote.cover_url} icon="book" eager /></span>
        <span class="text">
            <blockquote>{quote.snippet}</blockquote>
            <small class="pw-cut">{[quote.title, quote.authors].filter(Boolean).join(' · ')}</small>
        </span>
        <span class="mark" title={t('books.quote.label')}><Icon name="quotes" class="w-7 h-7" /></span>
    </a>
{/if}

<style>
    a {
        position: relative;
        display: grid;
        grid-template-columns: 74px minmax(0, 1fr);
        align-items: center;
        gap: 20px;
        max-width: 820px;
        margin-bottom: 30px;
        padding: 14px 64px 14px 14px;
        border-radius: 12px;
        background: var(--pw-up);
        color: inherit;
        text-decoration: none;
        transition: background var(--pw-fast);
        animation: pw-fade-up var(--pw-slow) var(--pw-ease) backwards;
    }
    a:hover {
        background: var(--pw-up2);
    }
    a:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: -2px;
    }
    blockquote {
        display: -webkit-box;
        margin: 0 0 8px;
        overflow: hidden;
        -webkit-box-orient: vertical;
        font-family: 'Lora', Georgia, serif;
        font-size: 17px;
        line-clamp: 4;
        line-height: 1.5;
        -webkit-line-clamp: 4;
    }
    small {
        display: block;
        color: var(--pw-fg-dim);
        font-size: 13px;
    }
    .mark {
        position: absolute;
        top: 14px;
        right: 16px;
        color: var(--pw-accent);
    }
    @media (max-width: 640px) {
        a {
            grid-template-columns: 52px minmax(0, 1fr);
            gap: 14px;
            padding-right: 44px;
        }
        blockquote {
            font-size: 15.5px;
        }
        .mark {
            top: 10px;
            right: 10px;
        }
    }
</style>

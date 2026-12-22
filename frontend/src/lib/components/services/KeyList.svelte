<script lang="ts">
    import CopyButton from '#lib/components/CopyButton.svelte';
    import Icon from '#lib/components/Icon.svelte';
    import { t } from '#lib/i18n.svelte.ts';

    let {
        masked,
        full = [],
        onRemove
    }: { masked: string[]; full?: string[]; onRemove: (masked: string) => void } = $props();

    let visible = $state<number | null>(null);
</script>

<ul>
    {#each masked as mask, i (mask + i)}
        {@const open = visible === i}
        <li>
            <code class="pw-cut">{open ? (full[i] ?? mask) : mask}</code>
            {#if full[i]}
                <button
                    type="button"
                    class="pw-mini"
                    onclick={() => (visible = open ? null : i)}
                    aria-label={t(open ? 'services.key.hide' : 'services.key.show')}
                    title={t(open ? 'services.key.hide' : 'services.key.show')}
                >
                    <Icon name={open ? 'eye-off' : 'eye'} class="w-4 h-4" />
                </button>
                <CopyButton text={full[i]} />
            {/if}
            <button
                type="button"
                class="pw-mini is-danger"
                onclick={() => onRemove(mask)}
                aria-label={t('common.remove')}
                title={t('common.remove')}
            >
                <Icon name="trash" class="w-4 h-4" />
            </button>
        </li>
    {/each}
</ul>

<style>
    ul {
        display: grid;
        gap: 4px;
        margin: 0 0 14px;
        padding: 0;
        list-style: none;
    }
    li {
        display: flex;
        align-items: center;
        gap: 2px;
        padding: 3px 4px 3px 14px;
        border-radius: 8px;
        background: var(--pw-bg);
    }
    code {
        flex: 1;
        color: var(--pw-fg-soft);
        font-size: 13px;
    }
</style>

<script lang="ts">
    import { countTones, TONES, type EpisodeTone } from '#lib/episodeTone.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import Icon from './Icon.svelte';

    /** Counts of episodes by state. Also explains the colours used in the list below. */
    let { tones }: { tones: EpisodeTone[] } = $props();
</script>

<ul>
    {#each countTones(tones) as { tone, count } (tone)}
        <li style:--tone={TONES[tone].color}>
            <Icon name={TONES[tone].icon} class="w-3.5 h-3.5" strokeWidth={2.8} />{t(TONES[tone].count)}<b>{count}</b>
        </li>
    {/each}
</ul>

<style>
    ul {
        display: flex;
        flex-wrap: wrap;
        gap: 6px 20px;
        margin: 0 0 12px;
        padding: 0;
        color: var(--pw-fg-soft);
        font-size: 13px;
        list-style: none;
    }
    li {
        display: flex;
        align-items: center;
        gap: 7px;
    }
    li > :global(svg) {
        color: var(--tone);
    }
    b {
        color: var(--tone);
        font-weight: 600;
        font-variant-numeric: tabular-nums;
    }
</style>

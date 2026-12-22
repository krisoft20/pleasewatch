<script lang="ts">
    import Icon from '#lib/components/Icon.svelte';
    import { fmtBytes } from '#lib/format.ts';
    import { plural, t } from '#lib/i18n.svelte.ts';
    import { seedsTone, type NextRelease } from '#lib/torrents.ts';

    let { items = $bindable() }: { items: NextRelease[] } = $props();
</script>

<p class="lead">{t('torrents.next.lead')}</p>
<ul class="pw-stack">
    {#each items as item (item.episode)}
        <li>
            <label>
                <input type="checkbox" bind:checked={item.on} />
                <span class="box"><Icon name="check-alt" class="w-3.5 h-3.5" strokeWidth={3} /></span>
                <b>{t('player.episode_n', { n: item.episode })}</b>
                <small
                    >{fmtBytes(item.release.size)} ·
                    <span style:color={seedsTone(item.release.seeds)}
                        >{plural('torrents.seeds', item.release.seeds)}</span
                    ></small
                >
            </label>
        </li>
    {/each}
</ul>

<style>
    .lead {
        margin: 0 0 14px;
        color: var(--pw-fg-dim);
        font-size: 14.5px;
        line-height: 1.5;
    }
    label {
        display: flex;
        align-items: center;
        gap: 12px;
        min-height: 48px;
        padding: 8px 14px;
        border-radius: 10px;
        background: var(--pw-bg);
        font-size: 14.5px;
        cursor: pointer;
    }
    label:hover {
        background: var(--pw-up2);
    }
    input {
        position: absolute;
        opacity: 0;
    }
    .box {
        display: grid;
        flex: none;
        width: 20px;
        height: 20px;
        place-items: center;
        border-radius: 6px;
        box-shadow: inset 0 0 0 2px var(--pw-up3);
        color: transparent;
    }
    input:checked + .box {
        background: var(--pw-accent);
        box-shadow: none;
        color: var(--pw-on-accent);
    }
    input:focus-visible + .box {
        outline: 2px solid var(--pw-accent);
        outline-offset: 2px;
    }
    b {
        flex: 1;
        font-weight: 500;
    }
    small {
        color: var(--pw-fg-dim);
        font-size: 13px;
        font-variant-numeric: tabular-nums;
    }
</style>

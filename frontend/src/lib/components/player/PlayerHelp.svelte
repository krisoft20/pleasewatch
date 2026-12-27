<script lang="ts">
    import Dialog from '#lib/components/Dialog.svelte';
    import { t } from '#lib/i18n.svelte.ts';
    import { fmtSpeed, HOLD_SPEED, REPLAY } from '#lib/player.ts';
    import { helpGroups, keyName } from '#lib/shortcuts.ts';

    let { skipSeconds, learnOn, onClose }: { skipSeconds: number; learnOn: boolean; onClose: () => void } = $props();

    const WIDTH = 760;

    const groups = $derived(helpGroups(learnOn));
    const values = $derived({ n: skipSeconds, speed: fmtSpeed(HOLD_SPEED), replay: REPLAY.seconds });
</script>

<Dialog title={t('help.shortcuts')} width={WIDTH} {onClose}>
    <div class="groups">
        {#each groups as group (group.label)}
            <section>
                <h3>{t(group.label)}</h3>
                <dl>
                    {#each group.rows as row (row.label)}
                        <div>
                            <dt>{t(row.label, values)}</dt>
                            <dd>
                                {#if row.how}<span>{t(row.how)}</span>{/if}
                                {#each row.binds ?? [] as [key] (key)}
                                    <kbd class="pw-key">{keyName(key, t('help.space'))}</kbd>
                                {/each}
                            </dd>
                        </div>
                    {/each}
                </dl>
            </section>
        {/each}
    </div>
</Dialog>

<style>
    .groups {
        display: grid;
        gap: 20px 40px;
    }
    h3 {
        margin: 0 0 4px;
        color: var(--pw-fg-dim);
        font-size: 13px;
        font-weight: 500;
    }
    dl {
        margin: 0;
    }
    dl > div {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 16px;
        min-height: 36px;
    }
    dt {
        min-width: 0;
        font-size: 14px;
    }
    dd {
        display: flex;
        flex: none;
        align-items: center;
        gap: 5px;
        margin: 0;
        color: var(--pw-fg-dim);
        font-size: 13px;
    }
    .pw-key {
        min-width: 26px;
        padding: 3px 7px;
        color: var(--pw-fg);
        text-align: center;
    }
    @media (min-width: 641px) {
        .groups {
            grid-template-columns: repeat(2, minmax(0, 1fr));
        }
    }
</style>

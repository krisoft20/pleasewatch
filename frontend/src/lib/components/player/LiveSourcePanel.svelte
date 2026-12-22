<script lang="ts">
    import FloatPanel from '#lib/components/FloatPanel.svelte';
    import { t } from '#lib/i18n.svelte.ts';
    import NavRow from './NavRow.svelte';
    import PickRow from './PickRow.svelte';

    const AUTO = -1;

    let {
        isMobile = false,
        sourceName,
        sourceMirrors = false,
        levels,
        activeLevel,
        onPickLevel,
        onReconnect,
        onClose
    }: {
        isMobile?: boolean;
        sourceName: string;
        sourceMirrors?: boolean;
        levels: { i: number; label: string; meta: string }[];
        activeLevel: number;
        onPickLevel: (i: number) => void;
        onReconnect: () => void;
        onClose: () => void;
    } = $props();
</script>

<FloatPanel title={t('live.quality')} place="bottom" rows sheet={isMobile} {onClose}>
    {#if levels.length > 1}
        <PickRow
            label={t('live.quality.auto')}
            desc={t('live.quality.auto.hint')}
            picked={activeLevel === AUTO}
            onPick={() => onPickLevel(AUTO)}
        />
        {#each levels as level (level.i)}
            <PickRow
                label={level.label}
                desc={level.meta}
                picked={activeLevel === level.i}
                onPick={() => onPickLevel(level.i)}
            />
        {/each}
    {:else}
        <p class="pw-opt-note">{t('live.quality.none')}</p>
    {/if}
    <h3 class="pw-opt-head">{t('live.source')}</h3>
    <PickRow
        label={sourceName}
        desc={t(sourceMirrors ? 'live.source.mirrors' : 'live.source.only')}
        picked
        onPick={onClose}
    />
    <NavRow
        icon="refresh"
        label={t('live.reconnect')}
        leads={false}
        onClick={() => {
            onClose();
            onReconnect();
        }}
    />
</FloatPanel>

<script lang="ts">
    import FloatPanel from '#lib/components/FloatPanel.svelte';
    import Segments from '#lib/components/reader/Segments.svelte';
    import Stepper from '#lib/components/reader/Stepper.svelte';
    import Swatches from '#lib/components/Swatches.svelte';
    import { t } from '#lib/i18n.svelte.ts';
    import {
        FIT_CHOICES,
        fmtDelay,
        fmtSpeed,
        keep,
        LAYOUT_CHOICES,
        PLAYER_KEYS,
        SKIP_SECONDS,
        SPEED,
        SUB_BACKS,
        SUB_BOX_COLOURS,
        SUB_COLOURS,
        SUB_DELAY,
        SUB_OPACITIES,
        SUB_RISE,
        SUB_SIZES,
        type FitMode,
        type LayoutMode
    } from '#lib/player.ts';
    import { hasKeys, withKey } from '#lib/shortcuts.ts';
    import Icon from '../Icon.svelte';
    import NavRow from './NavRow.svelte';
    import PickRow from './PickRow.svelte';
    import ToggleRow from './ToggleRow.svelte';

    const PAGES = {
        main: 'player.settings',
        speed: 'player.playback_speed',
        skip: 'player.skip_duration',
        fit: 'player.video_fit',
        layout: 'player.player_layout',
        subs: 'player.sub_style'
    };

    let {
        isMobile,
        isIPhone,
        partyActive,
        unreadCount,
        currentSpeed,
        skipDuration = $bindable(),
        autoNextEpisode = $bindable(),
        autoSkipIntro = $bindable(),
        useNativeIOSFs = $bindable(),
        layoutMode,
        videoFit,
        subSize = $bindable(),
        subColor = $bindable(),
        subBg = $bindable(),
        subBgColor = $bindable(),
        subBgOpacity = $bindable(),
        subBgJoin = $bindable(),
        subSync = $bindable(),
        subYOffset = $bindable(),
        onClose,
        onHelp,
        onClip,
        onOpenChat,
        onStartParty,
        onLeaveParty,
        onSetSpeed,
        onSetVideoFit,
        onSetLayoutMode
    }: {
        isMobile: boolean;
        isIPhone: boolean;
        partyActive: boolean;
        unreadCount: number;
        currentSpeed: number;
        skipDuration: number;
        autoNextEpisode: boolean;
        autoSkipIntro: boolean;
        useNativeIOSFs: boolean;
        layoutMode: LayoutMode;
        videoFit: FitMode;
        subSize: string;
        subColor: string;
        subBg: string;
        subBgColor: string;
        subBgOpacity: string;
        subBgJoin: boolean;
        subSync: number;
        subYOffset: number;
        onClose: () => void;
        onHelp: () => void;
        onClip: () => void;
        onOpenChat: () => void;
        onStartParty: () => void | Promise<void>;
        onLeaveParty: () => void;
        onSetSpeed: (speed: number) => void;
        onSetVideoFit: (fit: FitMode) => void;
        onSetLayoutMode: (mode: LayoutMode) => void;
    } = $props();

    let page = $state<keyof typeof PAGES>('main');

    const listed = $derived(page === 'main' || page === 'fit' || page === 'layout');
    const nameOf = (choices: { value: string; label: string }[], value: string) =>
        t(choices.find((c) => c.value === value)?.label ?? value);

    function closeAfter(run: () => void | Promise<void>) {
        onClose();
        void run();
    }
</script>

{#snippet help()}
    <button
        class="pw-tool help"
        onclick={onHelp}
        aria-label={t('help.shortcuts')}
        title={withKey(t('help.shortcuts'), 'help')}
    >
        <Icon name="question" class="w-[18px] h-[18px]" />
    </button>
{/snippet}

<FloatPanel
    title={t(PAGES[page])}
    place="bottom"
    rows={listed}
    sheet={isMobile}
    onBack={page === 'main' ? undefined : () => (page = 'main')}
    {onClose}
    beside={page === 'main' && hasKeys() ? help : undefined}
>
    {#if page === 'main'}
        <NavRow
            icon="gauge"
            label={t('player.playback_speed')}
            value={fmtSpeed(currentSpeed)}
            onClick={() => (page = 'speed')}
        />
        <NavRow
            icon="skip-fast"
            label={t('player.skip_duration')}
            value="{skipDuration} s"
            onClick={() => (page = 'skip')}
        />
        <NavRow
            icon="frame"
            label={t('player.video_fit')}
            value={nameOf(FIT_CHOICES, videoFit)}
            onClick={() => (page = 'fit')}
        />
        <NavRow
            icon="device"
            label={t('player.player_layout')}
            value={nameOf(LAYOUT_CHOICES, layoutMode)}
            onClick={() => (page = 'layout')}
        />
        <NavRow
            icon="type"
            label={t('player.sub_style')}
            value={nameOf(SUB_SIZES, subSize)}
            onClick={() => (page = 'subs')}
        />
        <hr />
        <ToggleRow
            icon="next-episode"
            label={t('player.auto_next_episode')}
            value={autoNextEpisode}
            onChange={() => keep(PLAYER_KEYS.autoNext, (autoNextEpisode = !autoNextEpisode))}
        />
        <ToggleRow
            icon="timer"
            label={t('player.auto_skip_intro')}
            desc={t('player.auto_skip_intro_desc')}
            value={autoSkipIntro}
            onChange={() => keep(PLAYER_KEYS.autoSkipIntro, (autoSkipIntro = !autoSkipIntro))}
        />
        {#if isIPhone}
            <ToggleRow
                icon="expand"
                label={t('player.native_fullscreen')}
                desc={t('player.native_fullscreen.desc')}
                value={useNativeIOSFs}
                onChange={() => keep(PLAYER_KEYS.nativeFullscreen, (useNativeIOSFs = !useNativeIOSFs))}
            />
        {/if}
        <hr />
        <NavRow icon="scissors" label={t('player.create_clip')} leads={false} onClick={() => closeAfter(onClip)} />
        {#if partyActive}
            <NavRow
                icon="chat"
                label={t('player.chat')}
                count={unreadCount}
                leads={false}
                onClick={() => closeAfter(onOpenChat)}
            />
            <NavRow
                icon="logout-right"
                label={t('player.leave_party')}
                tone="danger"
                leads={false}
                onClick={() => closeAfter(onLeaveParty)}
            />
        {:else}
            <NavRow
                icon="users"
                label={t('player.watch_together')}
                leads={false}
                onClick={() => closeAfter(onStartParty)}
            />
        {/if}
    {:else if page === 'speed'}
        <Stepper
            label={t('player.playback_speed')}
            {...SPEED}
            value={currentSpeed}
            format={fmtSpeed}
            onChange={onSetSpeed}
        />
        <Segments
            label={t('player.speed_presets')}
            options={SPEED.presets.map((value) => ({ value, label: fmtSpeed(value) }))}
            value={currentSpeed}
            onChange={onSetSpeed}
        />
    {:else if page === 'skip'}
        <Segments
            label={t('player.skip_seconds')}
            options={SKIP_SECONDS.map((value) => ({ value, label: String(value) }))}
            value={skipDuration}
            onChange={(v) => keep(PLAYER_KEYS.skip, (skipDuration = v))}
        />
        <p>{t('player.skip_keys')}</p>
    {:else if page === 'fit'}
        {#each FIT_CHOICES as { value, label, desc } (value)}
            <PickRow label={t(label)} desc={t(desc)} picked={videoFit === value} onPick={() => onSetVideoFit(value)} />
        {/each}
    {:else if page === 'layout'}
        {#each LAYOUT_CHOICES as { value, label, desc } (value)}
            <PickRow
                label={t(label)}
                desc={t(desc)}
                picked={layoutMode === value}
                onPick={() => onSetLayoutMode(value)}
            />
        {/each}
    {:else}
        <Segments
            label={t('player.size')}
            options={SUB_SIZES}
            value={subSize}
            onChange={(v) => keep(PLAYER_KEYS.subSize, (subSize = v))}
        />
        <div class="pw-field">
            <span>{t('player.font_color')}</span>
            <Swatches
                label={t('player.font_color')}
                names="player"
                colours={SUB_COLOURS}
                value={subColor}
                onPick={(v) => keep(PLAYER_KEYS.subColour, (subColor = v))}
            />
        </div>
        <Segments
            label={t('player.background')}
            options={SUB_BACKS}
            value={subBg}
            onChange={(v) => keep(PLAYER_KEYS.subBack, (subBg = v))}
        />
        {#if subBg === 'box'}
            <div class="pw-field">
                <span>{t('player.box_color')}</span>
                <Swatches
                    label={t('player.box_color')}
                    names="player"
                    colours={SUB_BOX_COLOURS}
                    value={subBgColor}
                    onPick={(v) => keep(PLAYER_KEYS.subBoxColour, (subBgColor = v))}
                />
            </div>
            <Segments
                label={t('player.opacity')}
                options={SUB_OPACITIES}
                value={subBgOpacity}
                onChange={(v) => keep(PLAYER_KEYS.subOpacity, (subBgOpacity = v))}
            />
        {/if}
        <Stepper
            label={t('player.sync_offset')}
            {...SUB_DELAY}
            value={subSync}
            format={fmtDelay}
            onChange={(v) => keep(PLAYER_KEYS.subDelay, (subSync = v))}
        />
        <Stepper
            label={t('player.position')}
            {...SUB_RISE}
            value={subYOffset}
            unit=" px"
            onChange={(v) => keep(PLAYER_KEYS.subRise, (subYOffset = v))}
        />
        {#if subSync !== 0 || subYOffset !== 0}
            <button
                class="pw-btn"
                onclick={() => {
                    keep(PLAYER_KEYS.subDelay, (subSync = 0));
                    keep(PLAYER_KEYS.subRise, (subYOffset = 0));
                }}>{t('player.reset_to_zero')}</button
            >
        {/if}
        <div class="join">
            <ToggleRow
                label={t('player.join_lines')}
                desc={t('player.join_lines_desc')}
                value={subBgJoin}
                onChange={() => keep(PLAYER_KEYS.subJoin, (subBgJoin = !subBgJoin))}
            />
        </div>
    {/if}
</FloatPanel>

<style>
    hr {
        height: 1px;
        margin: 6px 10px;
        border: 0;
        background: var(--pw-line);
    }
    .help {
        width: 28px;
        height: 28px;
    }
    p {
        margin: 0;
        color: var(--pw-fg-dim);
        font-size: 13px;
    }
    .pw-btn {
        justify-self: start;
    }
    .join {
        margin: 0 -10px;
    }
    .pw-field > span {
        color: var(--pw-fg-dim);
        font-weight: 400;
    }
</style>

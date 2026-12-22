<script lang="ts">
    import { fly } from 'svelte/transition';
    import CopyButton from '#lib/components/CopyButton.svelte';
    import Dialog from '#lib/components/Dialog.svelte';
    import FloatPanel from '#lib/components/FloatPanel.svelte';
    import { plural, t } from '#lib/i18n.svelte.ts';
    import { MOTION } from '#lib/motion.ts';
    import { sendWaitMode, watchTogether, type ChatMessage } from '#lib/stores/watchTogether.ts';
    import Icon from '../Icon.svelte';
    import ToggleRow from './ToggleRow.svelte';

    /** Messages drawn over the picture on a phone. */
    const RECENT = 4;

    let {
        isMobile,
        quiet,
        kbOffset,
        showChat,
        chatInput = $bindable(),
        chatToasts,
        shareCode,
        showShareModal = $bindable(),
        chatScrollEl = $bindable(),
        chatInputEl = $bindable(),
        onToggleChat,
        onSendChat
    }: {
        isMobile: boolean;
        /** Controls and panels are hidden, so the chat button is drawn in the corner. */
        quiet: boolean;
        kbOffset: number;
        showChat: boolean;
        chatInput: string;
        chatToasts: ChatMessage[];
        shareCode: string;
        showShareModal: boolean;
        chatScrollEl?: HTMLDivElement;
        chatInputEl?: HTMLInputElement;
        onToggleChat: () => void;
        onSendChat: () => void;
    } = $props();

    const link = $derived(`${location.origin}/party/${shareCode}`);
</script>

{#snippet message(msg: ChatMessage)}<b>{msg.name}</b> {msg.message}{/snippet}

{#snippet writer()}
    <form
        class="writer"
        onsubmit={(e) => {
            e.preventDefault();
            onSendChat();
        }}
    >
        <input
            bind:this={chatInputEl}
            type="text"
            bind:value={chatInput}
            placeholder={t('player.type_a_message')}
            aria-label={t('player.type_a_message')}
        />
        <button class="pw-mini send" aria-label={t('player.send')} title={t('player.send')}>
            <Icon name="send" class="w-[17px] h-[17px]" />
        </button>
    </form>
{/snippet}

{#snippet waitToggle()}
    <ToggleRow
        icon="hourglass"
        label={t('player.wait_for_all')}
        desc={t('player.wait_for_all.desc')}
        value={$watchTogether.wait}
        onChange={() => sendWaitMode(!$watchTogether.wait)}
    />
{/snippet}

{#if $watchTogether.active && quiet}
    <button class="corner" onclick={onToggleChat} aria-label={t('player.chat')} title={t('player.chat')}>
        <Icon name="chat" class="w-5 h-5" />
        {#if chatToasts.length > 0}<i></i>{/if}
    </button>
{/if}

{#if chatToasts.length > 0 && !showChat && !isMobile}
    <div class="toasts">
        {#each chatToasts as toast (toast.time)}
            <button class="bubble" onclick={onToggleChat} transition:fly={{ y: MOTION.rise, duration: MOTION.medium }}>
                {@render message(toast)}
            </button>
        {/each}
    </div>
{/if}

{#if showChat && isMobile}
    <div class="over" style:bottom="{kbOffset}px" transition:fly={{ y: MOTION.rise * 2, duration: MOTION.medium }}>
        {#each $watchTogether.messages.slice(-RECENT) as msg (msg.time)}
            <p class="bubble">{@render message(msg)}</p>
        {/each}
        <div class="line">
            {@render writer()}
            <button class="pw-mini" onclick={onToggleChat} aria-label={t('common.close')}>
                <Icon name="close" class="w-[18px] h-[18px]" strokeWidth={2} />
            </button>
        </div>
    </div>
{:else if showChat}
    <FloatPanel
        title="{t('player.chat')} · {plural('player.watching', $watchTogether.participants)}"
        place="bottom"
        rows
        onClose={onToggleChat}
        footer={writer}
    >
        {@render waitToggle()}
        <div class="messages" bind:this={chatScrollEl}>
            {#each $watchTogether.messages as msg (msg.time)}
                <p>{@render message(msg)}</p>
            {:else}
                <p class="none">{t('player.no_messages_yet')}</p>
            {/each}
        </div>
    </FloatPanel>
{/if}

{#if showShareModal}
    <Dialog title={t('player.watch_together')} width={460} onClose={() => (showShareModal = false)}>
        <div class="invite">
            <p>{t('player.share_link_with_friends')}</p>
            <div class="link">
                <code>{link}</code>
                <CopyButton text={link} />
            </div>
            <div class="wait">{@render waitToggle()}</div>
            <p class="here"><i></i>{plural('player.watching', $watchTogether.participants)}</p>
        </div>
    </Dialog>
{/if}

<style>
    b {
        color: var(--pw-ok);
        font-weight: 600;
    }
    p {
        margin: 0;
    }
    i {
        width: 8px;
        height: 8px;
        border-radius: 50%;
        background: var(--pw-ok);
    }
    .corner {
        position: absolute;
        z-index: 26;
        right: 16px;
        bottom: 32px;
        display: grid;
        width: 42px;
        height: 42px;
        place-items: center;
        border: 0;
        border-radius: 50%;
        background: rgb(16 18 20 / 0.6);
        color: var(--pw-fg-soft);
        opacity: 0.7;
        cursor: pointer;
    }
    .corner:hover {
        opacity: 1;
    }
    .corner i {
        position: absolute;
        top: 4px;
        right: 4px;
    }
    .toasts {
        position: absolute;
        z-index: 25;
        right: 32px;
        bottom: 128px;
        display: grid;
        justify-items: end;
        gap: 6px;
        max-width: 280px;
    }
    .bubble {
        padding: 7px 12px;
        border: 0;
        border-radius: 12px;
        background: rgb(16 18 20 / 0.78);
        color: var(--pw-fg);
        font: inherit;
        font-size: 14px;
        line-height: 1.35;
        text-align: left;
        overflow-wrap: anywhere;
    }
    .over {
        position: fixed;
        z-index: 50;
        right: 0;
        left: 0;
        display: grid;
        justify-items: start;
        gap: 5px;
        padding: 0 12px calc(12px + env(safe-area-inset-bottom));
        pointer-events: none;
    }
    .line {
        display: flex;
        align-items: center;
        gap: 6px;
        width: 100%;
        padding: 5px;
        border-radius: 14px;
        background: var(--pw-bg);
        pointer-events: auto;
    }
    .writer {
        display: flex;
        flex: 1;
        align-items: center;
        gap: 6px;
        min-width: 0;
    }
    input {
        flex: 1;
        min-width: 0;
        height: 38px;
        padding: 0 12px;
        border: 0;
        border-radius: 9px;
        outline: 0;
        background: var(--pw-up);
        color: var(--pw-fg);
        font: inherit;
        font-size: 15px;
    }
    input::placeholder {
        color: var(--pw-fg-faint);
    }
    input:focus {
        box-shadow: inset 0 0 0 2px var(--pw-accent);
    }
    .send {
        width: 38px;
        height: 38px;
        background: var(--pw-accent);
        color: var(--pw-on-accent);
    }
    .messages {
        display: grid;
        align-content: end;
        gap: 7px;
        min-height: 160px;
        padding: 10px;
        font-size: 14px;
        line-height: 1.4;
        overflow-wrap: anywhere;
    }
    .none {
        align-self: center;
        color: var(--pw-fg-dim);
        text-align: center;
    }
    .invite {
        display: grid;
        gap: 14px;
        color: var(--pw-fg-soft);
        font-size: 14.5px;
    }
    .link {
        display: flex;
        align-items: center;
        gap: 8px;
        padding: 6px 6px 6px 14px;
        border-radius: 9px;
        background: var(--pw-bg);
    }
    code {
        flex: 1;
        min-width: 0;
        overflow: hidden;
        font-size: 13.5px;
        text-overflow: ellipsis;
        white-space: nowrap;
    }
    .wait {
        margin: 0 -10px;
    }
    .here {
        display: flex;
        align-items: center;
        gap: 9px;
        color: var(--pw-fg-dim);
        font-size: 13.5px;
    }
</style>

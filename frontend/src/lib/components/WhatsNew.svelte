<script lang="ts">
    import { onMount } from 'svelte';
    import { api, type TvChannel } from '#lib/api.ts';
    import { category } from '#lib/category.svelte.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import Dialog from './Dialog.svelte';

    const RELEASE = '2026-10b';
    const SEEN_KEY = 'pw-whatsnew';
    /** Channels with a logo in the picture, at most LOGOS of them. */
    const PICKS = ['Polsat', 'TVP Info', 'TV Puls', 'Polsat News', 'TV4', 'Puls 2'];
    const LOGOS = 5;

    let open = $state(false);
    let logos = $state<TvChannel[]>([]);

    onMount(() => {
        if (localStorage.getItem(SEEN_KEY) === RELEASE) return;
        open = true;
        api.tvChannels()
            .then(({ channels }) => {
                logos = PICKS.flatMap((name) => channels.find((c) => c.name === name && c.logo) ?? []).slice(0, LOGOS);
            })
            .catch(() => {});
    });

    function close() {
        open = false;
        localStorage.setItem(SEEN_KEY, RELEASE);
    }

    function openTv() {
        category.set('tv');
        close();
    }
</script>

{#snippet actions()}
    <button class="pw-btn is-go" onclick={close}>{t('whatsnew.close')}</button>
    <button class="pw-btn" onclick={openTv}>{t('whatsnew.tv.cta')}</button>
{/snippet}

{#if open}
    <Dialog title={t('whatsnew.title')} width={500} footer={actions} onClose={close}>
        <section>
            <h3>{t('whatsnew.tv.title')}</h3>
            <p>{t('whatsnew.tv.body')}</p>
            {#if logos.length > 0}
                <div class="logos">
                    {#each logos as channel (channel.id)}
                        <span>
                            <img
                                src={channel.logo?.replace(/^http:/, 'https:')}
                                alt={channel.name}
                                referrerpolicy="no-referrer"
                            />
                        </span>
                    {/each}
                </div>
            {/if}
        </section>
        <section>
            <h3>{t('whatsnew.subs.title')}</h3>
            <p>{t('whatsnew.subs.body')}</p>
            <div class="screen" lang="pl">
                <small lang="en">I'll be there in an <mark>hour</mark>.</small>
                <span>Będę tam za <mark>godzinę</mark>.</span>
            </div>
        </section>
        <section>
            <h3>{t('whatsnew.ext.title')}</h3>
            <p>{t('whatsnew.ext.body')}</p>
        </section>
    </Dialog>
{/if}

<style>
    section + section {
        margin-top: 22px;
    }
    h3 {
        margin: 0;
        font-size: 15.5px;
        font-weight: 600;
    }
    p {
        margin: 4px 0 0;
        color: var(--pw-fg-dim);
        font-size: 14.5px;
        line-height: 1.5;
    }
    .logos {
        display: grid;
        grid-template-columns: repeat(5, 1fr);
        gap: 6px;
        margin-top: 12px;
    }
    .logos span {
        display: grid;
        aspect-ratio: 16 / 9;
        place-items: center;
        border-radius: 8px;
        background: var(--pw-up3);
    }
    img {
        max-width: 70%;
        max-height: 58%;
        object-fit: contain;
    }
    .screen {
        display: grid;
        gap: 2px;
        margin-top: 12px;
        padding: 34px 12px 14px;
        border-radius: 10px;
        background: linear-gradient(var(--pw-up3), #000);
        font-size: 17px;
        font-weight: 600;
        text-align: center;
    }
    .screen small {
        color: var(--pw-fg-soft);
        font-size: 13px;
    }
    mark {
        border-radius: 3px;
        background: color-mix(in oklab, var(--pw-star) 45%, transparent);
        color: inherit;
    }
</style>

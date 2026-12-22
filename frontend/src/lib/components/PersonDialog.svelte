<script lang="ts">
    import { t } from '#lib/i18n.svelte.ts';
    import CoverShelf, { type ShelfItem } from './CoverShelf.svelte';
    import Dialog from './Dialog.svelte';
    import EmptyState from './EmptyState.svelte';
    import Icon, { type IconName } from './Icon.svelte';

    let {
        person,
        failed = false,
        icon,
        onClose
    }: {
        /** Not set until the data is loaded. */
        person: {
            name: string;
            photo: string | null;
            /** Address of the same photo in full size. */
            photoLarge?: string | null;
            lines: string[];
            bio: string | null;
            works: ShelfItem[];
            worksTitle: string;
        } | null;
        failed?: boolean;
        icon: IconName;
        onClose: () => void;
    } = $props();

    let photoOpen = $state(false);
</script>

<Dialog label={person?.name ?? t('common.loading')} width={680} {onClose}>
    {#if failed}
        <EmptyState icon="user" title={t('media.error.load')} />
    {:else if !person}
        <EmptyState loading />
    {:else}
        <div class="head">
            <button
                class="photo"
                onclick={() => (photoOpen = !photoOpen)}
                disabled={!person.photo}
                aria-label={t('person.photo')}
                aria-expanded={photoOpen}
            >
                {#if person.photo}<img src={person.photo} alt="" />{:else}<Icon name="user" class="w-10 h-10" />{/if}
            </button>
            <div>
                <h2>{person.name}</h2>
                {#each person.lines as line (line)}<p>{line}</p>{/each}
            </div>
        </div>
        {#if photoOpen && person.photo}
            <img class="large" src={person.photoLarge ?? person.photo} alt={person.name} />
        {/if}
        {#if person.bio}<p class="bio">{person.bio}</p>{/if}
        <CoverShelf title={person.worksTitle} items={person.works} {icon} layout="row" width={104} />
    {/if}
</Dialog>

<style>
    .head {
        display: flex;
        align-items: center;
        gap: 18px;
        padding: 18px 40px 4px 0;
    }
    .photo {
        display: grid;
        flex: none;
        width: 92px;
        height: 92px;
        padding: 0;
        place-items: center;
        overflow: hidden;
        border: 0;
        border-radius: 50%;
        background: var(--pw-up2);
        color: var(--pw-fg-faint);
    }
    .photo:enabled {
        cursor: zoom-in;
    }
    .photo:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: 2px;
    }
    .photo img {
        width: 100%;
        height: 100%;
        object-fit: cover;
        object-position: 50% 20%;
    }
    .large {
        display: block;
        max-width: 100%;
        max-height: 60vh;
        margin: 16px 0 0;
        border-radius: 10px;
        animation: pw-fade-up var(--pw-medium) var(--pw-ease);
    }
    h2 {
        margin: 0 0 4px;
        font-size: 24px;
        font-weight: 650;
        letter-spacing: -0.02em;
        line-height: 1.15;
    }
    p {
        margin: 0;
        color: var(--pw-fg-dim);
        font-size: 14px;
        line-height: 1.5;
    }
    .bio {
        margin: 18px 0 26px;
        color: var(--pw-fg-soft);
        font-size: 14.5px;
        line-height: 1.6;
        white-space: pre-line;
    }
</style>

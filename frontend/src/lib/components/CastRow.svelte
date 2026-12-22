<script lang="ts">
    import type { TmdbCastMember } from '#lib/api.ts';
    import { t } from '#lib/i18n.svelte.ts';
    import Icon from './Icon.svelte';
    import Scroller from './Scroller.svelte';

    let { cast, onSelect }: { cast: TmdbCastMember[]; onSelect: (id: number) => void } = $props();
</script>

<section class="pw-shelf">
    <div class="pw-row-head"><h2 class="pw-h2">{t('media.cast')}</h2></div>
    <Scroller>
        {#each cast as person (person.id)}
            <button type="button" onclick={() => onSelect(person.id)}>
                <span class="photo">
                    {#if person.photo_url}
                        <img src={person.photo_url} alt="" loading="lazy" />
                    {:else}
                        <Icon name="users" class="w-8 h-8" strokeWidth={1.5} />
                    {/if}
                </span>
                <b class="pw-cut">{person.name}</b>
                <small class="pw-cut">{person.character}</small>
            </button>
        {/each}
    </Scroller>
</section>

<style>
    button {
        flex: none;
        width: 116px;
        padding: 0;
        border: 0;
        border-radius: 8px;
        background: none;
        color: inherit;
        font: inherit;
        text-align: left;
        cursor: pointer;
    }
    button:focus-visible {
        outline: 2px solid var(--pw-accent);
        outline-offset: -2px;
    }
    .photo {
        display: grid;
        height: 146px;
        overflow: hidden;
        place-items: center;
        border-radius: 8px;
        background: var(--pw-up);
        color: var(--pw-up3);
    }
    img {
        display: block;
        width: 100%;
        height: 100%;
        object-fit: cover;
    }
    button:hover img {
        filter: brightness(1.12);
    }
    b {
        margin-top: 7px;
        font-size: 13px;
        font-weight: 550;
        line-height: 1.35;
    }
    small {
        color: var(--pw-fg-dim);
        font-size: 12px;
    }
</style>

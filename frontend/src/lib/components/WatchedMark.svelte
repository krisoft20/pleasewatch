<script lang="ts">
    import Icon from './Icon.svelte';

    /** Full green circle for a watched episode, empty ring for the others. */
    let { watched }: { watched: boolean } = $props();
</script>

<span class="mark" class:watched>
    {#if watched}<Icon name="check-alt" class="w-3 h-3" strokeWidth={3.6} />{/if}
</span>

<style>
    .mark {
        display: grid;
        flex: none;
        width: 20px;
        height: 20px;
        place-items: center;
        border-radius: 50%;
        box-shadow: inset 0 0 0 2px var(--ring, var(--pw-fg-faint));
        color: var(--pw-on-accent);
        transition:
            background var(--pw-fast),
            box-shadow var(--pw-fast);
    }
    .watched {
        background: var(--pw-ok);
        box-shadow: none;
    }
    :global(button:hover) > .mark:not(.watched) {
        box-shadow: inset 0 0 0 2px var(--pw-ok);
    }
</style>

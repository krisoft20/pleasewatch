<script lang="ts">
    import { darkLogo, ink } from '#lib/live.svelte.ts';

    let { team, size = 30 }: { team: { abbr: string; logo?: string | null; color: string }; size?: number } = $props();
</script>

<span style:width="{size}px" style:height="{size}px">
    {#if team.logo}
        <img src={darkLogo(team.logo)} alt="" loading="lazy" />
    {:else}
        <b style:background={team.color} style:color={ink(team.color)}>{team.abbr}</b>
    {/if}
</span>

<style>
    span {
        display: grid;
        flex: none;
        place-items: center;
    }
    img {
        width: 100%;
        height: 100%;
        object-fit: contain;
        /* Dark badges need an edge on the dark page */
        filter: drop-shadow(0 0 1px rgb(255 255 255 / 0.7));
    }
    b {
        display: grid;
        width: 100%;
        height: 100%;
        place-items: center;
        border-radius: 7px;
        font-size: 10.5px;
        font-weight: 700;
    }
</style>

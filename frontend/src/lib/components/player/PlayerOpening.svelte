<script lang="ts">
    import { fade } from 'svelte/transition';
    import { MOTION } from '#lib/motion.ts';

    let { poster }: { poster: string } = $props();
    let ready = $state(false);
</script>

<div out:fade={{ duration: MOTION.slow }}>
    <img src={poster} alt="" class:ready onload={() => (ready = true)} />
</div>

<style>
    div {
        position: absolute;
        z-index: 1;
        inset: 0;
        overflow: hidden;
        background: #000;
        pointer-events: none;
    }
    img {
        width: 100%;
        height: 100%;
        object-fit: cover;
        opacity: 0;
        filter: blur(36px) saturate(1.25);
        scale: 1.2;
        transition: opacity var(--pw-slow);
        animation: pw-drift 18s ease-in-out infinite alternate;
    }
    .ready {
        opacity: 0.42;
    }
    @media (prefers-reduced-motion: reduce) {
        img {
            animation: none;
        }
    }
</style>

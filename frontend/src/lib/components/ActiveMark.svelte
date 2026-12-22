<script lang="ts" module>
    import { cubicOut } from 'svelte/easing';
    import { crossfade, fade } from 'svelte/transition';
    import { MOTION } from '#lib/motion.ts';

    const [send, receive] = crossfade({
        duration: () => MOTION.medium,
        easing: cubicOut,
        fallback: (node) => fade(node, { duration: MOTION.medium })
    });
</script>

<script lang="ts">
    /** Background of the open item in a menu. Moves to the next item when another one with the same key is opened. */
    let { group, strong = false }: { group: string; strong?: boolean } = $props();
</script>

<span class="mark" class:strong in:receive={{ key: group }} out:send={{ key: group }}></span>

<style>
    /* The item needs position: relative and isolation: isolate */
    .mark {
        position: absolute;
        z-index: -1;
        border-radius: inherit;
        background: var(--pw-active);
        inset: 0;
        pointer-events: none;
    }
    .strong {
        background: var(--pw-accent);
    }
</style>

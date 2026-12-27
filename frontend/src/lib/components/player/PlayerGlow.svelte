<script lang="ts">
    import { fade } from 'svelte/transition';
    import { MOTION } from '#lib/motion.ts';

    /** Blurred colours of the picture on the black bars around it. Nothing is drawn when there are no bars. */
    let { video }: { video: HTMLVideoElement } = $props();

    /** Size of the copy. The blur hides the lack of detail. */
    const COPY = { width: 32, height: 18 };
    const EVERY_MS = 100;
    /** Share of the new frame in the copy: about a second to follow a cut. */
    const BLEND = 0.12;
    const MIN_BAR_PX = 12;
    const BLUR = { share: 0.55, min: 20, max: 80 };

    let canvas = $state<HTMLCanvasElement>();
    let box = $state({ width: 0, height: 0 });
    let picture = $state({ width: 0, height: 0 });
    let drawn = $state(false);

    const place = $derived.by(() => {
        if (!box.width || !box.height || !picture.width || !picture.height) return null;
        const scale = Math.min(box.width / picture.width, box.height / picture.height);
        const width = picture.width * scale;
        const height = picture.height * scale;
        const bar = Math.max(box.width - width, box.height - height) / 2;
        if (bar < MIN_BAR_PX) return null;
        return { width, height, blur: Math.min(BLUR.max, Math.max(BLUR.min, bar * BLUR.share)) };
    });

    $effect(() => {
        const measure = () => {
            box = { width: video.clientWidth, height: video.clientHeight };
            picture = { width: video.videoWidth, height: video.videoHeight };
        };
        const watcher = new ResizeObserver(measure);
        watcher.observe(video);
        video.addEventListener('resize', measure);
        video.addEventListener('loadedmetadata', measure);
        measure();
        return () => {
            watcher.disconnect();
            video.removeEventListener('resize', measure);
            video.removeEventListener('loadedmetadata', measure);
        };
    });

    $effect(() => {
        const pen = canvas?.getContext('2d', { alpha: false });
        if (!pen) return;
        let first = true;
        const draw = (share: number) => {
            if (video.readyState < HTMLMediaElement.HAVE_CURRENT_DATA) return;
            pen.globalAlpha = first ? 1 : share;
            pen.drawImage(video, 0, 0, COPY.width, COPY.height);
            first = false;
            drawn = true;
        };
        const jump = () => draw(1);
        const timer = setInterval(() => {
            if (!video.paused && !document.hidden) draw(BLEND);
        }, EVERY_MS);
        video.addEventListener('seeked', jump);
        jump();
        return () => {
            clearInterval(timer);
            video.removeEventListener('seeked', jump);
            drawn = false;
        };
    });
</script>

{#if place}
    <canvas
        bind:this={canvas}
        class={{ drawn }}
        width={COPY.width}
        height={COPY.height}
        aria-hidden="true"
        style:width="{place.width}px"
        style:height="{place.height}px"
        style:--blur="{place.blur}px"
        transition:fade={{ duration: MOTION.slow }}
    ></canvas>
{/if}

<style>
    /* Behind the video, above the black background of the player */
    canvas {
        position: absolute;
        z-index: -1;
        inset: 0;
        margin: auto;
        scale: 1.05;
        opacity: 0;
        filter: blur(var(--blur)) saturate(1.3);
        transition: opacity var(--pw-slow);
        pointer-events: none;
    }
    .drawn {
        opacity: 0.8;
    }
</style>

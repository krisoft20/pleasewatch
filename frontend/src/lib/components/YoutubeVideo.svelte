<script lang="ts">
    let { id, title }: { id: string; title: string } = $props();
</script>

<iframe
    src="https://www.youtube-nocookie.com/embed/{encodeURIComponent(id)}?autoplay=1&playsinline=1&rel=0"
    {title}
    allow="autoplay; encrypted-media; picture-in-picture; fullscreen"
    allowfullscreen
></iframe>

<style>
    iframe {
        display: block;
        width: 100%;
        height: 100%;
        border: 0;
        background: #000;
    }
</style>

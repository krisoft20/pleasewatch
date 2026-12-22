<script lang="ts">
    import type { TmdbSearchItem } from '#lib/api.ts';
    import { toCover } from '#lib/discover.ts';
    import CoverShelf from './CoverShelf.svelte';

    let { title, items, width }: { title: string; items: TmdbSearchItem[]; width?: number } = $props();
</script>

<CoverShelf {title} items={items.map(toCover)} layout="row" {width} />

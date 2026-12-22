<script lang="ts">
    import Swatches from '#lib/components/Swatches.svelte';
    import { t } from '#lib/i18n.svelte.ts';
    import { HIGHLIGHTS } from '#lib/reader.ts';

    let { value = null, onPick }: { value?: string | null; onPick: (colour: string) => void } = $props();
</script>

<Swatches label={t('reader.colour')} names="reader.colour" colours={HIGHLIGHTS} {value} {onPick} />

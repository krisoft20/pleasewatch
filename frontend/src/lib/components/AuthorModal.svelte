<script lang="ts">
    import { onMount } from 'svelte';
    import { api, type AuthorDetail } from '#lib/api.ts';
    import { siblingCover } from '#lib/books.ts';
    import { plural, t } from '#lib/i18n.svelte.ts';
    import { lifeLine } from '#lib/years.ts';
    import PersonDialog from './PersonDialog.svelte';

    let { olid, onClose }: { olid: string; onClose: () => void } = $props();

    let detail = $state<AuthorDetail | null>(null);
    let failed = $state(false);

    onMount(async () => {
        try {
            detail = await api.bookAuthor(olid);
        } catch (e) {
            console.error('[book] author failed', e);
            failed = true;
        }
    });

    const person = $derived(
        detail && {
            name: detail.name,
            photo: detail.photo_url,
            lines: [
                lifeLine(detail.birth_date, detail.death_date),
                detail.top_works.length > 0 ? plural('books.author.works_count', detail.top_works.length) : ''
            ].filter(Boolean),
            bio: detail.bio,
            works: detail.top_works.map(siblingCover),
            worksTitle: t('books.author.known_for')
        }
    );
</script>

<PersonDialog {person} {failed} icon="book" {onClose} />

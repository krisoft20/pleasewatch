<script lang="ts">
    import { onMount } from 'svelte';
    import { api, type TmdbPersonDetail } from '#lib/api.ts';
    import { yearSpan } from '#lib/books.ts';
    import { plural, t } from '#lib/i18n.svelte.ts';
    import { titleHref } from '#lib/mediaKind.ts';
    import { lifeLine } from '#lib/years.ts';
    import PersonDialog from './PersonDialog.svelte';

    let { personId, onClose }: { personId: number; onClose: () => void } = $props();

    const OTHER_NAMES_MAX = 3;

    let detail = $state<TmdbPersonDetail | null>(null);
    let failed = $state(false);

    onMount(async () => {
        try {
            detail = await api.tmdbPerson(personId);
        } catch (e) {
            console.error('[cast] person failed', e);
            failed = true;
        }
    });

    const person = $derived(
        detail && {
            name: detail.name,
            photo: detail.photo_url,
            photoLarge: detail.photo_url?.replace(/\/t\/p\/w\d+\//, '/t/p/original/'),
            lines: [
                [detail.known_for_department, detail.place_of_birth].filter(Boolean).join(' · '),
                lifeLine(detail.birthday, detail.deathday),
                [
                    detail.total_credits > 0 && plural('person.credits', detail.total_credits),
                    yearSpan(detail.career_start, detail.career_end)
                ]
                    .filter(Boolean)
                    .join(' · '),
                detail.also_known_as
                    .filter((name) => name !== detail!.name)
                    .slice(0, OTHER_NAMES_MAX)
                    .join(', ')
            ].filter(Boolean),
            bio: detail.biography,
            works: detail.credits.map((credit, i) => ({
                key: `${credit.media_type}${credit.tmdb_id}-${i}`,
                href: titleHref(credit.media_type, credit.tmdb_id),
                title: credit.title,
                sub: [credit.year, credit.character].filter(Boolean).join(' · '),
                cover: credit.poster_url
            })),
            worksTitle: t('cast.known_for')
        }
    );
</script>

<PersonDialog {person} {failed} icon="film" {onClose} />

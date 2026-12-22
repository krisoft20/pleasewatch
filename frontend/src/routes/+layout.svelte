<script lang="ts">
    import '../app.css';
    import { onMount } from 'svelte';
    import { beforeNavigate, goto } from '$app/navigation';
    import { page, updated } from '$app/state';
    import { api, type User } from '#lib/api.ts';
    import { category } from '#lib/category.svelte.ts';
    import { categoryOf, isBarePage } from '#lib/nav.ts';
    import { desk } from '#lib/viewport.svelte.ts';
    import BottomBar from '#lib/components/BottomBar.svelte';
    import Footer from '#lib/components/Footer.svelte';
    import Notices from '#lib/components/Notices.svelte';
    import PwaInstallBanner from '#lib/components/PwaInstallBanner.svelte';
    import SideNav from '#lib/components/SideNav.svelte';

    let { children } = $props();

    let user = $state<User | null>(null);
    let guest = $state(false);
    const bare = $derived(isBarePage(page.url.pathname));
    /** The column is kept while the account loads, so the page does not jump sideways. */
    const side = $derived(desk.current && !bare && !guest);

    $effect(() => {
        if (bare) {
            user = null;
            guest = false;
            return;
        }
        api.me()
            .then((me) => (user = me))
            .catch(() => (guest = true));
    });

    // A title opened from a link or a search can be of another category than the last one used
    $effect(() => {
        const current = categoryOf(page.url.pathname);
        if (current) category.set(current);
    });

    // After a deploy, the open app still runs the old code: pages it has already visited
    // reuse their scripts from memory. Once SvelteKit sees a new version (it checks when the
    // tab comes back into view), make the next navigation a full page load.
    beforeNavigate(({ willUnload, to }) => {
        if (updated.current && !willUnload && to?.url) location.href = to.url.href;
    });

    function isTyping(t: EventTarget | null): boolean {
        if (!(t instanceof HTMLElement)) return false;
        const tag = t.tagName.toLowerCase();
        if (tag === 'input' || tag === 'textarea' || tag === 'select') return true;
        if (t.isContentEditable) return true;
        return false;
    }

    let lastG = 0;

    function onKey(e: KeyboardEvent) {
        if (isTyping(e.target)) return;
        if (e.metaKey || e.ctrlKey || e.altKey) return;

        if (e.key === '/') {
            const input = document.querySelector<HTMLInputElement>('input[data-search], input[type="search"]');
            if (input) {
                e.preventDefault();
                input.focus();
                return;
            }
        }
        if (e.key === 'g') {
            lastG = Date.now();
            return;
        }
        if (lastG && Date.now() - lastG < 1200) {
            lastG = 0;
            if (e.key === 'l') {
                e.preventDefault();
                goto('/');
                return;
            }
            if (e.key === 'd') {
                e.preventDefault();
                goto('/?tab=discover');
                return;
            }
            if (e.key === 'a') {
                e.preventDefault();
                goto('/admin');
                return;
            }
        }
    }

    function onPreloadError(e: Event) {
        e.preventDefault();
        const key = 'pw-preload-reload';
        const last = Number(sessionStorage.getItem(key) || 0);
        if (Date.now() - last < 10000) return;
        sessionStorage.setItem(key, String(Date.now()));
        window.location.reload();
    }

    onMount(() => {
        window.addEventListener('keydown', onKey);
        window.addEventListener('vite:preloadError', onPreloadError);
        return () => {
            window.removeEventListener('keydown', onKey);
            window.removeEventListener('vite:preloadError', onPreloadError);
        };
    });
</script>

<div class="pw-app" class:has-side={side}>
    {#if side}
        {#if user}<SideNav {user} />{:else}<div class="pw-side-blank"></div>{/if}
    {/if}
    <div class="pw-app-main">
        {@render children()}
        <Footer />
    </div>
</div>
{#if user && !desk.current}
    <BottomBar {user} />
{/if}
<PwaInstallBanner />
<Notices />

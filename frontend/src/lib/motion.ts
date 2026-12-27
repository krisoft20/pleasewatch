import { prefersReducedMotion } from 'svelte/motion';

/** Animation lengths in milliseconds and distances in pixels. The same steps are in app.css. */
export const MOTION = {
    get medium() {
        return prefersReducedMotion.current ? 0 : 260;
    },
    get slow() {
        return prefersReducedMotion.current ? 0 : 460;
    },
    rise: 10
};

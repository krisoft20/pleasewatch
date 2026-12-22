import { MediaQuery } from 'svelte/reactivity';

/** Narrower screens get the bottom bar instead of the side menu. */
const DESK_MIN_PX = 861;
/** Room for the side menu, five covers and the details panel. */
const PANEL_MIN_PX = 1180;

export const desk = new MediaQuery(`min-width: ${DESK_MIN_PX}px`);
export const panelFits = new MediaQuery(`min-width: ${PANEL_MIN_PX}px`);

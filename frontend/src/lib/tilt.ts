import { prefersReducedMotion } from 'svelte/motion';

/** Largest angle in degrees, at the edges of the element. */
const MAX_DEG = 11;

/**
 * Follows the mouse with four custom properties: `--rx` and `--ry` are angles,
 * `--mx` and `--my` give the position of the light in percent.
 */
export function tilt(node: HTMLElement) {
    function move(event: PointerEvent) {
        if (event.pointerType !== 'mouse' || prefersReducedMotion.current) return;
        const box = node.getBoundingClientRect();
        const x = (event.clientX - box.left) / box.width;
        const y = (event.clientY - box.top) / box.height;
        node.style.setProperty('--ry', `${(x - 0.5) * 2 * MAX_DEG}deg`);
        node.style.setProperty('--rx', `${(0.5 - y) * 2 * MAX_DEG}deg`);
        node.style.setProperty('--mx', `${x * 100}%`);
        node.style.setProperty('--my', `${y * 100}%`);
    }
    function leave() {
        for (const name of ['--rx', '--ry', '--mx', '--my']) node.style.removeProperty(name);
    }
    node.addEventListener('pointermove', move);
    node.addEventListener('pointerleave', leave);
    return {
        destroy() {
            node.removeEventListener('pointermove', move);
            node.removeEventListener('pointerleave', leave);
        }
    };
}

export const LOGO_BOX = 96;
const MIDDLE = LOGO_BOX / 2;
const CORNER = 23;

/** Colours named in app.css */
export const LOGO_COLORS = { screen: '--pw-accent', ink: '--pw-deep', glint: '#fff' };

// brows turn into smudges in a browser tab, so `small` has none
const DRAWINGS = {
    full: {
        eye: { dx: 19.9, y: 55, rx: 14.6, ry: 18 },
        glints: [
            { dx: 4.2, dy: -7.4, r: 6.1 },
            { dx: -5.3, dy: 7.6, r: 3.2 }
        ],
        brow: { path: 'M15.5 29.5q8.2-1.8 14.6-8.2', width: 6 }
    },
    small: {
        eye: { dx: 20.7, y: 49, rx: 17.5, ry: 24 },
        glints: [{ dx: 4.5, dy: -8.5, r: 8 }]
    }
};

const SIDES = [-1, 1];

/** `corner` 0 = plain square for systems with icon shapes of their own, `face` = size of the eyes and brows */
export function logoShapes(detail, colors, { corner = CORNER, face = 1 } = {}) {
    const { eye, glints, brow } = DRAWINGS[detail];
    const eyes = SIDES.map((side) => {
        const x = MIDDLE + side * eye.dx;
        const lights = glints.map(
            (g) => `<circle cx="${x + g.dx}" cy="${eye.y + g.dy}" r="${g.r}" fill="${colors.glint}"/>`
        );
        return `<ellipse cx="${x}" cy="${eye.y}" rx="${eye.rx}" ry="${eye.ry}" fill="${colors.ink}"/>${lights.join('')}`;
    });
    const mirror = `translate(${LOGO_BOX}) scale(-1 1)`;
    const line =
        brow &&
        `d="${brow.path}" fill="none" stroke="${colors.ink}" stroke-width="${brow.width}" stroke-linecap="round"`;
    const brows = line ? `<path ${line}/><path ${line} transform="${mirror}"/>` : '';
    const middle = `translate(${MIDDLE} ${MIDDLE}) scale(${face}) translate(${-MIDDLE} ${-MIDDLE})`;
    const features = brows + eyes.join('');
    return `<rect width="${LOGO_BOX}" height="${LOGO_BOX}" rx="${corner}" fill="${colors.screen}"/>${face === 1 ? features : `<g transform="${middle}">${features}</g>`}`;
}

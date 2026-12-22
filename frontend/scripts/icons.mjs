// logo icons in static/: CHROME_PATH=... npm run icons
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { LOGO_BOX, LOGO_COLORS, logoShapes } from './logo.mjs';

const STATIC = fileURLToPath(new URL('../static/', import.meta.url));
const STYLES = readFileSync(new URL('../src/app.css', import.meta.url), 'utf8');

const ICONS = [
    { file: 'favicon.png', size: 48, detail: 'small' },
    { file: 'icon-192.png', size: 192, detail: 'full' },
    { file: 'icon-512.png', size: 512, detail: 'full' },
    // android crops to a circle of 80 % of the width, brows have to fit
    { file: 'icon-maskable-512.png', size: 512, detail: 'full', corner: 0, face: 0.9 },
    { file: 'apple-touch-icon.png', size: 180, detail: 'full', corner: 0 }
];

const SVG_ICON = 'favicon.svg';
const LINKED_FROM = ['../static/manifest.json', '../src/app.html'].map((path) => new URL(path, import.meta.url));
const HASH_LENGTH = 8;

const chrome = process.env.CHROME_PATH;
if (!chrome) throw new Error('CHROME_PATH is not set');

// first match = the default theme
const fromStyles = (color) => (color.startsWith('--') ? STYLES.match(new RegExp(`${color}:\\s*([^;]+);`))[1] : color);
const colors = Object.fromEntries(Object.entries(LOGO_COLORS).map(([key, color]) => [key, fromStyles(color)]));

const svg = ({ detail, corner, face, size = LOGO_BOX }) =>
    `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 ${LOGO_BOX} ${LOGO_BOX}">${logoShapes(detail, colors, { corner, face })}</svg>`;

const page = `<!doctype html><script type="module">
for (const { size, svg } of ${JSON.stringify(ICONS.map((icon) => ({ size: icon.size, svg: svg(icon) })))}) {
    const image = new Image();
    image.src = 'data:image/svg+xml,' + encodeURIComponent(svg);
    await image.decode();
    const canvas = Object.assign(document.createElement('canvas'), { width: size, height: size });
    canvas.getContext('2d').drawImage(image, 0, 0);
    document.body.append(Object.assign(document.createElement('pre'), { textContent: canvas.toDataURL() }));
}
</script>`;

// same address = no new icon on the phone, chrome 144+
function stampLinks() {
    const stamps = [...ICONS.map((icon) => icon.file), SVG_ICON].map((file) => {
        const hash = createHash('sha256')
            .update(readFileSync(join(STATIC, file)))
            .digest('hex');
        return { file, hash: hash.slice(0, HASH_LENGTH) };
    });

    for (const url of LINKED_FROM) {
        const linked = stamps.reduce(
            (text, { file, hash }) => text.replace(new RegExp(`"/${file}(\\?v=\\w+)?"`, 'g'), `"/${file}?v=${hash}"`),
            readFileSync(url, 'utf8')
        );
        writeFileSync(url, linked);
    }
}

const work = mkdtempSync(join(tmpdir(), 'pw-icons-'));
try {
    const file = join(work, 'icons.html');
    writeFileSync(file, page);
    const args = [
        '--headless',
        '--disable-gpu',
        `--user-data-dir=${join(work, 'profile')}`,
        '--virtual-time-budget=5000',
        '--dump-dom'
    ];
    const dom = execFileSync(chrome, [...args, pathToFileURL(file).href], {
        encoding: 'utf8',
        maxBuffer: 2 ** 26,
        stdio: ['ignore', 'pipe', 'ignore']
    });
    const drawn = [...dom.matchAll(/<pre>data:image\/png;base64,([^<]+)<\/pre>/g)];
    if (drawn.length !== ICONS.length) throw new Error(`drawn ${drawn.length} of ${ICONS.length} icons`);

    drawn.forEach(([, data], i) => writeFileSync(join(STATIC, ICONS[i].file), Buffer.from(data, 'base64')));
    writeFileSync(join(STATIC, SVG_ICON), svg({ detail: 'small' }) + '\n');
    stampLinks();
} finally {
    rmSync(work, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}

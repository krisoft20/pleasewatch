import { fmtBytes } from '#lib/format.ts';

export function fmtSpeed(bytesPerSecond?: number): string {
    return `${fmtBytes(bytesPerSecond)}/s`;
}

/** Seeds, peers and speed of a running download, for example "12↓ · 3↑ · 4.2 MB/s". */
export function transferStats(download?: { seeds?: number; peers?: number; dlspeed?: number }): string {
    if (!download) return '';
    const { seeds, peers, dlspeed } = download;
    return [
        seeds !== undefined && `${seeds}↓`,
        peers !== undefined && `${peers}↑`,
        dlspeed !== undefined && fmtSpeed(dlspeed)
    ]
        .filter(Boolean)
        .join(' · ');
}

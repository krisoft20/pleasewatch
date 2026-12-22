export function seasonCode(season: number): string {
    return `S${String(season).padStart(2, '0')}`;
}

export function episodeCode(season: number, episode: number): string {
    return `${seasonCode(season)}E${String(episode).padStart(2, '0')}`;
}

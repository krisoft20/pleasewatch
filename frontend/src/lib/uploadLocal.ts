import { uploadError } from '#lib/api.ts';

export const VIDEO_FILES = 'video/*,.mkv,.mp4,.avi,.webm,.m4v,.mov';

/** Sends a video file to the server. XMLHttpRequest is used because fetch gives no upload progress. */
export function uploadLocal(
    mediaId: string,
    file: File,
    { season, onPercent }: { season?: number | null; onPercent: (percent: number) => void }
): Promise<void> {
    const form = new FormData();
    form.append('file', file);
    if (season != null) form.append('season', String(season));

    return new Promise((resolve, reject) => {
        const xhr = new XMLHttpRequest();
        xhr.open('POST', `/api/media/${mediaId}/upload-local`);
        xhr.withCredentials = true;
        xhr.upload.onprogress = (e) => {
            if (e.lengthComputable) onPercent(Math.round((e.loaded / e.total) * 100));
        };
        xhr.onload = () => (xhr.status >= 200 && xhr.status < 300 ? resolve() : reject(new Error(uploadError(xhr))));
        xhr.onerror = () => reject(new Error('upload failed'));
        xhr.send(form);
    });
}

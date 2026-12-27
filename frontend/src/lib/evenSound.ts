/** Quiet parts louder, loud parts quieter. The make-up gain is part of the compressor. */
export const EVEN_SOUND = { threshold: -32, knee: 18, ratio: 5, attack: 0.003, release: 0.25 };
/** Stops short peaks from being clipped. */
export const PEAK_LIMIT = { threshold: -4, knee: 0, ratio: 20, attack: 0.001, release: 0.1 };

/** iPhones and iPads: sound sent through Web Audio stops with the screen off and is missing in HLS streams. */
export function canEvenSound(): boolean {
    if (typeof window === 'undefined' || !('AudioContext' in window)) return false;
    const { userAgent, maxTouchPoints } = navigator;
    return !/iPhone|iPad|iPod/.test(userAgent) && !(/Macintosh/.test(userAgent) && maxTouchPoints > 1);
}

/** Compressor and limiter between `from` and `to`. Returns the function that takes them out. */
export function connectEven(ctx: BaseAudioContext, from: AudioNode, to: AudioNode): () => void {
    const even = new DynamicsCompressorNode(ctx, EVEN_SOUND);
    const limit = new DynamicsCompressorNode(ctx, PEAK_LIMIT);
    from.connect(even).connect(limit).connect(to);
    return () => {
        from.disconnect(even);
        limit.disconnect();
    };
}

const WAKE_EVENTS = ['pointerdown', 'keydown'] as const;

/**
 * Sound of the player's elements with the loudness evened out. An element taken over once stays here:
 * the browser has no way back, so switching off only takes the compressor out.
 */
export class EvenSound {
    #ctx = new AudioContext();
    #input = new GainNode(this.#ctx);
    #output = new GainNode(this.#ctx);
    #sources = new Map<HTMLMediaElement, MediaElementAudioSourceNode>();
    #waiting = new Set<HTMLMediaElement>();
    #takeOut: (() => void) | null = null;
    #onTaken: () => void;

    /** `onTaken`: called when the volume of an element has to be set again. */
    constructor(onTaken: () => void) {
        this.#onTaken = onTaken;
        this.#output.connect(this.#ctx.destination);
        this.#input.connect(this.#output);
        this.#ctx.addEventListener('statechange', this.#takeWaiting);
        for (const name of WAKE_EVENTS) window.addEventListener(name, this.wake);
        this.wake();
    }

    /** Browsers start sound only after a click or a key press. */
    wake = () => {
        if (this.#ctx.state !== 'running' && this.#ctx.state !== 'closed') this.#ctx.resume().catch(() => {});
    };

    set on(on: boolean) {
        if (on === !!this.#takeOut) return;
        if (on) {
            this.#input.disconnect(this.#output);
            this.#takeOut = connectEven(this.#ctx, this.#input, this.#output);
        } else {
            this.#takeOut?.();
            this.#takeOut = null;
            this.#input.connect(this.#output);
        }
    }

    /** Takes over the sound of an element, once sound is allowed. Before that the element would go silent. */
    take(element: HTMLMediaElement) {
        if (this.#sources.has(element)) return;
        this.#waiting.add(element);
        this.#takeWaiting();
    }

    drop(element: HTMLMediaElement) {
        this.#waiting.delete(element);
        this.#sources.get(element)?.disconnect();
        this.#sources.delete(element);
    }

    has(element: HTMLMediaElement): boolean {
        return this.#sources.has(element);
    }

    /** Volume after the compressor, so quiet listening is evened out the same way. */
    set volume(volume: number) {
        this.#output.gain.value = volume;
    }

    close() {
        for (const name of WAKE_EVENTS) window.removeEventListener(name, this.wake);
        this.#ctx.removeEventListener('statechange', this.#takeWaiting);
        void this.#ctx.close();
    }

    #takeWaiting = () => {
        if (this.#ctx.state !== 'running' || this.#waiting.size === 0) return;
        for (const element of this.#waiting) {
            const source = new MediaElementAudioSourceNode(this.#ctx, { mediaElement: element });
            source.connect(this.#input);
            this.#sources.set(element, source);
        }
        this.#waiting.clear();
        this.#onTaken();
    };
}

import { explain } from '#lib/errors.ts';

export type Question = {
    title: string;
    body?: string;
    /** Text of the button that agrees. */
    action: string;
    danger?: boolean;
};
export type Note = { id: number; text: string; failed: boolean };

const NOTE_MS = 5000;

/** Questions and short messages, drawn by Notices.svelte above every page. */
class Notices {
    question = $state<Question | null>(null);
    notes = $state<Note[]>([]);
    #answer: ((agreed: boolean) => void) | null = null;
    #nextId = 0;

    ask(question: Question): Promise<boolean> {
        this.#answer?.(false);
        this.question = question;
        return new Promise((resolve) => (this.#answer = resolve));
    }

    answer(agreed: boolean) {
        this.#answer?.(agreed);
        this.#answer = null;
        this.question = null;
    }

    add(text: string, failed: boolean) {
        const id = this.#nextId++;
        this.notes = [...this.notes, { id, text, failed }];
        setTimeout(() => this.drop(id), NOTE_MS);
    }

    drop(id: number) {
        this.notes = this.notes.filter((note) => note.id !== id);
    }
}

export const notices = new Notices();

/** Resolves to true after a click on the action button. */
export const ask = (question: Question) => notices.ask(question);
export const tell = (text: string) => notices.add(text, false);
export const tellError = (error: unknown, fallback: string) => notices.add(explain(error, fallback), true);

import { t } from '#lib/i18n.svelte.ts';
import { ask } from '#lib/notices.svelte.ts';

/** Questions asked in more than one place. Each resolves to true when the answer is yes. */

export function askRemoveTitle(title: string): Promise<boolean> {
    return ask({ title: t('lib.remove_confirm', { title }), action: t('common.remove'), danger: true });
}

export function askCancelDownload(): Promise<boolean> {
    return ask({
        title: t('media.cancel_confirm'),
        body: t('media.cancel_confirm.body'),
        action: t('media.cancel_download'),
        danger: true
    });
}

/** Asked before a book file with edits outside the master copy is replaced. */
export function askReplaceEditedBook(edits: number): Promise<boolean> {
    return ask({
        title: t('edit.unmerged_confirm'),
        body: t('edit.unmerged_confirm.body', { n: edits }),
        action: t('edit.unmerged_confirm.action'),
        danger: true
    });
}

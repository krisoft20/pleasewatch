import { api } from '#lib/api.ts';
import type { AdminTab } from '#lib/nav.ts';

/** Numbers beside the admin sections: accounts waiting for approval and downloads in progress. */
class AdminCounts {
    byTab = $state<Partial<Record<AdminTab, number>>>({});

    async refresh() {
        try {
            const { users, downloads } = await api.adminMetrics();
            this.byTab = { users: users.pending, downloads: downloads.active };
        } catch (e) {
            console.error('[admin] counts failed', e);
        }
    }
}

export const adminCounts = new AdminCounts();

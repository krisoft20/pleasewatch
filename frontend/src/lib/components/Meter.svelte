<script lang="ts" module>
    export type Level = 'plain' | 'ok' | 'warn' | 'bad';

    /** Level of a share between 0 and 1 of something that can run out. */
    export function levelOf(share: number, warn: number, bad: number): Level {
        return share >= bad ? 'bad' : share >= warn ? 'warn' : 'ok';
    }
</script>

<script lang="ts">
    let {
        share,
        rest = 0,
        level = 'plain',
        label
    }: { share: number; rest?: number; level?: Level; label?: string } = $props();

    const pct = (value: number) => `${Math.min(1, Math.max(0, value)) * 100}%`;
</script>

<span
    class="meter {level}"
    role={label ? 'meter' : undefined}
    aria-label={label}
    aria-valuenow={label ? Math.round((share + rest) * 100) : undefined}
    aria-valuemin={label ? 0 : undefined}
    aria-valuemax={label ? 100 : undefined}
>
    <i style:width={pct(share)}></i>
    {#if rest > 0}<i class="rest" style:width={pct(rest)}></i>{/if}
</span>

<style>
    .meter {
        --fill: var(--pw-accent);
        display: flex;
        gap: 2px;
        height: 6px;
        overflow: hidden;
        border-radius: 99px;
        background: var(--pw-up3);
    }
    .ok {
        --fill: var(--pw-ok);
    }
    .warn {
        --fill: var(--pw-star);
    }
    .bad {
        --fill: var(--pw-danger);
    }
    i {
        min-width: 3px;
        border-radius: 99px;
        background: var(--fill);
        transition: width var(--pw-slow) var(--pw-ease);
    }
    .rest {
        background: var(--pw-fg-faint);
    }
</style>

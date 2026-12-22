<script lang="ts">
    let {
        label,
        value,
        min,
        max,
        step = 1,
        unit = '',
        format = (v: number) => `${v}${unit}`,
        onChange
    }: {
        label: string;
        value: number;
        min: number;
        max: number;
        step?: number;
        unit?: string;
        format?: (value: number) => string;
        onChange: (value: number) => void;
    } = $props();
</script>

<label>
    <span>{label}<b>{format(value)}</b></span>
    <input type="range" {min} {max} {step} {value} oninput={(e) => onChange(e.currentTarget.valueAsNumber)} />
</label>

<style>
    label {
        display: grid;
        gap: 8px;
    }
    span {
        display: flex;
        justify-content: space-between;
        color: var(--pw-fg-dim);
        font-size: 13px;
    }
    b {
        color: var(--pw-fg);
        font-weight: 600;
        font-variant-numeric: tabular-nums;
    }
    input {
        width: 100%;
        margin: 0;
        accent-color: var(--pw-accent);
        cursor: pointer;
    }
</style>

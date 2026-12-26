<script lang="ts">
    let { on }: { on: boolean } = $props();
</script>

<i class="switch" class:on></i>

<style>
    .switch {
        position: relative;
        flex: none;
        width: 36px;
        height: 21px;
        border-radius: 99px;
        background: var(--pw-up3);
        transition: background var(--pw-medium);
    }
    .switch::after {
        position: absolute;
        top: 3px;
        left: 3px;
        width: 15px;
        height: 15px;
        border-radius: 50%;
        background: var(--pw-fg);
        transition: translate var(--pw-medium) var(--pw-ease);
        content: '';
    }
    .on {
        background: var(--pw-accent);
    }
    .on::after {
        background: var(--pw-on-accent);
        translate: 15px 0;
    }
</style>

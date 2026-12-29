<script lang="ts">
  /** Labels with their values, in an opened `Expand.Row`. Goes with it. */
  let { facts }: { facts: { label: string; value?: string | null; mono?: boolean }[] } = $props();
</script>

<div class="flex flex-wrap items-baseline gap-x-4 gap-y-1 text-sm">
  {#each facts as f (f.label)}
    <span class="inline-flex items-baseline gap-1.5">
      <span class="text-xs tracking-wider text-muted-foreground uppercase">{f.label}</span>
      <span class={f.mono ? "font-mono text-xs" : ""}>{f.value}</span>
    </span>
  {/each}
</div>

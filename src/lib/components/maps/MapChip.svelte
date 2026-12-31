<script lang="ts">
  // A button over a map that shows one kind of thing on it.
  let { icon, hue, name, n, on, onclick }: { /** A 24-unit stroke path. */ icon: string; hue: string; name: string; n: number; on: boolean; onclick: () => void } = $props();
</script>

<button type="button" class="chip" class:on aria-pressed={on} style="--hue: var({hue})" {onclick}>
  <svg viewBox="0 0 24 24" aria-hidden="true"><path d={icon} /></svg>{name}<span>{n.toLocaleString("en-US")}</span>
</button>

<style>
  .chip {
    all: unset;
    box-sizing: border-box;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 30px;
    padding: 0 11px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    font-size: var(--text-small);
    white-space: nowrap;
    color: var(--text);
    cursor: pointer;
  }
  svg {
    width: 15px;
    height: 15px;
    fill: none;
    stroke: color-mix(in srgb, var(--hue) 85%, var(--text));
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  span {
    color: var(--text-dim);
    font-variant-numeric: tabular-nums;
  }
  .chip:hover {
    background: color-mix(in srgb, var(--text) 4%, transparent);
  }
  .chip:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 1px;
  }
  .chip.on {
    border-color: var(--accent-border);
    background: var(--accent-fill-weak);
    color: var(--text-strong);
  }
</style>

<script lang="ts">
  // Which services the star map marks: any number of them, so the list stays
  // open while one picks. Its button shows the symbols the map uses.
  import { Popup } from "@veelume/ui";
  import type { Service } from "$lib/bindings";
  import { service } from "$lib/maps/star/services";

  let {
    services,
    picked,
    open = $bindable(false),
    onpick,
  }: {
    /** The ones some place has. */
    services: Service[];
    picked: Service[];
    open?: boolean;
    onpick: (picked: Service[]) => void;
  } = $props();

  /** So many symbols fit on the button. */
  const FIT = 5;
  const groups = $derived([
    { name: "Services", of: services.filter((s) => !service(s).shop) },
    { name: "Shops", of: services.filter((s) => service(s).shop) },
  ]);
  const toggle = (s: Service) => onpick(services.filter((x) => (x === s ? !picked.includes(s) : picked.includes(x))));
  let list = $state<HTMLDivElement>();
  function onkeydown(e: KeyboardEvent) {
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (!step) return;
    e.preventDefault();
    const all = [...(list?.querySelectorAll("button") ?? [])];
    all.at((all.indexOf(document.activeElement as HTMLButtonElement) + step) % all.length)?.focus();
  }
</script>

{#snippet icon(s: Service)}<svg viewBox="0 0 24 24" aria-hidden="true"><path d={service(s).icon} /></svg>{/snippet}

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="pick" {onkeydown}>
  <button type="button" class="trigger" class:open aria-haspopup="menu" aria-expanded={open} aria-label="Which services: {picked.map((s) => service(s).name).join(', ') || 'none'}" onclick={() => (open = !open)}>
    {#if !picked.length}<span class="none">Pick services</span>
    {:else if picked.length === 1}{@render icon(picked[0])}<span class="one">{service(picked[0]).name}</span>
    {:else}
      {#each picked.length > FIT ? picked.slice(0, FIT - 1) : picked as s (s)}{@render icon(s)}{/each}
      {#if picked.length > FIT}<span>+{picked.length - FIT + 1}</span>{/if}
    {/if}
    <svg class="more" viewBox="0 0 10 6" aria-hidden="true"><path d="M1 1l4 4 4-4" /></svg>
  </button>
  <Popup {open} onclose={() => (open = false)} label="Which services" offset={6} class="service-pop">
    <div bind:this={list} role="menu" class="list">
      {#each groups as g (g.name)}
        <div role="group" aria-label={g.name}>
          <h4>{g.name}</h4>
          {#each g.of as s (s)}
            {@const on = picked.includes(s)}
            <button type="button" role="menuitemcheckbox" aria-checked={on} onclick={() => toggle(s)}>
              {@render icon(s)}<span>{service(s).name}</span>{#if on}<i aria-hidden="true">✓</i>{/if}
            </button>
          {/each}
        </div>
      {/each}
    </div>
    <button type="button" class="clear" disabled={!picked.length} onclick={() => onpick([])}>Clear</button>
  </Popup>
</div>

<style>
  .pick {
    display: grid;
  }
  button {
    all: unset;
    box-sizing: border-box;
    cursor: pointer;
  }
  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  .trigger {
    display: flex;
    align-items: center;
    gap: 7px;
    height: 36px;
    min-width: 0;
    padding: 0 10px 0 11px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg);
    font-size: 0.84rem;
    color: var(--text);
  }
  .trigger:hover {
    border-color: color-mix(in srgb, var(--accent) 50%, transparent);
  }
  .trigger.open {
    border-color: var(--accent);
  }
  .trigger svg {
    stroke: color-mix(in srgb, var(--hue-apricot) 70%, var(--text));
  }
  .one {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .none {
    color: var(--text-dim);
  }
  svg {
    flex: none;
    width: 15px;
    height: 15px;
    fill: none;
    stroke: var(--text-dim);
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .trigger .more {
    width: 10px;
    height: 6px;
    margin-left: auto;
    stroke: var(--text-dim);
    stroke-width: 1.5;
  }
  .pick :global(.service-pop) {
    width: 190px;
    padding: 4px;
  }
  h4 {
    margin: 6px 8px 2px;
    font-family: var(--font-body);
    font-size: 0.75rem;
    font-weight: normal;
    letter-spacing: 0;
    text-transform: none;
    color: var(--text-dim);
  }
  .list button {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    height: 30px;
    padding: 0 8px;
    border-radius: var(--radius);
    font-size: 0.84rem;
    color: var(--text-dim);
  }
  .list button:hover {
    background: color-mix(in srgb, var(--text) 5%, transparent);
    color: var(--text);
  }
  .list [aria-checked="true"] {
    color: var(--text-strong);
  }
  .list [aria-checked="true"] svg {
    stroke: var(--hue-apricot);
  }
  i {
    margin-left: auto;
    font-style: normal;
    color: var(--accent);
  }
  .clear {
    width: 100%;
    margin-top: 4px;
    padding: 6px 8px;
    border-top: 1px solid var(--border);
    font-size: 0.8rem;
    color: var(--text-dim);
  }
  .clear:hover {
    color: var(--text);
  }
  .clear:disabled {
    cursor: default;
    color: var(--text-faint);
  }
</style>

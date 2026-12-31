<script lang="ts">
  // Services by name, two in a row: in the hover card and in an opened row.
  // `short`: only their symbols, in one line, for a row of a list.
  import type { Service } from "$lib/bindings";
  import { service } from "$lib/maps/star/services";

  let {
    of,
    lit = [],
    short = false,
  }: {
    of: Service[];
    /** The ones the map shows. */
    lit?: Service[];
    short?: boolean;
  } = $props();
</script>

<ul class:short>
  {#each of as s (s)}
    <li class:lit={lit.includes(s)} data-tip={short ? service(s).name : undefined}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d={service(s).icon} /></svg><span>{service(s).name}</span>
    </li>
  {/each}
</ul>

<style>
  ul {
    display: grid;
    grid-template-columns: repeat(2, max-content);
    gap: 5px 16px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 0.8rem;
    white-space: nowrap;
    color: var(--text);
  }
  svg {
    flex: none;
    width: 14px;
    height: 14px;
    fill: none;
    stroke: var(--text-dim);
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .lit svg {
    stroke: var(--hue-apricot);
  }
  .short {
    display: flex;
    gap: 6px;
  }
  .short span {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
  .short li:not(.lit) svg {
    stroke: color-mix(in srgb, var(--text-dim) 70%, transparent);
  }
</style>

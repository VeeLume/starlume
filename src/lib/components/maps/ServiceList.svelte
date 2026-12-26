<script lang="ts">
  // Services by name, two in a row: in the hover card and in an opened row.
  import type { Service } from "$lib/bindings";
  import { service } from "$lib/maps/star/services";

  let { of }: { of: Service[] } = $props();
</script>

<ul>
  {#each of as s (s)}
    <li><svg viewBox="0 0 24 24" aria-hidden="true"><path d={service(s).icon} /></svg>{service(s).name}</li>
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
</style>

<script lang="ts">
  // The columns of a page that browses a catalog (Contracts, Crafting, Items): what
  // the list is of on the left, the list, and the picked thing on the right. In
  // a narrower window the left column is a menu in the list's head, and in a
  // small one the picked thing takes the list's place until Escape or its way
  // back.
  import type { Snippet } from "svelte";
  import { Popup } from "@veelume/ui";
  import Chevron from "$lib/components/Chevron.svelte";

  let {
    beside = $bindable(true),
    wide = $bindable(true),
    rail,
    railLabel,
    heading,
    listLabel,
    head,
    list,
    pane,
    picked,
    onback,
  }: {
    /** Set here: the picked thing has a place beside the list. */
    beside?: boolean;
    /** Set here: the left column is there, not a menu. */
    wide?: boolean;
    /** The left column. It calls what it is given once something is picked. */
    rail: Snippet<[close: () => void]>;
    railLabel: string;
    /** What is picked in the left column, for its menu. */
    heading: string;
    listLabel: string;
    /** Above the list. It is given the menu where there is no left column, to
     *  stand in place of a title. */
    head?: Snippet<[menu: Snippet | undefined]>;
    list: Snippet;
    pane: Snippet;
    /** Something of the list was picked. */
    picked: boolean;
    onback: () => void;
  } = $props();

  let width = $state(0);
  $effect.pre(() => {
    wide = width === 0 || width >= 1120;
    beside = width === 0 || width >= 840;
  });
  let open = $state(false);
  const close = () => (open = false);

  function onkeydown(e: KeyboardEvent) {
    if (e.key !== "Escape" || beside || !picked || e.defaultPrevented) return;
    if ((e.target as HTMLElement | null)?.closest("input, textarea, select, [role=listbox], [role=menu]")) return;
    onback();
  }
</script>

<svelte:window {onkeydown} />

{#snippet menu()}
  <span class="menu">
    <button type="button" aria-haspopup="dialog" aria-expanded={open} onclick={() => (open = !open)}>{heading}<Chevron {open} /></button>
    <Popup {open} onclose={close} label={railLabel} class="browse-rail">{@render rail(close)}</Popup>
  </span>
{/snippet}

<div class="cols" class:wide class:beside bind:clientWidth={width}>
  {#if wide}<aside>{@render rail(close)}</aside>{/if}
  {#if beside || !picked}
    <section aria-label={listLabel}>
      {#if head}<div class="head">{@render head(wide ? undefined : menu)}</div>{:else if !wide}<div class="head">{@render menu()}</div>{/if}
      <div class="list">{@render list()}</div>
    </section>
  {/if}
  {#if beside || picked}{@render pane()}{/if}
</div>

<style>
  /* The lists end at the window's edge, as a page that scrolls does. */
  .cols {
    flex: 1;
    display: grid;
    grid-template: minmax(0, 1fr) / minmax(0, 1fr);
    column-gap: 20px;
    min-height: 0;
    margin-bottom: calc(-1 * var(--content-pad));
  }
  .cols.beside {
    --pane: var(--browse-pane, clamp(420px, 36%, 580px));
    grid-template-columns: minmax(0, 1fr) var(--pane);
  }
  .cols.wide {
    grid-template-columns: var(--browse-rail-width, 256px) minmax(0, 1fr) var(--pane);
  }
  aside {
    min-height: 0;
  }
  section {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .head {
    container: head / inline-size;
    padding-bottom: 2px;
  }
  .menu {
    position: relative;
    display: inline-flex;
  }
  .menu > button {
    all: unset;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-height: 32px;
    padding-inline: 10px;
    margin-left: -10px;
    border-radius: var(--radius);
    font: 600 var(--type-title) / 1.4 var(--font-sans);
    cursor: pointer;
  }
  .menu > button:hover {
    background: var(--secondary);
  }
  .menu > button:focus-visible {
    outline: 2px solid var(--primary);
  }
  .menu :global(.browse-rail) {
    width: 300px;
    height: min(640px, 70vh);
    padding: 6px 6px 0;
  }
  .list {
    flex: 1;
    display: flex;
    min-height: 0;
    container: rows / inline-size;
  }
  /* The picked thing is what stands out, so the list lies on the page itself. */
  .list :global([data-region]) {
    border: 0;
    border-radius: 0;
    background: transparent;
  }
  .list :global(li[data-key]) {
    padding-left: 0 !important;
  }
  .list :global(li:not([data-key]) > div) {
    padding-inline: 10px;
  }
</style>

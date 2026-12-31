<script lang="ts">
  /**
   * A row that opens its details underneath, taken over from kit 0.1.
   *
   * On the way out: the kit shows details beside a list, never under the row
   * (kit 0.2). Each page here leaves this behind with its own design pass, so
   * nothing new is built on it.
   *
   *   [ gutter ] [ caret ] [ title (+ meta) ] ……… [ right ] [ actions ]
   *
   * Passing `children` is what makes a row open. Without them it is a line.
   */
  import { tick, type Snippet } from "svelte";

  let {
    title,
    subtitle,
    open = false,
    ontoggle,
    gutter,
    meta,
    right,
    actions,
    children,
  }: {
    title: string;
    subtitle?: string;
    /** Controlled: the row reports the click and shows what it is told. */
    open?: boolean;
    ontoggle?: () => void;
    /** Leading slot of fixed width, so what is in it lines up down the list. */
    gutter?: Snippet;
    meta?: Snippet;
    right?: Snippet;
    /** Trailing controls, outside the part that toggles. */
    actions?: Snippet;
    children?: Snippet;
  } = $props();

  let node: HTMLElement | undefined;

  /** The clicked row stays under the cursor: where only one row is open at a
   * time, closing one above would pull it away. Corrected after `tick()`, and
   * once more after a frame, since a windowed list lays out again there. A
   * hidden window runs no frames, hence the timeout beside it. */
  function toggle() {
    if (!ontoggle) return;
    const scroller = scrollParent(node);
    const before = node?.getBoundingClientRect().top;
    ontoggle();
    if (!scroller || before === undefined || !node) return;
    const correct = () => {
      if (!node) return;
      const delta = node.getBoundingClientRect().top - before;
      if (delta !== 0) scroller.scrollTop += delta;
    };
    void tick().then(() => {
      correct();
      let done = false;
      const late = () => {
        if (done) return;
        done = true;
        correct();
      };
      requestAnimationFrame(late);
      setTimeout(late, 40);
    });
  }

  function scrollParent(from: HTMLElement | undefined): HTMLElement | null {
    for (let el = from?.parentElement; el; el = el.parentElement) {
      const y = getComputedStyle(el).overflowY;
      if ((y === "auto" || y === "scroll") && el.scrollHeight > el.clientHeight) return el;
    }
    return null;
  }
</script>

<div bind:this={node} class="border-b border-border last:border-b-0">
  <div class="flex items-stretch">
    {#if gutter}
      <div class="flex w-10 shrink-0 items-center justify-center py-2">{@render gutter()}</div>
    {/if}
    {#if children}
      <button
        type="button"
        class="flex min-w-0 flex-1 items-center gap-3 py-2 pr-2 text-left text-sm hover:bg-muted"
        aria-expanded={open}
        onclick={toggle}
      >
        <span class="w-4 shrink-0 text-xs text-muted-foreground">{open ? "▾" : "▸"}</span>
        {@render body()}
      </button>
    {:else}
      <div class="flex min-w-0 flex-1 items-center gap-3 py-2 pr-2 text-sm">{@render body()}</div>
    {/if}
    {#if actions}
      <div class="flex shrink-0 items-center gap-1 pr-2">{@render actions()}</div>
    {/if}
  </div>
  {#if children && open}
    <div class="pr-3 pb-3" style:padding-left="{(gutter ? 40 : 0) + 28}px">{@render children()}</div>
  {/if}
</div>

{#snippet body()}
  <span class="min-w-0 flex-1">
    <span class="block truncate font-medium">{title}</span>
    {#if subtitle}<span class="block truncate text-xs text-muted-foreground">{subtitle}</span>{/if}
    {#if meta}<span class="mt-0.5 flex flex-wrap items-center gap-1">{@render meta()}</span>{/if}
  </span>
  {#if right}<span class="shrink-0 text-xs text-muted-foreground tabular-nums">{@render right()}</span>{/if}
{/snippet}

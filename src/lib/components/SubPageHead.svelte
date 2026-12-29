<script lang="ts">
  // The head of a page the sidebar lists under its section: its name, and at
  // the end what holds for all of it (the build, the channel).
  import type { Snippet } from "svelte";

  let { title, children }: { title: string; children?: Snippet } = $props();
</script>

<header>
  <h1>{title}</h1>
  <span class="grow"></span>
  {@render children?.()}
</header>

<style>
  header {
    display: flex;
    align-items: baseline;
    gap: 12px;
    min-width: 0;
  }
  h1 {
    margin: 0;
    font-family: var(--font-display);
    font-size: 1.6rem;
    font-weight: var(--weight-bold);
    color: var(--text-strong);
  }
  .grow {
    flex: 1;
  }
</style>

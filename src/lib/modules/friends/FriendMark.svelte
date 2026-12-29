<script lang="ts">
  // A friend's initials with a presence dot: green in the universe, amber in
  // the menu, none offline.
  import type { ScFriend } from "$lib/bindings";
  import Monogram from "$lib/components/Monogram.svelte";

  let { friend, size = 32 }: { friend: ScFriend; size?: number } = $props();
</script>

<span class="mark" class:off={!friend.place}>
  <Monogram name={friend.name} {size} />
  {#if friend.place}<i class:menu={friend.place === "menu"}></i>{/if}
</span>

<style>
  .mark {
    position: relative;
    flex: none;
    display: block;
  }
  .off {
    opacity: 0.55;
  }
  i {
    position: absolute;
    right: -1px;
    bottom: -1px;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--success);
    border: 2px solid var(--bg);
  }
  i.menu {
    background: var(--warning);
  }
</style>

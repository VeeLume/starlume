<script lang="ts">
  // Friends before the opt-in: the list comes from an unofficial API, so
  // nothing is read until the user allows it. The terms stand beside the
  // button, and pressing it is the consent (as on a What's-new page).
  import { Button } from "@veelume/ui";
  import { settingsStore } from "$lib/state/settings.svelte";
  import { allowFeature, unofficialTerms } from "$lib/unofficial";

  let error = $state("");
  const online = $derived(settingsStore.current?.online_enabled ?? false);

  async function turnOn() {
    error = (await allowFeature("friends", true))?.message ?? "";
  }
</script>

<div class="notice">
  <p>See which of your in-game friends are online, in the menu or in the universe.</p>
  <p class="dim">{unofficialTerms(["Friends"])}</p>
  {#if online}
    <Button onclick={() => void turnOn()}>Show my friends</Button>
  {:else}
    <p class="dim">
      Online features are off. <a href="/settings/online">Settings</a> turns them on.
    </p>
  {/if}
  {#if error}<p class="error">{error}</p>{/if}
</div>

<style>
  .notice {
    max-width: 60ch;
  }
  p {
    margin: 0 0 12px;
  }
</style>

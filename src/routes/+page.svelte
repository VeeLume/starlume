<script lang="ts">
  // Home: cards answering "can I play?" and "what is going on?", on the kit's
  // dashboard. The shell and the enabled modules have the cards
  // ($lib/home/cards); where they stand is the user's, saved Rust-side as
  // `AppSettings.home_cards` (frontend rule 6). Cards read stores only:
  // Home fetches nothing and starts no polling.
  import PageBar from "$lib/components/PageBar.svelte";
  import { Button, Dashboard, type PlacedCard } from "@veelume/ui";
  import { SlidersHorizontal } from "lucide-svelte";
  import { settingsStore, applySettings } from "$lib/state/settings.svelte";
  import { homeCards } from "$lib/home/cards";
  import { toArrangement, toPrefs } from "$lib/home/layout";

  const settings = $derived(settingsStore.current);
  const cards = $derived(homeCards(settings?.enabled_modules ?? []));
  const arrangement = $derived(toArrangement(settings?.home_cards ?? [], cards));

  let arranging = $state(false);
  let error = $state("");

  async function save(next: readonly PlacedCard[] | null) {
    const err = await applySettings({ home_cards: toPrefs(next, settings?.home_cards ?? []) });
    error = err ? err.message : "";
  }
</script>

<div class="home">
  <PageBar title="Home" />

  {#if error}<p class="error">{error}</p>{/if}

  {#if settings}
    <Dashboard {cards} bind:arrangement={() => arrangement, (next) => void save(next ?? null)} bind:arranging />
    <!-- Under the cards: a row of its own above them would only hold this. -->
    <div class="foot">
      <Button variant="ghost" disabled={arranging} onclick={() => (arranging = true)}>
        <SlidersHorizontal size={15} /> Customize
      </Button>
    </div>
  {/if}
</div>

<style>
  .home {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .foot {
    display: flex;
    justify-content: flex-end;
  }
</style>

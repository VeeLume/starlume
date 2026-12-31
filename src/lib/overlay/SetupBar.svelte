<script lang="ts">
  // What the Overlay page arranges: every ship together or one with places of
  // its own, and the picture of the game it is arranged on, which the player
  // takes from the running game or picks from their screenshots.
  import { open as pickFile } from "@tauri-apps/plugin-dialog";
  import { Button, Select } from "@veelume/ui";
  import { Camera, Image, X } from "lucide-svelte";
  import { overlayPictures, removePicture, takePicture, usePicture } from "$lib/state/overlay.svelte";
  import type { SetupId, SetupOption } from "./setups";

  let {
    ship,
    options,
    onpick,
    onerror,
  }: {
    ship: SetupId;
    options: SetupOption[];
    onpick: (ship: SetupId) => void;
    /** What went wrong; "" when it went well. */
    onerror: (message: string) => void;
  } = $props();

  let busy = $state(false);
  const own = $derived(overlayPictures.all.some((p) => p.ship === ship));

  async function run(change: () => Promise<string>) {
    busy = true;
    onerror(await change());
    busy = false;
  }
  async function choose() {
    const of = ship;
    const path = await pickFile({ multiple: false, filters: [{ name: "Screenshots", extensions: ["png", "jpg", "jpeg"] }] });
    if (typeof path === "string") await run(() => usePicture(of, path));
  }
</script>

<div class="bar">
  <div class="ship">
    <Select class="w-full" label="Arrange it for" {options} value={ship ?? ""} onchange={(v) => onpick(v || null)} />
  </div>
  <span class="tools">
    {#if own}
      <Button
        variant="ghost"
        disabled={busy}
        title={ship === null ? "Remove your picture, back to the example" : "Remove this ship's picture, back to the one for every ship"}
        onclick={() => run(() => removePicture(ship))}
      >
        <X size={16} />
      </Button>
    {/if}
    <Button variant="secondary" disabled={busy} title="A screenshot of yours. It is copied and stays on this PC." onclick={choose}>
      <Image size={16} /> Pick a screenshot
    </Button>
    <Button
      variant="secondary"
      disabled={busy}
      title="What the game shows right now, without the overlay. It may be behind this window, but not minimised."
      onclick={() => run(() => takePicture(ship))}
    >
      <Camera size={16} /> Take a picture
    </Button>
  </span>
</div>

<style>
  .bar,
  .tools {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .bar {
    justify-content: space-between;
  }
  .ship {
    flex: 0 1 280px;
    min-width: 200px;
  }
</style>

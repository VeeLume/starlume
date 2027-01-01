<script lang="ts">
  // A ship's hologram seen straight from above or from its side, nose to the
  // left, showing so many metres across: next to others of the same width it
  // stands at their scale. Lines behind it mark the metres. Seen from far off
  // through a long lens, so what is near does not look larger.
  import type { ShipScene as DrawnScene, ShipView } from "@veelume/sc-render";
  import { ShipViewport } from "@veelume/sc-render/svelte";
  import { tauriSource } from "@veelume/sc-render/tauri";
  import type { ShipScene } from "$lib/bindings";

  let { scene, wide, step, side }: { scene: ShipScene | null; /** Metres across. */ wide: number; /** Metres between the lines. */ step: number; side: boolean } = $props();

  const FOV = 6;
  let view = $state<ShipView | null>(null);
  let drawn = $state<ShipScene | null>(null);
  let w = $state(0);
  let h = $state(0);

  $effect(() => {
    const [v, s] = [view, scene];
    if (!v || !s) return;
    v.controls.enabled = false;
    v.show(s as DrawnScene)
      .then(() => {
        if (scene === s) drawn = s;
      })
      .catch((e) => console.warn("the ship holo failed:", e));
  });
  $effect(() => {
    if (!view || !drawn || !w || !h) return;
    const { camera, controls, centre } = view;
    const far = wide / (2 * Math.tan((FOV * Math.PI) / 360) * (w / h));
    camera.fov = FOV;
    camera.near = far / 10;
    camera.far = far * 3;
    controls.target.copy(centre);
    camera.position.copy(centre);
    if (side) camera.position.x -= far;
    else {
      // Not straight down, which has no left and right.
      camera.position.x -= far * 0.0005;
      camera.position.z += far;
    }
    camera.updateProjectionMatrix();
    controls.update();
    view.render();
  });
</script>

<div class="scale" bind:clientWidth={w} bind:clientHeight={h} style:--step="{(step / wide) * 100}%">
  <div class="model" class:drawn={!!drawn}><ShipViewport source={tauriSource()} bind:view options={{ mode: "holo", background: false, grid: false }} /></div>
</div>

<style>
  .scale {
    position: relative;
    height: 100%;
    overflow: hidden;
    border-radius: inherit;
    background: repeating-linear-gradient(to right, color-mix(in oklab, var(--foreground) 9%, transparent) 0 1px, transparent 1px var(--step)), var(--bg-sunk);
  }
  .model {
    position: absolute;
    inset: 0;
    pointer-events: none;
    opacity: 0;
    transition: opacity 240ms var(--easing);
  }
  .drawn {
    opacity: 1;
  }
</style>

<script lang="ts">
  import { Segmented, Settings, Switch } from "@veelume/ui";
  import { settingsStore, applySettings, loadSettings } from "$lib/state/settings.svelte";
  import type { OverlayDebugMode } from "$lib/bindings";
  import { onMount } from "svelte";

  const settings = $derived(settingsStore.current);
  let error = $state("");
  let exeInput = $state("");

  onMount(async () => {
    await loadSettings();
    exeInput = settingsStore.current?.overlay_debug.exe ?? "";
  });

  async function apply(patch: Parameters<typeof applySettings>[0]) {
    error = "";
    const err = await applySettings(patch);
    if (err) error = err.message;
  }

  function setDebug(patch: Partial<{ mode: OverlayDebugMode; exe: string }>) {
    if (!settings) return;
    void apply({ overlay_debug: { ...settings.overlay_debug, ...patch } });
  }

  function toggleLayer(id: string, on: boolean) {
    if (!settings) return;
    const rest = (settings.overlay_layers ?? []).filter((l) => l !== id);
    void apply({ overlay_layers: on ? [...rest, id] : rest });
  }

  const MODES: { value: OverlayDebugMode; label: string }[] = [
    { value: "off", label: "Over the game" },
    { value: "always", label: "Always" },
    { value: "follow", label: "Over a program" },
  ];
</script>

<Settings.Page title="Overlay">
  {#if settings}
    <Settings.Section title="Overlay">
      <Settings.Row
        label="Show the overlay"
        hint="A click-through layer over Star Citizen, only while the game is in front. Closes when the game ends."
      >
        <Switch
          label="Show the overlay"
          checked={settings.overlay_enabled}
          onchange={(v) => apply({ overlay_enabled: v })}
        />
      </Settings.Row>
    </Settings.Section>

    {#if settings.overlay_enabled}
      <Settings.Section title="Layers">
        <Settings.Row
          label="Mining"
          hint="Reads the game's scan panel by itself and shows how to crack the rock beside it, with your Calculator loadout."
        >
          <Switch
            label="Mining"
            checked={(settings.overlay_layers ?? []).includes("mining")}
            onchange={(v) => toggleLayer("mining", v)}
          />
        </Settings.Row>
      </Settings.Section>
    {/if}

    {#if import.meta.env.DEV}
      <Settings.Section title="Debug (dev builds)">
        <Settings.Row label="Show it" hint="Where the overlay shows instead of over the game.">
          <Segmented
            options={MODES}
            value={settings.overlay_debug.mode}
            onchange={(v) => setDebug({ mode: v as OverlayDebugMode })}
          />
        </Settings.Row>
        {#if settings.overlay_debug.mode === "follow"}
          <Settings.Row label="Program" hint="Shown while this program's window is in front.">
            <input
              class="input"
              placeholder="notepad.exe"
              bind:value={exeInput}
              onchange={() => setDebug({ exe: exeInput.trim() })}
            />
          </Settings.Row>
        {/if}
      </Settings.Section>
    {/if}

    {#if error}
      <p class="text-sm text-destructive">{error}</p>
    {/if}
  {/if}
</Settings.Page>

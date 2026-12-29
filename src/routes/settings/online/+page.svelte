<script lang="ts">
  import { ask } from "@tauri-apps/plugin-dialog";
  import { Button, Select, Settings, Switch } from "@veelume/ui";
  import { commands, type GrpcFeatureInfo } from "$lib/bindings";
  import { settingsStore, applySettings, loadSettings } from "$lib/state/settings.svelte";
  import {
    blueprintsStore,
    loadOwnedBlueprints,
    refreshOwnedBlueprints,
  } from "$lib/state/blueprints.svelte";
  import { UNOFFICIAL_CONSENT } from "$lib/unofficial";
  import { onMount } from "svelte";

  const settings = $derived(settingsStore.current);
  let error = $state("");
  let grpcFeatures = $state<GrpcFeatureInfo[]>([]);

  // The blueprint automations only apply when the blueprints feature is live.
  const blueprintsEnabled = $derived(
    !!settings?.online_enabled &&
      !!settings?.grpc_enabled &&
      (settings?.grpc_features.includes("blueprints") ?? false),
  );

  // The friends timers only apply while Friends reads.
  const friendsEnabled = $derived(
    !!settings?.online_enabled &&
      !!settings?.grpc_enabled &&
      settings.grpc_features.includes("friends") &&
      settings.enabled_modules.includes("friends"),
  );
  const minutes = (steps: number[], now: number) =>
    // A value set elsewhere stays pickable.
    [...new Set([...steps, now])]
      .sort((a, b) => a - b)
      .map((m) => ({ value: String(m), label: m === 1 ? "Every minute" : `Every ${m} minutes` }));

  const fetchedLabel = $derived(
    blueprintsStore.fetchedAt
      ? new Date(blueprintsStore.fetchedAt * 1000).toLocaleString()
      : null,
  );

  onMount(async () => {
    await Promise.all([loadSettings(), loadOwnedBlueprints()]);
    grpcFeatures = await commands.listGrpcFeatures();
  });

  async function apply(patch: Parameters<typeof applySettings>[0]) {
    error = "";
    const err = await applySettings(patch);
    if (err) error = err.message;
  }

  async function toggleGrpc(on: boolean) {
    // First enable shows the one-time ToS consent (the Hearth pattern);
    // the backend records grpc_consented on the transition.
    if (on && settings && !settings.grpc_consented) {
      const consent = await ask(UNOFFICIAL_CONSENT.message, {
        title: UNOFFICIAL_CONSENT.title,
        kind: "warning",
      });
      if (!consent) return;
    }
    await apply({ grpc_enabled: on });
  }

  function toggleGrpcFeature(id: string, on: boolean) {
    const current = settings?.grpc_features ?? [];
    const next = on ? [...current, id] : current.filter((f) => f !== id);
    void apply({ grpc_features: next });
  }
</script>

<Settings.Page title="Online & privacy">
  {#if settings}
    <Settings.Section>
      <Settings.Row
        label="Enable online features"
        hint="Master switch — off means no network calls at all (update checks excepted)."
      >
        <Switch
          label="Enable online features"
          checked={settings.online_enabled}
          onchange={(v) => apply({ online_enabled: v })}
        />
      </Settings.Row>
    </Settings.Section>

    <Settings.Section title="Unofficial APIs">
      <Settings.Row
        label="Allow unofficial API calls"
        hint="RSI and CIG services Starlume is not an official client of. ToS-grey, read-only, opt-in per feature below."
      >
        <Switch
          label="Allow unofficial API calls"
          checked={settings.grpc_enabled}
          disabled={!settings.online_enabled}
          onchange={(v) => toggleGrpc(v)}
        />
      </Settings.Row>
      {#if grpcFeatures.length === 0}
        <p class="text-sm text-muted-foreground">
          No unofficial-API features in this build yet — per-feature toggles appear here
          as they land.
        </p>
      {:else}
        {#each grpcFeatures as f (f.id)}
          <Settings.Row label={f.name} hint={f.description}>
            <Switch
              label={f.name}
              checked={settings.grpc_features.includes(f.id)}
              disabled={!settings.online_enabled || !settings.grpc_enabled}
              onchange={(v) => toggleGrpcFeature(f.id, v)}
            />
          </Settings.Row>
        {/each}
      {/if}
    </Settings.Section>

    {#if blueprintsEnabled}
      <Settings.Section title="Owned blueprints">
        <Settings.Row
          label={blueprintsStore.count > 0 ? `${blueprintsStore.count} owned` : "Not fetched yet"}
          hint={fetchedLabel ? `Updated ${fetchedLabel}` : undefined}
        >
          <Button
            variant="secondary"
            onclick={refreshOwnedBlueprints}
            disabled={blueprintsStore.refreshing}
          >
            {blueprintsStore.refreshing ? "Fetching…" : "Refresh from game"}
          </Button>
        </Settings.Row>
        {#if blueprintsStore.error}
          <p class="text-sm text-destructive">{blueprintsStore.error}</p>
        {/if}
        <Settings.Row
          label="Fetch at startup"
          hint="Read your owned-blueprint set from CIG's backend each time Starlume starts."
        >
          <Switch
            label="Fetch at startup"
            checked={settings.blueprints_auto_fetch ?? true}
            onchange={(v) => apply({ blueprints_auto_fetch: v })}
          />
        </Settings.Row>
        <Settings.Row
          label="Update text patching on change"
          hint="When your owned blueprints change, re-apply text patching so the in-game mission text marks what you own."
        >
          <Switch
            label="Update text patching on change"
            checked={settings.blueprints_auto_langpatch ?? true}
            onchange={(v) => apply({ blueprints_auto_langpatch: v })}
          />
        </Settings.Row>
      </Settings.Section>
    {/if}

    {#if friendsEnabled}
      <Settings.Section title="Friends">
        <Settings.Row
          label="While Starlume is open"
          hint="How often to check who is online. Coming back to the window checks at once when the last check is older than this."
        >
          <Select
            label="While Starlume is open"
            options={minutes([2, 5, 10, 15, 30], settings.friends_visible_minutes)}
            value={String(settings.friends_visible_minutes)}
            onchange={(v) => apply({ friends_visible_minutes: Number(v) })}
          />
        </Settings.Row>
        <Settings.Row
          label="Minimized or in the tray"
          hint="Only while a friend has notifications on; without one it doesn't check at all."
        >
          <Select
            label="Minimized or in the tray"
            options={minutes([5, 10, 15, 30, 60], settings.friends_hidden_minutes)}
            value={String(settings.friends_hidden_minutes)}
            onchange={(v) => apply({ friends_hidden_minutes: Number(v) })}
          />
        </Settings.Row>
      </Settings.Section>
    {/if}

    {#if error}
      <p class="text-sm text-destructive">{error}</p>
    {/if}
  {/if}
</Settings.Page>

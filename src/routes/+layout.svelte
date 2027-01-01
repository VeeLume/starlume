<script lang="ts">
  import "../app.css";
  import { onMount, onDestroy } from "svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { commands } from "$lib/bindings";
  import type { UnlistenFn } from "@tauri-apps/api/event";
  import { moduleRegistry } from "$lib/modules/registry";
  import { settingsStore, loadSettings } from "$lib/state/settings.svelte";
  import { loadScFriends, watchScFriends } from "$lib/state/scfriends.svelte";
  import { authStore, loadAuth, listenForAuthChanges } from "$lib/state/auth.svelte";
  import { scStore, loadSc } from "$lib/state/sc.svelte";
  import { loadStatus, ensureChannel, refreshBuildsIfShown } from "$lib/state/data.svelte";
  import { listenForActivities, syncActivities } from "$lib/state/activities.svelte";
  import { prefetchCatalogs, invalidateCatalogs } from "$lib/state/catalog.svelte";
  import { listen } from "@tauri-apps/api/event";
  import { onboarding, maybeStartOnboarding } from "$lib/state/onboarding.svelte";
  import { maybeOpenGuide } from "$lib/state/guide.svelte";
  import { listenForNotifications, syncNotifications } from "$lib/state/notifications.svelte";
  import { loadOwnedBlueprints } from "$lib/state/blueprints.svelte";
  import { Notify, Shell, Tag, setKitContext, type NavGroup, type NavItem } from "@veelume/ui";
  import type { NavEntry } from "$lib/modules/types";
  import { itemCatalog } from "$lib/state/itemCatalog.svelte";
  import { House, Layers, Library, Map as MapIcon, Newspaper, PackageSearch, Settings, Sparkles, UserRound } from "lucide-svelte";
  import brandMark from "../../src-tauri/icons/source/icon-small.svg?url";
  import Onboarding from "$lib/components/Onboarding.svelte";
  import { checkForUpdates } from "$lib/updater";
  import { SHOW_UNRELEASED } from "$lib/unreleased";
  import { findContent } from "$lib/search/content";
  import { appWindow, ownWindow, watchWindow, windowControls } from "$lib/state/window.svelte";

  let { children } = $props();

  // The overlay window (overlay.rs, the /hud route) renders its page bare:
  // no shell, and none of the startup hydration below — it only shows what
  // layers hand it. (/overlay is the Overlay page, in the shell.)
  const bare = typeof location !== "undefined" && location.pathname.startsWith("/hud");

  // The kit's only channel into app state. Two locales on purpose: the UI is
  // English while formatting follows the user's system (24h clock, 1.234,56
  // for a German user — the split the kit context exists for).
  setKitContext({
    messageLocale: () => "en",
    formattingLocale: () => (typeof navigator !== "undefined" ? navigator.language : "en"),
    labels: { searchAllHint: () => "Find a ship, an item, a contract, a place or a page" },
    // Ctrl+F is ours in the app's window; in a browser it stays the browser's.
    ownWindow,
  });

  let unlistenAuth: UnlistenFn | undefined;
  let unlistenNotify: UnlistenFn | undefined;
  let unlistenActivities: UnlistenFn | undefined;
  let unlistenDataChanged: UnlistenFn | undefined;
  let unlistenBlueprints: UnlistenFn | undefined;

  // Startup hydration (frontend rule, CLAUDE.md): refresh install statuses
  // and prefetch the default channel's catalogs so pages render from cache.
  // Cheap when nothing changed; also the focus/`data:changed` catch-up.
  // No prefetch while the catalog pages are unreleased — nothing would read it.
  async function hydrateData() {
    await loadStatus();
    refreshBuildsIfShown();
    const channel = await ensureChannel();
    if (channel && SHOW_UNRELEASED) prefetchCatalogs(channel);
  }

  // Notification center (sidebar bell). The kit Center marks everything
  // read on open; the per-session log stays in the panel.
  let centerOpen = $state(false);

  // Four groups, divided: what's going on (Home, News, and module pages
  // in the `news` section: the dev tracker, Plans), the game tools
  // (registry order), what runs alongside the game (the `companion`
  // section: Session Log, Friends, Discord, Text Patching), then Catalogs
  // (shell-level, unreleased). The rail draws the rows and lists a section's
  // sub pages under it while one is in it.
  const navItem = (e: NavEntry): NavItem => ({
    path: e.href,
    label: e.label,
    icon: e.icon,
    count: e.badge && (() => e.badge?.() || null),
    pages: e.pages,
  });
  const moduleNav = $derived(
    moduleRegistry
      .filter((d) => settingsStore.current?.enabled_modules.includes(d.id))
      .flatMap((d) => d.nav ?? []),
  );
  // Items is the app's own reference page (module rule 4) and stands right
  // before My Items, or last without it. The Map is the app's own too.
  const gameNav = $derived.by(() => {
    const rows = moduleNav.filter((e) => !e.section).map(navItem);
    const at = rows.findIndex((r) => r.path === "/items");
    return [
      ...rows.toSpliced(at < 0 ? rows.length : at, 0, {
        path: "/catalog",
        label: "Items",
        icon: PackageSearch,
        pages: [
          { path: "/catalog", label: "All items", count: () => itemCatalog.listed },
          { path: "/catalog/ships", label: "Mission ships", count: () => itemCatalog.ships?.length },
        ],
      }),
      { path: "/map", label: "Map", icon: MapIcon },
    ];
  });
  const navGroups: NavGroup[] = $derived(
    [
      [
        { path: "/", label: "Home", icon: House },
        { path: "/news", label: "News", icon: Newspaper },
        ...moduleNav.filter((e) => e.section === "news").map(navItem),
      ],
      gameNav,
      [
        ...moduleNav.filter((e) => e.section === "companion").map(navItem),
        // The overlay over the game: shell-level (its layers come from
        // modules).
        { path: "/overlay", label: "Overlay", icon: Layers },
      ],
      SHOW_UNRELEASED
        ? [
            {
              path: "/data/items",
              label: "Catalogs",
              icon: Library,
              pages: [
                { path: "/data/items", label: "Items" },
                { path: "/data/resources", label: "Resources" },
                { path: "/data/manufacturers", label: "Manufacturers" },
              ],
            },
          ]
        : [],
    ]
      .filter((items) => items.length > 0)
      .map((items) => ({ items })),
  );

  // Pages the sidebar does not name, for Ctrl+K.
  const morePages: NavItem[] = [
    { path: "/me", label: "Me", icon: UserRound },
    { path: "/whats-new", label: "What's new", icon: Sparkles },
  ];

  // The title bar names a page the sidebar does not.
  const place = $derived(
    page.url.pathname.startsWith("/settings")
      ? "Settings"
      : morePages.find((p) => p.path === page.url.pathname)?.label,
  );

  // Account footer — RSI-primary identity (who you are in the game);
  // Discord is a secondary connector, surfaced on the Me page.
  const account = $derived.by(() => {
    if (scStore.account) {
      const a = scStore.account;
      return {
        name: a.handle,
        detail: a.citizen_record ? `✓ Citizen #${a.citizen_record}` : "RSI · unverified",
        char: a.handle.charAt(0).toUpperCase(),
        img: null as string | null,
        muted: false,
      };
    }
    if (authStore.current?.logged_in && authStore.profile) {
      return {
        name: authStore.profile.username,
        detail: "Discord · no SC account",
        char: authStore.profile.username.charAt(0).toUpperCase(),
        img: authStore.profile.avatar_url ?? null,
        muted: false,
      };
    }
    return {
      name: "Not set up",
      detail: "open to set up →",
      char: "?",
      img: null,
      muted: true,
    };
  });

  // Who is online: the sidebar's count (a local read; the checks run Rust-side).
  const friendsOn = $derived(settingsStore.current?.enabled_modules.includes("friends") ?? false);
  $effect(() => {
    if (!bare && friendsOn) return watchScFriends();
  });

  $effect(() => {
    if (!bare && ownWindow) return watchWindow();
  });

  onMount(() => {
    if (bare) return;
    // A window closed while hidden (window.rs) comes back on its page.
    void commands.takeRestoreRoute().then((route) => {
      if (route && route !== location.pathname + location.search + location.hash) {
        void goto(route, { replaceState: true });
      }
    });
    void (async () => {
      // The single notification funnel — live events plus a hydration pass
      // for anything raised before mount (or while the webview was
      // suspended; the focus handler below covers later suspensions).
      unlistenNotify = await listenForNotifications();
      await syncNotifications();
      // Background activity — same funnel shape: live snapshots plus a
      // catch-up read. The center's "Now" section, the bell's busy mark and
      // the inline surfaces (catalog card, langpatch row) all read this
      // store; there is no page-wide banner.
      unlistenActivities = await listenForActivities();
      await syncActivities();
      // Settings first — the online master switch gates loadAuth's profile
      // fetch (backend-side). The update check is exempt by design.
      await loadSettings();
      // RSI identity is local-only (no online gate) — the primary identity
      // for the sidebar banner. Discord is a secondary connector.
      void loadSc();
      await loadAuth();
      unlistenAuth = await listenForAuthChanges();
      await maybeStartOnboarding();
      // A pending What's-new guide opens once per run; never over setup.
      if (!onboarding.open) await maybeOpenGuide();
      void checkForUpdates();
    })();
    // Game-data hydration runs independently of the auth chain — local only.
    void (async () => {
      unlistenDataChanged = await listen("data:changed", () => {
        invalidateCatalogs();
        void hydrateData();
      });
      await hydrateData();
    })();
    // Owned blueprints: render the cached set immediately, and re-load when
    // the backend's startup/manual fetch changes it (catalog + text marks).
    void (async () => {
      await loadOwnedBlueprints();
      unlistenBlueprints = await listen("blueprints:changed", () => void loadOwnedBlueprints());
    })();
  });

  onDestroy(() => {
    unlistenAuth?.();
    unlistenNotify?.();
    unlistenActivities?.();
    unlistenDataChanged?.();
    unlistenBlueprints?.();
  });
</script>

<svelte:window
  onfocus={() => {
    if (bare) return;
    void syncNotifications();
    void syncActivities();
    void hydrateData();
    if (friendsOn) void loadScFriends();
  }}
/>

{#if bare}
  {@render children()}
{:else}
<!-- The bell, in the title bar or, in a browser, in the sidebar. -->
{#snippet bell(side: "right" | "bottom")}
  <div class="relative flex">
    <Notify.Bell onclick={() => (centerOpen = !centerOpen)} />
    <Notify.Center
      open={centerOpen}
      onclose={() => (centerOpen = false)}
      {side}
      align={side === "right" ? "start" : "end"}
    />
  </div>
{/snippet}

{#snippet titleBar()}
  <Shell.WindowBar name={appWindow.name} {place} controls={windowControls}>
    {#snippet mark()}<img class="brand-mark" src={brandMark} alt="" />{/snippet}
    {#if appWindow.name !== "Starlume"}<Tag label={appWindow.name.replace("Starlume ", "")} class="shrink-0" />{/if}
    {@render bell("bottom")}
  </Shell.WindowBar>
{/snippet}

<Shell.Root groups={navGroups} bar={ownWindow ? titleBar : undefined}>
  <!-- The brand speaks the display face (Lekton), the rest the body face. -->
  <Shell.Rail>
    {#snippet header({ showLabels })}
      <div
        class="relative flex items-center"
        class:w-full={showLabels}
        class:justify-center={!showLabels}
      >
        {#if showLabels}
          <span class="brand min-w-0 flex-1 px-2">
            <img src={brandMark} alt="" />
            <span class="brand-name truncate">Starlume</span>
          </span>
        {:else}
          <img class="brand-mark-only" src={brandMark} alt="Starlume" />
        {/if}
        {@render bell("right")}
      </div>
    {/snippet}
    {#snippet footer({ showLabels })}
      <div class="w-full font-sans">
        <Shell.AccountFooter
        name={account.name}
        detail={account.detail}
        href="/me"
        settingsIcon={Settings}
        {showLabels}
      >
        {#snippet avatar({ size })}
          {#if account.img}
            <img
              src={account.img}
              alt=""
              class="shrink-0 rounded-full object-cover"
              style="width: {size}px; height: {size}px"
            />
          {:else}
            <span
              class="avatar-fallback"
              class:muted={account.muted}
              style="width: {size}px; height: {size}px"
              aria-hidden="true"
            >
              {account.char}
            </span>
          {/if}
        {/snippet}
      </Shell.AccountFooter>
      </div>
    {/snippet}
  </Shell.Rail>
  <Shell.Content>
    {@render children()}
  </Shell.Content>
  <!-- Ctrl+K: the sidebar's pages by themselves, and these. -->
  <Shell.Palette records={findContent} pages={morePages} />
</Shell.Root>

<Notify.Toasts />

{#if onboarding.open}
  <Onboarding />
{/if}
{/if}

<style>
  /* WebView2 lays a window over every piece of the title bar that drags, and
     `no-drag` is inherited: the bell's ring, turning while the app is busy,
     changed those pieces with every frame. The window then stopped answering
     for as long as the work took. Only `initial` takes a part out of it. */
  :global([data-window-bar] > .vk-window-bar :is(button, a) *) {
    -webkit-app-region: initial;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 9px;
  }
  .brand-mark {
    flex: none;
    width: 20px;
    height: 20px;
    border-radius: 5px;
  }
  .brand img,
  .brand-mark-only {
    width: 22px;
    height: 22px;
    flex: none;
    border-radius: 6px;
  }
  .brand-name {
    font-family: var(--font-display);
    font-size: 1.05rem;
    font-weight: 700;
    color: var(--text-strong);
    letter-spacing: 0.04em;
  }
  .avatar-fallback {
    display: flex;
    flex-shrink: 0;
    align-items: center;
    justify-content: center;
    border-radius: 999px;
    background: var(--accent-fill);
    color: var(--primary-text);
    font-size: 0.8rem;
    font-weight: 700;
  }
  .avatar-fallback.muted {
    background: var(--bg-raised);
    color: var(--text-dim);
  }
</style>

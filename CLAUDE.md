# CLAUDE.md

Starlume — the unified Star Citizen companion (Tauri 2 + Svelte 5 + Rust workspace).
Consolidation target for Hearth, sc-langpatch, sc-cargo-planner, and sc-fleetsync; those
migrate in as feature modules over time.

## Orientation

- `README.md` — the user-facing overview (features, install, privacy).
- `CONTRIBUTING.md` — architecture picture + the module rules. Read the rules before adding
  code.
- Design decisions, rationale, measurements, open work and ideas live in the maintainer's
  Firefly records (project `starlume`), not in this repo. Public design docs come later,
  once things are stable.
- Sibling repos this consolidates (read-only reference): [hearth](https://github.com/VeeLume/hearth)
  (the architecture donor — when in doubt, mirror its patterns),
  [sc-langpatch](https://github.com/VeeLume/sc-langpatch),
  [sc-cargo-planner](https://github.com/VeeLume/sc-cargo-planner), and sc-fleetsync.
  Local checkout paths are in `CLAUDE.local.md`.

## Workspace shape

- `crates/app-kit` — paths, atomic IO, JSON persistence. No Tauri, no tokio, no domain types.
- `crates/svc-*` — shared services. `svc-discovery` (install scan + RSI profiles + the
  game-running check), `svc-data` (DCB parse + snapshot cache + reference catalogs incl.
  missions), `svc-telemetry` (the game's loopback telemetry stream → a small current
  state) and `svc-log` (the Game.log tailer + typed events; a parser is added only
  with a verbatim real log line as its test) are live; `svc-maps` turns the collision
  shapes of one place into its floor plans (`svc-data` opens the archive and saves each
  map in a file of its own, built the first time it is asked for), packs what places look like
  from outside for the page's hologram, reads the ground of a planet or moon (heights,
  colours, sea) for its globe and for around any point of it (`Terrain`, held while one
  looks at that body), and sorts the bodies and places of the systems into the star map;
  `svc-nav` works out where the player's ship is on a planet or moon (the telemetry names
  the place it jumps to or flies into, and says how it goes on from there) and the way to a
  target, and among the planets the jump it is on and how far its fuel goes; `svc-sync` is a doc-only stub, filled by carving working code out of Hearth,
  **not** by writing speculative APIs. Reference catalogs are app framework, not modules —
  CONTRIBUTING module rule 4.
- `src-tauri` — the shell: lifecycle (plugins, tray, windows), settings, auth, module
  registry, typed IPC.
- `src` — SvelteKit static SPA (adapter-static, SSR off).

## Conventions

- **Typed IPC via tauri-specta.** Every command is listed once in `src-tauri/src/ipc.rs`;
  `src/lib/bindings.ts` is generated (debug startup regenerates it, or
  `cargo run --bin export-bindings --features bindgen`). Never hand-edit bindings.ts.
- **Plugin order in `lifecycle.rs` is load-bearing** — single-instance first; its
  `deep-link` feature forwards second-instance `starlume://` URLs to `on_open_url`.
- **Settings** are one JSON snapshot (`AppSettings`, `#[serde(default)]`) under
  `app_kit::app_data_root()`. Add fields, never rename/repurpose them. Side effects of a
  settings change (autostart registration) happen in `update_settings`.
- **Online policy gates — INVARIANT.** Every outbound network call, anywhere in the app
  (shell, `svc-*`, modules, frontend), passes a gate first: `AppState::require_online()`
  for any network call (Discord, RSI, server), and `AppState::require_unofficial("<feature>")`
  for any **unofficial API** — an RSI/CIG API Starlume is not an official client of:
  CIG's game-services gRPC and the RSI launcher's API (`svc-dossier`) and RSI's Spectrum
  REST API (`svc-spectrum`).
  ToS-grey; master opt-in + per-feature allow-list. The persisted fields keep their
  original gRPC names (`AppSettings::grpc_enabled` / `grpc_features`) with the widened
  meaning; feature ids are registered in `settings::GRPC_FEATURES` (debug-only ones,
  whose consumer hasn't shipped, in `UNRELEASED_GRPC_FEATURES`).
  New network code without a gate call is a bug, not a style issue. Offline trumps
  everything: unofficial-API settings are preserved but inert while online is off.
  **Sole exception: update checks** (`src/lib/updater.ts`) — a legitimate app function
  with no ToS implications; offline-mode users still get (security-)fixed builds. Do not
  add further exceptions without the same level of justification, documented here.
  **Not an outbound call: the game's local telemetry stream** (`svc-telemetry`,
  `src-tauri/src/telemetry.rs`). It is loopback (`127.0.0.1:2942`, served by the running
  game), so it passes neither gate and works with online off. Its gate is its own opt-in,
  `AppSettings::telemetry_enabled`, off by default; the reader runs only while that is on
  and connects only while the game runs. Anything that *sends* telemetry-derived data
  somewhere (Discord Rich Presence, the server) is a network call and takes the gates
  above plus its own toggle.
- **Secrets** (the device token) go in the Windows Credential Manager via `keyring`,
  never in JSON.
- **Dev builds are an app of their own**, "Starlume Dev" (`app_kit::is_dev_build`: every
  debug build, and any release build not made by GitHub Actions). Own app id, so own
  single-instance lock and webview folder, own sign-in, own tray colour, and data in
  `%APPDATA%\starlume-dev`; the installed app uses `%APPDATA%\starlume`.
  `STARLUME_DATA_DIR` overrides. Dev experiments must never touch release data, and both
  run side by side. Only the installer registers `starlume://`.
- **Module rules** are in CONTRIBUTING.md; treat them as invariants, not guidelines.
- Updater signing: private key is a GitHub secret (`TAURI_SIGNING_PRIVATE_KEY`), only the
  pubkey lives in `tauri.conf.json`. Never commit `*.key`.

## Frontend

The component system is **@veelume/ui** (github.com/VeeLume/veelume-ui,
pinned by tag; ships source — dev builds exclude it from Vite's dependency
pre-bundler). The kit's rulebook (`packages/ui/CLAUDE.md` there) is binding
for what it covers: layers, the coupling contract, surfaces, URL-backed
browse. What stays Starlume's is below.

**Data-lifecycle rules** (SvelteKit re-mounts pages on every navigation; these
keep the app from refetching and re-spinning). Code comments cite them by name.

1. **Stores own data.** Anything that outlives one visit (installs, statuses,
   catalogs, friends, identity) lives in a store under
   `src/lib/state/*.svelte.ts`. Pages hold only ephemeral UI state. A page
   owning a long-lived dataset in local `$state` is a bug. Store shape:
   module-level `$state` + a read-only exported view + exported
   loader/mutator functions (`sc.svelte.ts` is the reference).
2. **Cache-first render.** Loaders return the cache and refresh in the
   background (stale-while-revalidate); pages render cached data
   synchronously. Spinners are for the genuine first load only.
3. **Startup hydration.** The root layout fires every cheap load at mount
   (settings → auth, SC scan, data statuses, default-channel catalog
   prefetch). Heavy work (the DCB cook) runs Rust-side; a multi-minute parse
   must never read as a hang. All background work is an `Activity` guard
   (`activity.rs`): the bell's busy mark, the notification center's "Now"
   section, the tray tooltip and inline surfaces (catalog card, langpatch
   row) read `activities.svelte.ts` — never page-local progress state, and
   no page-wide banner.
4. **Onboarding reads stores.** Wizard steps render from the store and
   refresh silently; they never gate on a fetch the shell already did.
5. **Backend pushes invalidation.** Rust emits `data:changed` after
   load/wipe/warm; stores also refresh on window focus (a suspended webview
   runs no JS, so focus is the catch-up point).
6. **Disposable frontend.** Stores must be rebuildable from Tauri commands at
   any time; nothing user-durable lives only in JS.
7. **URL-backed browse** (the kit's `createBrowseState`): search, facets, sort
   live in the URL. Expansion is page-local (`createExpansion`), never the URL.

**Search.** Ctrl+K finds content through `src/lib/search/content.ts`: a module with
things to look up adds its kind there, gated by its own toggle, reading local data
only. A result opens through `openAsked`, and a page that keeps the picked thing or
an open pane in local state follows it with `whenAsked`. A page's search field
takes the kit's `pageSearch`, so Ctrl+F lands in it.

**Styling.** The colours are the kit's: `src/theme.css` is written by its
`veelume-theme` (the command stands in its head; run it again, never edit the
file). `src/app.css` gives them Starlume's names and adds what only Starlume
has: the channel and category hues, the type roles, a few shared patterns.
Components use **tokens only, no hex**. Tailwind 4 **with preflight** is
layered; app.css is unlayered and wins, so never add an element-level rule for
anything the kit renders. Text sizes are `rem`, never `px`: the text size
chosen in Settings works through them (the overlay window keeps its own).

Two text roles, in sentence case: `.card-title` (`--font-title`) names a card or a
group, `.label` (`--font-caption`) a small thing under it. Lekton is for names of
things, versions and large figures, never for a title.

Home is the kit's `Dashboard`. A module's card (`HomeCard` in `modules/types.ts`) draws
all of itself, without a title row, and must fit every size it offers: one that is
higher stretches its row, and every card in it.

Controls and marks are the kit's: `Button`, `SearchField`, `NumberInput`,
`Figures`, `Tag`, `data-tip` for a tooltip (never `title` on an element). A
status or a channel is `components/Pill.svelte`. `.input` stays for the fields
the kit has no part for. A pattern on 2+ pages goes to the kit when there is
one right answer (fix in kit, bump — never copy a kit part into the app), to
app.css when it is Starlume idiom, scoped `<style>` only for page-specific
layout.

The app draws its own title bar (`Shell.WindowBar`, `state/window.svelte.ts`, the layout
menu in `snap.rs`): page name, Ctrl+K, bell, window buttons. In a browser there is none, and
the sidebar has these. A section's pages stand in the sidebar (`NavEntry.pages`). The title
bar names the page, so no page shows its title. Every page starts with `PageBar`: one row for its views, its search
and what holds for all of it, gone when there is none of that, with the title in it for
screen readers. What a section's pages share is in its `+layout.svelte` (`keepSearch`
there keeps each page's search); a page puts its search into the layout's bar with
`BarLead`. What sticks while the page scrolls sticks at `var(--bar)`, under the bar. Tabs
on a page are views of that page. Catalogs are
`Surface.Root` → `Surface.List`; the windowed list, never a pager, and a page
whose rows need whole records gives it a `sample` for the rows it draws while
loading. One with a rail and the picked thing beside its list (Contracts, Crafting, Items, My Items, the Rock finder) is
built from `components/browse`, so both look and fold the same. `components/expand` (details that open under a row) is on its way out:
the kit shows details beside a list, each page moves with its own design pass,
and nothing new is built on it.

Game text goes through `RichText.svelte`, never `{@html}`. Icons:
lucide-svelte for chrome/nav, Unicode glyphs for inline data marks. Three
self-hosted faces (Lekton / IBM Plex Sans / JetBrains Mono) under
`static/fonts/` — **no webfont CDN**, since a runtime font fetch would violate
the online-policy invariant.

## Memory

Resident tray app — idle footprint is a product feature. Rules for caches and
long-lived state (code comments cite them by name):

- **No raw DataCore after the cook.** Parse → cook → drop; the raw pools never
  outlive the build step (enforced by the by-value cook signature).
- **Cooked data is evictable.** Every hide path evicts it beside the WebView2
  suspension; the next query reloads the on-disk snapshot. The disk snapshot
  is the product. (A lease model is deferred until a module must hold data
  while hidden.)
- **Parse only on build change** — never on a timer. `InstallChanged` and
  missing/stale snapshots are the only triggers; watchers are stat-only.
- **One resident poll: is the game running.** The stream and a log that has
  gone quiet cannot be stat-ed, so the telemetry worker and the Game.log
  watcher ask `svc_discovery::process::game_running_recent`, which reuses a
  young scan: one process scan serves both, and none runs with both opt-ins
  off. A new consumer shares this check; it never adds its own scan.
- **Disposable frontend** (frontend rule 6) — a suspended webview runs no JS,
  so anything the UI must show after a hide lives Rust-side (e.g. `NotifLog`).
- **Measure commit size**, not working set, across the app + all
  `msedgewebview2` children.

## Gotchas

- **Icons come from three SVGs** in `src-tauri/icons/source/`: `icon.svg` (48 px and up),
  `icon-small.svg` (40 px and below) and `tray.svg` (the tray glyph). Regenerating:
  `pnpm tauri icon src-tauri/icons/source/icon.svg`, then drop the `android/` and `ios/`
  output, copy the small source's 32 px render over `32x32.png`, and rebuild `icon.ico`
  with the small renders as its 16–40 px frames. `tray.png` is the 32 px render of
  `tray.svg`.
- The auth flow is wired desktop-side but the server doesn't exist yet; `login_start`
  errors politely without a configured server URL. Don't invent server endpoints — the
  contract lands together with `hearth-server`'s successor.
- Frontend dev server runs on port **1445** (Hearth uses 1420 — both apps run side by side
  in dev). A second checkout (the App's worktree) sets `STARLUME_DEV_PORT` in its untracked
  `.env.local` and starts with `just dev-here`; it also needs `STARLUME_PROFILE` there when the
  other checkout's app runs, since a debug build takes the single-instance lock otherwise.

<!-- code-review-graph MCP tools -->
## MCP Tools: code-review-graph

**IMPORTANT: This project has a knowledge graph. ALWAYS use the
code-review-graph MCP tools BEFORE using Grep/Glob/Read to explore
the codebase.** The graph is faster, cheaper (fewer tokens), and gives
you structural context (callers, dependents, test coverage) that file
scanning cannot.

### When to use graph tools FIRST

- **Exploring code**: `semantic_search_nodes_tool` or `query_graph_tool` instead of Grep
- **Understanding impact**: `get_impact_radius_tool` instead of manually tracing imports
- **Code review**: `detect_changes_tool` + `get_review_context_tool` instead of reading entire files
- **Finding relationships**: `query_graph_tool` with callers_of/callees_of/imports_of/tests_for
- **Architecture questions**: `get_architecture_overview_tool` + `list_communities_tool`

Fall back to Grep/Glob/Read **only** when the graph doesn't cover what you need.

### Key Tools

| Tool | Use when |
| ------ | ---------- |
| `detect_changes_tool` | Reviewing code changes — gives risk-scored analysis |
| `get_review_context_tool` | Need source snippets for review — token-efficient |
| `get_impact_radius_tool` | Understanding blast radius of a change |
| `get_affected_flows_tool` | Finding which execution paths are impacted |
| `query_graph_tool` | Tracing callers, callees, imports, tests, dependencies |
| `semantic_search_nodes_tool` | Finding functions/classes by name or keyword |
| `get_architecture_overview_tool` | Understanding high-level codebase structure |
| `refactor_tool` | Planning renames, finding dead code |

### Workflow

1. The graph auto-updates on file changes (via hooks).
2. Use `detect_changes_tool` for code review.
3. Use `get_affected_flows_tool` to understand impact.
4. Use `query_graph_tool` pattern="tests_for" to check coverage.

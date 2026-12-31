//! App-global preferences. One JSON file (`settings.json` under
//! [`app_kit::app_data_root`]), one snapshot struct, whole-snapshot updates —
//! per-key setters can come back if the surface grows past what one Settings
//! page edits.

use tauri::AppHandle;
use tauri::Emitter;
use tauri_plugin_autostart::ManagerExt;

use crate::AppState;
use crate::error::AppError;

/// App-global preferences surfaced to the Settings page.
///
/// `#[serde(default)]` keeps old settings files loading after new fields are
/// added — never rename or repurpose a field, add a new one.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, specta::Type)]
#[serde(default)]
pub struct AppSettings {
    /// Whether the first-launch onboarding has been completed/skipped.
    pub onboarding_completed: bool,
    /// Launch hidden to tray (companion mode). Also forced by `--minimized`,
    /// which autostart passes.
    pub start_minimized: bool,
    /// Closing the main window hides to tray instead of quitting.
    pub close_to_tray: bool,
    /// Minimizing the main window hides it to tray instead of the taskbar.
    /// Default off — taskbar minimize is the common expectation; tray purists
    /// opt in.
    pub minimize_to_tray: bool,
    /// Run at login (delegated to the autostart plugin on update).
    pub autostart: bool,
    /// Starlume server base URL. `None` → all online features disabled.
    /// A default ships once the server exists.
    pub server_url: Option<String>,
    /// Feature modules the user enabled in onboarding/settings. Module ids
    /// not in this list stay invisible in the UI.
    pub enabled_modules: Vec<String>,
    /// Master online switch (default ON). Off → no Discord auth, no RSI
    /// fetch, no unofficial API — no network calls except **update checks**
    /// (the one documented exception; see CLAUDE.md). Enforced via
    /// [`AppState::require_online`](crate::AppState).
    pub online_enabled: bool,
    /// Master switch for **unofficial API** calls — the ToS-grey surface
    /// (default OFF, opt-in): CIG's game-services gRPC backend and RSI's
    /// Spectrum REST API, any RSI/CIG API Starlume is not an official client
    /// of. Named for gRPC, its first member; the meaning widened when
    /// Spectrum joined (2026-10), the name stays (settings rule: never
    /// rename). Preserved but inert while `online_enabled` is off. Enforced
    /// via `AppState::require_unofficial`.
    pub grpc_enabled: bool,
    /// One-time ToS acknowledgement — set automatically the first time
    /// `grpc_enabled` flips on (the UI shows the consent dialog before that).
    /// Covers every unofficial API, like `grpc_enabled`.
    pub grpc_consented: bool,
    /// Per-feature allow-list for unofficial API calls (ids from
    /// [`GRPC_FEATURES`] — gRPC and Spectrum features alike, despite the
    /// name), so users can enable e.g. blueprints but not the dev tracker. A
    /// feature is live only when `online_enabled` + `grpc_enabled` +
    /// membership here all hold.
    pub grpc_features: Vec<String>,
    /// Show native OS toasts for notifications raised while the window is
    /// hidden/minimized (companion mode). Default ON — a hidden tray app has
    /// no other way to reach the user.
    pub native_notifications: bool,
    /// Warm the game-data cache in the background at app start (scan installs,
    /// cook the newest PU build if its snapshot is missing/stale). Default ON —
    /// catalogs are instantly browsable instead of gated on a manual Load.
    /// Local file reads only, no online implications; the heavy parse runs at
    /// most once per game patch.
    pub auto_load_game_data: bool,
    /// Fetch the owned-blueprint set from CIG's backend at app start (gated
    /// by the `blueprints` gRPC feature — inert unless online + gRPC + that
    /// feature are all on). Default ON: the Hearth-style automation the owned
    /// catalog/text marking rides on.
    #[serde(default = "default_true")]
    pub blueprints_auto_fetch: bool,
    /// When the owned-blueprint set changes, re-apply text patching for
    /// owned installs so the in-game mission text re-renders ownership.
    /// Default ON; honors all the langpatch write-gates.
    #[serde(default = "default_true")]
    pub blueprints_auto_langpatch: bool,
    /// Build archive: how many releases (newest first) keep an archived
    /// game-data build after a patch replaces it. Default 3 — the raw
    /// extract (~35 MB) per kept build, the input for patch diffs.
    pub archive_releases: u32,
    /// Keep every build within a kept release (PTU waves, hotfixes), not
    /// only its newest one. Default off — a power-user option.
    pub archive_all_builds: bool,
    /// Archive PTU / Tech Preview builds too. Default off: Live/Hotfix only.
    pub archive_test_channels: bool,
    /// The Home page layout: the cards the user arranged, in order, each
    /// with its size, shown or hidden. Ids are `<owner>:<card>` (`shell:game-status`,
    /// `items:summary`). Empty = the default layout. Cards not listed — a
    /// module enabled later — follow the listed ones at their default
    /// visibility; listed ids no longer available are skipped, not dropped,
    /// so re-enabling a module restores its placement.
    pub home_cards: Vec<HomeCardPref>,
    /// Modules the user has been offered: shown in onboarding or on a
    /// What's-new page. A module this build offers that is missing here
    /// gets a What's-new page and a startup notification, once
    /// (`modules::not_yet_offered`). `None` = an install from before the
    /// guide existed; [`AppSettings::load`] seeds it.
    pub modules_offered: Option<Vec<String>>,
    /// The newest release whose What's-new changes the user has seen (a
    /// version like "0.2.0"; the changes are authored in
    /// `src/lib/guides.ts`). `None` is seeded like `modules_offered`.
    pub guide_seen: Option<String>,
    /// Draw the fitted ship in 3D on Build. Off, Build shows its picture and
    /// reads no models.
    #[serde(default = "default_true")]
    pub ship_holo: bool,
    /// Read the running game's local telemetry stream (vehicle, vitals,
    /// events, the aUEC balance) from `127.0.0.1`. Default OFF, opt-in.
    /// Loopback, not an outbound call: **not** behind `online_enabled` or the
    /// unofficial-API switches, and unaffected by them (see CLAUDE.md).
    /// Turning it on starts the reader (`telemetry::sync`) and makes
    /// `launcher_open` start the launcher with the variable the game needs;
    /// the permanent variable install is its own explicit action.
    pub telemetry_enabled: bool,
    /// Read the ship's position off the game's own display (`r_DisplayInfo`
    /// in its console) while one flies: the window's top right corner, about
    /// once a second (`nav_display.rs`). Goes with `telemetry_enabled`.
    /// Default OFF. Nothing of the picture is kept or sent.
    pub nav_display: bool,
    /// Follow the game's `Game.log` for what happens in a session (shard,
    /// location, missions, purchases, refinery orders). Default OFF, opt-in
    /// (as Hearth's log sensor was). A local file read, not a network call:
    /// **not** behind `online_enabled`. Turning it on starts the watcher
    /// (`gamelog::sync`); off, no log is statted or read.
    pub gamelog_enabled: bool,
    /// Keep a capture of every session (Session Log): all its telemetry
    /// frames and its Game.log, compressed, beside the session's file
    /// (`capture.rs`). Default OFF. About 3 MB an hour.
    pub session_capture: bool,
    /// The most all captures may take together, in MB; the oldest go
    /// first. Default 500.
    #[serde(default = "default_capture_budget")]
    pub session_capture_budget_mb: u32,
    /// Discord Rich Presence (Settings › Discord). Sends what you are doing
    /// to the Discord app, which publishes it: a network call, so it also
    /// needs `online_enabled`. Off by default.
    pub presence: PresenceSettings,
    /// Friends: how often to ask who is online while the window can be seen,
    /// in minutes. Default 5. Held to a sane range where it is used
    /// (`scfriends.rs`).
    pub friends_visible_minutes: u32,
    /// The same while Starlume is minimized or in the tray, where it asks
    /// only if a friend has notifications on. Default 15.
    pub friends_hidden_minutes: u32,
    /// The overlay over the game (`overlay.rs`, decision 01a20c94): one
    /// click-through window shown while Star Citizen can be seen, closed
    /// when the game ends. Default OFF. Its page is the sidebar's Overlay.
    pub overlay_enabled: bool,
    /// Keep the overlay up while another window is in front beside the
    /// game (another screen, beside it). Off hides it whenever the game
    /// isn't in front. Default ON.
    pub overlay_keep_beside: bool,
    /// Darken the shade under the overlay's text over a bright picture
    /// (`overlay_glass.rs`). Default ON.
    pub overlay_dark: bool,
    /// Where the player put a piece of the overlay and how large it is, by
    /// piece (`overlay::SPOTS`). Default: none moved.
    pub overlay_places: crate::overlay::OverlayPlaces,
    /// The same for single ships, by class (`DRAK_Golem`): a piece named here
    /// stands so in that ship, the others as in `overlay_places`
    /// ([`Self::places_in`]). Default: none.
    pub overlay_ships: std::collections::BTreeMap<String, crate::overlay::OverlayPlaces>,
    /// The flight warnings over the game that are on: `"pull"`, `"brake"`,
    /// `"down"`. `None` until the player picks: then they go with the
    /// navigation layer, whose plate had them ([`Self::flight_warning`]).
    pub overlay_warnings: Option<Vec<String>>,
    /// Parts left off a piece that has no list of its own: `"stops:sides"`,
    /// `"air:health"`.
    pub overlay_hidden: Vec<String>,
    /// The mining layer's plates and what they show.
    pub overlay_mining: crate::overlay_mining::OverlayMiningSettings,
    /// What the navigation layer's plate shows.
    pub overlay_nav: crate::overlay_nav::OverlayNavSettings,
    /// When the thirst and hunger layer shows.
    pub overlay_needs: crate::overlay_needs::OverlayNeedsSettings,
    /// The spoken "Pull up" (`pull_up.rs`). Goes with `telemetry_enabled`,
    /// not with the overlay.
    pub pull_up: crate::pull_up::PullUpSettings,
    /// The spoken "No air" (`no_air.rs`), likewise. Its sign is the
    /// overlay's layer `"air"`.
    pub no_air: crate::no_air::NoAirSettings,
    /// Dev builds only: show the overlay always, or over another program,
    /// instead of over the game. Release builds ignore it.
    pub overlay_debug: crate::overlay::OverlayDebug,
    /// The overlay's layers that are on, by id (`"mining"`, `"nav"`,
    /// `"needs"`, `"air"`, `"stops"`).
    /// Default: mining.
    #[serde(default = "default_overlay_layers")]
    pub overlay_layers: Vec<String>,
}

fn default_overlay_layers() -> Vec<String> {
    vec!["mining".into()]
}

/// What Discord Rich Presence shares ([`AppSettings::presence`]; decision
/// 01a2085d). Mirrors `svc_presence::Share` plus the switch.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, specta::Type)]
#[serde(default)]
pub struct PresenceSettings {
    /// Show the game on Discord at all. Default OFF.
    pub enabled: bool,
    /// How much of the place: exact, the system (default), or none.
    pub place: svc_presence::PlaceLevel,
    /// The ship's picture and name.
    pub ship: bool,
    /// The contract's type and faction; its title and progress on hover.
    pub contracts: bool,
    /// The "Get Starlume" button.
    pub button: bool,
}

impl Default for PresenceSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            place: svc_presence::PlaceLevel::System,
            ship: true,
            contracts: true,
            button: false,
        }
    }
}

impl PresenceSettings {
    pub fn share(&self) -> svc_presence::Share {
        svc_presence::Share {
            place: self.place,
            ship: self.ship,
            contracts: self.contracts,
            button: self.button,
        }
    }
}

/// What an install that finished onboarding before the What's-new guide
/// existed has been offered: the 0.2.0 modules and its changes.
const GUIDE_BASELINE_MODULES: &[&str] = &["devtracker", "langpatch", "items"];
const GUIDE_BASELINE_VERSION: &str = "0.2.0";

/// One card's place on Home (see [`AppSettings::home_cards`]).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, specta::Type)]
pub struct HomeCardPref {
    pub id: String,
    pub visible: bool,
    /// Columns by rows on Home's grid (`2x1`). `None` = the card's usual size,
    /// as in an arrangement from before cards had sizes.
    #[serde(default)]
    pub size: Option<String>,
}

fn default_true() -> bool {
    true
}

fn default_capture_budget() -> u32 {
    500
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            onboarding_completed: false,
            start_minimized: false,
            close_to_tray: true,
            minimize_to_tray: false,
            autostart: false,
            server_url: None,
            enabled_modules: Vec::new(),
            online_enabled: true,
            grpc_enabled: false,
            grpc_consented: false,
            grpc_features: Vec::new(),
            native_notifications: true,
            auto_load_game_data: true,
            blueprints_auto_fetch: true,
            blueprints_auto_langpatch: true,
            archive_releases: 3,
            archive_all_builds: false,
            archive_test_channels: false,
            home_cards: Vec::new(),
            modules_offered: None,
            guide_seen: None,
            ship_holo: true,
            telemetry_enabled: false,
            nav_display: false,
            gamelog_enabled: false,
            session_capture: false,
            session_capture_budget_mb: default_capture_budget(),
            presence: PresenceSettings::default(),
            friends_visible_minutes: 5,
            friends_hidden_minutes: 15,
            overlay_enabled: false,
            overlay_keep_beside: true,
            overlay_dark: true,
            overlay_places: Default::default(),
            overlay_ships: Default::default(),
            overlay_warnings: None,
            overlay_hidden: Vec::new(),
            overlay_mining: crate::overlay_mining::OverlayMiningSettings::default(),
            overlay_nav: crate::overlay_nav::OverlayNavSettings::default(),
            overlay_needs: crate::overlay_needs::OverlayNeedsSettings::default(),
            pull_up: crate::pull_up::PullUpSettings::default(),
            no_air: crate::no_air::NoAirSettings::default(),
            overlay_debug: crate::overlay::OverlayDebug::default(),
            overlay_layers: default_overlay_layers(),
        }
    }
}

/// An unofficial-API feature users can individually allow (named for gRPC,
/// its first member; Spectrum features are listed too). The registry grows
/// as features land (blueprints, missions, inventory, reputation, the dev
/// tracker…) — each new unofficial-API call site names its feature id here
/// and gates through `AppState::require_unofficial(id)`.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
pub struct GrpcFeatureInfo {
    pub id: String,
    pub name: String,
    pub description: String,
}

/// Compiled-in unofficial-API features: `(id, name, description)`. The
/// name is historical — Spectrum features belong here as much as gRPC ones.
pub(crate) const GRPC_FEATURES: &[(&str, &str, &str)] = &[
    (
        "blueprints",
        "Owned blueprints",
        "Read your owned-blueprint set from CIG's backend, to mark owned rewards in mission text.",
    ),
    (
        "items",
        "Items & ships",
        "Read where your items and ships are, what is fitted to what, and who owns it, for My Items.",
    ),
    (
        "loadouts",
        "Saved loadouts",
        "Read your ships' stock and saved loadouts, to show them beside the fitted state in My Items.",
    ),
    (
        "devtracker",
        "Dev tracker",
        "Read the CIG staff posts feed from Spectrum (RSI's forums and chat) with your launcher session, for the dev tracker.",
    ),
    (
        "standing",
        "Reputation and completed contracts",
        "Read your reputation with each faction and which contracts you have completed from CIG's backend, so Contracts can show what is open to you.",
    ),
    (
        "friends",
        "Friends online",
        "Read your in-game friends list and who of them is online from CIG's backend, checked every few minutes.",
    ),
];

/// Unofficial-API features whose consumer hasn't shipped: listed in debug
/// builds only, so release users never see a toggle that does nothing — the
/// Rust half of `$lib/unreleased` for features, like the debug-only half of
/// `modules::registry()`. Move an entry into [`GRPC_FEATURES`] when its
/// consumer ships.
const UNRELEASED_GRPC_FEATURES: &[(&str, &str, &str)] = &[(
    "launcher",
    "Launcher library",
    "Read which game channels your account can play and their current builds from the RSI launcher's API, so Home can tell when an install needs an update.",
)];

/// The unofficial-API features this build offers.
fn grpc_features() -> impl Iterator<Item = &'static (&'static str, &'static str, &'static str)> {
    let unreleased: &[_] = if cfg!(debug_assertions) {
        UNRELEASED_GRPC_FEATURES
    } else {
        &[]
    };
    GRPC_FEATURES.iter().chain(unreleased)
}

/// List the unofficial-API features this build knows — drives the Settings
/// toggles.
#[tauri::command]
#[specta::specta]
pub(crate) fn list_grpc_features() -> Vec<GrpcFeatureInfo> {
    grpc_features()
        .map(|(id, name, description)| GrpcFeatureInfo {
            id: (*id).into(),
            name: (*name).into(),
            description: (*description).into(),
        })
        .collect()
}

impl AppSettings {
    fn path() -> std::path::PathBuf {
        app_kit::app_data_root().join("settings.json")
    }

    pub fn load() -> Self {
        let mut settings: Self = app_kit::load_json(&Self::path());
        settings.seed_guide();
        settings
    }

    /// Fill the guide fields of an install that finished onboarding before
    /// they existed, so its first guide offers only what is new since.
    /// Onboarding sets them itself on a fresh install.
    fn seed_guide(&mut self) {
        if !self.onboarding_completed {
            return;
        }
        self.modules_offered.get_or_insert_with(|| {
            GUIDE_BASELINE_MODULES
                .iter()
                .map(|m| m.to_string())
                .collect()
        });
        self.guide_seen
            .get_or_insert_with(|| GUIDE_BASELINE_VERSION.into());
    }

    /// Whether a layer of the overlay is on.
    pub(crate) fn overlay_layer(&self, id: &str) -> bool {
        self.overlay_enabled && self.overlay_layers.iter().any(|l| l == id)
    }

    /// Where the overlay's pieces stand in a ship (its class; `None`: in every
    /// ship without its own places, and on foot).
    pub(crate) fn places_in(&self, ship: Option<&str>) -> crate::overlay::OverlayPlaces {
        let mut places = self.overlay_places.clone();
        if let Some(own) = ship.and_then(|class| self.overlay_ships.get(class)) {
            places.extend(own.iter().map(|(id, p)| (id.clone(), p.clone())));
        }
        places
    }

    /// Whether a flight warning shows over the game. Until the player picks
    /// it goes with the navigation layer and what was left off its plate.
    pub(crate) fn flight_warning(&self, id: &str) -> bool {
        let part = match id {
            "pull" => "ground",
            "down" => "approach",
            id => id,
        };
        let on = match &self.overlay_warnings {
            Some(on) => on.iter().any(|w| w == id),
            None => {
                self.overlay_layers.iter().any(|l| l == "nav")
                    && !self.overlay_nav.hidden.iter().any(|h| h == part)
            }
        };
        self.overlay_enabled && on
    }

    pub fn save(&self) -> Result<(), AppError> {
        app_kit::save_json(&Self::path(), self)?;
        Ok(())
    }
}

#[tauri::command]
#[specta::specta]
pub(crate) fn get_settings(state: tauri::State<'_, AppState>) -> AppSettings {
    state.settings.lock().unwrap().clone()
}

/// Replace the settings snapshot: persist to disk, sync side effects
/// (autostart registration, the telemetry reader, the Game.log watcher), swap the in-memory copy. Returns the new
/// snapshot so the frontend stays consistent without a second call.
/// Pushed to every window after a change ([`update_settings`]).
pub(crate) const SETTINGS_EVENT: &str = "settings:changed";

#[tauri::command]
#[specta::specta]
pub(crate) fn update_settings(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    mut settings: AppSettings,
) -> Result<AppSettings, AppError> {
    let (old_autostart, old_grpc, old_retention) = {
        let old = state.settings.lock().unwrap();
        (old.autostart, old.grpc_enabled, retention(&old))
    };
    // First enable of the gRPC master records the one-time ToS consent (the
    // UI shows the consent dialog before submitting) — the Hearth pattern.
    if settings.grpc_enabled && !old_grpc {
        settings.grpc_consented = true;
    }
    if settings.autostart != old_autostart {
        let manager = app.autolaunch();
        let result = if settings.autostart {
            manager.enable()
        } else {
            manager.disable()
        };
        if let Err(e) = result {
            return Err(AppError::Internal(format!("autostart change failed: {e}")));
        }
    }
    settings.save()?;
    *state.settings.lock().unwrap() = settings.clone();
    // Other windows (the overlay's) follow the change.
    let _ = app.emit(SETTINGS_EVENT, &settings);
    // The change may have opened the dev tracker's gate or enabled it.
    crate::devtracker::nudge();
    crate::patchnotes::nudge();
    crate::commlinks::nudge();
    crate::uex::nudge();
    crate::scfriends::nudge();
    // Start or stop the telemetry reader with its opt-in.
    crate::telemetry::sync(&app);
    crate::nav_display::sync(&app);
    crate::pull_up::sync(&app);
    crate::no_air::sync(&app);
    // Start or stop the Game.log watcher with its opt-in.
    crate::gamelog::sync(&app);
    // After both: the session log lets go of what it holds when its module
    // or its last source went off.
    crate::session::sync(&app);
    // A capture ends with its switch; a tighter budget trims at once.
    crate::capture::sync(&app);
    // Rich Presence follows its switch, its share choices and the online gate.
    crate::presence::nudge(&app);
    // The overlay follows its switch (and, in dev builds, its debug mode).
    crate::overlay::sync(&app);
    // A tighter archive retention applies right away; a looser one only
    // keeps future builds (pruned ones are gone).
    if retention(&settings) != old_retention {
        let app = app.clone();
        tauri::async_runtime::spawn(async move { crate::data::prune_archive(&app).await });
    }
    Ok(settings)
}

fn retention(s: &AppSettings) -> (u32, bool, bool) {
    (
        s.archive_releases,
        s.archive_all_builds,
        s.archive_test_channels,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guide_fields_are_seeded_only_after_onboarding() {
        let mut fresh = AppSettings::default();
        fresh.seed_guide();
        assert_eq!(fresh.modules_offered, None);
        assert_eq!(fresh.guide_seen, None);

        let mut old: AppSettings =
            serde_json::from_str(r#"{"onboarding_completed": true}"#).unwrap();
        old.seed_guide();
        assert_eq!(
            old.modules_offered.as_deref(),
            Some(&["devtracker".to_string(), "langpatch".into(), "items".into()][..])
        );
        assert_eq!(old.guide_seen.as_deref(), Some("0.2.0"));

        // Recorded values are kept.
        let mut seen: AppSettings = serde_json::from_str(
            r#"{"onboarding_completed": true, "modules_offered": ["mining"], "guide_seen": "0.3.0"}"#,
        )
        .unwrap();
        seen.seed_guide();
        assert_eq!(
            seen.modules_offered.as_deref(),
            Some(&["mining".to_string()][..])
        );
        assert_eq!(seen.guide_seen.as_deref(), Some("0.3.0"));
    }

    #[test]
    fn the_game_log_watcher_is_opt_in_and_old_files_load_without_it() {
        assert!(!AppSettings::default().gamelog_enabled);
        let old: AppSettings = serde_json::from_str(r#"{"online_enabled": false}"#).unwrap();
        assert!(!old.gamelog_enabled);
        // A local file read: offline does not turn it off.
        let on: AppSettings =
            serde_json::from_str(r#"{"online_enabled": false, "gamelog_enabled": true}"#).unwrap();
        assert!(on.gamelog_enabled);
    }

    #[test]
    fn telemetry_is_opt_in_and_old_files_load_without_it() {
        assert!(!AppSettings::default().telemetry_enabled);
        let old: AppSettings = serde_json::from_str(r#"{"online_enabled": false}"#).unwrap();
        assert!(!old.telemetry_enabled);
        // Its own switch: offline does not turn it off.
        let on: AppSettings =
            serde_json::from_str(r#"{"online_enabled": false, "telemetry_enabled": true}"#)
                .unwrap();
        assert!(on.telemetry_enabled);
    }

    #[test]
    fn unreleased_features_are_listed_in_debug_builds_only() {
        let ids: Vec<String> = list_grpc_features().into_iter().map(|f| f.id).collect();
        assert!(ids.iter().any(|id| id == "blueprints"));
        assert_eq!(
            ids.iter().any(|id| id == "devtracker"),
            cfg!(debug_assertions)
        );
        // One id, one toggle.
        let mut unique = ids.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), ids.len());
    }
}

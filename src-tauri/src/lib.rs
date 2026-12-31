//! Tauri shell for Starlume — the desktop app crate.
//!
//! Thin by design: module wiring plus the public re-exports `main.rs` and the
//! `export-bindings` binary depend on.
//!
//! - [`lifecycle`] — plugin registration, tray, window behavior, `run()`.
//! - [`ipc`] — the single source-of-truth command list + bindings export.
//! - [`state`] — shared app state ([`state::AppState`]).
//! - [`settings`] — app-global preferences (JSON on disk via app-kit).
//! - [`auth`] — device-token auth against the Starlume server (deep-link
//!   callback + Windows Credential Manager storage).
//! - [`data`] — SC game-data commands over `svc-data` (parse/snapshot
//!   status, load, item/resource/manufacturer queries).
//! - [`bus`] — the in-process event bus (tokio broadcast; settled facts).
//! - [`watch`] — install-watcher wiring: svc-discovery's watcher → bus →
//!   shell reactions (cache invalidation, re-warm, notification).
//! - [`modules`] — the feature-module registry (empty until the first
//!   carve-out; the trait + enabled-set live here).
//! - [`notify`] — the global notification funnel (toast/center event +
//!   native-toast fallback when the window is hidden).
//! - [`telemetry`] — the game's local telemetry stream: the reader behind
//!   its own opt-in, the current-state snapshot, the variable install.
//! - [`error`] — the shared IPC error type.

mod activity;
mod auth;
mod bus;
mod capture;
mod catalog;
mod commlinks;
mod crafting;
mod data;
mod devtracker;
mod dossier;
mod error;
mod friends;
mod gamelog;
mod groups;
mod ipc;
mod items;
mod langpatch;
mod launcher;
mod lifecycle;
mod maps;
mod mining;
mod mining_capture;
mod modules;
mod nav;
mod nav_display;
mod no_air;
pub mod notify;
mod overlay;
mod overlay_glass;
mod overlay_mining;
mod overlay_nav;
mod overlay_needs;
mod overlay_record;
mod overlay_screen;
mod overlay_setup;
mod overlay_stops;
mod patchnotes;
mod performance;
mod plans;
mod plans_contracts;
mod presence;
mod pull_up;
mod sc;
mod scfriends;
mod session;
mod session_names;
mod session_ships;
mod settings;
mod ships;
mod snap;
mod spoken;
mod state;
mod suspend;
mod telemetry;
mod uex;
mod watch;
mod window;

pub use ipc::{export_bindings, ipc_builder};
pub use lifecycle::run;

pub(crate) use state::AppState;

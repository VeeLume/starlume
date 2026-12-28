//! Telemetry service — the running game's local telemetry stream, reduced to
//! a small current state.
//!
//! Wraps [`sc_dossier::telemetry`]. The game serves
//! `GameTelemetryService` on `127.0.0.1:2942` (plaintext, about 13–19 full
//! frames a second), but only when it was switched on: 4.10 by
//! [`enable::VAR`]`=true` in the launcher's environment and with no auth,
//! 5.0 by two lines in the channel's `user.cfg` and with a passphrase the
//! game keeps in the channel's profile ([`passphrase`]). A frame carries the
//! vehicle, the weapons, the actor's vitals and aUEC balance, and a few
//! events; no coordinates.
//!
//! What this crate adds for Starlume:
//!
//! - [`Reducer`] — folds frames into one [`Snapshot`] (the few fields the app
//!   shows) and says how much each frame changed it.
//! - [`Throttle`] — turns that into "tell the frontend now or not", so a
//!   15 Hz stream becomes state changes.
//! - [`enable`] — the permanent, reversible install of the environment
//!   variable (4.10), behind a seam so tests never touch the registry.
//! - [`usercfg`] — the same for the two `user.cfg` lines of a channel (5.0).
//!
//! # Policy contract
//!
//! Reading the stream is **loopback, not an outbound network call**: it does
//! not pass `AppState::require_online()` or `require_unofficial()` (decided
//! 2026-11-13). It has its own opt-in instead (`AppSettings::telemetry_enabled`,
//! off by default), which this crate cannot see — the shell connects only
//! while that setting is on. Anything that *publishes* what is read here
//! (Discord presence, the server) is a network call and keeps the normal
//! gates.
//!
//! # Posture
//!
//! Nothing here polls or reconnects. The shell connects only while the game
//! runs and drops the [`Reducer`] when the opt-in goes off, so the idle cost
//! of an unused feature is zero.

pub mod capture;
pub mod enable;
mod state;
mod throttle;
pub mod usercfg;

use std::time::Duration;

pub use sc_dossier::Error as StreamError;
pub use sc_dossier::telemetry::{
    Actor, CrewRole, DEFAULT_ADDR, Event, Frame, Locomotion, Mode as FlightMode, QuantumState,
    TelemetryStream, VehicleKind, passphrase,
};
pub use state::{
    ActorState, Change, EVENTS_KEPT, EventRecord, Gauge, Reducer, Snapshot, VehicleState,
};
pub use throttle::Throttle;

/// How often to look for the game while it is closed: one process scan, no
/// connection attempt.
pub const WAIT_FOR_GAME: Duration = Duration::from_secs(10);
/// How often to try the port while the game runs without the stream. The
/// port opens some time into the game's start, so this also covers loading.
pub const RETRY_STREAM: Duration = Duration::from_secs(5);
/// Connected but no frame for this long (menus, loading): flush what the
/// throttle still holds.
pub const IDLE_AFTER: Duration = Duration::from_secs(5);
/// The least time between two frontend updates for fast-moving values
/// (speed, fuel, vitals).
pub const MINOR_GAP: Duration = Duration::from_secs(1);

/// The longest one try of [`connect`] waits for the game to answer. Longer
/// than the library's own wait for the stream to open (5 s), so its "the
/// stream is switched off" is what comes back from a 5.0 game without it.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(8);

/// Why [`connect`] got no stream.
#[derive(Debug, thiserror::Error)]
pub enum ConnectError {
    /// The game wants a passphrase (5.0) and none of those tried is its own.
    #[error("the game's telemetry wants a passphrase, and none known is right")]
    Passphrase,
    /// The game's server is up but opens no stream: 5.0 without
    /// `server.game.telemetry.enabled` in the channel's `user.cfg`.
    #[error("the game's telemetry server is up but the stream is switched off")]
    Off,
    /// Nothing listens, or the port accepted and never answered (the game
    /// is closed, still starting, or was started without the stream).
    #[error("{0}")]
    NoStream(String),
}

/// Open the stream on the game's default loopback address, with the
/// passphrases of the installed channels (`keys`, [`passphrase`] of each):
/// which channel runs is not known, so each is tried until the game takes
/// one. 4.10 asks for none and takes any; with no key known the stream is
/// tried without. Fails fast when nothing listens, and after
/// [`CONNECT_TIMEOUT`] when the port accepts but never answers (a game
/// still loading): a caller must get back to its retry cadence either way.
pub async fn connect(keys: &[String]) -> Result<TelemetryStream, ConnectError> {
    connect_to(DEFAULT_ADDR, CONNECT_TIMEOUT, keys).await
}

async fn connect_to(
    addr: &str,
    timeout: Duration,
    keys: &[String],
) -> Result<TelemetryStream, ConnectError> {
    let mut tries: Vec<Option<&str>> = keys.iter().map(|k| Some(k.as_str())).collect();
    if tries.is_empty() {
        tries.push(None);
    }
    for key in tries {
        match tokio::time::timeout(timeout, sc_dossier::telemetry::connect(addr, key)).await {
            Ok(Ok(stream)) => return Ok(stream),
            // another channel's key: the next one
            Ok(Err(StreamError::TelemetryPassphrase)) => continue,
            Ok(Err(StreamError::TelemetryOff)) => return Err(ConnectError::Off),
            Ok(Err(e)) => return Err(ConnectError::NoStream(e.to_string())),
            Err(_) => {
                return Err(ConnectError::NoStream(format!(
                    "{addr} accepted the connection but did not answer in {timeout:?}"
                )));
            }
        }
    }
    Err(ConnectError::Passphrase)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A port that accepts and then says nothing (the game while loading)
    /// must not hold the caller: it gets an error after the timeout.
    #[tokio::test]
    async fn a_port_that_never_answers_times_out() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = format!("http://{}", listener.local_addr().unwrap());
        // Accept and hold the socket open without speaking HTTP/2.
        let held = tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            tokio::time::sleep(Duration::from_secs(30)).await;
            drop(socket);
        });
        let started = std::time::Instant::now();
        let result = connect_to(&addr, Duration::from_millis(300), &[]).await;
        assert!(matches!(result, Err(ConnectError::NoStream(_))));
        assert!(started.elapsed() < Duration::from_secs(5));
        held.abort();
    }
}

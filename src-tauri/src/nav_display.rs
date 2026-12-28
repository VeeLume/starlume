//! The ship's position off the game's own display (`r_DisplayInfo` in its
//! console), into the tracker (`nav.rs`): the one thing that says it all the
//! time, strafing and wind included.
//!
//! **Gate.** Its own opt-in (`nav_display`) and the telemetry's: that says
//! one is in a ship, and how high it is, which a reading must match. Only
//! the window's top right corner is copied, and nothing of it kept. No
//! network.
//!
//! **Cost.** Nothing runs of its own: the telemetry's frames drive it, a look
//! every [`EVERY`] while the display can be read. While it is off, a look
//! every [`REST`], and no capture is held open in between.

use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use svc_data::display::{CORNER, Display, Miss, Seen};
use svc_nav::Ground;
use tauri::{AppHandle, Manager};

use crate::AppState;
use crate::data::{cooked_for, install_for, release_if_hidden};

const EVERY: Duration = Duration::from_secs(1);
/// After a frame that was not clear: the next one may be.
const AGAIN: Duration = Duration::from_millis(300);
const REST: Duration = Duration::from_secs(5);
/// So many looks without the lines, and the display is off.
const OFF: u32 = 3;

/// What a look needs. It goes to the look and comes back with it.
struct Eyes {
    display: Display,
    session: Option<svc_capture::Session>,
    /// Looks in a row that found no lines.
    without: u32,
}

#[derive(Default)]
struct State {
    on: bool,
    /// Counts the streams and switches: what was opened for one is not for
    /// the next.
    turn: u32,
    /// The game data is being read, or a look is on.
    busy: bool,
    /// It cannot be read with this game's files: not tried again this turn.
    failed: bool,
    next: Option<Instant>,
    eyes: Option<Eyes>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Mutex::default);

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Follow the switches.
pub(crate) fn sync(app: &AppHandle) {
    let on = {
        let state = app.state::<AppState>();
        let s = state.settings.lock().unwrap();
        s.telemetry_enabled && s.nav_display
    };
    let was = std::mem::replace(&mut state().on, on);
    if was && !on {
        stop();
    }
}

/// Let go of all that is held for it.
pub(crate) fn stop() {
    let mut state = state();
    *state = State {
        on: state.on,
        turn: state.turn + 1,
        ..State::default()
    };
}

/// A frame of the stream went into the tracker.
pub(crate) fn on_frame(app: &AppHandle, in_ship: bool) {
    let (turn, eyes) = {
        let mut state = state();
        let due = state.next.is_none_or(|n| Instant::now() >= n);
        if !in_ship || !state.on || state.busy || state.failed || !due {
            return;
        }
        state.busy = true;
        (state.turn, state.eyes.take())
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let eyes = match eyes {
            Some(eyes) => Some(eyes),
            None => open(&app).await,
        };
        let Some(mut eyes) = eyes else {
            let mut state = state();
            if state.turn == turn {
                state.busy = false;
                state.failed = true;
            }
            return;
        };
        let looked = tauri::async_runtime::spawn_blocking(move || {
            let seen = eyes.look();
            let wait = eyes.after(&seen);
            (eyes, seen, wait)
        })
        .await;
        let Ok((eyes, seen, wait)) = looked else {
            tracing::warn!("nav: the look at the game's display stopped");
            return;
        };
        {
            let mut state = state();
            // Switched off, or the stream ended meanwhile.
            if state.turn != turn {
                return;
            }
            state.busy = false;
            state.next = Some(Instant::now() + wait);
            state.eyes = Some(eyes);
        }
        if let Ok(Some(seen)) = seen {
            let ground = Ground {
                id: seen.body,
                radius: seen.radius,
            };
            crate::nav::read(|t| t.seen(&ground, seen.at));
        }
    });
}

async fn open(app: &AppHandle) -> Option<Eyes> {
    let channel = crate::session_names::default_channel(app).await?;
    let install = install_for(app, &channel).await.ok()?;
    let cooked = cooked_for(app, &channel).await.ok()?;
    let display = tauri::async_runtime::spawn_blocking(move || Display::open(&install, &cooked))
        .await
        .ok()?;
    release_if_hidden(app);
    display
        .inspect_err(|e| tracing::warn!("nav: the game's display can't be read: {e:#}"))
        .ok()
        .map(|display| Eyes {
            display,
            session: None,
            without: 0,
        })
}

impl Eyes {
    /// One look at the window's corner.
    fn look(&mut self) -> Result<Option<Seen>, Miss> {
        let grab = |session: &mut Option<svc_capture::Session>| {
            if session.is_none() {
                *session = Some(svc_capture::Session::open()?);
            }
            let (w, h) = CORNER;
            session.as_mut().map(|s| s.corner(w, h)).transpose()
        };
        match grab(&mut self.session) {
            Ok(Some(frame)) => (self.display).read(frame.as_raw(), frame.width(), frame.height()),
            Ok(None) => Err(Miss::NoLines),
            Err(e) => {
                // A window gone or minimised: opened anew next time.
                tracing::debug!("nav: no picture of the game: {e}");
                self.session = None;
                self.without = OFF;
                Err(Miss::NoLines)
            }
        }
    }

    /// How long until the next look; without the lines the capture closes.
    fn after(&mut self, seen: &Result<Option<Seen>, Miss>) -> Duration {
        let (without, wait) = rest(self.without, seen);
        self.without = without;
        if without >= OFF {
            self.session = None;
        }
        wait
    }
}

/// The looks without lines so far, and how long to wait.
fn rest(without: u32, seen: &Result<Option<Seen>, Miss>) -> (u32, Duration) {
    match seen {
        Ok(Some(_)) => (0, EVERY),
        // Out in space there is nothing to say for a while.
        Ok(None) => (0, REST),
        Err(Miss::NoLines) if without + 1 >= OFF => (OFF, REST),
        Err(Miss::NoLines) => (without + 1, AGAIN),
        Err(_) => (0, AGAIN),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_the_display_it_looks_seldom() {
        let none = Err(Miss::NoLines);
        assert_eq!(rest(0, &none), (1, AGAIN));
        assert_eq!(rest(1, &none), (2, AGAIN));
        assert_eq!(rest(2, &none), (OFF, REST));
        assert_eq!(rest(OFF, &none), (OFF, REST));
        assert_eq!(rest(OFF, &Err(Miss::Unclear)), (0, AGAIN));
        assert_eq!(rest(2, &Ok(None)), (0, REST));
    }

    #[test]
    fn old_settings_leave_the_screen_alone() {
        let old: crate::settings::AppSettings =
            serde_json::from_str(r#"{"telemetry_enabled": true}"#).unwrap();
        assert!(old.telemetry_enabled && !old.nav_display);
    }
}

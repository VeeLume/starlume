//! Friends — who of your in-game friends is online: when to ask, what
//! changed, and the IPC surface. (`friends.rs` is something else: the friends
//! of Starlume's own server, unreleased.)
//!
//! The network read is `svc_dossier::friends`; the gate lives here: every
//! read passes `require_unofficial("friends")` first, and the module must be
//! enabled.
//!
//! **When it asks** (decision 01a29e31, [`next_check`]). The backend pushes
//! no presence, so it is polled:
//! - while the window is visible, every `friends_visible_minutes` (5);
//! - minimized or in the tray, every `friends_hidden_minutes` (15), and only
//!   while a friend has notifications on; paused otherwise;
//! - when the window shows or gets focus, at once if the last check is older
//!   than the visible interval.
//!
//! One task sleeps until the next check is due and works the rule out again
//! whenever it wakes ([`nudge`]: focus, settings, a bell switched). A nudge
//! is therefore cheap: it asks only when a check is due. Failures double the
//! wait, up to [`MAX_BACKOFF`].
//!
//! The list lives in memory, Rust-side (a hidden webview is suspended), and
//! never on disk. Only which friends have notifications on is kept.

use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use svc_dossier::friends::{Friend, FriendsReader, Place};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Notify;

use crate::AppState;
use crate::error::AppError;
use crate::notify::{Notification, notify};

/// Module id and unofficial-API feature id.
pub(crate) const MODULE_ID: &str = "friends";
/// Fired after the list, its error or a notification switch changed.
pub const SC_FRIENDS_CHANGED_EVENT: &str = "scfriends:changed";
/// Delay before the first check: startup has heavier work to do first.
const STARTUP_DELAY: Duration = Duration::from_secs(5);
/// What the timer settings are held to, whatever the file says.
const MINUTES: std::ops::RangeInclusive<u32> = 1..=240;
/// The longest wait repeated failures lead to (a longer interval stays).
const MAX_BACKOFF: Duration = Duration::from_secs(60 * 60);
/// Someone found online counts as "online since now" only when the list before
/// was at most this old; after a longer pause nobody knows when they came.
const SINCE_WITHIN_MS: i64 = 20 * 60 * 1000;
/// A refresh by hand this soon after a check shows that check.
const JUST_READ_MS: i64 = 10 * 1000;

/// Wakes the task to work out again when the next check is due.
static WAKE: LazyLock<Notify> = LazyLock::new(Notify::new);
static READER: LazyLock<FriendsReader> = LazyLock::new(FriendsReader::default);
/// One read at a time (the task and a refresh by hand).
static READING: LazyLock<tokio::sync::Mutex<()>> = LazyLock::new(Default::default);
static HELD: Mutex<Held> = Mutex::new(Held::new());
/// Serializes read-modify-writes of the config file.
static CONFIG_LOCK: Mutex<()> = Mutex::new(());

/// What the last checks came to. Times are epoch milliseconds.
struct Held {
    list: Option<Vec<Known>>,
    /// When `list` was read.
    read_at: i64,
    /// When a read last ended, well or not.
    tried_at: Option<i64>,
    failures: u32,
    error: Option<String>,
}

impl Held {
    const fn new() -> Self {
        Self {
            list: None,
            read_at: 0,
            tried_at: None,
            failures: 0,
            error: None,
        }
    }
}

/// A friend with what following them over several checks adds.
#[derive(Debug, Clone, PartialEq)]
struct Known {
    friend: Friend,
    /// When they were first found online, if Starlume saw them come online.
    since: Option<i64>,
    /// When they were last found online, if they have gone offline since.
    last_seen: Option<i64>,
}

/// Who came and went between two checks (account ids).
#[derive(Debug, Default, PartialEq)]
struct Changes {
    came: Vec<u32>,
    left: Vec<u32>,
}

/// Fold a fresh list into what was known. The first list ever says nothing
/// about who came or went, and neither does a friend who wasn't on the last.
fn fold(before: Option<(&[Known], i64)>, now_list: Vec<Friend>, now: i64) -> (Vec<Known>, Changes) {
    let mut changes = Changes::default();
    let list = now_list
        .into_iter()
        .map(|friend| {
            let old = before.and_then(|(list, read_at)| {
                let old = list
                    .iter()
                    .find(|k| k.friend.account_id == friend.account_id)?;
                Some((old, read_at))
            });
            let Some((old, read_at)) = old else {
                return Known {
                    friend,
                    since: None,
                    last_seen: None,
                };
            };
            let (since, last_seen) = match (old.friend.place.is_some(), friend.place.is_some()) {
                (false, true) => {
                    changes.came.push(friend.account_id);
                    ((now - read_at <= SINCE_WITHIN_MS).then_some(now), None)
                }
                (true, false) => {
                    changes.left.push(friend.account_id);
                    (None, Some(read_at))
                }
                _ => (old.since, old.last_seen),
            };
            Known {
                friend,
                since,
                last_seen,
            }
        })
        .collect();
    (list, changes)
}

/// What decides when the next check is due.
#[derive(Debug, Clone, Copy)]
struct Timing {
    /// The main window can be seen (not minimized, not in the tray).
    visible: bool,
    /// A friend on the list has notifications on.
    watching: bool,
    visible_minutes: u32,
    hidden_minutes: u32,
    failures: u32,
    /// How long ago the last read ended; `None` = none yet.
    age: Option<Duration>,
}

/// How long until the next check; `None` = paused until something changes.
fn next_check(t: Timing) -> Option<Duration> {
    let minutes = if t.visible {
        t.visible_minutes
    } else if t.watching {
        t.hidden_minutes
    } else {
        return None;
    };
    let every =
        Duration::from_secs(60 * u64::from(minutes.clamp(*MINUTES.start(), *MINUTES.end())));
    let Some(age) = t.age else {
        return Some(Duration::ZERO);
    };
    let wait = (every * 2u32.pow(t.failures.min(6))).min(MAX_BACKOFF.max(every));
    Some(wait.saturating_sub(age))
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

// ── Which friends notify ─────────────────────────────────────────────────

/// `friends/config.json`.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Config {
    /// Account ids whose coming online and going offline notifies.
    notify: Vec<u32>,
}

fn config_path() -> std::path::PathBuf {
    app_kit::app_data_root().join("friends").join("config.json")
}

fn load_config() -> Config {
    app_kit::load_json(&config_path())
}

// ── The task ─────────────────────────────────────────────────────────────

/// Whether checks may run: the module on, and the gate open.
fn allowed(app: &AppHandle) -> bool {
    let state = app.state::<AppState>();
    let enabled = {
        let settings = state.settings.lock().unwrap();
        settings.enabled_modules.iter().any(|m| m == MODULE_ID)
    };
    enabled && state.require_unofficial(MODULE_ID).is_ok()
}

fn timing(app: &AppHandle) -> Timing {
    let (visible_minutes, hidden_minutes) = {
        let state = app.state::<AppState>();
        let s = state.settings.lock().unwrap();
        (s.friends_visible_minutes, s.friends_hidden_minutes)
    };
    let notify = load_config().notify;
    // Before the lock: this waits for the main thread, which may itself be
    // waiting for the lock in `sc_friends_state`.
    let visible = crate::window::is_shown(app);
    let held = HELD.lock().unwrap();
    Timing {
        visible,
        // Someone no longer on the list has no bell to switch off, so they
        // must not keep the checks running.
        watching: match &held.list {
            Some(list) => list.iter().any(|k| notify.contains(&k.friend.account_id)),
            None => !notify.is_empty(),
        },
        visible_minutes,
        hidden_minutes,
        failures: held.failures,
        age: held
            .tried_at
            .map(|at| Duration::from_millis((now_ms() - at).max(0) as u64)),
    }
}

/// Work out again when the next check is due: the window came to the front,
/// a setting or a notification switch changed.
pub fn nudge() {
    WAKE.notify_one();
}

/// The checker. Silent when the module or the gate is off: then it only waits
/// for a nudge, and holds nothing.
pub fn spawn(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(STARTUP_DELAY).await;
        loop {
            let wait = if allowed(&app) {
                next_check(timing(&app))
            } else {
                forget(&app).await;
                None
            };
            match wait {
                Some(Duration::ZERO) => {
                    if let Err(e) = check(&app).await {
                        tracing::info!("friends check failed: {e}");
                    }
                }
                Some(wait) => {
                    tokio::select! {
                        _ = tokio::time::sleep(wait) => {}
                        _ = WAKE.notified() => {}
                    }
                }
                None => WAKE.notified().await,
            }
        }
    });
}

/// Let go of the list and the login: the feature is off.
async fn forget(app: &AppHandle) {
    READER.forget().await;
    let had = {
        let mut held = HELD.lock().unwrap();
        let had = held.tried_at.is_some();
        *held = Held::new();
        had
    };
    if had {
        let _ = app.emit(SC_FRIENDS_CHANGED_EVENT, ());
    }
}

/// Read the list once, keep it, and notify about the friends who came or went.
async fn check(app: &AppHandle) -> Result<(), AppError> {
    let _one = READING.lock().await;
    app.state::<AppState>().require_unofficial(MODULE_ID)?;
    let read = READER.read(crate::dossier::GRPC_USER_AGENT).await;
    // Switched off while the read ran: what came back is not kept.
    if !allowed(app) {
        return Ok(());
    }
    let now = now_ms();
    let notify_for = load_config().notify;
    let result = {
        let mut held = HELD.lock().unwrap();
        held.tried_at = Some(now);
        match read {
            Ok(friends) => {
                let before = held.list.take();
                let (list, changes) =
                    fold(before.as_deref().map(|l| (l, held.read_at)), friends, now);
                let notes = notes(&list, &changes, &notify_for);
                held.list = Some(list);
                held.read_at = now;
                held.failures = 0;
                held.error = None;
                Ok(notes)
            }
            Err(e) => {
                held.failures += 1;
                let say = svc_dossier::friends::explain(&e);
                held.error = Some(say.clone());
                tracing::debug!("friends read: {e:#}");
                Err(AppError::Internal(say))
            }
        }
    };
    let _ = app.emit(SC_FRIENDS_CHANGED_EVENT, ());
    for n in result? {
        notify(app, n);
    }
    Ok(())
}

/// The notifications for a check: one for who came online, one for who went
/// offline, so an evening's start doesn't raise five.
fn notes(list: &[Known], changes: &Changes, notify_for: &[u32]) -> Vec<Notification> {
    let watched = |ids: &[u32]| -> Vec<&Known> {
        list.iter()
            .filter(|k| {
                ids.contains(&k.friend.account_id) && notify_for.contains(&k.friend.account_id)
            })
            .collect()
    };
    let names = |who: &[&Known]| {
        who.iter()
            .map(|k| k.friend.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let note = |title: String, body: Option<String>| {
        let n = Notification::info(title)
            .with_action("View", "/friends")
            .with_source(MODULE_ID);
        match body {
            Some(body) => n.with_body(body),
            None => n,
        }
    };
    let mut out = Vec::new();
    match watched(&changes.came).as_slice() {
        [] => {}
        [one] => out.push(note(
            format!("{} is online", one.friend.name),
            one.friend.place.and_then(|p| match p {
                Place::Menu => Some("In the main menu".into()),
                Place::Universe => Some("In the universe".into()),
                Place::Other => None,
            }),
        )),
        many => out.push(note(
            format!("{} friends are online", many.len()),
            Some(names(many)),
        )),
    }
    match watched(&changes.left).as_slice() {
        [] => {}
        [one] => out.push(note(format!("{} went offline", one.friend.name), None)),
        many => out.push(note(
            format!("{} friends went offline", many.len()),
            Some(names(many)),
        )),
    }
    out
}

// ── IPC ──────────────────────────────────────────────────────────────────

/// Where an online friend is (`svc_dossier::friends::Place`).
#[derive(Debug, Clone, Copy, serde::Serialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum FriendPlace {
    Menu,
    Universe,
    Other,
}

#[derive(Debug, Clone, serde::Serialize, specta::Type)]
pub struct ScFriend {
    pub account_id: u32,
    pub handle: String,
    pub name: String,
    /// `null` = offline.
    pub place: Option<FriendPlace>,
    /// When Starlume saw them come online, epoch ms; `null` = they already
    /// were, or it wasn't looking.
    pub since: Option<f64>,
    /// When they were last seen online, epoch ms, if Starlume saw them leave.
    pub last_seen: Option<f64>,
    /// Coming online and going offline notifies.
    pub notify: bool,
}

/// The Friends module as the frontend sees it.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
pub struct ScFriendsView {
    /// Online, the unofficial APIs and the feature are all on.
    pub allowed: bool,
    pub friends: Vec<ScFriend>,
    /// When the list was read, epoch ms; `null` = not yet.
    pub read_at: Option<f64>,
    /// Why the last check failed; the list is then an older one.
    pub error: Option<String>,
}

fn view(app: &AppHandle) -> ScFriendsView {
    let allowed = allowed(app);
    let notify = load_config().notify;
    let held = HELD.lock().unwrap();
    let list = held.list.as_deref().filter(|_| allowed);
    ScFriendsView {
        allowed,
        friends: list
            .unwrap_or_default()
            .iter()
            .map(|k| ScFriend {
                account_id: k.friend.account_id,
                handle: k.friend.handle.clone(),
                name: k.friend.name.clone(),
                place: k.friend.place.map(|p| match p {
                    Place::Menu => FriendPlace::Menu,
                    Place::Universe => FriendPlace::Universe,
                    Place::Other => FriendPlace::Other,
                }),
                since: k.since.map(|t| t as f64),
                last_seen: k.last_seen.map(|t| t as f64),
                notify: notify.contains(&k.friend.account_id),
            })
            .collect(),
        read_at: list.map(|_| held.read_at as f64),
        error: held.error.clone().filter(|_| allowed),
    }
}

/// The friends as last read. **No network, no gate.**
#[tauri::command]
#[specta::specta]
pub(crate) fn sc_friends_state(app: AppHandle) -> ScFriendsView {
    view(&app)
}

/// Check now, by hand. **Gated** by `require_unofficial("friends")`.
#[tauri::command]
#[specta::specta]
pub(crate) async fn sc_friends_refresh(app: AppHandle) -> Result<ScFriendsView, AppError> {
    app.state::<AppState>().require_unofficial(MODULE_ID)?;
    let fresh = {
        let held = HELD.lock().unwrap();
        held.error.is_none() && held.list.is_some() && now_ms() - held.read_at < JUST_READ_MS
    };
    if !fresh {
        check(&app).await?;
        // The next check counts from this one.
        nudge();
    }
    Ok(view(&app))
}

/// Switch a friend's notifications. The first one starts the checks while
/// Starlume is hidden, the last one off ends them.
#[tauri::command]
#[specta::specta]
pub(crate) fn sc_friends_notify(
    app: AppHandle,
    account_id: u32,
    on: bool,
) -> Result<ScFriendsView, AppError> {
    {
        let _guard = CONFIG_LOCK.lock().unwrap();
        let mut config = load_config();
        config.notify.retain(|id| *id != account_id);
        if on {
            config.notify.push(account_id);
        }
        app_kit::save_json(&config_path(), &config)?;
    }
    nudge();
    let _ = app.emit(SC_FRIENDS_CHANGED_EVENT, ());
    Ok(view(&app))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: i64 = 60_000;

    fn friend(id: u32, place: Option<Place>) -> Friend {
        Friend {
            account_id: id,
            handle: format!("handle{id}"),
            name: format!("Name{id}"),
            place,
        }
    }

    fn mins(n: u64) -> Duration {
        Duration::from_secs(n * 60)
    }

    fn timing() -> Timing {
        Timing {
            visible: true,
            watching: false,
            visible_minutes: 5,
            hidden_minutes: 15,
            failures: 0,
            age: Some(mins(2)),
        }
    }

    #[test]
    fn a_visible_window_checks_on_its_own_timer() {
        assert_eq!(next_check(timing()), Some(mins(3)));
        // Shown again after a while: due at once.
        let stale = Timing {
            age: Some(mins(9)),
            ..timing()
        };
        assert_eq!(next_check(stale), Some(Duration::ZERO));
        assert_eq!(
            next_check(Timing {
                age: None,
                ..timing()
            }),
            Some(Duration::ZERO)
        );
    }

    #[test]
    fn a_hidden_window_checks_only_for_a_friend_with_notifications() {
        let hidden = Timing {
            visible: false,
            ..timing()
        };
        assert_eq!(next_check(hidden), None);
        assert_eq!(
            next_check(Timing {
                age: None,
                ..hidden
            }),
            None
        );
        assert_eq!(
            next_check(Timing {
                watching: true,
                ..hidden
            }),
            Some(mins(13))
        );
    }

    #[test]
    fn failures_wait_longer_up_to_an_hour() {
        let after = |failures| {
            next_check(Timing {
                failures,
                age: Some(mins(0)),
                ..timing()
            })
        };
        assert_eq!(after(1), Some(mins(10)));
        assert_eq!(after(2), Some(mins(20)));
        assert_eq!(after(40), Some(mins(60)));
        // A longer interval than the cap stays as set.
        let slow = Timing {
            visible_minutes: 120,
            failures: 3,
            age: Some(mins(0)),
            ..timing()
        };
        assert_eq!(next_check(slow), Some(mins(120)));
    }

    #[test]
    fn a_broken_timer_setting_never_hammers() {
        let zero = Timing {
            visible_minutes: 0,
            age: Some(mins(0)),
            ..timing()
        };
        assert_eq!(next_check(zero), Some(mins(1)));
    }

    #[test]
    fn the_first_list_brings_no_news() {
        let (list, changes) = fold(None, vec![friend(1, Some(Place::Menu))], MIN);
        assert_eq!(changes, Changes::default());
        assert_eq!(list[0].since, None);
    }

    #[test]
    fn coming_and_going_is_followed_across_checks() {
        let (a, _) = fold(
            None,
            vec![friend(1, None), friend(2, Some(Place::Universe))],
            0,
        );
        let (b, changes) = fold(
            Some((&a, 0)),
            vec![friend(1, Some(Place::Menu)), friend(2, None)],
            5 * MIN,
        );
        assert_eq!(
            changes,
            Changes {
                came: vec![1],
                left: vec![2]
            }
        );
        assert_eq!(b[0].since, Some(5 * MIN));
        assert_eq!(b[1].last_seen, Some(0));
        // From the menu into the universe is not coming online again.
        let (c, changes) = fold(
            Some((&b, 5 * MIN)),
            vec![
                friend(1, Some(Place::Universe)),
                friend(2, None),
                friend(3, Some(Place::Menu)),
            ],
            10 * MIN,
        );
        assert_eq!(changes, Changes::default());
        assert_eq!(c[0].since, Some(5 * MIN));
        assert_eq!(c[1].last_seen, Some(0));
    }

    #[test]
    fn after_a_long_pause_nobody_knows_when_they_came() {
        let (a, _) = fold(None, vec![friend(1, None)], 0);
        let (b, changes) = fold(Some((&a, 0)), vec![friend(1, Some(Place::Menu))], 180 * MIN);
        assert_eq!(changes.came, vec![1]);
        assert_eq!(b[0].since, None);
    }

    #[test]
    fn only_friends_with_notifications_notify_and_several_share_one() {
        let known = |id, place| Known {
            friend: friend(id, place),
            since: None,
            last_seen: None,
        };
        let list = [
            known(1, Some(Place::Universe)),
            known(2, Some(Place::Menu)),
            known(3, None),
        ];
        let changes = Changes {
            came: vec![1, 2],
            left: vec![3],
        };
        assert!(notes(&list, &changes, &[]).is_empty());
        let one = notes(&list, &changes, &[1]);
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].title, "Name1 is online");
        assert_eq!(one[0].body.as_deref(), Some("In the universe"));
        let all = notes(&list, &changes, &[1, 2, 3]);
        assert_eq!(all[0].title, "2 friends are online");
        assert_eq!(all[0].body.as_deref(), Some("Name1, Name2"));
        assert_eq!(all[1].title, "Name3 went offline");
    }
}

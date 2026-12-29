//! Session log: the shell side of the module. `mod-session` is the model
//! and the reducer; this file feeds it, keeps the live session, files the
//! finished ones and serves both to the page.
//!
//! **Sources.** Nothing here scans a process or opens a stream, and no log
//! is tailed. The two readers the app already has call in: the Game.log
//! watcher's signal callback ([`on_log_signal`], `gamelog.rs`) and the
//! telemetry read loop ([`on_telemetry`], `telemetry.rs`). Each has its own
//! opt-in; this module works with either alone, says in
//! [`SessionStateView`] which are off, and never turns one on.
//!
//! **No network.** Everything is local, so no online gate applies.
//!
//! **Only while the module is offered and enabled** (module rule 2): with
//! it off the feeds do nothing, nothing is held and nothing is written.
//!
//! **One queue.** Every feed is a job on one ordered queue, run one at a
//! time on the blocking pool ([`feed`]). So the callers (the watcher's
//! thread, the telemetry task, `update_settings` on the main thread) only
//! enqueue; the reducer calls and all file IO happen off their threads, in
//! the order they were sent. Commands wait for the queue to drain before
//! they read ([`drained`]).
//!
//! **Memory** (CLAUDE.md "Memory"). Resident: one [`Reducer`] with the
//! current session, bounded by `mod_session::MAX_TIMELINE` entries and
//! `MAX_WALLET_CHANGES` balance changes. It lives Rust-side because a
//! suspended webview runs no JS. With both sources off, or the module off,
//! it is dropped. Past sessions are on disk only; the history list reads a
//! small index, one past session reads one file.
//!
//! **On disk** (`<app data>/sessions/`, compact JSON through app-kit's
//! atomic write):
//! - `<id>.json`: one finished session per file. Per file rather than one
//!   history file, so the list never loads every timeline and finishing a
//!   session rewrites one small file, not all of them.
//! - `index.json`: a [`SessionSummary`] per kept session, newest first.
//! - `runs.json`: every kept session's mission runs ([`Session::runs`]),
//!   by session id: what Plans measures your own mission times from,
//!   without opening every session file. Built from the files the first
//!   time it is missing, then kept beside the index.
//! - `current.json`: the live session, written at most every
//!   [`CHECKPOINT_EVERY`] and on exit. The log can rebuild its own half
//!   after a restart; the telemetry half (the wallet) exists nowhere else.
//!
//! **Retention:** the newest [`HISTORY_CAP`] sessions; an older one is
//! deleted, with its capture, when a session is filed. How many captures
//! are kept is a matter of their size alone (`crate::capture`).
//!
//! **Reading a past session again** ([`session_reread`]): a newer reader
//! finds more in an old log. The session's log is found by its first lines
//! (the game keeps old ones in `logbackups/`), read whole, and the session
//! is rebuilt and filed again under its id; its telemetry half is kept.
//! Only on request, and only with the Game.log opt-in on.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use mod_session::{
    ContractRun, Millis, Outcome, Reducer, Session, SessionSummary, TelemetryEvent,
    TelemetrySample, Vehicle,
};
use svc_log::{LogEvent, WatchSignal};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::{mpsc, oneshot};

use crate::AppState;
use crate::error::AppError;
use crate::telemetry::TelemetryStatus;

/// Module id (Rust registry, settings, frontend descriptor).
pub(crate) const MODULE_ID: &str = "session";

/// Emitted when the current session or the history changed, payload
/// [`SessionChange`]. The store re-reads [`session_state`].
pub(crate) const SESSION_CHANGED_EVENT: &str = "session:changed";

/// Most finished sessions kept on disk.
const HISTORY_CAP: usize = 1000;
/// The least time between two writes of the live session.
const CHECKPOINT_EVERY: Duration = Duration::from_secs(60);
/// How much of a seed is remembered to recognise a batch it already held.
const SEED_TAIL: usize = 512;

/// Payload of [`SESSION_CHANGED_EVENT`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
struct SessionChange {
    /// A session was filed: the history list changed too.
    history: bool,
}

// ── Store ───────────────────────────────────────────────────────────────────

/// The sessions directory.
struct Store {
    dir: PathBuf,
    /// Sessions kept ([`HISTORY_CAP`]).
    keep: usize,
}

fn write_compact<T: serde::Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    let bytes = serde_json::to_vec(value)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    app_kit::atomic_write(path, &bytes)
}

impl Store {
    fn at_data_root() -> Self {
        Self {
            dir: app_kit::app_data_root().join("sessions"),
            keep: HISTORY_CAP,
        }
    }

    fn index_path(&self) -> PathBuf {
        self.dir.join("index.json")
    }

    fn runs_path(&self) -> PathBuf {
        self.dir.join("runs.json")
    }

    /// The kept sessions' mission runs, by session id; built from their
    /// files when the record is missing.
    fn runs(&self) -> BTreeMap<String, Vec<ContractRun>> {
        let path = self.runs_path();
        if path.exists() {
            return app_kit::load_json(&path);
        }
        let built: BTreeMap<String, Vec<ContractRun>> = self
            .index()
            .iter()
            .filter_map(|s| Some((s.id.clone(), self.get(&s.id)?.runs())))
            .collect();
        if !built.is_empty()
            && let Err(e) = write_compact(&path, &built)
        {
            tracing::warn!("could not keep the mission runs: {e}");
        }
        built
    }

    /// Your average minutes per contract record name, over the kept
    /// sessions.
    fn run_minutes(&self) -> HashMap<String, f32> {
        let mut sums: HashMap<String, (f64, u32)> = HashMap::new();
        for run in self.runs().into_values().flatten() {
            let e = sums.entry(run.contract).or_default();
            e.0 += run.seconds;
            e.1 += 1;
        }
        sums.into_iter()
            .map(|(c, (secs, n))| (c, (secs / f64::from(n) / 60.0) as f32))
            .collect()
    }

    fn checkpoint_path(&self) -> PathBuf {
        self.dir.join("current.json")
    }

    /// `None` for an id that is not one of ours: an id from the webview
    /// never becomes a path unchecked.
    fn session_path(&self, id: &str) -> Option<PathBuf> {
        mod_session::is_session_id(id).then(|| self.dir.join(format!("{id}.json")))
    }

    /// A session's capture (`capture.rs`): its frames and its Game.log.
    fn capture_dir(&self, id: &str) -> Option<PathBuf> {
        mod_session::is_session_id(id).then(|| self.dir.join(format!("{id}.capture")))
    }

    /// The kept sessions, newest first. One whose digest an older version
    /// built (or none did) gets it from its file, once.
    fn index(&self) -> Vec<SessionSummary> {
        let mut index: Vec<SessionSummary> = app_kit::load_json(&self.index_path());
        let mut rebuilt = false;
        for summary in &mut index {
            if summary.digest.rev >= mod_session::DIGEST_REV {
                continue;
            }
            // An unreadable file keeps an empty digest and is not read again.
            summary.digest = self.get(&summary.id).map_or_else(
                || mod_session::Digest {
                    rev: mod_session::DIGEST_REV,
                    ..Default::default()
                },
                |s| s.digest(),
            );
            rebuilt = true;
        }
        if rebuilt && let Err(e) = write_compact(&self.index_path(), &index) {
            tracing::warn!("could not keep the session digests: {e}");
        }
        index
    }

    fn get(&self, id: &str) -> Option<Session> {
        let bytes = std::fs::read(self.session_path(id)?).ok()?;
        serde_json::from_slice(&bytes)
            .inspect_err(|e| tracing::warn!("session {id} is unreadable: {e}"))
            .ok()
    }

    /// File a finished session (again: the same id replaces its file) and
    /// drop what falls out of the retention cap.
    fn file(&self, session: &Session) -> std::io::Result<()> {
        let Some(path) = self.session_path(&session.id) else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "not a session id",
            ));
        };
        write_compact(&path, session)?;
        let mut index = self.index();
        index.retain(|s| s.id != session.id);
        index.push(session.summary());
        index.sort_by_key(|s| std::cmp::Reverse(s.started_at));
        for dropped in index.drain(self.keep.min(index.len())..) {
            if let Some(old) = self.session_path(&dropped.id) {
                let _ = std::fs::remove_file(old);
            }
            if let Some(capture) = self.capture_dir(&dropped.id)
                && capture.is_dir()
            {
                let _ = std::fs::remove_dir_all(capture);
            }
        }
        write_compact(&self.index_path(), &index)?;
        let mut runs = self.runs();
        runs.insert(session.id.clone(), session.runs());
        runs.retain(|id, _| index.iter().any(|s| &s.id == id));
        write_compact(&self.runs_path(), &runs)
    }

    /// File `session` unless there is nothing in it. Returns whether the
    /// history changed.
    fn file_if_worth(&self, session: &Session) -> bool {
        if session.is_trivial() {
            return false;
        }
        match self.file(session) {
            Ok(()) => true,
            Err(e) => {
                tracing::warn!("could not file session {}: {e}", session.id);
                false
            }
        }
    }

    fn checkpoint(&self, session: &Session) -> std::io::Result<()> {
        write_compact(&self.checkpoint_path(), session)
    }

    /// The live session of the last run of the app, removed from disk.
    fn take_checkpoint(&self) -> Option<Session> {
        let path = self.checkpoint_path();
        let bytes = std::fs::read(&path).ok()?;
        let _ = std::fs::remove_file(&path);
        serde_json::from_slice(&bytes)
            .inspect_err(|e| tracing::warn!("the kept live session is unreadable: {e}"))
            .ok()
    }

    fn clear_checkpoint(&self) {
        let _ = std::fs::remove_file(self.checkpoint_path());
    }
}

// ── Host ────────────────────────────────────────────────────────────────────

/// What the shell holds for the module while it is enabled.
#[derive(Default)]
struct Host {
    reducer: Reducer,
    /// The checkpoint of the last run was looked for.
    restored: bool,
    /// The log watcher's current session was taken in, by its signals or
    /// by [`Host::seed`].
    seeded: bool,
    /// The end of what [`Host::seed`] replayed, until the next batch
    /// arrives: that batch may be one the seed already held.
    seed_tail: Option<Vec<LogEvent>>,
    checkpointed: Option<Instant>,
}

static HOST: LazyLock<Mutex<Host>> = LazyLock::new(Mutex::default);

fn now_ms() -> Millis {
    chrono::Utc::now().timestamp_millis()
}

/// What the watcher holds of the session it follows, for [`Host::seed`].
struct Watched {
    log: PathBuf,
    /// The log from its first line, oldest first.
    events: Vec<LogEvent>,
}

impl Host {
    /// Anything held that a switched-off module must let go of.
    fn active(&self) -> bool {
        self.restored || self.seeded || self.reducer.current().is_some()
    }

    /// Take one reducer call's outcome to disk. Returns what to announce.
    fn settle(&mut self, store: &Store, outcome: Outcome, now: Instant) -> Option<SessionChange> {
        if let Some(done) = &outcome.finished {
            let history = store.file_if_worth(done);
            store.clear_checkpoint();
            self.checkpointed = None;
            return Some(SessionChange { history });
        }
        if !outcome.changed {
            return None;
        }
        let due = self
            .checkpointed
            .is_none_or(|at| now.duration_since(at) >= CHECKPOINT_EVERY);
        if due {
            self.checkpoint(store);
            self.checkpointed = Some(now);
        }
        Some(SessionChange { history: false })
    }

    fn checkpoint(&self, store: &Store) {
        if let Some(live) = self.reducer.current().filter(|s| s.live)
            && let Err(e) = store.checkpoint(live)
        {
            tracing::warn!("could not keep the live session: {e}");
        }
    }

    /// Once per run: the session that was live when the app last stopped
    /// is closed and filed. If the game still runs, its log's replay
    /// rebuilds it under the same id and takes the telemetry half back in.
    /// Returns whether the history changed.
    fn restore(&mut self, store: &Store) -> bool {
        if std::mem::replace(&mut self.restored, true) {
            return false;
        }
        store
            .take_checkpoint()
            .is_some_and(|kept| store.file_if_worth(&self.reducer.restore(kept)))
    }

    /// Take in the session the log watcher already follows: the module was
    /// switched on after the watcher started following it, so its signals
    /// went by unheard. A no-op once the watcher's session is known.
    fn seed(&mut self, watched: impl FnOnce() -> Option<Watched>) -> Outcome {
        if std::mem::replace(&mut self.seeded, true) {
            return Outcome::default();
        }
        let Some(watched) = watched() else {
            return Outcome::default();
        };
        self.reducer.log_session_started(channel_of(&watched.log));
        let outcome = self.reducer.log_events(&watched.events, true);
        let tail = watched.events.len().saturating_sub(SEED_TAIL);
        self.seed_tail = Some(watched.events[tail..].to_vec());
        outcome
    }

    /// The part of a watcher batch the seed did not already replay. The
    /// watcher puts a batch into its session before it signals it, so a
    /// seed taken in between holds that batch at its end, and a seed read
    /// from the file may be ahead of the watcher by part of a batch.
    fn unseen<'a>(&mut self, batch: &'a [LogEvent]) -> &'a [LogEvent] {
        let Some(seeded) = self.seed_tail.take() else {
            return batch;
        };
        let held = (1..=batch.len().min(seeded.len()))
            .rev()
            .find(|&n| seeded.ends_with(&batch[..n]))
            .unwrap_or(0);
        &batch[held..]
    }

    /// The module went off: close and file what is live, hold nothing.
    /// Returns what to announce.
    fn shut_down(&mut self, store: &Store, now: Millis) -> Option<SessionChange> {
        if !self.active() {
            return None;
        }
        let mut history = false;
        for outcome in [
            self.reducer.log_session_ended(now),
            self.reducer.telemetry_stopped(now),
        ] {
            if let Some(done) = &outcome.finished {
                history |= store.file_if_worth(done);
            }
        }
        store.clear_checkpoint();
        *self = Host::default();
        Some(SessionChange { history })
    }

    /// One feed, start to finish: restore once, run `call`, take its
    /// outcome to disk, and let go of everything when nothing can feed the
    /// session any more.
    fn run(
        &mut self,
        store: &Store,
        gates: Gates,
        call: impl FnOnce(&mut Host) -> Outcome,
    ) -> Option<SessionChange> {
        if !gates.module {
            return self.shut_down(store, now_ms());
        }
        let restored = self.restore(store);
        let outcome = call(self);
        let mut change = self.settle(store, outcome, Instant::now());
        if restored {
            change = Some(SessionChange { history: true });
        }
        // Both sources off and nothing live: the last session is on disk,
        // and nothing in memory can still grow.
        let idle =
            !gates.log && !gates.telemetry && self.reducer.current().is_some_and(|s| !s.live);
        if idle {
            self.reducer.clear();
            self.seed_tail = None;
            change = change.or(Some(SessionChange { history: false }));
        }
        change
    }
}

/// The install channel a `Game.log` belongs to: its directory's name
/// (`…/StarCitizen/LIVE/Game.log` → `LIVE`).
fn channel_of(log: &Path) -> Option<String> {
    Some(log.parent()?.file_name()?.to_str()?.to_owned())
}

/// The settings a feed depends on, read once per job.
#[derive(Debug, Clone, Copy)]
struct Gates {
    /// The module is offered by this build and enabled.
    module: bool,
    log: bool,
    telemetry: bool,
}

/// Is the module part of this build? An unreleased module is not in a
/// release build's registry, whatever a shared data dir says is enabled.
fn offered() -> bool {
    crate::modules::registry()
        .iter()
        .any(|m| m.id() == MODULE_ID)
}

fn gates(app: &AppHandle) -> Gates {
    let state = app.state::<AppState>();
    let settings = state.settings.lock().unwrap();
    Gates {
        module: offered() && settings.enabled_modules.iter().any(|m| m == MODULE_ID),
        log: settings.gamelog_enabled,
        telemetry: settings.telemetry_enabled,
    }
}

// ── The queue ───────────────────────────────────────────────────────────────

type Job = Box<dyn FnOnce() + Send>;

/// The feed queue: one task that runs the jobs in order, each on the
/// blocking pool. Started on first use; idle, it is a parked task.
static QUEUE: LazyLock<mpsc::UnboundedSender<Job>> = LazyLock::new(|| {
    let (tx, mut rx) = mpsc::unbounded_channel::<Job>();
    tauri::async_runtime::spawn(async move {
        while let Some(job) = rx.recv().await {
            if let Err(e) = tauri::async_runtime::spawn_blocking(job).await {
                tracing::warn!("a session log job failed: {e}");
            }
        }
    });
    tx
});

/// Queue one reducer call: it runs after every call queued before it, off
/// the caller's thread, files what it finished and announces what it
/// changed. Never blocks.
fn feed(app: &AppHandle, call: impl FnOnce(&mut Host) -> Outcome + Send + 'static) {
    let app = app.clone();
    let job: Job = Box::new(move || {
        let gates = gates(&app);
        let change = HOST
            .lock()
            .unwrap()
            .run(&Store::at_data_root(), gates, call);
        if let Some(change) = change {
            let _ = app.emit(SESSION_CHANGED_EVENT, change);
            crate::presence::nudge(&app);
            crate::capture::on_session_change(&app);
        }
    });
    let _ = QUEUE.send(job);
}

/// Wait until everything queued so far has run.
async fn drained() {
    let (tx, rx) = oneshot::channel();
    let job: Job = Box::new(move || {
        let _ = tx.send(());
    });
    if QUEUE.send(job).is_ok() {
        let _ = rx.await;
    }
}

// ── Feeds (called by gamelog.rs, telemetry.rs and settings.rs) ──────────────

/// A signal of the Game.log watcher, on its thread: copied and queued.
pub(crate) fn on_log_signal(app: &AppHandle, signal: &WatchSignal) {
    let signal = signal.clone();
    feed(app, move |host| match signal {
        WatchSignal::SessionStarted { log } => {
            host.seeded = true;
            host.seed_tail = None;
            host.reducer.log_session_started(channel_of(&log));
            Outcome::default()
        }
        WatchSignal::Events { events, replay } => {
            let fresh = host.unseen(&events);
            host.reducer.log_events(fresh, replay)
        }
        WatchSignal::SessionEnded => {
            host.seed_tail = None;
            host.reducer.log_session_ended(now_ms())
        }
    });
}

/// The Game.log opt-in went off: the watcher is gone and will send no end
/// signal.
pub(crate) fn on_log_stopped(app: &AppHandle) {
    feed(app, |host| {
        host.seeded = false;
        host.seed_tail = None;
        host.reducer.log_session_ended(now_ms())
    });
}

/// What the session keeps of a telemetry frame. Built under the telemetry
/// lock, so it only copies; `at` is Unix milliseconds.
///
/// The balance is taken **only from a frame that carries an actor**: the
/// snapshot keeps the last balance across frames without one, and a value
/// carried over is not a reading (it may be another character's).
pub(crate) fn sample_of(
    snapshot: &svc_telemetry::Snapshot,
    frame: &svc_telemetry::Frame,
    at: Millis,
) -> TelemetrySample {
    use svc_telemetry::Event as E;
    TelemetrySample {
        at,
        balance: frame.actor.as_ref().map(|a| a.uec_balance),
        vehicle: snapshot.vehicle.as_ref().map(|v| Vehicle {
            class_name: v.class_name.clone(),
            name: v.name.clone(),
        }),
        events: frame
            .events
            .iter()
            .filter_map(|e| match e {
                E::Spawn => Some(TelemetryEvent::Spawn),
                E::Dead => Some(TelemetryEvent::Dead),
                E::Downed => Some(TelemetryEvent::Downed),
                E::Respawn => Some(TelemetryEvent::Respawn),
                // Seat events are incomplete; vehicles come from the
                // snapshot instead.
                _ => None,
            })
            .collect(),
    }
}

/// A telemetry frame that changed something a person would notice (the
/// read loop passes only those: a few a minute, not fifteen a second).
pub(crate) fn on_telemetry(app: &AppHandle, sample: TelemetrySample) {
    feed(app, move |host| host.reducer.telemetry(&sample));
}

/// The telemetry status changed. Game closed or opt-in off ends a session
/// that only telemetry fed; a stream that merely dropped does not.
pub(crate) fn on_telemetry_status(app: &AppHandle, status: TelemetryStatus) {
    if matches!(
        status,
        TelemetryStatus::WaitingForGame | TelemetryStatus::Off
    ) {
        feed(app, |host| host.reducer.telemetry_stopped(now_ms()));
    }
}

/// The settings changed (`update_settings`): with the module switched off,
/// or the last source, what is held is let go of.
pub(crate) fn sync(app: &AppHandle) {
    feed(app, |_| Outcome::default());
}

/// App exit: keep the live session so the next run can close and file it.
/// Synchronous on purpose: the queue does not outlive the runtime.
pub(crate) fn flush(app: &AppHandle) {
    if gates(app).module {
        HOST.lock().unwrap().checkpoint(&Store::at_data_root());
    }
    // The capture's held frames: the session goes on after a restart.
    crate::capture::flush();
}

// ── IPC ─────────────────────────────────────────────────────────────────────

/// The current session and which sources feed it.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
pub struct SessionStateView {
    /// The Game.log opt-in (`gamelog_enabled`). Off: no session bounds from
    /// the log, no shards, places, missions, trades or purchases.
    pub log_enabled: bool,
    /// The telemetry opt-in (`telemetry_enabled`). Off: no wallet, no
    /// vehicles, no deaths.
    pub telemetry_enabled: bool,
    /// The live session, or the last one seen in this run of the app.
    /// While a replay runs (dev builds), the replayed session.
    pub current: Option<Session>,
    /// `current` as the history will list it, while it is live: the sums
    /// over a timeframe count the running session too.
    pub current_summary: Option<SessionSummary>,
    /// The replay that stands in for the live session, if one runs.
    pub replay: Option<ReplayView>,
}

/// The session the watcher follows right now, from its first line. The
/// watcher keeps only the newest events of a long session; when it dropped
/// some, the log itself is read, because the session is named by its first
/// line. `None` when no live session is followed.
fn watched(app: &AppHandle) -> Option<Watched> {
    let snapshot = app
        .state::<AppState>()
        .log_watch
        .lock()
        .unwrap()
        .as_ref()
        .map(|w| w.session())?;
    if !snapshot.live {
        // A finished one is history the module never saw: not rebuilt.
        return None;
    }
    let log = PathBuf::from(snapshot.log?);
    let events = if snapshot.dropped == 0 {
        snapshot.events
    } else {
        match svc_log::read_log(&log) {
            Ok(events) => events,
            Err(e) => {
                tracing::warn!("could not read {} whole: {e}", log.display());
                snapshot.events
            }
        }
    };
    Some(Watched { log, events })
}

/// The current session. A memory read, after the queue has drained; the
/// first call of a run also files the session kept from the last one, and
/// the first after the module was switched on takes in the session the log
/// watcher already follows.
#[tauri::command]
#[specta::specta]
pub(crate) async fn session_state(app: AppHandle) -> SessionStateView {
    let gates = gates(&app);
    if gates.module {
        let handle = app.clone();
        feed(&app, move |host| host.seed(|| watched(&handle)));
    }
    drained().await;
    let mut view = SessionStateView {
        log_enabled: gates.log,
        telemetry_enabled: gates.telemetry,
        current: HOST.lock().unwrap().reducer.current().cloned(),
        current_summary: None,
        replay: None,
    };
    if let Some(r) = REPLAY.lock().unwrap().as_ref() {
        view.current = Some(r.shown.clone());
        view.replay = Some(r.view());
    }
    view.current_summary = view
        .current
        .as_ref()
        .filter(|s| s.live)
        .map(Session::summary);
    view
}

/// The session being played right now, for Discord Rich Presence
/// (`presence.rs`): `None` while the module is off or no game runs. A copy
/// of the reducer's: the presence worker reads it off this module's queue.
pub(crate) fn live(app: &AppHandle) -> Option<Session> {
    if !gates(app).module {
        return None;
    }
    if let Some(r) = REPLAY.lock().unwrap().as_ref() {
        return Some(r.shown.clone());
    }
    HOST.lock()
        .unwrap()
        .reducer
        .current()
        .filter(|s| s.live)
        .cloned()
}

/// The session being played right now, by id, for captures (`capture.rs`):
/// never a replay. `None` while the module is off or no game runs.
pub(crate) fn live_id(app: &AppHandle) -> Option<String> {
    if !gates(app).module {
        return None;
    }
    HOST.lock()
        .unwrap()
        .reducer
        .current()
        .filter(|s| s.live)
        .map(|s| s.id.clone())
}

/// Where a session's capture is kept; `None` for an id that is not one.
pub(crate) fn capture_dir(id: &str) -> Option<PathBuf> {
    Store::at_data_root().capture_dir(id)
}

/// The sessions directory, where the captures sit beside the sessions.
pub(crate) fn sessions_dir() -> PathBuf {
    Store::at_data_root().dir
}

/// The Game.log a filed session was read from, if it is still there.
pub(crate) fn log_for(app: &AppHandle, id: &str) -> Option<PathBuf> {
    let session = Store::at_data_root().get(id)?;
    log_of(&game_dirs(app), &session)
}

/// The areas come into in each session on `channel` that was still on at
/// `since`, or in the newest one alone; oldest session first. A session
/// filed before they were kept has them read from its log, while that is
/// there and the log may be read. Blocking. Empty while the module is off.
pub(crate) fn areas(
    app: &AppHandle,
    channel: &str,
    since: Option<Millis>,
) -> Vec<Vec<mod_session::AreaVisit>> {
    let gates = gates(app);
    if !gates.module {
        return Vec::new();
    }
    let of = |c: &Option<String>| {
        c.as_deref()
            .is_some_and(|c| c.eq_ignore_ascii_case(channel))
    };
    let store = Store::at_data_root();
    let dirs = game_dirs(app);
    let mut out = Vec::new();
    let current = HOST.lock().unwrap().reducer.current().cloned();
    let current = current.filter(|s| of(&s.channel) && !s.areas.is_empty());
    let mut known = String::new();
    if let Some(s) = current {
        known = s.id.clone();
        out.push(s.areas);
    }
    for summary in store.index() {
        let on = summary.ended_at.unwrap_or(summary.started_at);
        if since.map_or(!out.is_empty(), |since| on < since) {
            break;
        }
        if summary.id == known || !of(&summary.channel) || !summary.sources.log {
            continue;
        }
        let Some(session) = store.get(&summary.id) else {
            continue;
        };
        let areas = areas_of(&dirs, gates, &session);
        if !areas.is_empty() {
            out.push(areas);
        }
    }
    out.reverse();
    out
}

/// A session's areas; those of one filed before they were kept from its
/// log, read once.
fn areas_of(dirs: &[PathBuf], gates: Gates, session: &Session) -> Vec<mod_session::AreaVisit> {
    static READ: LazyLock<Mutex<HashMap<String, Vec<mod_session::AreaVisit>>>> =
        LazyLock::new(Mutex::default);
    if !session.areas.is_empty() || !gates.log {
        return session.areas.clone();
    }
    let read = READ.lock().unwrap().get(&session.id).cloned();
    read.unwrap_or_else(|| {
        let found = areas_in_log(dirs, session);
        (READ.lock().unwrap()).insert(session.id.clone(), found.clone());
        found
    })
}

/// What the log said about where the player is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Seen {
    /// Came into the area of this number.
    Area(u32),
    /// Opened an inventory at the place of this internal name.
    Place(String),
}

/// What a session says about where the player was, the latest first.
pub(crate) fn seen_in(session: &Session, areas: &[mod_session::AreaVisit]) -> Vec<Seen> {
    let places = session.timeline.iter().filter_map(|e| match &e.kind {
        mod_session::EntryKind::Location { location } => {
            Some((e.at, Seen::Place(location.clone())))
        }
        _ => None,
    });
    let mut seen: Vec<(Millis, Seen)> = (areas.iter().map(|a| (a.at, Seen::Area(a.area))))
        .chain(places)
        .collect();
    seen.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    seen.into_iter().map(|(_, seen)| seen).collect()
}

/// How many sessions back a place is still taken for where the player is.
const SEEN_BACK: usize = 4;

/// The newest of `sessions` (newest first) that says anything: an older
/// one's place is where the player was before that.
pub(crate) fn newest_seen(sessions: impl Iterator<Item = Vec<Seen>>) -> Vec<Seen> {
    (sessions.take(SEEN_BACK))
        .find(|seen| !seen.is_empty())
        .unwrap_or_default()
}

/// What the newest session on `channel` that says anything about it says
/// about where the player was, the latest first. Empty while the module is
/// off.
pub(crate) async fn last_seen(app: &AppHandle, channel: &str) -> Vec<Seen> {
    let gates = gates(app);
    if !gates.module {
        return Vec::new();
    }
    let current = session_state(app.clone()).await.current;
    let (app, channel) = (app.clone(), channel.to_owned());
    tokio::task::spawn_blocking(move || {
        let of = |c: &Option<String>| {
            c.as_deref()
                .is_some_and(|c| c.eq_ignore_ascii_case(&channel))
        };
        let store = Store::at_data_root();
        let dirs = game_dirs(&app);
        let known = current.as_ref().map(|s| s.id.clone());
        let filed = (store.index().into_iter())
            .filter(|s| of(&s.channel) && s.sources.log && Some(&s.id) != known.as_ref())
            .filter_map(|s| store.get(&s.id));
        newest_seen(
            (current.into_iter().filter(|s| of(&s.channel)))
                .chain(filed)
                .map(|s| seen_in(&s, &areas_of(&dirs, gates, &s))),
        )
    })
    .await
    .unwrap_or_default()
}

fn areas_in_log(dirs: &[PathBuf], session: &Session) -> Vec<mod_session::AreaVisit> {
    let Some(events) = log_of(dirs, session).and_then(|log| svc_log::read_log(&log).ok()) else {
        return Vec::new();
    };
    let mut out: Vec<mod_session::AreaVisit> = Vec::new();
    for e in &events {
        if let svc_log::LogEventKind::AreaChanged { area, .. } = e.event
            && area != 0
            && out.last().is_none_or(|a| a.area != area)
            && let Some(at) = mod_session::parse_ts(&e.ts)
        {
            out.push(mod_session::AreaVisit { at, area });
        }
    }
    out
}

/// Your average minutes per mission contract (its record name), measured
/// from the sessions the module filed: the first source of a mission's
/// time in Plans. Empty while the module is off (module rule 2).
pub(crate) fn your_run_minutes(app: &AppHandle) -> HashMap<String, f32> {
    if !gates(app).module {
        return HashMap::new();
    }
    Store::at_data_root().run_minutes()
}

/// Your average minutes per mission contract (its record name), for the
/// Contracts catalog's time column: the same figures Plans reads. One small
/// file read; empty while the module is off.
#[tauri::command]
#[specta::specta]
pub(crate) async fn session_run_minutes(app: AppHandle) -> HashMap<String, f32> {
    tokio::task::spawn_blocking(move || your_run_minutes(&app))
        .await
        .unwrap_or_default()
}

/// The finished sessions, newest first (at most [`HISTORY_CAP`]). One small
/// file read, after the queue has drained (so a session being filed is in
/// it); empty while the module is off.
#[tauri::command]
#[specta::specta]
pub(crate) async fn session_history(app: AppHandle) -> Result<Vec<SessionSummary>, AppError> {
    if !gates(&app).module {
        return Ok(Vec::new());
    }
    // The first feed of a run files the session kept from the last one.
    sync(&app);
    drained().await;
    tokio::task::spawn_blocking(|| Store::at_data_root().index())
        .await
        .map_err(|e| AppError::Internal(format!("session history read failed: {e}")))
}

/// One finished session with its timeline; `None` when it is not kept (any
/// more).
#[tauri::command]
#[specta::specta]
pub(crate) async fn session_get(app: AppHandle, id: String) -> Result<Option<Session>, AppError> {
    if !gates(&app).module {
        return Ok(None);
    }
    tokio::task::spawn_blocking(move || Store::at_data_root().get(&id))
        .await
        .map_err(|e| AppError::Internal(format!("session read failed: {e}")))
}

// ── Replay (dev builds) ─────────────────────────────────────────────────────

/// A past session played back as if it were the live one, cut after its
/// first `step` entries, for debugging what follows the live session (the
/// Session Log page, Discord Rich Presence) without playing. Dev builds
/// only. While it runs, [`session_state`] and [`live`] hand out the cut
/// session instead of the reducer's; the reducer keeps running underneath
/// and nothing of the replay is written.
struct Replay {
    source: Session,
    step: usize,
    shown: Session,
}

static REPLAY: LazyLock<Mutex<Option<Replay>>> = LazyLock::new(Mutex::default);

/// Where a replay stands, for the page's step bar.
#[derive(Debug, Clone, PartialEq, serde::Serialize, specta::Type)]
pub struct ReplayView {
    /// The past session played back.
    pub id: String,
    /// Entries shown: 0 is before the first.
    pub step: u32,
    pub total: u32,
    /// The last entry shown: its kind (`mission_accepted`) and when, in
    /// the session's own time.
    pub kind: Option<String>,
    #[specta(type = Option<f64>)]
    pub at: Option<Millis>,
}

impl Replay {
    fn view(&self) -> ReplayView {
        let last = self
            .step
            .checked_sub(1)
            .and_then(|i| self.source.timeline.get(i));
        ReplayView {
            id: self.source.id.clone(),
            step: self.step as u32,
            total: self.source.timeline.len() as u32,
            kind: last.and_then(|e| {
                serde_json::to_value(&e.kind)
                    .ok()?
                    .get("type")?
                    .as_str()
                    .map(str::to_owned)
            }),
            at: last.map(|e| e.at),
        }
    }
}

/// `s` as it stood after its first `step` entries, live, every time moved so
/// the last entry shown happened at `now`: timers, "since" and staleness
/// read as they did then. What happened later is not known yet: arrivals,
/// shard leaves and the wallet are cut too.
fn replay_cut(s: &Session, step: usize, now: Millis) -> Session {
    let step = step.min(s.timeline.len());
    let timeline = &s.timeline[..step];
    let cut = timeline.last().map_or(s.started_at, |e| e.at);
    let shift = now - cut;
    let at = |t: Millis| t + shift;
    let timeline = timeline
        .iter()
        .cloned()
        .map(|mut e| {
            e.at = at(e.at);
            if let mod_session::EntryKind::QuantumTravel { arrived_at, .. } = &mut e.kind {
                *arrived_at = arrived_at.filter(|a| *a <= cut).map(at);
            }
            e
        })
        .collect();
    Session {
        started_at: at(s.started_at),
        ended_at: None,
        last_activity_at: now,
        live: true,
        end_reason: None,
        shards: s
            .shards
            .iter()
            .filter(|sh| sh.joined_at <= cut)
            .map(|sh| mod_session::ShardStay {
                shard: sh.shard.clone(),
                joined_at: at(sh.joined_at),
                left_at: sh.left_at.filter(|l| *l <= cut).map(at),
            })
            .collect(),
        timeline,
        timeline_dropped: 0,
        areas: (s.areas.iter().filter(|a| a.at <= cut))
            .map(|a| mod_session::AreaVisit { at: at(a.at), ..*a })
            .collect(),
        wallet: mod_session::Wallet::default(),
        ..s.clone()
    }
}

/// Start, step or stop a replay (dev builds): `id` a filed session and
/// `step` the entries to show (clamped); `id: None` stops it. Announces the
/// change like a live one, so the page and Rich Presence follow.
#[tauri::command]
#[specta::specta]
pub(crate) async fn session_replay(
    app: AppHandle,
    id: Option<String>,
    step: u32,
) -> Result<Option<ReplayView>, AppError> {
    if !cfg!(debug_assertions) {
        return Err(AppError::Config("replay is for dev builds".into()));
    }
    let view = tokio::task::spawn_blocking(move || -> Result<Option<ReplayView>, AppError> {
        let mut replay = REPLAY.lock().unwrap();
        let Some(id) = id else {
            *replay = None;
            return Ok(None);
        };
        let source = match replay.take() {
            Some(r) if r.source.id == id => r.source,
            _ => Store::at_data_root()
                .get(&id)
                .ok_or_else(|| AppError::Config(format!("no filed session {id}")))?,
        };
        let step = (step as usize).min(source.timeline.len());
        let shown = replay_cut(&source, step, now_ms());
        let r = Replay {
            source,
            step,
            shown,
        };
        let view = r.view();
        *replay = Some(r);
        Ok(Some(view))
    })
    .await
    .map_err(|e| AppError::Internal(format!("replay failed: {e}")))??;
    let _ = app.emit(SESSION_CHANGED_EVENT, SessionChange { history: false });
    crate::presence::nudge(&app);
    Ok(view)
}

// ── Reading a past session again ────────────────────────────────────────────

/// The install folders (where `Game.log` and `logbackups/` are).
fn game_dirs(app: &AppHandle) -> Vec<PathBuf> {
    app.state::<AppState>()
        .installs
        .lock()
        .unwrap()
        .iter()
        .filter_map(|install| install.p4k_path.parent().map(Path::to_path_buf))
        .collect()
}

/// The log a filed session was read from: the install's `Game.log` until
/// the game starts again, then its copy in `logbackups/`. Matched by the
/// start time in its first lines, which names the session. Only files
/// written since the session began are opened, and only their head is read.
fn log_of(game_dirs: &[PathBuf], session: &Session) -> Option<PathBuf> {
    let since =
        std::time::UNIX_EPOCH + Duration::from_millis(u64::try_from(session.started_at).ok()?);
    // The session's own install first.
    let mut dirs: Vec<&PathBuf> = game_dirs.iter().collect();
    dirs.sort_by_key(|dir| channel_of(&dir.join("Game.log")) != session.channel);
    for dir in dirs {
        let mut candidates = vec![svc_log::game_log_path(dir)];
        if let Ok(backups) = std::fs::read_dir(dir.join("logbackups")) {
            candidates.extend(
                backups
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.extension().is_some_and(|x| x == "log")),
            );
        }
        let found = candidates.into_iter().find(|path| {
            let written = std::fs::metadata(path).and_then(|m| m.modified());
            written.is_ok_and(|at| at >= since) && starts_at(path, session.started_at)
        });
        if found.is_some() {
            return found;
        }
    }
    None
}

/// Does the log begin at `at`? Its first lines (the backup name, "Log
/// started on") carry the time the session is named after.
fn starts_at(log: &Path, at: Millis) -> bool {
    use std::io::Read;
    let mut head = [0u8; 512];
    let Ok(n) = std::fs::File::open(log).and_then(|mut f| f.read(&mut head)) else {
        return false;
    };
    String::from_utf8_lossy(&head[..n])
        .lines()
        .take(3)
        .filter_map(|line| line.strip_prefix('<')?.split_once('>'))
        .any(|(ts, _)| mod_session::parse_ts(ts) == Some(at))
}

/// Rebuild filed session `id` from its log and file it again. `None` when
/// it is not kept, is the live one, or its log is gone.
fn reread(store: &Store, dirs: &[PathBuf], id: &str) -> Result<Option<SessionSummary>, AppError> {
    let Some(kept) = store.get(id) else {
        return Ok(None);
    };
    // The live session is the watcher's to read.
    let live = HOST
        .lock()
        .unwrap()
        .reducer
        .current()
        .is_some_and(|s| s.live && s.id == id);
    if live {
        return Ok(None);
    }
    let Some(log) = log_of(dirs, &kept) else {
        return Ok(None);
    };
    let events = svc_log::read_log(&log)
        .map_err(|e| AppError::Internal(format!("could not read {}: {e}", log.display())))?;
    let Some(again) = Reducer::reread(kept, &events) else {
        return Ok(None);
    };
    store.file(&again)?;
    Ok(Some(again.summary()))
}

/// Read a past session's Game.log again: what this version reads in it
/// that the one that filed it did not. Returns the session as filed again;
/// `None` when it is not kept or its log is gone. Needs the Game.log
/// opt-in. Runs on the feed queue, so it never races a session being filed.
#[tauri::command]
#[specta::specta]
pub(crate) async fn session_reread(
    app: AppHandle,
    id: String,
) -> Result<Option<SessionSummary>, AppError> {
    let gates = gates(&app);
    if !gates.module {
        return Ok(None);
    }
    if !gates.log {
        return Err(AppError::Config(
            "Reading Game.log is off. Turn it on in Settings, Game data.".into(),
        ));
    }
    let dirs = game_dirs(&app);
    let (tx, rx) = oneshot::channel();
    let job: Job = Box::new(move || {
        let _ = tx.send(reread(&Store::at_data_root(), &dirs, &id));
    });
    QUEUE
        .send(job)
        .map_err(|_| AppError::Internal("the session queue is gone".into()))?;
    let filed = rx
        .await
        .map_err(|_| AppError::Internal("reading the log again failed".into()))??;
    if filed.is_some() {
        let _ = app.emit(SESSION_CHANGED_EVENT, SessionChange { history: true });
    }
    Ok(filed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use svc_log::LogEventKind;

    #[test]
    fn a_session_finds_its_log_by_its_first_lines() {
        let dir = tempfile::tempdir().unwrap();
        let live = dir.path().join("LIVE");
        std::fs::create_dir_all(live.join("logbackups")).unwrap();
        let head = |ts: &str| {
            format!(
                "<{ts}> BackupNameAttachment=\" Build(13165946) 17 Nov 26 (22 54 44)\"  -- used by backup system\n<{ts}> Log started on Tue Nov 17 21:54:55 2026\n"
            )
        };
        std::fs::write(live.join("Game.log"), head("2026-11-18T19:17:17.168Z")).unwrap();
        let backup = live
            .join("logbackups")
            .join("Game Build(13165946) 17 Nov 26 (22 54 44).log");
        std::fs::write(&backup, head("2026-11-17T21:54:55.111Z")).unwrap();

        let session = |ts: &str| Session {
            started_at: mod_session::parse_ts(ts).unwrap(),
            channel: Some("LIVE".into()),
            ..Session::default()
        };
        let dirs = [live.clone()];
        assert_eq!(
            log_of(&dirs, &session("2026-11-17T21:54:55.111Z")),
            Some(backup)
        );
        assert_eq!(
            log_of(&dirs, &session("2026-11-18T19:17:17.168Z")),
            Some(live.join("Game.log"))
        );
        assert_eq!(log_of(&dirs, &session("2026-11-16T10:00:00.000Z")), None);
    }

    /// Areas by the minute one came into them, and places by the minute one
    /// opened an inventory there.
    fn seen_of(areas: &[(i64, u32)], places: &[(i64, &str)]) -> Vec<Seen> {
        let session = Session {
            timeline: (places.iter())
                .map(|(at, place)| mod_session::Entry {
                    at: *at,
                    kind: mod_session::EntryKind::Location {
                        location: (*place).into(),
                    },
                    ..Default::default()
                })
                .collect(),
            areas: (areas.iter())
                .map(|(at, area)| mod_session::AreaVisit {
                    at: *at,
                    area: *area,
                })
                .collect(),
            ..Session::default()
        };
        seen_in(&session, &session.areas)
    }

    #[test]
    fn the_latest_area_or_place_says_where_one_is() {
        let place = |name: &str| Seen::Place(name.into());
        // Areas alone: no inventory was opened anywhere.
        assert_eq!(
            seen_of(&[(1, 10), (5, 20)], &[]),
            [Seen::Area(20), Seen::Area(10)]
        );
        // A place older than a later area comes after it.
        assert_eq!(
            seen_of(&[(1, 10), (5, 20)], &[(3, "Vega2_NewCorvo")]),
            [Seen::Area(20), place("Vega2_NewCorvo"), Seen::Area(10)]
        );
        assert_eq!(
            seen_of(&[(1, 10)], &[(3, "Vega2_NewCorvo")]).first(),
            Some(&place("Vega2_NewCorvo"))
        );
    }

    #[test]
    fn an_older_session_says_where_one_is_only_when_the_newer_ones_say_nothing() {
        let old = seen_of(&[], &[(1, "Vega2_NewCorvo")]);
        let new = seen_of(&[(9, 20)], &[]);
        let newest = |sessions: Vec<Vec<Seen>>| newest_seen(sessions.into_iter());
        assert_eq!(newest(vec![new.clone(), old.clone()]), new);
        assert_eq!(newest(vec![vec![], old.clone()]), old);
        assert_eq!(newest(vec![vec![]; SEEN_BACK - 1]), []);
        let mut far = vec![vec![]; SEEN_BACK];
        far.push(old);
        assert_eq!(newest(far), []);
    }

    const ALL_ON: Gates = Gates {
        module: true,
        log: true,
        telemetry: true,
    };

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store {
            dir: dir.path().join("sessions"),
            keep: 6,
        };
        (dir, store)
    }

    fn ev(ts: &str, event: LogEventKind) -> LogEvent {
        LogEvent {
            ts: ts.to_owned(),
            event,
        }
    }

    fn joined(ts: &str) -> LogEvent {
        ev(
            ts,
            LogEventKind::ShardJoined {
                shard: "pub_euw1b_13165946_100".into(),
            },
        )
    }

    /// A finished log session that started at `day` (two digits) of
    /// November 2026, with one entry.
    fn finished(day: u32) -> Session {
        let mut reducer = Reducer::default();
        reducer.log_session_started(Some("LIVE".into()));
        reducer.log_events(
            &[
                ev(
                    &format!("2026-11-{day:02}T16:10:48.019Z"),
                    LogEventKind::SessionStarted,
                ),
                joined(&format!("2026-11-{day:02}T16:13:05.561Z")),
                ev(
                    &format!("2026-11-{day:02}T18:00:00.000Z"),
                    LogEventKind::SessionEnded {
                        reason: "Quit via console command".into(),
                    },
                ),
            ],
            false,
        );
        reducer.log_session_ended(0).finished.unwrap()
    }

    #[test]
    fn a_filed_session_is_listed_and_read_back() {
        let (_dir, store) = store();
        assert!(store.index().is_empty());
        assert_eq!(store.get("2026-11-13T16-10-48.019Z"), None);

        let session = finished(13);
        store.file(&session).unwrap();
        store.file(&finished(11)).unwrap();
        store.file(&finished(12)).unwrap();

        let ids: Vec<String> = store.index().into_iter().map(|s| s.id).collect();
        assert_eq!(
            ids,
            [
                "2026-11-13T16-10-48.019Z",
                "2026-11-12T16-10-48.019Z",
                "2026-11-11T16-10-48.019Z",
            ],
            "newest first, whatever the filing order"
        );
        assert_eq!(store.get(&session.id), Some(session.clone()));

        // Filed again (its log was read again): replaced, not doubled.
        store.file(&session).unwrap();
        assert_eq!(store.index().len(), 3);

        // Compact: one line.
        let raw = std::fs::read_to_string(store.session_path(&session.id).unwrap()).unwrap();
        assert!(!raw.contains('\n'));
    }

    #[test]
    fn an_id_that_is_not_one_never_becomes_a_path() {
        let (_dir, store) = store();
        assert_eq!(store.session_path("..\\..\\settings"), None);
        assert_eq!(store.session_path("index"), None);
        assert_eq!(store.get("../settings"), None);
        let mut bad = finished(13);
        bad.id = "../escape".into();
        assert!(store.file(&bad).is_err());
    }

    #[test]
    fn the_history_keeps_the_newest_sessions_and_deletes_the_rest() {
        let (_dir, store) = store();
        let template = finished(13);
        let sessions = store.keep;
        for i in 0..(sessions as i64 + 3) {
            let mut session = template.clone();
            session.started_at += i * 86_400_000;
            session.id = mod_session::session_id(session.started_at);
            std::fs::create_dir_all(store.capture_dir(&session.id).unwrap()).unwrap();
            store.file(&session).unwrap();
        }
        let index = store.index();
        assert_eq!(index.len(), sessions);
        assert!(
            index.windows(2).all(|w| w[0].started_at > w[1].started_at),
            "newest first"
        );
        assert_eq!(store.get(&template.id), None, "the oldest file is gone");
        let files = std::fs::read_dir(&store.dir).unwrap().count();
        assert_eq!(
            files,
            2 * sessions + 2,
            "the sessions, each with its capture, the index and the runs"
        );
        assert!(
            index
                .iter()
                .all(|s| store.capture_dir(&s.id).unwrap().is_dir()),
            "a kept session keeps its capture"
        );
        assert_eq!(store.runs().len(), sessions, "the runs of the kept ones");
    }

    #[test]
    fn a_history_from_before_the_digests_gets_them_from_its_files() {
        let (_dir, store) = store();
        let session = finished(13);
        store.file(&session).unwrap();
        let mut old = store.index();
        old[0].digest = mod_session::Digest::default();
        write_compact(&store.index_path(), &old).unwrap();

        assert_eq!(store.index()[0].digest, session.digest());
        // Kept: the next read finds it built, with the file gone too.
        std::fs::remove_file(store.session_path(&session.id).unwrap()).unwrap();
        assert_eq!(store.index()[0].digest, session.digest());
    }

    fn live_host() -> Host {
        let mut host = Host::default();
        host.reducer.log_session_started(Some("LIVE".into()));
        host.reducer.log_events(
            &[ev("2026-11-13T16:10:48.019Z", LogEventKind::SessionStarted)],
            false,
        );
        host
    }

    #[test]
    fn the_live_session_is_kept_at_most_once_a_minute_and_filed_when_it_ends() {
        let (_dir, store) = store();
        let mut host = live_host();
        let start = Instant::now();
        let changed = || Outcome {
            changed: true,
            finished: None,
        };

        assert!(host.settle(&store, Outcome::default(), start).is_none());
        assert!(!store.checkpoint_path().exists(), "nothing changed");

        let change = host.settle(&store, changed(), start).unwrap();
        assert!(!change.history);
        assert!(store.checkpoint_path().exists());

        // A second change inside the minute is announced but not written.
        std::fs::remove_file(store.checkpoint_path()).unwrap();
        assert!(
            host.settle(&store, changed(), start + Duration::from_secs(5))
                .is_some()
        );
        assert!(!store.checkpoint_path().exists());
        host.settle(&store, changed(), start + CHECKPOINT_EVERY);
        assert!(store.checkpoint_path().exists());

        let ended = host.reducer.log_session_ended(now_ms());
        let change = host.settle(&store, ended, start).unwrap();
        assert!(change.history);
        assert!(!store.checkpoint_path().exists(), "no live session left");
        assert_eq!(store.index().len(), 1);
    }

    #[test]
    fn a_session_with_nothing_in_it_is_not_filed() {
        let (_dir, store) = store();
        let mut host = Host::default();
        host.reducer.telemetry(&TelemetrySample {
            at: 1_794_586_385_000,
            balance: Some(125_000),
            ..TelemetrySample::default()
        });
        let ended = host.reducer.telemetry_stopped(1_794_586_390_000);
        let change = host.settle(&store, ended, Instant::now()).unwrap();
        assert!(!change.history);
        assert!(store.index().is_empty());
    }

    #[test]
    fn the_session_live_at_the_last_exit_is_filed_and_announced_by_the_first_feed() {
        let (_dir, store) = store();
        let host = live_host();
        host.checkpoint(&store);

        // The first feed of the next run, whatever it is, announces the
        // filing: the history list that loads beside it must reload.
        let mut next = Host::default();
        let change = next.run(&store, ALL_ON, |_| Outcome::default());
        assert_eq!(change, Some(SessionChange { history: true }));
        assert!(!store.checkpoint_path().exists());
        let index = store.index();
        assert_eq!(index.len(), 1);
        assert!(index[0].ended_at.is_some());
        let last = next.reducer.current().unwrap();
        assert!(!last.live);
        assert_eq!(last.id, index[0].id);

        // Only once per run.
        host.checkpoint(&store);
        assert_eq!(next.run(&store, ALL_ON, |_| Outcome::default()), None);
        assert!(store.checkpoint_path().exists());
    }

    fn snapshot_events() -> Vec<LogEvent> {
        vec![
            ev("2026-11-13T16:10:48.019Z", LogEventKind::SessionStarted),
            joined("2026-11-13T16:13:05.561Z"),
        ]
    }

    fn watched_ptu(events: Vec<LogEvent>) -> Option<Watched> {
        Some(Watched {
            // Joined, not a Windows literal: CI runs the tests on Linux too.
            log: ["Games", "StarCitizen", "PTU", "Game.log"].iter().collect(),
            events,
        })
    }

    #[test]
    fn switching_the_module_on_mid_game_takes_the_watchers_session_in() {
        let mut host = Host::default();
        assert!(host.seed(|| watched_ptu(snapshot_events())).changed);
        let session = host.reducer.current().unwrap();
        assert!(session.live);
        assert_eq!(session.channel.as_deref(), Some("PTU"));
        assert_eq!(session.id, "2026-11-13T16-10-48.019Z");
        assert_eq!(session.shards.len(), 1);
        // Only once: the signals carry on from here, and the watcher is
        // not even asked again.
        assert_eq!(
            host.seed(|| panic!("asked the watcher twice")),
            Outcome::default()
        );

        // Nothing followed: nothing rebuilt.
        let mut host = Host::default();
        assert_eq!(host.seed(|| None), Outcome::default());
        assert!(host.reducer.current().is_none());
    }

    #[test]
    fn a_batch_the_seed_already_held_is_not_replayed_twice() {
        // The watcher put this batch into its session, the seed read the
        // session, and only then did the batch's own signal arrive.
        let mut host = Host::default();
        host.seed(|| watched_ptu(snapshot_events()));
        let late = snapshot_events().split_off(1);
        assert!(host.unseen(&late).is_empty());
        // Checked against one batch only.
        assert_eq!(host.unseen(&late).len(), 1);

        // A seed read from the file can be ahead by part of a batch.
        let mut host = Host::default();
        host.seed(|| watched_ptu(snapshot_events()));
        let mut batch = snapshot_events().split_off(1);
        batch.push(joined("2026-11-13T17:00:00.000Z"));
        let fresh = host.unseen(&batch).to_vec();
        assert_eq!(fresh, [joined("2026-11-13T17:00:00.000Z")]);
        let outcome = host.reducer.log_events(&fresh, false);
        assert!(outcome.changed);
        assert_eq!(host.reducer.current().unwrap().shards.len(), 2);

        // A batch the seed did not hold passes whole.
        let mut host = Host::default();
        host.seed(|| watched_ptu(snapshot_events()));
        let new = [joined("2026-11-13T17:00:00.000Z")];
        assert_eq!(host.unseen(&new).len(), 1);
    }

    #[test]
    fn the_module_going_off_files_the_live_session_and_holds_nothing() {
        let (_dir, store) = store();
        let mut host = live_host();
        host.reducer
            .log_events(&[joined("2026-11-13T16:13:05.561Z")], false);
        host.checkpoint(&store);
        let off = Gates {
            module: false,
            ..ALL_ON
        };

        let change = host.run(&store, off, |_| panic!("fed while off"));
        assert_eq!(change, Some(SessionChange { history: true }));
        assert!(!host.active());
        assert!(!store.checkpoint_path().exists());
        assert_eq!(store.index().len(), 1);

        // Off and empty: nothing happens, nothing is read.
        assert_eq!(host.run(&store, off, |_| panic!("fed while off")), None);
        assert!(!host.restored);
    }

    #[test]
    fn with_both_sources_off_the_last_session_leaves_memory() {
        let (_dir, store) = store();
        let mut host = live_host();
        let both_off = Gates {
            log: false,
            telemetry: false,
            ..ALL_ON
        };

        // The telemetry opt-in's stop arrives first: the log session is
        // still live and must not be dropped unfiled.
        let change = host.run(&store, both_off, |host| {
            host.reducer.telemetry_stopped(now_ms())
        });
        assert_eq!(change, None);
        assert!(host.reducer.current().unwrap().live);

        // Then the log opt-in's stop: filed, then let go of.
        let change = host.run(&store, both_off, |host| {
            host.reducer.log_session_ended(now_ms())
        });
        assert_eq!(change, Some(SessionChange { history: true }));
        assert!(host.reducer.current().is_none());
        assert_eq!(store.index().len(), 1);

        // One source still on: the last session stays to be shown.
        let mut host = live_host();
        let one_on = Gates {
            log: false,
            ..ALL_ON
        };
        host.run(&store, one_on, |host| {
            host.reducer.log_session_ended(now_ms())
        });
        assert!(host.reducer.current().is_some());
    }

    #[test]
    fn a_replay_cut_knows_only_what_happened_so_far_and_happens_now() {
        use mod_session::{Entry, EntryKind, ShardStay};
        let entry = |at: Millis, kind: EntryKind| Entry {
            at,
            kind,
            ..Entry::default()
        };
        let past = Session {
            id: "2026-11-22T19-24-53.832Z".into(),
            started_at: 1_000,
            ended_at: Some(9_000),
            shards: vec![ShardStay {
                shard: "pub".into(),
                joined_at: 2_000,
                left_at: Some(7_000),
            }],
            timeline: vec![
                entry(
                    2_000,
                    EntryKind::ShardJoined {
                        shard: "pub".into(),
                    },
                ),
                entry(
                    3_000,
                    EntryKind::QuantumTravel {
                        from: None,
                        to: "OOC_Stanton_2c_Yela".into(),
                        vehicle: None,
                        arrived_at: Some(5_000),
                    },
                ),
                entry(
                    6_000,
                    EntryKind::Location {
                        location: "Yela".into(),
                    },
                ),
            ],
            ..Session::default()
        };
        let cut = replay_cut(&past, 2, 100_000);
        assert!(cut.live);
        assert_eq!(cut.ended_at, None);
        assert_eq!(cut.timeline.len(), 2);
        assert_eq!(cut.started_at, 98_000);
        assert_eq!(cut.timeline[1].at, 100_000);
        // The arrival was after the cut: still under way.
        assert!(matches!(
            cut.timeline[1].kind,
            EntryKind::QuantumTravel {
                arrived_at: None,
                ..
            }
        ));
        assert_eq!(cut.shards[0].joined_at, 99_000);
        assert_eq!(cut.shards[0].left_at, None);
        assert_eq!(replay_cut(&past, 99, 100_000).timeline.len(), 3);
        assert!(replay_cut(&past, 0, 100_000).shards.is_empty());
    }

    #[test]
    fn the_module_is_offered_by_every_build() {
        // Shipped in v0.6.0: both halves of the registry list it.
        assert!(offered());
    }

    #[test]
    fn the_channel_is_the_logs_directory() {
        assert_eq!(
            channel_of(
                &["Games", "StarCitizen", "LIVE", "Game.log"]
                    .iter()
                    .collect::<PathBuf>()
            )
            .as_deref(),
            Some("LIVE")
        );
        assert_eq!(channel_of(Path::new("Game.log")), None);
    }

    fn frame(json: serde_json::Value) -> svc_telemetry::Frame {
        let mut full = serde_json::json!({
            "vehicle": null, "weapons": null, "actor": null, "turret": null, "events": [],
        });
        for (k, v) in json.as_object().unwrap() {
            full[k] = v.clone();
        }
        serde_json::from_value(full).unwrap()
    }

    fn actor(balance: i64) -> serde_json::Value {
        let mut actor = serde_json::to_value(svc_telemetry::Actor::default()).unwrap();
        actor["uec_balance"] = balance.into();
        actor
    }

    #[test]
    fn a_sample_keeps_the_vehicle_and_the_life_events() {
        let frame = frame(serde_json::json!({
            "events": ["EnterSeat", "Dead", { "Other": 42 }, "Respawn"],
        }));
        let mut reducer = svc_telemetry::Reducer::default();
        reducer.apply(&frame, 1_794_586_385);
        let sample = sample_of(reducer.snapshot(), &frame, 1_794_586_385_000);
        assert_eq!(sample.at, 1_794_586_385_000);
        assert_eq!(sample.vehicle, None);
        assert_eq!(
            sample.events,
            [TelemetryEvent::Dead, TelemetryEvent::Respawn]
        );
    }

    #[test]
    fn a_balance_is_a_reading_only_from_a_frame_with_an_actor() {
        let mut reducer = svc_telemetry::Reducer::default();
        let with_actor = frame(serde_json::json!({ "actor": actor(125_000) }));
        reducer.apply(&with_actor, 1);
        assert_eq!(
            sample_of(reducer.snapshot(), &with_actor, 1_000).balance,
            Some(125_000)
        );

        // The snapshot still shows the last balance; the frame said none.
        let without = frame(serde_json::json!({ "events": ["Spawn"] }));
        reducer.apply(&without, 2);
        assert_eq!(reducer.snapshot().balance, Some(125_000));
        assert_eq!(sample_of(reducer.snapshot(), &without, 2_000).balance, None);
    }
}

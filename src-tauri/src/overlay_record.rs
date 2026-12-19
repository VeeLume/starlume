//! Recording the mining layer's reads for replay (`STARLUME_OVERLAY_RECORD=1`,
//! off by default): a session folder under `mining/recordings/<start>` with
//! the frames and regions exactly as the reader got them (numbered PNGs)
//! and `reads.jsonl`, one line per read: what was searched, where the panel
//! was, every value read, the time each part took. `mod-mining`'s
//! `overlay_replay` example runs the current reader over such a folder, so
//! a change can be profiled on real frames and checked for identical reads.
//!
//! Capped: every scan read while a panel is tracked, scan reads without one
//! at most every [`EMPTY_EVERY`], every [`ARC_EVERY`]th arc tick, frames
//! dropped (the line still written) while [`MAX_PENDING`] PNGs are being
//! written or once the folder holds [`MAX_BYTES`].

use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use svc_capture::Frame;

const EMPTY_EVERY: Duration = Duration::from_secs(2);
const ARC_EVERY: u32 = 4;
const MAX_PENDING: usize = 6;
const MAX_BYTES: u64 = 4 << 30;

pub(crate) struct Recorder {
    dir: PathBuf,
    lines: std::fs::File,
    n: u32,
    arc_ticks: u32,
    last_empty: Option<Instant>,
    bytes: Arc<AtomicU64>,
    pending: Arc<AtomicUsize>,
}

impl Recorder {
    /// A new session folder when `STARLUME_OVERLAY_RECORD` is set.
    pub(crate) fn from_env() -> Option<Self> {
        let on = std::env::var("STARLUME_OVERLAY_RECORD").is_ok_and(|v| !v.is_empty() && v != "0");
        if !on {
            return None;
        }
        let dir = app_kit::app_data_root()
            .join("mining")
            .join("recordings")
            .join(chrono::Local::now().format("%Y-%m-%d_%H-%M-%S").to_string());
        let lines = std::fs::create_dir_all(&dir)
            .and_then(|_| std::fs::File::create(dir.join("reads.jsonl")));
        match lines {
            Ok(lines) => {
                tracing::info!(dir = %dir.display(), "overlay mining: recording reads");
                Some(Self {
                    dir,
                    lines,
                    n: 0,
                    arc_ticks: 0,
                    last_empty: None,
                    bytes: Arc::default(),
                    pending: Arc::default(),
                })
            }
            Err(e) => {
                tracing::warn!("overlay mining: can't record: {e}");
                None
            }
        }
    }

    pub(crate) fn dir(&self) -> &std::path::Path {
        &self.dir
    }

    /// A scan read: its frame is kept while a panel was found, and without
    /// one at most every [`EMPTY_EVERY`].
    pub(crate) fn scan(&mut self, frame: Option<Frame>, panel: bool, mut line: serde_json::Value) {
        let due = panel || self.last_empty.is_none_or(|t| t.elapsed() >= EMPTY_EVERY);
        if !panel && due {
            self.last_empty = Some(Instant::now());
        }
        let file = frame.filter(|_| due).and_then(|f| self.save(f));
        line["kind"] = "scan".into();
        line["frame"] = file.into();
        self.write(line);
    }

    /// An arc tick: every [`ARC_EVERY`]th is kept, with its region.
    pub(crate) fn arc(&mut self, part: Option<Frame>, mut line: serde_json::Value) {
        self.arc_ticks = self.arc_ticks.wrapping_add(1);
        if !self.arc_ticks.is_multiple_of(ARC_EVERY) {
            return;
        }
        let file = part.and_then(|f| self.save(f));
        line["kind"] = "arc".into();
        line["frame"] = file.into();
        self.write(line);
    }

    /// Write `frame` as the next numbered PNG, off this thread; its name,
    /// or `None` when it was dropped (busy or full).
    fn save(&mut self, frame: Frame) -> Option<String> {
        if self.bytes.load(Ordering::Relaxed) >= MAX_BYTES
            || self.pending.load(Ordering::Relaxed) >= MAX_PENDING
        {
            return None;
        }
        self.n += 1;
        let name = format!("{:05}.png", self.n);
        let path = self.dir.join(&name);
        let (bytes, pending) = (self.bytes.clone(), self.pending.clone());
        pending.fetch_add(1, Ordering::Relaxed);
        tauri::async_runtime::spawn_blocking(move || {
            let png = frame.to_png();
            match std::fs::write(&path, &png) {
                Ok(()) => {
                    bytes.fetch_add(png.len() as u64, Ordering::Relaxed);
                }
                Err(e) => tracing::warn!("overlay mining: a recorded frame wasn't written: {e}"),
            }
            pending.fetch_sub(1, Ordering::Relaxed);
        });
        Some(name)
    }

    fn write(&mut self, mut line: serde_json::Value) {
        line["unix_ms"] = (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64))
        .into();
        if let Err(e) = writeln!(self.lines, "{line}") {
            tracing::warn!("overlay mining: a recorded read wasn't written: {e}");
        }
    }
}

//! Making a 5.0 game serve the stream: the two lines it reads from the
//! channel's `user.cfg`, and their reversible install.
//!
//! From 5.0 the game serves telemetry only with both [`KEYS`] set in the
//! `user.cfg` of the channel folder (`…\StarCitizen\LIVE\user.cfg`). The
//! environment variable of [`enable`](crate::enable) still covers the first
//! of them, but the second has no environment route, so 5.0 needs the file.
//! The game reads the file at start and never rewrites it.
//!
//! The install mirrors [`enable`](crate::enable): it writes only the keys
//! that are missing or hold another value, and keeps a **receipt** per
//! channel folder of exactly which lines it wrote and what each line was
//! before. A line counts as this app's only while the receipt says so **and**
//! the file still holds exactly that line; [`CfgInstaller::uninstall`] then
//! puts back what was there (or takes the line out when there was none).
//! A receipt entry whose line changed is dropped the moment it is seen, and
//! the receipt with its last entry. Lines that turn the stream on but that
//! this app did not write are [`InstallState::SetElsewhere`] and never
//! touched.
//!
//! Every other line, the order of the lines, the file's line endings and a
//! UTF-8 byte-order mark are kept. A missing file is created; an uninstall
//! that leaves the file blank deletes it only when the install created it.
//!
//! **Key matching** follows `mod-langpatch`'s `user.cfg` helpers (a local
//! copy, see [`is_key_line`]): whitespace around the key and `=` is
//! tolerated, and a longer key sharing the prefix does not match. When a key
//! is assigned more than once, the last line is the one in effect and the
//! one this module reads and writes.
//!
//! **Where the receipt lives.** Beside the env receipt, in the user's
//! registry (`HKCU\Software\Starlume\TelemetryCfg`, one value per channel
//! folder), for the same reason: every build of the app must see and undo
//! the same install. The folder is passed in at every call, never cached:
//! the launcher can rename channel folders.
//!
//! The receipt sits behind a seam ([`ReceiptStore`]), so the logic is tested
//! against a fake and a temporary folder; no test writes the real registry
//! or a game folder.

use std::io;
use std::path::{Path, PathBuf};

pub use crate::enable::InstallState;

/// The `user.cfg` file name inside a channel folder.
pub const FILE: &str = "user.cfg";

/// The keys a 5.0 game needs, with the value each is written with.
pub const KEYS: [(&str, &str); 2] = [
    ("grpc.client.server.enabled", "true"),
    ("server.game.telemetry.enabled", "1"),
];

/// Does `value` of `key` turn its part of the stream on? Only the value the
/// game was measured with counts (case aside): anything else is rewritten.
pub fn is_enabling(key: &str, value: &str) -> bool {
    KEYS.iter()
        .find(|(k, _)| *k == key)
        .is_some_and(|(_, want)| value.trim().eq_ignore_ascii_case(want))
}

/// The `user.cfg` of the channel folder `dir`.
pub fn path(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

/// One line the install wrote.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Written {
    pub key: String,
    /// Exactly the line written (no line ending).
    pub line: String,
    /// The line it replaced; `None` = it was appended.
    pub previous: Option<String>,
}

/// Proof that this app wrote lines into one channel's `user.cfg`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Receipt {
    /// The file did not exist before the install.
    pub created_file: bool,
    pub lines: Vec<Written>,
}

/// Where the receipts are kept, one per channel folder.
pub trait ReceiptStore {
    /// The receipt for `dir`, or `None` when there is none **or it cannot be
    /// read whole**: an unreadable receipt proves nothing, so it is not ours.
    fn load(&self, dir: &Path) -> Option<Receipt>;
    fn save(&self, dir: &Path, receipt: &Receipt) -> io::Result<()>;
    fn clear(&self, dir: &Path) -> io::Result<()>;
}

/// Whether a `user.cfg` line assigns `key`, tolerating whitespace around the
/// key and `=`. A longer key sharing the prefix does not match: after the
/// key, the next non-blank character must be `=`. A copy of
/// `mod-langpatch`'s `is_cfg_key_line`: five lines do not justify a shared
/// crate, and app-kit stays free of game formats.
pub fn is_key_line(line: &str, key: &str) -> bool {
    match line.trim().strip_prefix(key) {
        Some(rest) => rest.trim_start().starts_with('='),
        None => false,
    }
}

/// One line of the file and the ending it had (`""` for a last line with
/// none).
#[derive(Debug, Clone)]
struct Line {
    text: String,
    eol: &'static str,
}

/// The file, split so that writing it back changes only what was changed.
#[derive(Debug, Clone)]
struct Doc {
    bom: bool,
    lines: Vec<Line>,
    /// The ending a new line gets: the file's own (CRLF if it has any).
    eol: &'static str,
}

const BOM: char = '\u{feff}';

impl Doc {
    /// A file that does not exist yet: Windows line endings.
    fn new() -> Self {
        Self {
            bom: false,
            lines: Vec::new(),
            eol: "\r\n",
        }
    }

    fn parse(content: &str) -> Self {
        let (bom, body) = match content.strip_prefix(BOM) {
            Some(rest) => (true, rest),
            None => (false, content),
        };
        let lines = body
            .split_inclusive('\n')
            .map(|piece| {
                if let Some(text) = piece.strip_suffix("\r\n") {
                    Line {
                        text: text.into(),
                        eol: "\r\n",
                    }
                } else if let Some(text) = piece.strip_suffix('\n') {
                    Line {
                        text: text.into(),
                        eol: "\n",
                    }
                } else {
                    Line {
                        text: piece.into(),
                        eol: "",
                    }
                }
            })
            .collect();
        // LF only when the file uses LF only; CRLF otherwise (and for a file
        // with no line break yet).
        let eol = if body.contains('\n') && !body.contains("\r\n") {
            "\n"
        } else {
            "\r\n"
        };
        Self { bom, lines, eol }
    }

    fn render(&self) -> String {
        let mut out = String::new();
        if self.bom {
            out.push(BOM);
        }
        for line in &self.lines {
            out.push_str(&line.text);
            out.push_str(line.eol);
        }
        out
    }

    /// The line in effect for `key`: the last one assigning it.
    fn find(&self, key: &str) -> Option<usize> {
        self.lines.iter().rposition(|l| is_key_line(&l.text, key))
    }

    fn line(&self, key: &str) -> Option<&str> {
        self.find(key).map(|i| self.lines[i].text.as_str())
    }

    fn value(&self, key: &str) -> Option<&str> {
        self.line(key)
            .and_then(|l| l.split_once('='))
            .map(|(_, v)| v.trim())
    }

    fn enabled(&self, key: &str) -> bool {
        self.value(key).is_some_and(|v| is_enabling(key, v))
    }

    /// Write `line` for `key`: over the line in effect, else appended.
    /// Returns the line it replaced.
    fn set(&mut self, key: &str, line: String) -> Option<String> {
        if let Some(i) = self.find(key) {
            return Some(std::mem::replace(&mut self.lines[i].text, line));
        }
        if let Some(last) = self.lines.last_mut()
            && last.eol.is_empty()
        {
            last.eol = self.eol;
        }
        self.lines.push(Line {
            text: line,
            eol: self.eol,
        });
        None
    }

    /// Undo one [`set`](Self::set), only if the line in effect is still the
    /// one written.
    fn revert(&mut self, w: &Written) {
        let Some(i) = self.find(&w.key) else { return };
        if self.lines[i].text != w.line {
            return;
        }
        match &w.previous {
            Some(previous) => self.lines[i].text = previous.clone(),
            None => {
                self.lines.remove(i);
            }
        }
    }

    fn is_blank(&self) -> bool {
        self.lines.iter().all(|l| l.text.trim().is_empty())
    }
}

/// `Ok(None)` for a file that is not there.
fn read(dir: &Path) -> io::Result<Option<Doc>> {
    match std::fs::read_to_string(path(dir)) {
        Ok(content) => Ok(Some(Doc::parse(&content))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Write the file whole: a sibling temporary file, then a rename over the
/// old one, so the game never reads half a file.
fn write(dir: &Path, doc: &Doc) -> io::Result<()> {
    let target = path(dir);
    let tmp = dir.join("user.cfg.starlume-tmp");
    std::fs::write(&tmp, doc.render())?;
    std::fs::rename(&tmp, &target).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// The install / uninstall over one channel folder at a time and a
/// [`ReceiptStore`].
pub struct CfgInstaller<R> {
    receipts: R,
}

impl<R: ReceiptStore> CfgInstaller<R> {
    pub fn new(receipts: R) -> Self {
        Self { receipts }
    }

    /// The receipt for `dir`, cut to the lines the file still holds as
    /// written. A changed line is dropped from it, and the receipt with its
    /// last line; the cut is saved.
    fn ours(&self, dir: &Path, doc: Option<&Doc>) -> Option<Receipt> {
        let mut receipt = self.receipts.load(dir)?;
        let before = receipt.lines.len();
        receipt
            .lines
            .retain(|w| doc.and_then(|d| d.line(&w.key)) == Some(w.line.as_str()));
        if receipt.lines.is_empty() {
            let _ = self.receipts.clear(dir);
            return None;
        }
        if receipt.lines.len() != before {
            let _ = self.receipts.save(dir, &receipt);
        }
        Some(receipt)
    }

    fn state(&self, dir: &Path, doc: Option<&Doc>) -> InstallState {
        let ours = self.ours(dir, doc).is_some();
        let on = doc.is_some_and(|d| KEYS.iter().all(|(k, _)| d.enabled(k)));
        match (on, ours) {
            (false, _) => InstallState::NotInstalled,
            (true, true) => InstallState::Installed,
            (true, false) => InstallState::SetElsewhere,
        }
    }

    /// Where the install stands for the channel folder `dir`. Drops a stale
    /// receipt as a side effect.
    pub fn status(&self, dir: &Path) -> io::Result<InstallState> {
        Ok(self.state(dir, read(dir)?.as_ref()))
    }

    /// Write the keys that are missing or do not turn the stream on. Lines
    /// that already do are left as they are (and stay the user's own).
    pub fn install(&self, dir: &Path) -> io::Result<InstallState> {
        let found = read(dir)?;
        let state = self.state(dir, found.as_ref());
        if state != InstallState::NotInstalled {
            return Ok(state);
        }
        let kept = self.ours(dir, found.as_ref());
        let mut receipt = kept.clone().unwrap_or(Receipt {
            created_file: found.is_none(),
            lines: Vec::new(),
        });
        let mut doc = found.unwrap_or_else(Doc::new);
        for (key, value) in KEYS {
            if doc.enabled(key) {
                continue;
            }
            let line = format!("{key} = {value}");
            let previous = doc.set(key, line.clone());
            receipt.lines.retain(|w| w.key != key);
            receipt.lines.push(Written {
                key: key.into(),
                line,
                previous,
            });
        }
        // Receipt first: a failure between the two steps leaves a receipt
        // that matches nothing (dropped at the next look), never lines
        // without one.
        self.receipts.save(dir, &receipt)?;
        if let Err(e) = write(dir, &doc) {
            let _ = match &kept {
                Some(kept) => self.receipts.save(dir, kept),
                None => self.receipts.clear(dir),
            };
            return Err(e);
        }
        self.status(dir)
    }

    /// Undo [`install`](Self::install): put back the lines it replaced and
    /// take out the ones it added, only where the file still holds what it
    /// wrote. Anything else is left exactly as it is.
    pub fn uninstall(&self, dir: &Path) -> io::Result<InstallState> {
        let Some(mut doc) = read(dir)? else {
            return self.status(dir);
        };
        if let Some(receipt) = self.ours(dir, Some(&doc)) {
            for w in receipt.lines.iter().rev() {
                doc.revert(w);
            }
            if receipt.created_file && doc.is_blank() {
                std::fs::remove_file(path(dir))?;
            } else {
                write(dir, &doc)?;
            }
            self.receipts.clear(dir)?;
        }
        self.status(dir)
    }
}

/// The real receipt store: `HKCU\Software\Starlume\TelemetryCfg`, one string
/// value per channel folder (named by the folder, lowercased: Windows paths
/// ignore case), holding the receipt as JSON.
#[derive(Debug, Clone, Copy, Default)]
pub struct RegistryReceipts;

/// The registry value name for a channel folder.
pub fn receipt_name(dir: &Path) -> String {
    dir.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

#[cfg(windows)]
mod registry {
    use std::io;
    use std::path::Path;

    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};

    use super::{Receipt, ReceiptStore, RegistryReceipts, receipt_name};

    const PARENT: &str = r"Software\Starlume";
    const KEY: &str = "TelemetryCfg";

    fn key(access: u32) -> io::Result<RegKey> {
        RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(format!(r"{PARENT}\{KEY}"), access)
    }

    impl ReceiptStore for RegistryReceipts {
        fn load(&self, dir: &Path) -> Option<Receipt> {
            // Any read or parse error makes the receipt unreadable: not ours.
            let json: String = key(KEY_READ).ok()?.get_value(receipt_name(dir)).ok()?;
            serde_json::from_str(&json).ok()
        }

        fn save(&self, dir: &Path, receipt: &Receipt) -> io::Result<()> {
            let (key, _) =
                RegKey::predef(HKEY_CURRENT_USER).create_subkey(format!(r"{PARENT}\{KEY}"))?;
            let json = serde_json::to_string(receipt).map_err(io::Error::other)?;
            key.set_value(receipt_name(dir), &json)
        }

        fn clear(&self, dir: &Path) -> io::Result<()> {
            let key = match key(KEY_READ | KEY_SET_VALUE) {
                Ok(key) => key,
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
                Err(e) => return Err(e),
            };
            match key.delete_value(receipt_name(dir)) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
            // The last receipt gone: no empty key left behind.
            if key
                .query_info()
                .is_ok_and(|i| i.values == 0 && i.sub_keys == 0)
            {
                drop(key);
                if let Ok(parent) = RegKey::predef(HKEY_CURRENT_USER)
                    .open_subkey_with_flags(PARENT, KEY_READ | KEY_SET_VALUE)
                {
                    let _ = parent.delete_subkey(KEY);
                }
            }
            Ok(())
        }
    }
}

#[cfg(not(windows))]
mod registry {
    use std::io;
    use std::path::Path;

    use super::{Receipt, ReceiptStore, RegistryReceipts};

    impl ReceiptStore for RegistryReceipts {
        fn load(&self, _: &Path) -> Option<Receipt> {
            None
        }
        fn save(&self, _: &Path, _: &Receipt) -> io::Result<()> {
            Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "the game runs on Windows only",
            ))
        }
        fn clear(&self, _: &Path) -> io::Result<()> {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    use super::*;

    /// In-memory receipts; `unreadable` stands for a damaged one.
    #[derive(Default)]
    struct FakeReceipts {
        map: RefCell<BTreeMap<PathBuf, Receipt>>,
        unreadable: RefCell<bool>,
    }

    impl ReceiptStore for &FakeReceipts {
        fn load(&self, dir: &Path) -> Option<Receipt> {
            if *self.unreadable.borrow() {
                return None;
            }
            self.map.borrow().get(dir).cloned()
        }
        fn save(&self, dir: &Path, receipt: &Receipt) -> io::Result<()> {
            self.map.borrow_mut().insert(dir.into(), receipt.clone());
            Ok(())
        }
        fn clear(&self, dir: &Path) -> io::Result<()> {
            self.map.borrow_mut().remove(dir);
            *self.unreadable.borrow_mut() = false;
            Ok(())
        }
    }

    const GRPC: &str = "grpc.client.server.enabled = true";
    const TELEMETRY: &str = "server.game.telemetry.enabled = 1";

    fn channel() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    fn put(dir: &Path, content: &str) {
        std::fs::write(path(dir), content).unwrap();
    }

    fn get(dir: &Path) -> Option<String> {
        std::fs::read_to_string(path(dir)).ok()
    }

    #[test]
    fn a_missing_file_is_created_and_deleted_again() {
        let (dir, receipts) = (channel(), FakeReceipts::default());
        let i = CfgInstaller::new(&receipts);
        assert_eq!(i.status(dir.path()).unwrap(), InstallState::NotInstalled);

        assert_eq!(i.install(dir.path()).unwrap(), InstallState::Installed);
        assert_eq!(
            get(dir.path()).unwrap(),
            format!("{GRPC}\r\n{TELEMETRY}\r\n")
        );
        // Twice is once.
        assert_eq!(i.install(dir.path()).unwrap(), InstallState::Installed);
        assert_eq!(
            get(dir.path()).unwrap(),
            format!("{GRPC}\r\n{TELEMETRY}\r\n")
        );

        assert_eq!(i.uninstall(dir.path()).unwrap(), InstallState::NotInstalled);
        assert_eq!(get(dir.path()), None, "the install made it, so it goes");
        assert!(receipts.map.borrow().is_empty());
        assert!(!dir.path().join("user.cfg.starlume-tmp").exists());
    }

    #[test]
    fn an_empty_file_it_did_not_create_stays() {
        let (dir, receipts) = (channel(), FakeReceipts::default());
        put(dir.path(), "");
        let i = CfgInstaller::new(&receipts);
        assert_eq!(i.install(dir.path()).unwrap(), InstallState::Installed);
        assert_eq!(
            get(dir.path()).unwrap(),
            format!("{GRPC}\r\n{TELEMETRY}\r\n")
        );
        assert_eq!(i.uninstall(dir.path()).unwrap(), InstallState::NotInstalled);
        assert_eq!(get(dir.path()).as_deref(), Some(""));
    }

    #[test]
    fn other_lines_order_and_crlf_are_kept() {
        let (dir, receipts) = (channel(), FakeReceipts::default());
        let before = "; my settings\r\ng_language = english\r\nr_DisplayInfo = 0";
        put(dir.path(), before);
        let i = CfgInstaller::new(&receipts);
        assert_eq!(i.install(dir.path()).unwrap(), InstallState::Installed);
        assert_eq!(
            get(dir.path()).unwrap(),
            format!(
                "; my settings\r\ng_language = english\r\nr_DisplayInfo = 0\r\n{GRPC}\r\n{TELEMETRY}\r\n"
            )
        );
        assert_eq!(i.uninstall(dir.path()).unwrap(), InstallState::NotInstalled);
        // Back to the lines it had; the last line keeps the ending it needed
        // for the lines after it.
        assert_eq!(get(dir.path()).unwrap(), format!("{before}\r\n"));
    }

    #[test]
    fn lf_files_stay_lf_and_a_bom_is_kept() {
        let (dir, receipts) = (channel(), FakeReceipts::default());
        put(dir.path(), "\u{feff}g_language = english\n");
        let i = CfgInstaller::new(&receipts);
        i.install(dir.path()).unwrap();
        assert_eq!(
            get(dir.path()).unwrap(),
            format!("\u{feff}g_language = english\n{GRPC}\n{TELEMETRY}\n")
        );
        i.uninstall(dir.path()).unwrap();
        assert_eq!(get(dir.path()).unwrap(), "\u{feff}g_language = english\n");
    }

    #[test]
    fn lines_someone_else_set_are_left_alone() {
        let (dir, receipts) = (channel(), FakeReceipts::default());
        let mine = "server.game.telemetry.enabled=1\r\n  grpc.client.server.enabled =TRUE\r\n";
        put(dir.path(), mine);
        let i = CfgInstaller::new(&receipts);
        assert_eq!(i.status(dir.path()).unwrap(), InstallState::SetElsewhere);
        assert_eq!(i.install(dir.path()).unwrap(), InstallState::SetElsewhere);
        assert_eq!(i.uninstall(dir.path()).unwrap(), InstallState::SetElsewhere);
        assert_eq!(get(dir.path()).unwrap(), mine);
        assert!(receipts.map.borrow().is_empty());
    }

    #[test]
    fn with_one_line_present_only_the_other_is_written() {
        let (dir, receipts) = (channel(), FakeReceipts::default());
        put(dir.path(), "grpc.client.server.enabled = true\r\n");
        let i = CfgInstaller::new(&receipts);
        assert_eq!(i.status(dir.path()).unwrap(), InstallState::NotInstalled);
        assert_eq!(i.install(dir.path()).unwrap(), InstallState::Installed);
        assert_eq!(
            get(dir.path()).unwrap(),
            format!("{GRPC}\r\n{TELEMETRY}\r\n")
        );
        let receipt = receipts.map.borrow().get(dir.path()).cloned().unwrap();
        assert_eq!(receipt.lines.len(), 1);
        assert_eq!(receipt.lines[0].key, "server.game.telemetry.enabled");

        assert_eq!(i.uninstall(dir.path()).unwrap(), InstallState::NotInstalled);
        assert_eq!(get(dir.path()).unwrap(), format!("{GRPC}\r\n"));
    }

    #[test]
    fn uninstall_puts_back_the_values_it_found() {
        let (dir, receipts) = (channel(), FakeReceipts::default());
        let before = "server.game.telemetry.enabled = 0\r\nsys_maxfps = 60\r\ngrpc.client.server.enabled=false\r\n";
        put(dir.path(), before);
        let i = CfgInstaller::new(&receipts);
        assert_eq!(i.install(dir.path()).unwrap(), InstallState::Installed);
        assert_eq!(
            get(dir.path()).unwrap(),
            format!("{TELEMETRY}\r\nsys_maxfps = 60\r\n{GRPC}\r\n"),
            "written in place, not appended"
        );
        assert_eq!(i.uninstall(dir.path()).unwrap(), InstallState::NotInstalled);
        assert_eq!(get(dir.path()).unwrap(), before);
    }

    #[test]
    fn the_last_assignment_is_the_one_in_effect() {
        let (dir, receipts) = (channel(), FakeReceipts::default());
        let before = "server.game.telemetry.enabled = 1\r\nserver.game.telemetry.enabled = 0\r\n";
        put(dir.path(), before);
        let i = CfgInstaller::new(&receipts);
        assert_eq!(i.install(dir.path()).unwrap(), InstallState::Installed);
        assert_eq!(
            get(dir.path()).unwrap(),
            format!("server.game.telemetry.enabled = 1\r\n{TELEMETRY}\r\n{GRPC}\r\n")
        );
        i.uninstall(dir.path()).unwrap();
        assert_eq!(get(dir.path()).unwrap(), before);
    }

    #[test]
    fn a_line_changed_since_is_dropped_from_the_receipt_and_left() {
        let (dir, receipts) = (channel(), FakeReceipts::default());
        put(dir.path(), "a = 1\r\n");
        let i = CfgInstaller::new(&receipts);
        i.install(dir.path()).unwrap();
        // The user edits one of the written lines.
        put(
            dir.path(),
            &format!("a = 1\r\n{GRPC}\r\nserver.game.telemetry.enabled = 2\r\n"),
        );
        assert_eq!(i.status(dir.path()).unwrap(), InstallState::NotInstalled);
        let receipt = receipts.map.borrow().get(dir.path()).cloned().unwrap();
        assert_eq!(
            receipt.lines.len(),
            1,
            "only the untouched line is still ours"
        );

        assert_eq!(i.uninstall(dir.path()).unwrap(), InstallState::NotInstalled);
        assert_eq!(
            get(dir.path()).unwrap(),
            "a = 1\r\nserver.game.telemetry.enabled = 2\r\n"
        );
        assert!(receipts.map.borrow().is_empty());
    }

    #[test]
    fn a_stale_receipt_is_dropped_and_lines_set_again_are_not_ours() {
        let (dir, receipts) = (channel(), FakeReceipts::default());
        let i = CfgInstaller::new(&receipts);
        i.install(dir.path()).unwrap();
        // Deleted by hand; the app sees that once…
        std::fs::remove_file(path(dir.path())).unwrap();
        assert_eq!(i.status(dir.path()).unwrap(), InstallState::NotInstalled);
        assert!(receipts.map.borrow().is_empty());
        // …then another tool writes the very same lines.
        put(dir.path(), &format!("{GRPC}\r\n{TELEMETRY}\r\n"));
        assert_eq!(i.status(dir.path()).unwrap(), InstallState::SetElsewhere);
        assert_eq!(i.uninstall(dir.path()).unwrap(), InstallState::SetElsewhere);
        assert_eq!(
            get(dir.path()).unwrap(),
            format!("{GRPC}\r\n{TELEMETRY}\r\n")
        );
    }

    #[test]
    fn an_unreadable_receipt_is_not_ours() {
        let (dir, receipts) = (channel(), FakeReceipts::default());
        let i = CfgInstaller::new(&receipts);
        i.install(dir.path()).unwrap();
        *receipts.unreadable.borrow_mut() = true;
        assert_eq!(i.status(dir.path()).unwrap(), InstallState::SetElsewhere);
        assert_eq!(i.uninstall(dir.path()).unwrap(), InstallState::SetElsewhere);
        assert_eq!(
            get(dir.path()).unwrap(),
            format!("{GRPC}\r\n{TELEMETRY}\r\n")
        );
    }

    #[test]
    fn keys_sharing_the_prefix_are_untouched() {
        let (dir, receipts) = (channel(), FakeReceipts::default());
        let before =
            "grpc.client.server.enabledX = false\r\nserver.game.telemetry.enabled.verbose = 0\r\n";
        put(dir.path(), before);
        let i = CfgInstaller::new(&receipts);
        assert_eq!(i.status(dir.path()).unwrap(), InstallState::NotInstalled);
        i.install(dir.path()).unwrap();
        assert_eq!(
            get(dir.path()).unwrap(),
            format!("{before}{GRPC}\r\n{TELEMETRY}\r\n")
        );
        i.uninstall(dir.path()).unwrap();
        assert_eq!(get(dir.path()).unwrap(), before);
    }

    #[test]
    fn commented_lines_do_not_count() {
        assert!(!is_key_line(
            "; grpc.client.server.enabled = true",
            KEYS[0].0
        ));
        assert!(!is_key_line(
            "-- server.game.telemetry.enabled = 1",
            KEYS[1].0
        ));
        assert!(is_key_line(
            "  server.game.telemetry.enabled\t= 1",
            KEYS[1].0
        ));
        assert!(!is_enabling(KEYS[1].0, "true"));
        assert!(is_enabling(KEYS[0].0, " TRUE "));
    }

    #[test]
    fn receipt_names_ignore_case_and_slashes() {
        assert_eq!(
            receipt_name(Path::new("C:/Games/StarCitizen/LIVE/")),
            receipt_name(Path::new(r"c:\games\starcitizen\live"))
        );
    }
}

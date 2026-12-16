//! A recording of the overlay's mining layer (`STARLUME_OVERLAY_RECORD=1`)
//! through both scan readers, scored against hand-labelled truth: the old
//! reader (`read_scan_timed`, each frame with its recorded search and
//! loadout) and sc-screenscan's session (`hud::screen`, fed the frames at
//! their recorded times).
//!
//! Per kind of value, two tables:
//! - **per frame**: each frame's own read against the labels (the old
//!   reader's reading after its own checks; the session's raw read);
//! - **taken**: what reaches the overlay's card. The session takes a value
//!   once it has settled; the old reader a reading every check confirmed.
//!   "card" counts whole readings as the overlay takes them (all values
//!   sure, and placed by the model or read the same twice running).
//!
//! Also: the time per frame, how the session's panel spot (which the charge
//! arc is traced from) sits against the old reader's, and whether the arc
//! traced from each is the same.
//!
//! ```bash
//! STARLUME_REAL_P4K="C:\Games\StarCitizen\LIVE\Data.p4k" \
//!   cargo run -p mod-mining --release --example screen_replay -- \
//!   "$APPDATA/starlume-dev/mining/recordings/<start>" truth.json
//! ```
//!
//! `STARLUME_SCAN_BIN` reads the old path with that scan.bin. The HUD
//! layout is cooked into the test cache (by its load, or a DataCore parse
//! of its own when the cache's snapshot predates that, once), or read from
//! `STARLUME_HUD_JSON` when set; `STARLUME_REPLAY_CACHE` names another
//! cache folder. `STARLUME_SCAN_VIEW=player` places the HUD
//! at the install's profile FOV with the ship's eye correction instead of
//! the 65° stand-in.

use std::collections::BTreeMap;
use std::io::BufRead;
use std::path::Path;
use std::time::{Duration, Instant};

use mod_mining::hud::screen::{FOV, Inputs, SHIP, ScanView, Screen};
use mod_mining::{
    Arc, Catalog, LoadoutInput, NameSet, PanelSpot, ScanReading, Search, read_scan_timed,
};
use serde_json::Value;
use svc_capture::Frame;
use svc_data::{DataService, InstallRef};

type Key = (&'static str, usize);

const KINDS: [&str; 6] = [
    "mass",
    "resistance",
    "instability",
    "row percent",
    "row quality",
    "row name",
];

fn fixed(h: u32) -> String {
    format!("{}.{:02}", h / 100, h % 100)
}

/// A label's or a read's number as hundredths: `7.96%`, `0`, `44047`.
fn hundredths(s: &str) -> Option<u32> {
    let v: f64 = s
        .trim()
        .trim_end_matches('%')
        .replace(',', "")
        .parse()
        .ok()?;
    Some((v * 100.0).round() as u32)
}

fn label(v: &Value) -> Option<String> {
    let s = match v {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        _ => return None,
    };
    (!s.is_empty() && !s.contains('?')).then_some(s)
}

fn stem(frame: &str) -> String {
    Path::new(frame)
        .file_stem()
        .map_or(frame.to_string(), |s| s.to_string_lossy().into_owned())
}

/// A reading's values as text, one spelling for reads and labels; `only`
/// keeps the values not in the reading's `unsure`.
fn values(r: &ScanReading, only_sure: bool) -> BTreeMap<Key, String> {
    let mut out = BTreeMap::new();
    let sure = |what: &str| !only_sure || !r.unsure.iter().any(|u| u == what);
    let h = |v: f32| (v.max(0.0) * 100.0).round() as u32;
    if let Some(m) = r.mass.filter(|_| sure("mass")) {
        out.insert(("mass", 0), (m.max(0.0) as u32).to_string());
    }
    if let Some(v) = r.resistance.filter(|_| sure("resistance")) {
        out.insert(("resistance", 0), (v.round() as u32).to_string());
    }
    if let Some(v) = r.instability.filter(|_| sure("instability")) {
        out.insert(("instability", 0), fixed(h(v)));
    }
    for (i, row) in r.rows.iter().enumerate() {
        let n = i + 1;
        if let Some(p) = row.percent.filter(|_| sure(&format!("row {n} %"))) {
            out.insert(("row percent", i), fixed(h(p)));
        }
        if let Some(q) = row.quality.filter(|_| sure(&format!("row {n} quality"))) {
            out.insert(("row quality", i), q.to_string());
        }
        if let Some(name) = row.name.as_ref().filter(|_| sure(&format!("row {n} name"))) {
            out.insert(("row name", i), name.trim().to_uppercase());
        }
    }
    out
}

#[derive(Default)]
struct Visit {
    rock: String,
    fixed: BTreeMap<Key, String>,
    states: BTreeMap<String, BTreeMap<Key, String>>,
}

#[derive(Default)]
struct Truth {
    visits: Vec<Visit>,
    /// frame stem → (visit, beam state)
    frames: BTreeMap<String, (usize, Option<String>)>,
}

/// What a value may be: `now` in this frame, `other` in the rock's other
/// beam states (a vote that hasn't followed the beam yet: late, not wrong).
#[derive(Default)]
struct Want {
    now: Vec<String>,
    other: Vec<String>,
}

impl Truth {
    /// The labels file of the 2026-12-09 recording (sc-screenscan's
    /// `lab replay` reads the same).
    fn load(path: &Path) -> Self {
        let v: Value = serde_json::from_slice(&std::fs::read(path).expect("truth")).expect("json");
        let mut truth = Truth::default();
        let mut index = BTreeMap::new();
        let mut state_of = BTreeMap::new();
        let whole = |x: &Value| Some((hundredths(&label(x)?)? / 100).to_string());
        let two = |x: &Value| Some(fixed(hundredths(&label(x)?)?));
        for (i, x) in v["visits"].as_array().expect("visits").iter().enumerate() {
            let id = label(&x["id"]).unwrap_or(i.to_string());
            let certain = |what: &str| x["certain"][what] != false;
            let mut t = Visit {
                rock: label(&x["rock_key"]).unwrap_or(id.clone()),
                ..Visit::default()
            };
            if let Some(m) = whole(&x["mass"]).filter(|_| certain("mass")) {
                t.fixed.insert(("mass", 0), m);
            }
            let rows = x["rows"].as_array().map_or(&[][..], Vec::as_slice);
            for (k, row) in rows.iter().enumerate().filter(|_| certain("rows")) {
                if let Some(p) = two(&row["pct"]) {
                    t.fixed.insert(("row percent", k), p);
                }
                if let Some(q) = whole(&row["quality"]) {
                    t.fixed.insert(("row quality", k), q);
                }
                if let Some(n) = label(&row["element"]) {
                    t.fixed.insert(("row name", k), n.to_uppercase());
                }
            }
            for (k, values) in x["values"].as_array().into_iter().flatten().enumerate() {
                let mut m = BTreeMap::new();
                if let Some(r) = whole(&values["resist"]).filter(|_| certain("resist")) {
                    m.insert(("resistance", 0), r);
                }
                if let Some(i) = two(&values["instab"]).filter(|_| certain("instab")) {
                    m.insert(("instability", 0), i);
                }
                t.states.insert(k.to_string(), m);
                for f in values["frames"].as_array().into_iter().flatten() {
                    if let Some(f) = f.as_str() {
                        state_of.insert(stem(f), k.to_string());
                    }
                }
            }
            index.insert(id, truth.visits.len());
            truth.visits.push(t);
        }
        for (name, x) in v["frames"].as_object().expect("frames") {
            if x["state"] != "scanned" {
                continue;
            }
            if let Some(at) = label(&x["visit"]).and_then(|v| index.get(&v).copied()) {
                truth
                    .frames
                    .insert(stem(name), (at, state_of.get(&stem(name)).cloned()));
            }
        }
        truth
    }

    fn wants(&self, at: usize, state: Option<&str>) -> BTreeMap<Key, Want> {
        let visit = &self.visits[at];
        let mut out: BTreeMap<Key, Want> = BTreeMap::new();
        for (k, v) in &visit.fixed {
            out.entry(*k).or_default().now.push(v.clone());
        }
        let known = state.filter(|s| visit.states.contains_key(*s));
        for (i, other) in self.visits.iter().enumerate() {
            if other.rock != visit.rock {
                continue;
            }
            for (name, values) in &other.states {
                for (k, v) in values {
                    let want = out.entry(*k).or_default();
                    let list = if i == at && known.is_none_or(|s| s == name) {
                        &mut want.now
                    } else {
                        &mut want.other
                    };
                    if !list.contains(v) {
                        list.push(v.clone());
                    }
                }
            }
        }
        for want in out.values_mut() {
            want.other.retain(|v| !want.now.contains(v));
        }
        out
    }
}

/// Right, late (another beam state's value), wrong, none, per kind.
#[derive(Default, Clone, Copy)]
struct Count {
    right: u32,
    late: u32,
    wrong: u32,
    none: u32,
}

#[derive(Default)]
struct Score {
    kinds: BTreeMap<&'static str, Count>,
    /// Wrong values, for the listing.
    wrong: Vec<String>,
}

impl Score {
    /// `got` against `wants`; `missing_counts`: a value not given is
    /// counted (per-frame reads) or not (taken values: nothing taken).
    fn add(
        &mut self,
        frame: &str,
        wants: &BTreeMap<Key, Want>,
        got: &BTreeMap<Key, String>,
        missing_counts: bool,
    ) {
        for (key, want) in wants {
            let c = self.kinds.entry(key.0).or_default();
            match got.get(key) {
                None if missing_counts => c.none += 1,
                None => {}
                Some(v) if want.now.contains(v) => c.right += 1,
                Some(v) if want.other.contains(v) => c.late += 1,
                Some(v) => {
                    c.wrong += 1;
                    self.wrong.push(format!(
                        "{frame} {} {}: {v}, is {}",
                        key.0,
                        key.1 + 1,
                        want.now.join(" or ")
                    ));
                }
            }
        }
    }

    fn print(&self, title: &str, with_none: bool) {
        println!("\n{title}");
        println!(
            "  {:<12} {:>6} {:>6} {:>6} {:>6}",
            "",
            "right",
            "late",
            "WRONG",
            if with_none { "none" } else { "" }
        );
        for kind in KINDS {
            let c = self.kinds.get(kind).copied().unwrap_or_default();
            println!(
                "  {kind:<12} {:>6} {:>6} {:>6} {:>6}",
                c.right,
                c.late,
                c.wrong,
                if with_none {
                    c.none.to_string()
                } else {
                    String::new()
                }
            );
        }
    }
}

/// The overlay's card rule: a reading every check confirmed, taken at once
/// when the model placed it, else once a second read gives the same.
#[derive(Default)]
struct Card {
    last: Option<String>,
    taken: u32,
}

impl Card {
    fn take(&mut self, r: &ScanReading) -> bool {
        let accepted = r.unsure.is_empty()
            && r.mass.is_some()
            && !r.rows.is_empty()
            && r.rows
                .iter()
                .all(|w| w.percent.is_some() && (w.inert || w.element.is_some()));
        if !accepted {
            self.last = None;
            return false;
        }
        let key = format!("{:?}", values(r, false));
        let taken = r.basis.is_some() || self.last.as_ref() == Some(&key);
        self.last = Some(key);
        self.taken += u32::from(taken);
        taken
    }
}

fn times(v: &mut [f32]) -> String {
    v.sort_by(f32::total_cmp);
    match v.len() {
        0 => "-".into(),
        n => format!(
            "median {:.1} ms, p95 {:.1} ms, max {:.1} ms (n {n})",
            v[n / 2],
            v[n * 95 / 100],
            v[n - 1]
        ),
    }
}

fn median(v: &mut [f32]) -> f32 {
    v.sort_by(f32::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(f32::NAN)
}

fn spot_of(v: &Value) -> Option<PanelSpot> {
    let f = |k: &str| v.get(k)?.as_f64().map(|x| x as f32);
    Some(PanelSpot {
        x: f("x")?,
        y: f("y")?,
        scale: f("scale")?,
        score: f("score")?,
        parts: v.get("parts")?.as_u64()? as u8,
        angle: f("angle")?,
    })
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = std::path::PathBuf::from(args.next().expect("recording folder"));
    let truth = Truth::load(Path::new(&args.next().expect("truth json")));
    let bin = std::env::var("STARLUME_SCAN_BIN").unwrap_or_else(|_| "no/such/scan.bin".into());
    mod_mining::load_scan_data(Path::new(&bin)).expect("scan.bin");

    let p4k =
        std::path::PathBuf::from(std::env::var("STARLUME_REAL_P4K").expect("STARLUME_REAL_P4K"));
    let install = InstallRef {
        channel_key: "real-test".into(),
        p4k_path: p4k.clone(),
        build_id: "real-test-build".into(),
        version: "real-test".into(),
    };
    // The test cache names no real build, so it never goes stale by
    // itself: `STARLUME_REPLAY_CACHE` points at a fresh one after a patch.
    let cache = std::env::var_os("STARLUME_REPLAY_CACHE").map_or_else(
        || std::env::temp_dir().join("starlume-svcdata-real-test"),
        std::path::PathBuf::from,
    );
    let service = DataService::new(cache);
    let tier = service.status(&install).predicted_tier;
    let t = Instant::now();
    let cooked = service.load(&install, |_| {}).expect("load real install");
    println!(
        "data loaded ({tier:?}) in {:.1} s; HUD layout kept after the load: {}",
        t.elapsed().as_secs_f32(),
        service.mining_hud(&install, SHIP).is_some()
    );
    let catalog = Catalog::build(&cooked.mining, &cooked.locale).expect("ship ruleset");
    let movie = svc_data::read_p4k_file(&p4k, None, svc_data::HUD_FONTS).expect("fonts_en.gfx");
    let config = svc_data::read_p4k_file(&p4k, None, svc_data::HUD_FONT_CONFIG).ok();
    let name_font = svc_capture::gfxfont::find_font(&movie, "Blender Pro Bold").expect("font");
    let (locale, _) = svc_data::active_locale(&p4k, None).expect("locale");
    let names = NameSet::build(&name_font, &catalog, &locale);
    let t = Instant::now();
    let hud = match std::env::var_os("STARLUME_HUD_JSON") {
        Some(path) => {
            serde_json::from_slice(&std::fs::read(path).expect("hud json")).expect("a HUD layout")
        }
        None => service
            .mining_hud(&install, SHIP)
            .or_else(|| {
                service.cook_mining_huds(&install).expect("HUD cook");
                service.mining_hud(&install, SHIP)
            })
            .expect("the Golem's HUD layout"),
    };
    println!(
        "HUD {} ({}) in {:.1} s",
        hud.ship,
        hud.build,
        t.elapsed().as_secs_f32()
    );
    let t = Instant::now();
    let mut inputs =
        Inputs::new(hud, &movie, config.as_deref(), &locale, &catalog).expect("inputs");
    if ScanView::player_wanted() {
        let slider = svc_data::hud::player_fov(&install).expect("the profile's FOV");
        println!("profile FOV {slider}");
        inputs.use_player_view(slider).expect("the player view");
    }
    match inputs.scan_view() {
        ScanView::Stand => println!("view: the stand-in, FOV {FOV}, no eye correction"),
        ScanView::Player {
            fov,
            eye_correction,
        } => println!("view: the player's, FOV {fov}, eye correction {eye_correction} m"),
    }
    println!(
        "fonts, texts and names in {:.0} ms",
        t.elapsed().as_secs_f32() * 1e3
    );

    let lines =
        std::io::BufReader::new(std::fs::File::open(dir.join("reads.jsonl")).expect("reads.jsonl"));
    let mut origin = None;
    let mut screen: Option<Screen> = None;
    let (mut old_raw, mut new_raw) = (Score::default(), Score::default());
    let (mut old_card, mut new_card) = (Score::default(), Score::default());
    let mut new_settled = Score::default();
    let (mut old_cards, mut new_cards) = (Card::default(), Card::default());
    let (mut old_ms, mut new_cold, mut new_tracked, mut new_idle) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut dx, mut dy, mut ds) = (Vec::new(), Vec::new(), Vec::new());
    let (mut arcs_same, mut arcs_differ, mut arcs_one) = (0u32, 0u32, Vec::new());
    let (mut frames, mut labelled, mut placed, mut disagree, mut all_settled) = (0, 0, 0, 0, 0);
    let (mut old_found, mut new_found) = (0, 0);
    for line in lines.lines() {
        let rec: Value = serde_json::from_str(&line.expect("line")).expect("json");
        if rec["kind"] != "scan" {
            continue;
        }
        let Some(file) = rec["frame"].as_str() else {
            continue;
        };
        let ms = rec["unix_ms"].as_u64().unwrap_or(0);
        let at = Duration::from_millis(ms - *origin.get_or_insert(ms));
        let frame = Frame::open(&dir.join(file)).expect("frame");
        frames += 1;
        let loadout: Option<LoadoutInput> = serde_json::from_value(rec["loadout"].clone()).ok();

        // the old reader, as the overlay ran it
        let search = match rec["search"].as_str() {
            Some("near") => spot_of(&rec["hint"]).map_or(Search::Upright, Search::Near),
            Some("upright") => Search::Upright,
            _ => Search::Full,
        };
        let (old, phases) = read_scan_timed(&frame, &catalog, &names, loadout.as_ref(), search);
        old_ms.push(phases.total_ms);
        old_found += u32::from(old.panel.is_some());

        // the session
        let size = (frame.width(), frame.height());
        if screen.as_ref().is_none_or(|s| s.size() != size) {
            screen = Some(Screen::new(&inputs, size.0, size.1).expect("reader"));
        }
        let s = screen.as_mut().expect("made above");
        let new = s.read(frame.as_raw(), at, &catalog, loadout.as_ref());
        match (new.read, new.cold, new.raw.is_some()) {
            (false, ..) => {}
            (true, true, _) => new_cold.push(new.ms),
            (true, false, true) => new_tracked.push(new.ms),
            (true, false, false) => new_idle.push(new.ms),
        }
        new_found += u32::from(new.reading.panel.is_some());

        // the session's spot against the old reader's
        if let (Some(o), Some(n)) = (old.panel, new.reading.panel)
            && o.angle == 0.0
            && n.angle == 0.0
        {
            dx.push((o.x - n.x) / o.scale);
            dy.push((o.y - n.y) / o.scale);
            ds.push(o.scale / n.scale);
            match (Arc::locate(&frame, &o), Arc::locate(&frame, &n)) {
                (Some(a), Some(b)) => {
                    let p = |a: &Arc, t: f32| a.point(t, (0, 0));
                    let off = [0.0, 0.5, 1.0]
                        .iter()
                        .map(|&t| {
                            let (pa, pb) = (p(&a, t), p(&b, t));
                            (pa.0 - pb.0).hypot(pa.1 - pb.1)
                        })
                        .fold(0.0f32, f32::max);
                    if off <= 2.0 {
                        arcs_same += 1;
                    } else {
                        arcs_differ += 1;
                    }
                }
                (None, None) => {}
                (a, _) => arcs_one.push(format!(
                    "{file}: traced from the {} spot only",
                    if a.is_some() { "old" } else { "new" }
                )),
            }
        }

        let all = new.reading.unsure.is_empty() && !new.reading.rows.is_empty();
        all_settled += u32::from(all);
        placed += u32::from(all && new.reading.basis.is_some());
        disagree += u32::from(
            all && new
                .reading
                .notes
                .iter()
                .any(|n| n.contains("don't match the model")),
        );
        let old_taken = old_cards.take(&old);
        let new_taken = new_cards.take(&new.reading);
        let Some((visit, state)) = truth.frames.get(&stem(file)) else {
            continue;
        };
        labelled += 1;
        let wants = truth.wants(*visit, state.as_deref());
        old_raw.add(file, &wants, &values(&old, false), true);
        let raw = new
            .raw
            .as_ref()
            .map(|r| values(r, false))
            .unwrap_or_default();
        new_raw.add(file, &wants, &raw, true);
        new_settled.add(file, &wants, &values(&new.reading, true), false);
        if old_taken {
            old_card.add(file, &wants, &values(&old, false), false);
        }
        if new_taken {
            new_card.add(file, &wants, &values(&new.reading, false), false);
        }
    }

    println!(
        "\n{frames} frames, {labelled} labelled scanned; panel found: old {old_found}, new {new_found}"
    );
    old_raw.print("OLD reader, per frame:", true);
    new_raw.print("NEW session, per frame (raw read):", true);
    new_settled.print("NEW session, settled values (taken):", false);
    old_card.print(
        &format!(
            "OLD reader, card readings ({} frames taken):",
            old_cards.taken
        ),
        false,
    );
    new_card.print(
        &format!(
            "NEW session, card readings ({} frames taken):",
            new_cards.taken
        ),
        false,
    );
    for (title, s) in [
        ("old card", &old_card),
        ("new settled", &new_settled),
        ("new card", &new_card),
    ] {
        if !s.wrong.is_empty() {
            println!("\n{title}: wrong values taken");
            for l in s.wrong.iter().take(30) {
                println!("    {l}");
            }
        }
    }
    println!(
        "\nnew: {all_settled} frames with every value settled; the model placed {placed}, disagreed on {disagree}"
    );
    println!("\ntime per frame:");
    println!("  old reader:            {}", times(&mut old_ms));
    println!("  new, tracked panel:    {}", times(&mut new_tracked));
    println!("  new, tracked no panel: {}", times(&mut new_idle));
    println!("  new, cold (searched):  {}", times(&mut new_cold));
    println!(
        "\nspot (old - new) on {} frames, reference px: dx {:.2}, dy {:.2}; scale old/new {:.4}",
        dx.len(),
        median(&mut dx),
        median(&mut dy),
        median(&mut ds)
    );
    println!(
        "arc from both spots: same within 2 px {arcs_same}, differ {arcs_differ}, one only {}",
        arcs_one.len()
    );
    for l in arcs_one.iter().take(10) {
        println!("    {l}");
    }
}

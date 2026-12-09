//! Model against panel for a list of scanned rocks: prints each element's
//! cooked figures, then per rock the panel's instability beside the model's
//! (bare or with the beam, whichever is nearer) and the range the model can
//! reach over the digits the panel does not show. The panel truncates: a row
//! shown as 3.37 % is anywhere in 3.37..3.38, the mass in M..M+1, and the
//! rows (inert included) add up to 100. A reading agrees with the model when
//! the shown instability, itself truncated to two decimals, lies in that
//! range.
//!
//! ```bash
//! STARLUME_REAL_P4K="C:\Games\StarCitizen\LIVE\Data.p4k" \
//!   cargo run -p mod-mining --release --example scan_model_probe -- rocks.json
//! ```
//!
//! `rocks.json`: `[{"mass", "res", "inst", "rows": [{"element", "name",
//! "percent", "quality", "inert"}], "loadout"?}]`.

use mod_mining::{Catalog, EntryInput, LoadoutInput, RockInput, scanner_values};
use svc_data::{DataService, InstallRef, RecordCollection};

fn main() {
    let path = std::env::args().nth(1).expect("rocks.json");
    let install = InstallRef {
        channel_key: "real-test".into(),
        p4k_path: std::env::var("STARLUME_REAL_P4K")
            .expect("STARLUME_REAL_P4K")
            .into(),
        build_id: "real-test-build".into(),
        version: "real-test".into(),
    };
    let service = DataService::new(std::env::temp_dir().join("starlume-svcdata-real-test"));
    let cooked = service.load(&install, |_| {}).expect("load real install");
    let catalog = Catalog::build(&cooked.mining, &cooked.locale).expect("ship ruleset");
    println!("ruleset: {:#?}", catalog.ruleset);
    println!("element: density instability resistance");
    for n in &catalog.element_names {
        if let Some(e) = catalog.elements.get(&n.value) {
            println!(
                "  {:28} {:24} rho {:?} inst {} res {}",
                n.name, n.record_name, e.density, e.instability, e.resistance
            );
        }
    }
    let text = std::fs::read_to_string(path).expect("read rocks");
    let rocks: serde_json::Value = serde_json::from_str(&text).expect("json");
    println!("session mass | panel model diff | range over the unseen digits | verdict | rows");
    let mut outside = 0;
    for r in rocks.as_array().expect("array") {
        let loadout: Option<LoadoutInput> = r
            .get("loadout")
            .and_then(|l| serde_json::from_value(l.clone()).ok());
        let rows = r["rows"].as_array().expect("rows");
        let inert_shown: f64 = rows
            .iter()
            .filter(|x| x["inert"].as_bool().unwrap_or(false))
            .map(|x| x["percent"].as_f64().unwrap_or(0.0))
            .sum();
        let shown: Vec<(String, f64, Option<u16>)> = rows
            .iter()
            .filter(|x| !x["inert"].as_bool().unwrap_or(false))
            .map(|x| {
                (
                    x["element"].as_str().unwrap_or_default().to_string(),
                    x["percent"].as_f64().unwrap_or(0.0),
                    x["quality"].as_u64().map(|q| q as u16),
                )
            })
            .collect();
        let mass = r["mass"].as_f64().unwrap_or(0.0);
        let panel = r["inst"].as_f64().unwrap_or(f64::NAN);
        let rock_at = |hidden: &[f64], mass: f64| RockInput {
            mass: mass as f32,
            entries: shown
                .iter()
                .zip(hidden)
                .map(|((element, percent, quality), h)| EntryInput {
                    element: element.clone(),
                    percent: (percent + h) as f32,
                    quality: *quality,
                })
                .collect(),
            surface: None,
        };
        let desc: Vec<String> = rows
            .iter()
            .map(|x| format!("{} {} q{}", x["percent"], x["name"], x["quality"]))
            .collect();
        let zeros = vec![0.0; shown.len()];
        let Ok(at_shown) = scanner_values(&catalog, loadout.as_ref(), &rock_at(&zeros, mass))
        else {
            println!("{} mass {mass}: no model | {}", r["time"], desc.join("; "));
            continue;
        };
        // Bare or beam: whichever the panel is nearer to.
        let beam = at_shown.beam_instability.is_some_and(|b| {
            (panel - b as f64).abs() < (panel - at_shown.bare_instability as f64).abs()
        });
        let pick = |v: &mod_mining::ScannerValues| {
            if beam {
                v.beam_instability.unwrap_or(f32::NAN) as f64
            } else {
                v.bare_instability as f64
            }
        };
        // The unseen digits: each shown row hides 0..STEP, the inert row too,
        // and all rows add up to 100, so the shown rows' hidden parts add up
        // to `gap - (inert's hidden part)`, anywhere in gap-STEP..gap. The
        // model's instability is a ratio of two linear forms in them, so its
        // extremes sit on corners: every row but one at 0 or STEP, the last
        // one taking up what one of the two sums leaves.
        const STEP: f64 = 0.01;
        let gap = 100.0 - inert_shown - shown.iter().map(|s| s.1).sum::<f64>();
        let n = shown.len();
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        let mut corners = 0;
        for free in 0..n {
            for bits in 0..(1u32 << (n - 1)) {
                for total in [gap, gap - STEP] {
                    let mut hidden = vec![0.0; n];
                    let mut bit = 0;
                    for (i, h) in hidden.iter_mut().enumerate() {
                        if i != free {
                            *h = if bits >> bit & 1 == 1 { STEP } else { 0.0 };
                            bit += 1;
                        }
                    }
                    let rest = total - hidden.iter().sum::<f64>();
                    if !(-1e-6..=STEP + 1e-6).contains(&rest) {
                        continue;
                    }
                    hidden[free] = rest.clamp(0.0, STEP);
                    for m in [mass, mass + 1.0] {
                        if let Ok(v) =
                            scanner_values(&catalog, loadout.as_ref(), &rock_at(&hidden, m))
                        {
                            let i = pick(&v);
                            lo = lo.min(i);
                            hi = hi.max(i);
                            corners += 1;
                        }
                    }
                }
            }
        }
        let model = pick(&at_shown);
        // The shown instability is truncated too: the true one is in
        // panel..panel+0.01. 0.0005 for f32 arithmetic.
        let inside = corners > 0 && lo < panel + 0.01 + 0.0005 && hi >= panel - 0.0005;
        if !inside {
            outside += 1;
        }
        println!(
            "{} {:6} {} | {:7.2} {:8.3} {:+.3} | {:8.3}..{:8.3} | {} {} | res {} model {} | {}",
            r["time"].as_str().unwrap_or(""),
            mass,
            if beam { "beam" } else { "bare" },
            panel,
            model,
            panel - model,
            lo,
            hi,
            if (panel - model).abs() <= 0.011 {
                "old-check ok "
            } else {
                "old-check REFUSED"
            },
            if inside { "in range" } else { "OUTSIDE" },
            r["res"],
            if beam {
                at_shown.beam_resistance_pct.unwrap_or(f32::NAN)
            } else {
                at_shown.bare_resistance_pct
            },
            desc.join("; ")
        );
    }
    println!("{outside} rocks outside the range");
}

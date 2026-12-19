//! The laser plan and its rating on the playtest's rocks (2026-12-09, a
//! Golem: Pitman, Focus III + Rieger-C3, no gadget): the plan's rows as the
//! plate shows them, and how the simulated player does flying them. Each
//! argument rates a changed plan beside the guide's:
//!
//! - `keep+N`: the rise setting N throttle points higher;
//! - `waves`: no plan, the wave arithmetic per point over the balance;
//! - `old`: the plan as it was before that playtest (a ladder of 10 % steps,
//!   the rise setting on the first step over the balance);
//! - `full=C`: full power up to charge C %, then the climb limit;
//! - `nofull`: the climb limit all the way;
//! - `open=T`: the climb at T % all the way to the window (no full-power row);
//! - `ladder=T,C;T,C`: climb rows instead of the guide's, throttle % up to
//!   charge % each (after the full-power row).
//!
//! Changes joined with `/` apply together (`nofull/keep+-2`).
//!
//! ```bash
//! STARLUME_REAL_P4K="C:\Games\StarCitizen\LIVE\Data.p4k" PLAN_PROBE_RUNS=400 \
//!   cargo run -p mod-mining --example plan_probe -- keep+1 keep+2 open=20
//! ```

use mod_mining::player::{Environment, Plan, STEP, beam_off, rate};
use mod_mining::{Catalog, throttle_guide};
use svc_data::mining::{Entry, Laser, ModifiedRock, Rock, Setup, SimConfig, Timeline};
use svc_data::{DataService, InstallRef};

/// The mass (t) and the rock's rows (ore, share, quality); the rest is
/// inert.
type Case = (f32, &'static [(&'static str, f32, u16)]);

/// band_probe's and danger_probe's laranite: a narrower window.
const LARANITE: &[(&str, f32, u16)] = &[
    ("Laranite", 0.0727, 510),
    ("Laranite", 0.7305, 298),
    ("Tungsten", 0.0706, 530),
];

/// The playtest's iron rocks and a few of the same make around them, then
/// the laranite.
const CASES: &[Case] = &[
    (833.0, &[("Iron", 0.30, 500), ("Iron", 0.30, 325)]),
    (1403.0, &[("Iron", 0.30, 500), ("Iron", 0.30, 325)]),
    (1831.0, &[("Iron", 0.3577, 664), ("Iron", 0.2239, 325)]),
    (2300.0, &[("Iron", 0.30, 500), ("Iron", 0.30, 325)]),
    (2800.0, &[("Iron", 0.30, 500), ("Iron", 0.30, 325)]),
    (3500.0, &[("Iron", 0.30, 500), ("Iron", 0.30, 325)]),
    (4500.0, &[("Iron", 0.30, 500), ("Iron", 0.30, 325)]),
    (5500.0, &[("Iron", 0.30, 500), ("Iron", 0.30, 325)]),
    (7000.0, &[("Iron", 0.30, 500), ("Iron", 0.30, 325)]),
    (9351.0, &[("Iron", 0.1062, 874), ("Iron", 0.6019, 325)]),
    (10782.0, &[("Iron", 0.30, 500), ("Iron", 0.30, 325)]),
    (11153.0, &[("Iron", 0.1362, 710), ("Iron", 0.8368, 325)]),
    (16000.0, &[("Iron", 0.30, 500), ("Iron", 0.30, 325)]),
    (24384.0, &[("Iron", 0.1457, 500), ("Iron", 0.5669, 325)]),
    (1500.0, LARANITE),
    (2000.0, LARANITE),
    (3000.0, LARANITE),
    (4000.0, LARANITE),
    (5000.0, LARANITE),
    (6393.0, LARANITE),
    (7000.0, LARANITE),
    (9000.0, LARANITE),
];

fn main() {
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
    let rs = &catalog.ruleset;
    let element = |n: &str| {
        catalog
            .element_names
            .iter()
            .find(|e| e.name.contains(n))
            .expect(n)
            .value
    };
    let pitman = catalog
        .lasers
        .iter()
        .find(|l| l.name.contains("Pitman"))
        .expect("Pitman");
    let module = |n: &str| {
        catalog
            .modules
            .iter()
            .find(|m| m.name.contains(n))
            .expect(n)
            .value
            .clone()
    };
    let mut laser = Laser::new(pitman.value.stats.clone());
    laser.modules = vec![module("Focus III"), module("Rieger-C3")];
    let mut setup = Setup {
        lasers: vec![laser],
        gadgets: vec![],
        activations: vec![],
    };
    let runs: u32 = std::env::var("PLAN_PROBE_RUNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(mod_mining::solve::SIM_RUNS);
    let variants: Vec<String> = std::env::args().skip(1).collect();

    // PLAN_PROBE_MASS="1831,2800": only these rocks.
    let only: Option<Vec<f32>> = std::env::var("PLAN_PROBE_MASS")
        .ok()
        .map(|v| v.split(',').filter_map(|m| m.trim().parse().ok()).collect());
    // PLAN_PROBE_DISTANCE=41: the beam's distance, m (0: in range).
    // PLAN_PROBE_SURFACE=1: the rock on a surface (the ship hovers).
    let distance: f32 = std::env::var("PLAN_PROBE_DISTANCE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0);
    for l in &mut setup.lasers {
        l.distance_m = distance;
    }
    let environment = if std::env::var("PLAN_PROBE_SURFACE").is_ok() {
        Environment::Surface
    } else {
        Environment::Space
    };
    for (mass, rows) in CASES {
        let ore = rows[0].0;
        if only.as_ref().is_some_and(|o| !o.contains(mass)) {
            continue;
        }
        let entries: Vec<Entry> = rows
            .iter()
            .map(|&(ore, fraction, quality)| Entry {
                element: element(ore),
                fraction,
                quality: Some(quality),
            })
            .collect();
        let rock = Rock::from_mass(rs, &catalog.elements, &entries, *mass).expect("rock");
        let m = ModifiedRock::new(rs, &rock, &setup);
        let off = beam_off(rs, &rock, &setup);
        let g = throttle_guide(&m, &off, rs);
        let pct = |v: f32| (v * 1000.0).round() / 10.0;
        println!(
            "{ore} {mass:.0} t  resistance {:.1} %  instability {:.1}  window {}-{} %  balance {:?}  minimum {} %  safe climb {:?}  margin {:?}{}",
            m.resistance * 100.0,
            m.instability,
            pct(g.window_low),
            pct(g.window_high),
            g.balance.map(pct),
            pct(g.throttle_minimum),
            g.safe_climb.map(pct),
            g.keep_margin.map(pct),
            g.climb_at_minimum.map_or(String::new(), |c| format!(
                "  TOO MUCH POWER: {:.2} %/s at the minimum, {:.0} s to the window",
                c * 100.0,
                g.window_low / c
            )),
        );
        let plan = Plan::from_guide(&g).in_environment(environment);
        let line = |name: &str, p: &Plan| {
            let d = rate(
                &Timeline::from(m.clone()),
                rs,
                p,
                &catalog.rock_shapes,
                &SimConfig::default(),
                runs,
            )
            .difficulty;
            // lowest charge first, as the plate lists them
            let climb: Vec<String> = p
                .climb
                .iter()
                .rev()
                .map(|(until, t)| format!("{:.0} % to {:.1}", t * 100.0, until * 100.0))
                .collect();
            println!(
                "  {name:<14} clean {:>3.0}  over {:>3.0}  timed out {:>3.0}  median {:>4}  in window {:>3.0} %   climb [{}]  {}",
                d.controlled * 100.0,
                d.overcharged * 100.0,
                d.timed_out * 100.0,
                d.median_time_s.map_or("-".into(), |t| format!("{t:.0} s")),
                d.in_window * 100.0,
                climb.join(", "),
                if p.pulse {
                    format!("pulse at {:.0} %", p.minimum * 100.0)
                } else {
                    format!(
                        "keep {:.0} / {:.0} %",
                        p.keep_low * 100.0,
                        p.keep_high * 100.0
                    )
                },
            );
        };
        line("guide", &plan);
        'variants: for v in &variants {
            let mut p = plan.clone();
            if v == "waves" {
                // What the full-power row has to outlast: a usual wave there.
                println!(
                    "    full power: rise {:.2} %/s, usual wave {:.1} %, big wave {:.1} %",
                    m.net_rate(rs, 1.0) * 100.0,
                    mod_mining::guide::wave_lift(&m, rs, 1.0).1 * 100.0,
                    g.peak_jump_full * 100.0,
                );
                // The rise setting's arithmetic: per point over the balance,
                // the mean rise and what a usual and a big wave lift.
                let Some(b) = g.balance.filter(|_| !g.too_much_power) else {
                    continue;
                };
                let first = (b * 100.0).ceil() as i32;
                for point in first..first + 7 {
                    let t = point as f32 / 100.0;
                    let (big, usual) = mod_mining::guide::wave_lift(&m, rs, t);
                    println!(
                        "    {point} %: rise {:.3} %/s, usual wave {:.2} %, big wave {:.2} %  (half window {:.2} %)",
                        m.net_rate(rs, t) * 100.0,
                        usual * 100.0,
                        big * 100.0,
                        m.window.size() * 50.0,
                    );
                }
                continue;
            }
            // several changes at once: `nofull/keep+-2`
            for part in v.split('/') {
                if let Some(n) = part.strip_prefix("keep+") {
                    if p.pulse {
                        continue 'variants;
                    }
                    let n: f32 = n.parse().expect("keep+N");
                    p.keep_low = (p.keep_low + n / 100.0).min(1.0);
                } else if let Some(t) = part.strip_prefix("open=") {
                    let t: f32 = t.parse().expect("open=T");
                    p.climb = vec![(g.window_low, (t / 100.0).max(p.minimum))];
                } else if part == "old" {
                    // The plan before the playtest of 2026-12-09: full power
                    // while a maximum peak stays under the window's top, a
                    // ladder of 10 % steps down to the climb limit, and the
                    // rise setting on the first step over the balance. (With
                    // too much power the climb limit itself was another.)
                    let Some(b) = g.balance.filter(|_| !g.too_much_power) else {
                        continue 'variants;
                    };
                    let big = |t: f32| mod_mining::guide::wave_lift(&m, rs, t).0;
                    let full = Some(g.window_high - big(1.0))
                        .filter(|c| *c > 0.0)
                        .map(|c| c.min(g.window_low));
                    p.climb.truncate(1);
                    for n in 1..10 {
                        let t = n as f32 / 10.0;
                        let until = g.window_high - big(t);
                        if t > p.climb[0].1 && until > full.unwrap_or(0.0) && until < g.window_low {
                            p.climb.push((until, t));
                        }
                    }
                    p.climb.extend(full.map(|c| (c, 1.0)));
                    p.keep_low = ((b / STEP + 1e-2).ceil() * STEP).min(1.0);
                } else if let Some(c) = part.strip_prefix("full=") {
                    let c: f32 = c.parse().expect("full=C");
                    p.climb.truncate(1);
                    p.climb.push((c / 100.0, 1.0));
                } else if part == "nofull" {
                    // the climb limit all the way, no full-power row
                    p.climb.truncate(1);
                } else if let Some(rungs) = part.strip_prefix("ladder=") {
                    let full = p.climb.last().copied().filter(|(_, t)| *t >= 1.0);
                    let mut climb: Vec<(f32, f32)> = rungs
                        .split(';')
                        .map(|r| {
                            let (t, c) = r.split_once(',').expect("T,C");
                            let (t, c): (f32, f32) = (t.parse().expect("T"), c.parse().expect("C"));
                            (c / 100.0, t / 100.0)
                        })
                        .collect();
                    climb.sort_by(|a, b| b.0.total_cmp(&a.0));
                    climb.extend(full);
                    p.climb = climb;
                } else {
                    panic!("unknown variant {part}");
                }
            }
            line(v, &p);
        }
    }
}

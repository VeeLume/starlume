//! Ignored-by-default smoke test against a real Star Citizen install.
//!
//! Verifies on live data what the unit tests can't: that the `jurisdiction`
//! pool is actually populated under svc-data's feature set (the legality
//! index depends on it), that the weapons cook materializes real entities,
//! and that mission loc keys / crimestat flags come out non-trivial.
//!
//! Run (dev machine only):
//! ```text
//! STARLUME_REAL_P4K="C:\Games\StarCitizen\LIVE\Data.p4k" \
//!   cargo test -p svc-data --test real_sc_data -- --ignored --nocapture
//! ```
//!
//! (Not named `real_install` — an exe with "install" in its name trips
//! Windows' installer-elevation heuristic, os error 740. Same bug that
//! renamed svc-install → svc-discovery.)
//!
//! Caches under `%TEMP%\starlume-svcdata-real-test` so re-runs skip the p4k
//! read (tier 2). The processed snapshot is deleted before each run so the
//! current cook code always executes (a cached `foundations.cook` from a
//! previous run of the *same* rev would otherwise short-circuit it).

use svc_data::{CrimestatRisk, DataService, InstallRef, LegalityKind, LootAt, RecordCollection};

/// The known single files read the same through a cooked asset index as
/// through a full open. Point `STARLUME_REAL_INDEX` at a cook's `assets.index`.
#[test]
#[ignore = "needs a real Data.p4k and its assets.index"]
fn known_files_read_through_the_index() {
    let p4k = std::env::var("STARLUME_REAL_P4K").expect("set STARLUME_REAL_P4K");
    let index = std::env::var("STARLUME_REAL_INDEX").expect("set STARLUME_REAL_INDEX");
    let (p4k, index) = (std::path::Path::new(&p4k), std::path::Path::new(&index));
    assert!(index.exists(), "no index at {}", index.display());
    for path in [svc_data::BASE_GLOBAL_INI, svc_data::HUD_FONTS] {
        let started = std::time::Instant::now();
        let indexed = svc_data::read_p4k_file(p4k, Some(index), path).expect("indexed read");
        let indexed_took = started.elapsed();
        let started = std::time::Instant::now();
        let full = svc_data::read_p4k_file(p4k, None, path).expect("full read");
        eprintln!(
            "{path}: {} bytes, indexed {indexed_took:?}, full open {:?}",
            full.len(),
            started.elapsed()
        );
        assert_eq!(indexed, full, "{path} differs through the index");
    }
}

#[test]
#[ignore = "needs a real Data.p4k — set STARLUME_REAL_P4K"]
fn cook_from_real_install() {
    let p4k =
        std::env::var("STARLUME_REAL_P4K").expect("set STARLUME_REAL_P4K to a real Data.p4k path");
    let cache_root = std::env::temp_dir().join("starlume-svcdata-real-test");
    // A patched p4k is another build: an extract snapshot of the last one
    // beside today's archive mixes two games.
    let patched = std::fs::metadata(&p4k)
        .and_then(|m| m.modified())
        .expect("read the p4k's date")
        .duration_since(std::time::UNIX_EPOCH)
        .expect("a date after 1970")
        .as_secs();
    let build_id = format!("real-test-{patched}");
    // Force the cook to run: drop the processed snapshot, keep the extract
    // snapshot (tier 2 — skips the p4k read on re-runs).
    let _ = std::fs::remove_file(
        cache_root
            .join("builds")
            .join(&build_id)
            .join("foundations.cook"),
    );

    let install = InstallRef {
        channel_key: "real-test".into(),
        p4k_path: p4k.into(),
        build_id,
        version: "real-test".into(),
    };

    let service = DataService::new(cache_root);
    let cooked = service
        .load(&install, |stage| eprintln!("stage: {stage:?}"))
        .expect("load real install");

    // ── The star map (Map) ─────────────────────────────────────────────
    let stars = cooked.star_map();
    let map = &stars.map;
    for s in &map.systems {
        eprintln!(
            "{}: {} bodies, {} places",
            s.name,
            s.bodies.len(),
            s.places.len()
        );
        assert!(
            !s.bodies.is_empty() && !s.places.is_empty(),
            "{} is empty",
            s.name
        );
    }
    assert!(map.systems.len() >= 3 && map.systems[0].name == "Stanton");
    let places: Vec<_> = map.systems.iter().flat_map(|s| &s.places).collect();
    for kind in [
        svc_maps::StarKind::City,
        svc_maps::StarKind::Station,
        svc_maps::StarKind::Gateway,
        svc_maps::StarKind::Rock,
        svc_maps::StarKind::Outpost,
        svc_maps::StarKind::Array,
    ] {
        let n = places.iter().filter(|p| p.kind == kind).count();
        eprintln!("{kind:?}: {n}");
        assert!(n >= 5, "only {n} of {kind:?}");
    }
    assert!(places.iter().filter(|p| p.refinery).count() >= 10);
    assert_eq!(map.links.len(), 6, "three systems, joined both ways");
    // Every floor plan can be reached from its place; the Extraction Station
    // is the one the star map does not show.
    let lost: Vec<_> = svc_maps::SITES
        .iter()
        .map(|s| s.id)
        .filter(|id| !places.iter().any(|p| p.maps.iter().any(|m| m == id)))
        .collect();
    assert_eq!(lost, ["qv-extraction"]);

    // ── Loot (Plans' Looting, sc-loot) ─────────────────────────────────
    let loot = service
        .loot(&install)
        .expect("the cook writes the loot index");
    let mut busiest: std::collections::HashMap<u32, usize> = Default::default();
    for drops in loot.items.values() {
        for d in drops {
            for LootAt { place: p, .. } in &d.places {
                *busiest.entry(*p).or_default() += 1;
            }
        }
    }
    let mut busiest: Vec<_> = busiest.into_iter().collect();
    busiest.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    eprintln!(
        "loot: {} items, {} places; most drops at: {}",
        loot.items.len(),
        loot.places.len(),
        busiest
            .iter()
            .take(8)
            .map(|(p, n)| format!("{} ({n})", loot.place(*p).name))
            .collect::<Vec<_>>()
            .join(", ")
    );
    // How widely one item spreads: loot reaches its outpost.
    let mut spread: Vec<usize> = loot
        .items
        .values()
        .map(|drops| {
            let at: std::collections::HashSet<u32> = drops
                .iter()
                .flat_map(|d| d.places.iter().map(|p| p.place))
                .collect();
            at.len()
        })
        .collect();
    spread.sort_unstable();
    eprintln!(
        "loot: places per item: median {}, most {}",
        spread[spread.len() / 2],
        spread[spread.len() - 1]
    );
    let nyx = loot.places.iter().position(|p| p.name == "Nyx I");
    eprintln!(
        "loot: Nyx I on {} items",
        loot.items
            .values()
            .filter(|d| d
                .iter()
                .any(|d| d.places.iter().any(|p| Some(p.place as usize) == nyx)))
            .count()
    );
    assert!(
        loot.items.len() > 100,
        "items that drop somewhere on the map"
    );
    assert!(loot.places.len() > 20, "named places with loot");
    for drops in loot.items.values() {
        let named: usize = drops.iter().map(|d| d.places.len()).sum();
        let distinct: std::collections::HashSet<(Option<u32>, u32)> = drops
            .iter()
            .flat_map(|d| d.places.iter().map(|p| (d.container, p.place)))
            .collect();
        assert!(
            named > 0 && named == distinct.len(),
            "each place once per container"
        );
    }
    // What the containers look like: the Items page draws them.
    let mut met: std::collections::HashMap<u32, usize> = Default::default();
    for d in loot.items.values().flatten() {
        if let Some(c) = d.container {
            *met.entry(c).or_default() += 1;
        }
    }
    for (i, c) in loot.containers.iter().enumerate() {
        assert!(
            c.body || c.name().is_some(),
            "every box has a name: {:?}",
            c.look.as_ref().map(|l| &l.scene.root.pieces)
        );
        let pieces: Vec<_> = c
            .look
            .iter()
            .flat_map(|l| &l.scene.root.pieces)
            .map(|p| p.geometry.as_str())
            .collect();
        let hung = c
            .look
            .as_ref()
            .map_or(0, |l| l.scene.root.attachments.len());
        eprintln!(
            "container {i}: {:?} body {} on {} drops, {pieces:?} + {hung}, record {}",
            c.name(),
            c.body,
            met.get(&(i as u32)).unwrap_or(&0),
            cooked
                .holotable
                .paths
                .as_ref()
                .and_then(|p| p.get(&c.guid))
                .map_or("?", |p| p.name.as_str())
        );
    }

    // ── Ships missions spawn (the Items page) ─────────────────────────
    let spawned = service
        .mission_ships(&install)
        .expect("the cook writes the mission ships");
    let items = cooked.holotable.items.as_ref().unwrap();
    let mut kinds: std::collections::BTreeMap<&str, (std::collections::HashSet<&str>, usize)> =
        Default::default();
    for ship in &spawned.ships {
        for (part, _) in &ship.parts {
            let item = items.get(&part.parse().unwrap()).expect("a known part");
            let kind = kinds.entry(item.item_type.as_dcb_str()).or_default();
            kind.0.insert(part);
            kind.1 += 1;
        }
    }
    eprintln!(
        "mission ships: {} ships, {} missions; parts by kind (distinct, over ships): {:?}",
        spawned.ships.len(),
        spawned.missions.len(),
        kinds
            .iter()
            .map(|(k, (d, n))| (*k, d.len(), *n))
            .collect::<Vec<_>>()
    );
    for ship in spawned
        .ships
        .iter()
        .filter(|s| s.name.contains("Cutlass Black"))
    {
        eprintln!(
            "  {} ({:?}): {} loadouts, {} parts, {} missions",
            ship.name,
            ship.role,
            ship.loadouts,
            ship.parts.len(),
            ship.missions.len()
        );
    }
    assert!(spawned.ships.len() > 50, "missions spawn many ships");
    let known: std::collections::HashSet<&str> = cooked
        .missions
        .iter()
        .map(|m| m.mission_id.as_str())
        .collect();
    assert!(
        spawned.missions.iter().all(|m| known.contains(m.as_str())),
        "every mission is a catalog entry"
    );
    assert!(spawned.ships.iter().all(|s| !s.missions.is_empty()
        && !s.parts.is_empty()
        && s.parts.iter().all(|(_, n)| (1..=s.loadouts).contains(n))));

    // ── Mission minutes (Plans' earn steps, CIG's time_to_complete) ────
    let blueprints = service
        .blueprints(&install)
        .expect("the cook writes blueprints");
    let granting: std::collections::HashSet<&str> = blueprints
        .blueprints
        .iter()
        .flat_map(|b| b.granted_by.iter().map(|g| g.mission_id.as_str()))
        .collect();
    let mut minutes: Vec<f32> = cooked
        .missions
        .iter()
        .filter(|m| granting.contains(m.mission_id.as_str()))
        .map(|m| m.payout.time_to_complete)
        .filter(|t| *t > 0.0)
        .collect();
    minutes.sort_by(f32::total_cmp);
    eprintln!(
        "mission minutes: {} of {} granting missions have one; min {:?}, median {:?}, max {:?}",
        minutes.len(),
        granting.len(),
        minutes.first(),
        minutes.get(minutes.len() / 2),
        minutes.last()
    );
    assert!(!minutes.is_empty(), "granting missions carry CIG's minutes");

    // ── Chain gates (Contracts' "N runs of any of these") ──────────────
    let gated: Vec<_> = cooked
        .missions
        .iter()
        .filter(|m| !m.chain_gates.is_empty())
        .collect();
    let mut counts: std::collections::BTreeMap<u32, usize> = Default::default();
    for m in &gated {
        for g in &m.chain_gates {
            *counts.entry(g.need).or_default() += 1;
        }
    }
    eprintln!(
        "chain gates: {} gated missions, gates by need: {counts:?}",
        gated.len()
    );
    for m in gated.iter().filter(|m| {
        m.chain_gates.iter().any(|g| g.need > 1)
            || m.contracts.iter().any(|c| c.contains("Foxwell"))
    }) {
        for g in &m.chain_gates {
            eprintln!(
                "  {:?} ({}): {} points from [{}] tags {:?}",
                m.title,
                m.contracts.first().map_or("", String::as_str),
                g.need,
                g.missions
                    .iter()
                    .map(|r| format!(
                        "{} +{}",
                        r.title.clone().unwrap_or_else(|| r.mission_id.clone()),
                        r.adds
                    ))
                    .collect::<Vec<_>>()
                    .join(" | "),
                g.tags
            );
        }
    }
    assert!(
        gated
            .iter()
            .flat_map(|m| &m.chain_gates)
            .flat_map(|g| &g.missions)
            .all(|r| r.adds > 0),
        "every gate's mission adds points (sc-holotable v0.58.2 grant counts)"
    );
    assert!(
        gated.iter().all(|m| m.chain_required.len()
            >= m.chain_gates
                .iter()
                .map(|g| g.missions.len())
                .max()
                .unwrap_or(0)),
        "every gate's missions are in the flat chain list"
    );

    // ── Travel graph (Plans' trips, sc-travel) ─────────────────────────
    let travel = &cooked.ships.travel;
    eprintln!(
        "travel: {} places, {} bodies, {} jump links, tunnel {}",
        travel.waypoints().len(),
        travel.bodies().len(),
        travel.links().len(),
        travel.tunnel().is_some()
    );
    assert!(
        travel.waypoints().len() > 500,
        "the places quantum travel goes"
    );
    assert!(travel.bodies().len() > 20, "planets and moons");
    assert!(
        travel.links().len() >= 4,
        "Stanton-Pyro and Pyro-Nyx, both ways"
    );

    // ── Legality (the jurisdiction-pool spike) ─────────────────────────
    let drugs = cooked
        .legality
        .iter()
        .filter(|e| e.kind == LegalityKind::Drug)
        .count();
    let contraband = cooked.legality.len() - drugs;
    eprintln!(
        "legality: {} entries ({drugs} drugs, {contraband} contraband)",
        cooked.legality.len()
    );
    for e in cooked.legality.iter().take(5) {
        eprintln!(
            "  {:?} {} → {} (illegal in {} jurisdictions)",
            e.kind,
            e.record_name,
            e.name_key,
            e.jurisdictions.len()
        );
    }
    assert!(
        drugs >= 3,
        "expected several controlled substances (WiDoW, E'tam, …); jurisdiction pool empty?"
    );
    assert!(contraband >= 1, "expected at least one prohibited good");
    assert!(
        cooked
            .legality
            .iter()
            .all(|e| !e.name_key.is_empty() && !e.jurisdictions.is_empty())
    );

    // ── Weapons ────────────────────────────────────────────────────────
    let w = &cooked.weapons;
    let tracked = w.missiles.iter().filter(|m| m.tracking.is_some()).count();
    eprintln!(
        "weapons: {} ship weapons, {} missiles ({} with tracking)",
        w.ship_weapons.len(),
        w.missiles.len(),
        tracked
    );
    assert!(w.ship_weapons.len() > 100, "ship-weapon cook came up short");
    // 4.8 LIVE materializes 45 distinct missiles/torpedoes.
    assert!(w.missiles.len() > 20, "missile cook came up short");
    assert!(tracked > 0, "no guided missiles materialized");
    assert!(
        w.ship_weapons
            .iter()
            .any(|s| s.damage.is_some() && s.name_key.is_some()),
        "no ship weapon with damage + loc key"
    );

    // ── Mission loc keys + facts ───────────────────────────────────────
    let with_title_key = cooked
        .missions
        .iter()
        .filter(|m| m.title_key.is_some())
        .count();
    let risky = cooked
        .missions
        .iter()
        .filter(|m| m.facts.crimestat != CrimestatRisk::None)
        .count();
    eprintln!(
        "missions: {} entries, {} with title_key, {} with crimestat risk",
        cooked.missions.len(),
        with_title_key,
        risky
    );
    assert!(with_title_key > 0, "no mission retained its title key");
    assert!(
        risky > 0,
        "no mission classified as crimestat-risky (DontHarm walk broken?)"
    );

    // ── Event points ───────────────────────────────────────────────────
    // Present only while an event's contracts are in the data; when there
    // are any, each must carry an overall ladder with tiers.
    let events: Vec<_> = cooked
        .missions
        .iter()
        .flat_map(|m| m.event_rewards.iter().map(move |e| (m, e)))
        .collect();
    eprintln!("event points: {} mission entries", events.len());
    for (m, e) in events.iter().take(5) {
        eprintln!(
            "  {} [{}] {:?}",
            m.title.as_deref().unwrap_or(&m.debug_name),
            e.event,
            e.ladders
                .iter()
                .map(|l| (
                    l.name.as_deref().unwrap_or("Overall"),
                    l.points,
                    l.split_for_party
                ))
                .collect::<Vec<_>>()
        );
    }
    for (m, e) in &events {
        let overall = e.ladders.first().expect("event reward without ladders");
        assert!(
            overall.name.is_none() && !overall.tiers.is_empty(),
            "{}: overall ladder missing or without tiers",
            m.debug_name
        );
        assert!(
            e.ladders[1..].iter().all(|l| !l.split_for_party),
            "{}: a category ladder claims to split",
            m.debug_name
        );
    }
}

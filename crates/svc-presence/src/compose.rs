//! A moment of play, and what the profile shows of it (decision 01a2085d,
//! board "Discord Rich Presence" on the Starlume Design canvas):
//!
//! - **Details** says what: "On foot", the ship's name ("Galaxy"), or a
//!   contract as its type and who gives it ("Mercenary for Headhunters").
//! - **State** says where, at the level the user shares: the exact place,
//!   only the system, or nothing, and then the contract's progress instead.
//!   In a ship the telemetry adds how: "Stanton, in space", "Yela, landed".
//! - **The large image** is the ship: its store picture by URL, its name on
//!   hover. No ship: the Starlume mark.
//! - **The small image** is the app's own tile for what you are doing: the
//!   contract type's (as Contracts' catalog draws it) while a contract
//!   shows, else the ship's career (as Ships draws it), else none. Its
//!   hover holds the contract (title, objective, progress), or the seat
//!   and the career ("Gunner, Combat"). It never repeats a line.
//! - **The timer** counts from the contract's start while one shows, else
//!   from the session's start (Discord shows elapsed time anyway; sending
//!   the start keeps it right across a Starlume restart).
//!
//! The caller resolves every name (catalogs, the ship store); this module
//! only picks and shortens. A [`Moment`] reads from JSON, so the `presence`
//! example can send hand-written ones.

use serde::{Deserialize, Serialize};

use crate::activity::{Activity, Assets, Button, LINE_MAX, Timestamps, cut};

/// Discord's limit for a hover text.
const HOVER_MAX: usize = 128;

/// The asset keys uploaded to the Discord application (`art/`): the mark,
/// and the app's tiles. Keep the tables in step with Contracts' `CATEGORY`
/// (src/lib/modules/contracts/Catalog.svelte), Ships' `LOOKS`
/// (src/lib/modules/ships/careers.ts) and `art/make.mjs`.
pub mod asset {
    pub const MARK: &str = "starlume";

    /// The tile of a contract type, by the catalog's name ("Mercenary",
    /// "Hauling - Stellar"); `contract` when the app has none for it.
    pub fn contract(kind: Option<&str>) -> &'static str {
        match kind.map(str::trim) {
            Some("Mercenary") => "contract_mercenary",
            Some("Bounty Hunter") => "contract_bounty_hunter",
            Some("Delivery") => "contract_delivery",
            Some(k) if k == "Hauling" || k.starts_with("Hauling - ") => "contract_hauling",
            Some("Refueling") => "contract_refueling",
            Some("Collection") => "contract_collection",
            Some("Investigation") => "contract_investigation",
            Some("Maintenance") => "contract_maintenance",
            Some("Salvage") => "contract_salvage",
            Some("Racing") => "contract_racing",
            Some("Priority") => "contract_priority",
            Some("Appointment") => "contract_appointment",
            Some("Service Beacons") => "contract_service_beacons",
            _ => "contract",
        }
    }

    /// The tile of a ship career ("Combat", "Multi-Role"); `career` when
    /// the app has none for it.
    pub fn career(career: Option<&str>) -> &'static str {
        match career.map(str::trim) {
            Some("Combat" | "Snub Fighter") => "career_combat",
            Some("Gunship") => "career_gunship",
            Some("Transporter" | "Transport") => "career_transport",
            Some("Exploration") => "career_exploration",
            Some("Industrial") => "career_industrial",
            Some("Support") => "career_support",
            Some("Competition") => "career_competition",
            Some("Multi-Role") => "career_multi_role",
            Some("Starter") => "career_starter",
            Some("Ground") => "career_ground",
            _ => "career",
        }
    }
}

/// Where the "Get Starlume" button goes.
pub const STARLUME_URL: &str = "https://github.com/VeeLume/starlume/releases/latest";

/// What the user lets the profile show (Settings › Discord).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Share {
    pub place: PlaceLevel,
    /// The ship's picture and name.
    pub ship: bool,
    /// The contract's type and faction, and its title and progress on
    /// hover.
    pub contracts: bool,
    /// The "Get Starlume" button.
    pub button: bool,
}

impl Default for Share {
    fn default() -> Self {
        Share {
            place: PlaceLevel::System,
            ship: true,
            contracts: true,
            button: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum PlaceLevel {
    /// The station, moon or quantum target.
    Exact,
    /// Only the system: Stanton, Pyro, Nyx.
    #[default]
    System,
    /// No place; State shows progress.
    Off,
}

/// One moment of play, names resolved.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Moment {
    pub doing: Doing,
    /// Where you are; in quantum travel, where you are going.
    pub place: Option<Place>,
    /// The ship you are in.
    pub ship: Option<Ship>,
    /// The contract to show: the newest one still running.
    pub contract: Option<Contract>,
    /// When the game session started, Unix seconds.
    pub session_start: Option<i64>,
    /// The seat or the suit, by the telemetry; `None` without it.
    pub role: Option<Role>,
    /// How the ship flies, by the telemetry; `None` without it.
    pub flight: Option<Flight>,
}

/// What you physically are, as the telemetry says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Pilot,
    Gunner,
    Crew,
    /// Floating outside, in a suit.
    Eva,
}

/// Where a ship is, as the telemetry says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Flight {
    Landed,
    /// Inside a body's atmosphere shell, off the ground.
    Atmosphere,
    Space,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Doing {
    /// The game runs, no shard joined yet.
    #[default]
    Loading,
    OnFoot,
    Flying,
    Quantum,
    Mining,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    /// "Levski, Nyx", "Yela", "Onyx Facility, Lyria". Empty: a place the
    /// game data does not name, or one left for somewhere unknown; the
    /// system stands in at the exact level too.
    pub exact: String,
    /// "Nyx", "Stanton".
    pub system: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ship {
    /// The full name, for the hover: "RSI Galaxy".
    pub name: String,
    /// The name in a sentence: "Galaxy".
    pub short: String,
    /// Its ship store picture, an https URL.
    pub picture: Option<String>,
    /// Its career, as Ships names it: "Combat", "Multi-Role".
    pub career: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Contract {
    /// The catalog's type: "Mercenary", "Hauling - Stellar".
    pub kind: Option<String>,
    /// Who gives it: "Headhunters".
    pub faction: Option<String>,
    /// As the game titles it, without our tags.
    pub title: String,
    /// The current objective. It can name a place ("Go to Onyx Facility
    /// S3A4"), so it only goes out when the exact place does.
    pub objective: Option<String>,
    /// Progress that names no place: "7 contracts done".
    pub progress: Option<String>,
    /// When it was taken, Unix seconds.
    pub started: Option<i64>,
}

/// What the profile shows of `moment`, as `share` allows.
pub fn compose(moment: &Moment, share: &Share) -> Activity {
    let contract = moment.contract.as_ref().filter(|_| share.contracts);
    let ship = moment.ship.as_ref().filter(|_| share.ship);
    let exact = share.place == PlaceLevel::Exact;

    let details = match contract {
        Some(c) => contract_line(c),
        None => doing_line(moment.doing, ship, moment.role),
    };
    // How the ship flies belongs to where it is; a quantum trip says where to.
    let how = moment
        .flight
        .filter(|_| moment.doing == Doing::Flying)
        .map(|f| match f {
            Flight::Landed => "landed",
            Flight::Atmosphere => "in atmosphere",
            Flight::Space => "in space",
        });

    let state = match (share.place, &moment.place) {
        (PlaceLevel::Off, _) => contract.and_then(|c| c.progress.clone()),
        (_, None) => None,
        // An empty exact name is a place the game data does not name (a
        // mission beacon), or one left for somewhere unknown: only its
        // system is known.
        (PlaceLevel::Exact, Some(p)) if !p.exact.is_empty() && moment.doing == Doing::Quantum => {
            Some(format!("To {}", p.exact))
        }
        (PlaceLevel::Exact, Some(p)) if !p.exact.is_empty() => Some(with_how(&p.exact, how)),
        (PlaceLevel::Exact | PlaceLevel::System, Some(p)) => Some(with_how(&p.system, how)),
    };

    let (large_image, large_text) = match ship {
        Some(s) => (
            s.picture.clone().unwrap_or_else(|| asset::MARK.into()),
            s.name.clone(),
        ),
        None => (asset::MARK.into(), "Starlume".into()),
    };

    let seat = moment.role.and_then(|r| match r {
        Role::Pilot => Some("Pilot"),
        Role::Gunner => Some("Gunner"),
        Role::Crew => Some("Crew"),
        Role::Eva => None,
    });
    let (small_image, small_text) = match (contract, ship) {
        (Some(c), _) => {
            let objective = c.objective.as_deref().filter(|_| exact);
            let parts: Vec<&str> = [Some(c.title.as_str()), objective, c.progress.as_deref()]
                .into_iter()
                .flatten()
                .filter(|s| !s.trim().is_empty())
                .collect();
            (
                Some(asset::contract(c.kind.as_deref())),
                Some(parts.join(", ")),
            )
        }
        (None, Some(s)) => {
            let parts: Vec<&str> = [seat, s.career.as_deref()]
                .into_iter()
                .flatten()
                .filter(|s| !s.trim().is_empty())
                .collect();
            (
                Some(asset::career(s.career.as_deref())),
                (!parts.is_empty()).then(|| parts.join(", ")),
            )
        }
        (None, None) => (None, None),
    };

    let start = contract.and_then(|c| c.started).or(moment.session_start);

    Activity {
        details: text(&details, LINE_MAX),
        state: state.and_then(|s| text(&s, LINE_MAX)),
        timestamps: start.map(|start| Timestamps {
            start: Some(start),
            end: None,
        }),
        assets: Some(Assets {
            large_image: Some(large_image),
            large_text: text(&large_text, HOVER_MAX),
            small_image: small_image.map(Into::into),
            small_text: small_text.and_then(|s| text(&s, HOVER_MAX)),
        }),
        buttons: if share.button {
            vec![Button {
                label: "Get Starlume".into(),
                url: STARLUME_URL.into(),
            }]
        } else {
            Vec::new()
        },
    }
}

/// A contract's top line: its type and who gives it, or only the type when
/// both don't fit, or "On a contract" when the catalog knows neither.
fn contract_line(c: &Contract) -> String {
    let kind = c
        .kind
        .as_deref()
        .map(|k| k.split(" - ").next().unwrap_or(k).trim())
        .filter(|k| !k.is_empty());
    match (kind, c.faction.as_deref().filter(|f| !f.trim().is_empty())) {
        (Some(k), Some(f)) if k.chars().count() + f.chars().count() + 5 <= LINE_MAX => {
            format!("{k} for {f}")
        }
        (Some(k), _) => k.to_owned(),
        (None, _) => "On a contract".into(),
    }
}

/// The top line without a contract: the ship by its name alone (the large
/// image and the seat's hover say the rest), else what you are doing.
fn doing_line(doing: Doing, ship: Option<&Ship>, role: Option<Role>) -> String {
    match doing {
        Doing::Loading => "Loading in".into(),
        Doing::OnFoot if role == Some(Role::Eva) => "In EVA".into(),
        Doing::OnFoot => "On foot".into(),
        Doing::Mining => "Mining".into(),
        Doing::Flying | Doing::Quantum => {
            match ship
                .map(|s| s.short.trim())
                .filter(|s| s.chars().count() >= 2)
            {
                Some(s) => s.to_owned(),
                None => "Flying".into(),
            }
        }
    }
}

/// A place and how the ship flies there, on one line: "Yela, landed". A
/// line too long for Discord keeps the place's first part, then only the
/// place.
fn with_how(place: &str, how: Option<&str>) -> String {
    let Some(how) = how else {
        return place.to_owned();
    };
    let fits = |s: &str| s.chars().count() <= LINE_MAX;
    let full = format!("{place}, {how}");
    if fits(&full) {
        return full;
    }
    let first = place.split(", ").next().unwrap_or(place);
    let short = format!("{first}, {how}");
    if fits(&short) {
        short
    } else {
        place.to_owned()
    }
}

/// A text Discord accepts: cut to `max`, and at least two characters
/// (Discord refuses the whole activity over a shorter one).
fn text(s: &str, max: usize) -> Option<String> {
    let s = cut(s, max);
    (s.chars().count() >= 2).then_some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(exact: &str, system: &str) -> Option<Place> {
        Some(Place {
            exact: exact.into(),
            system: system.into(),
        })
    }

    fn ship(name: &str, short: &str, picture: Option<&str>, career: &str) -> Option<Ship> {
        Some(Ship {
            name: name.into(),
            short: short.into(),
            picture: picture.map(Into::into),
            career: Some(career.into()),
        })
    }

    const GALAXY: &str = "https://media.robertsspaceindustries.com/bb6z60h2ou5a0/slideshow.jpg";

    /// Valerie's Nov 22 session at 3:48: the Jorrit Dossier in her Hermes.
    fn dossier() -> Moment {
        Moment {
            doing: Doing::OnFoot,
            place: place("Onyx Facility, Lyria", "Stanton"),
            ship: ship("RSI Hermes", "Hermes", None, "Transport"),
            contract: Some(Contract {
                kind: Some("Investigation".into()),
                faction: None,
                title: "Jorrit Dossier: Retrieve Security Data".into(),
                objective: Some("Retrieve Security Data from Research Wing".into()),
                progress: Some("1 objective done".into()),
                started: Some(1_795_389_000),
            }),
            session_start: Some(1_795_375_494),
            ..Moment::default()
        }
    }

    /// The Nov 22 session at 1:13: the Galaxy in quantum to Yela.
    fn galaxy() -> Moment {
        Moment {
            doing: Doing::Quantum,
            place: place("Yela", "Stanton"),
            ship: ship("RSI Galaxy", "Galaxy", Some(GALAXY), "Multi-Role"),
            contract: None,
            session_start: Some(1_795_375_494),
            ..Moment::default()
        }
    }

    fn assets(a: &Activity) -> &Assets {
        a.assets.as_ref().unwrap()
    }

    #[test]
    fn in_quantum_details_names_the_ship_and_state_the_target() {
        let a = compose(
            &galaxy(),
            &Share {
                place: PlaceLevel::Exact,
                ..Share::default()
            },
        );
        assert_eq!(a.details.as_deref(), Some("Galaxy"));
        assert_eq!(a.state.as_deref(), Some("To Yela"));
        assert_eq!(assets(&a).large_image.as_deref(), Some(GALAXY));
        assert_eq!(assets(&a).large_text.as_deref(), Some("RSI Galaxy"));
        assert_eq!(assets(&a).small_image.as_deref(), Some("career_multi_role"));
        // The hover does not repeat State's place.
        assert_eq!(assets(&a).small_text.as_deref(), Some("Multi-Role"));
    }

    #[test]
    fn the_system_level_says_only_the_system_and_hovers_the_career() {
        let a = compose(&galaxy(), &Share::default());
        assert_eq!(a.state.as_deref(), Some("Stanton"));
        assert_eq!(assets(&a).small_text.as_deref(), Some("Multi-Role"));
    }

    #[test]
    fn a_contract_is_its_type_and_the_timer_starts_with_it() {
        let a = compose(&dossier(), &Share::default());
        assert_eq!(a.details.as_deref(), Some("Investigation"));
        assert_eq!(a.state.as_deref(), Some("Stanton"));
        assert_eq!(a.timestamps.as_ref().unwrap().start, Some(1_795_389_000));
        assert_eq!(
            assets(&a).small_image.as_deref(),
            Some("contract_investigation")
        );
        // No objective below the exact level: it names a place.
        assert_eq!(
            assets(&a).small_text.as_deref(),
            Some("Jorrit Dossier: Retrieve Security Data, 1 objective done")
        );
    }

    #[test]
    fn the_exact_level_adds_the_objective_to_the_hover() {
        let a = compose(
            &dossier(),
            &Share {
                place: PlaceLevel::Exact,
                ..Share::default()
            },
        );
        assert_eq!(a.state.as_deref(), Some("Onyx Facility, Lyria"));
        assert_eq!(
            assets(&a).small_text.as_deref(),
            Some(
                "Jorrit Dossier: Retrieve Security Data, Retrieve Security Data from Research Wing, 1 objective done"
            )
        );
    }

    #[test]
    fn with_the_place_off_state_shows_progress() {
        let a = compose(
            &dossier(),
            &Share {
                place: PlaceLevel::Off,
                ..Share::default()
            },
        );
        assert_eq!(a.state.as_deref(), Some("1 objective done"));
        let a = compose(
            &galaxy(),
            &Share {
                place: PlaceLevel::Off,
                ..Share::default()
            },
        );
        assert_eq!(a.state, None);
    }

    #[test]
    fn contracts_off_falls_back_to_the_ship_and_the_session_timer() {
        let mut m = dossier();
        m.doing = Doing::Flying;
        let a = compose(
            &m,
            &Share {
                contracts: false,
                ..Share::default()
            },
        );
        assert_eq!(a.details.as_deref(), Some("Hermes"));
        assert_eq!(a.timestamps.as_ref().unwrap().start, Some(1_795_375_494));
        assert_eq!(assets(&a).small_image.as_deref(), Some("career_transport"));
    }

    #[test]
    fn ship_off_hides_its_picture_and_its_name() {
        let a = compose(
            &galaxy(),
            &Share {
                ship: false,
                ..Share::default()
            },
        );
        assert_eq!(a.details.as_deref(), Some("Flying"));
        assert_eq!(assets(&a).large_image.as_deref(), Some(asset::MARK));
        assert_eq!(assets(&a).large_text.as_deref(), Some("Starlume"));
    }

    #[test]
    fn a_ship_without_a_store_picture_keeps_the_mark_and_its_name() {
        let m = Moment {
            doing: Doing::Flying,
            ship: ship("Kruger Stingray", "Stingray", None, "Combat"),
            ..Moment::default()
        };
        let a = compose(&m, &Share::default());
        assert_eq!(assets(&a).large_image.as_deref(), Some(asset::MARK));
        assert_eq!(assets(&a).large_text.as_deref(), Some("Kruger Stingray"));
    }

    #[test]
    fn type_and_faction_drop_the_faction_when_they_do_not_fit() {
        let c = |kind: &str, faction: &str| Contract {
            kind: Some(kind.into()),
            faction: Some(faction.into()),
            ..Contract::default()
        };
        assert_eq!(
            contract_line(&c("Mercenary", "Headhunters")),
            "Mercenary for Headhunters"
        );
        assert_eq!(
            contract_line(&c("Hauling - Stellar", "Covalex")),
            "Hauling for Covalex"
        );
        assert_eq!(
            contract_line(&c("Mercenary", "Citizens For Prosperity")),
            "Mercenary"
        );
        assert_eq!(contract_line(&Contract::default()), "On a contract");
    }

    #[test]
    fn telemetry_adds_how_the_ship_flies_and_the_seat() {
        let m = |flight, role| Moment {
            doing: Doing::Flying,
            place: place("Yela", "Stanton"),
            ship: ship("Aegis Avenger Titan", "Avenger Titan", None, "Starter"),
            flight: Some(flight),
            role: Some(role),
            ..Moment::default()
        };
        let a = compose(&m(Flight::Space, Role::Pilot), &Share::default());
        assert_eq!(a.details.as_deref(), Some("Avenger Titan"));
        assert_eq!(a.state.as_deref(), Some("Stanton, in space"));
        assert_eq!(assets(&a).small_text.as_deref(), Some("Pilot, Starter"));

        let exact = Share {
            place: PlaceLevel::Exact,
            ..Share::default()
        };
        let a = compose(&m(Flight::Landed, Role::Gunner), &exact);
        assert_eq!(a.state.as_deref(), Some("Yela, landed"));
        assert_eq!(assets(&a).small_text.as_deref(), Some("Gunner, Starter"));

        // No place shared: how the ship flies says where, so it stays out.
        let off = Share {
            place: PlaceLevel::Off,
            ..Share::default()
        };
        assert_eq!(
            compose(&m(Flight::Atmosphere, Role::Crew), &off).state,
            None
        );
    }

    #[test]
    fn a_long_place_keeps_its_first_part_beside_how() {
        assert_eq!(with_how("Yela", None), "Yela");
        assert_eq!(
            with_how("Onyx Facility, Lyria", Some("in atmosphere")),
            "Onyx Facility, in atmosphere"
        );
        assert_eq!(
            with_how("Shubin Mining Facility SCD-1", Some("in atmosphere")),
            "Shubin Mining Facility SCD-1"
        );
    }

    #[test]
    fn a_quantum_trip_says_where_to_not_how() {
        let m = Moment {
            flight: Some(Flight::Space),
            ..galaxy()
        };
        assert_eq!(
            compose(&m, &Share::default()).state.as_deref(),
            Some("Stanton")
        );
    }

    #[test]
    fn outside_in_a_suit_reads_as_eva() {
        let m = Moment {
            doing: Doing::OnFoot,
            role: Some(Role::Eva),
            ..Moment::default()
        };
        assert_eq!(
            compose(&m, &Share::default()).details.as_deref(),
            Some("In EVA")
        );
    }

    #[test]
    fn the_small_image_is_the_apps_tile_or_its_fallback() {
        assert_eq!(
            asset::contract(Some("Hauling - Stellar")),
            "contract_hauling"
        );
        assert_eq!(
            asset::contract(Some("Bounty Hunter")),
            "contract_bounty_hunter"
        );
        assert_eq!(asset::contract(Some("Something New")), "contract");
        assert_eq!(asset::contract(None), "contract");
        assert_eq!(asset::career(Some("Snub Fighter")), "career_combat");
        assert_eq!(asset::career(None), "career");
    }

    #[test]
    fn on_foot_without_a_contract_has_no_small_image() {
        let m = Moment {
            doing: Doing::OnFoot,
            place: place("Levski, Nyx", "Nyx"),
            ..Moment::default()
        };
        let a = compose(
            &m,
            &Share {
                place: PlaceLevel::Exact,
                ..Share::default()
            },
        );
        assert_eq!(assets(&a).small_image, None);
        assert_eq!(assets(&a).small_text, None);
    }

    #[test]
    fn loading_shows_the_mark_and_no_place() {
        let m = Moment {
            session_start: Some(10),
            ..Moment::default()
        };
        let a = compose(
            &m,
            &Share {
                place: PlaceLevel::Exact,
                ..Share::default()
            },
        );
        assert_eq!(a.details.as_deref(), Some("Loading in"));
        assert_eq!(a.state, None);
        assert_eq!(assets(&a).small_image, None);
        assert_eq!(a.timestamps.unwrap().start, Some(10));
    }

    #[test]
    fn the_button_only_when_shared() {
        assert!(compose(&galaxy(), &Share::default()).buttons.is_empty());
        let a = compose(
            &galaxy(),
            &Share {
                button: true,
                ..Share::default()
            },
        );
        assert_eq!(a.buttons[0].url, STARLUME_URL);
    }

    #[test]
    fn a_place_without_an_exact_name_says_its_system() {
        let m = Moment {
            doing: Doing::Quantum,
            place: Some(Place {
                exact: String::new(),
                system: "Nyx".into(),
            }),
            ..Moment::default()
        };
        let a = compose(
            &m,
            &Share {
                place: PlaceLevel::Exact,
                ..Share::default()
            },
        );
        assert_eq!(a.state.as_deref(), Some("Nyx"));
        assert_eq!(assets(&a).small_text, None);
    }

    #[test]
    fn a_moment_reads_from_sparse_json() {
        let m: Moment = serde_json::from_str(
            r#"{"doing":"on_foot","place":{"exact":"Levski, Nyx","system":"Nyx"}}"#,
        )
        .unwrap();
        let a = compose(
            &m,
            &Share {
                place: PlaceLevel::Exact,
                ..Share::default()
            },
        );
        assert_eq!(a.details.as_deref(), Some("On foot"));
        assert_eq!(a.state.as_deref(), Some("Levski, Nyx"));
        assert_eq!(a.timestamps, None);
    }
}

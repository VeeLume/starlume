//! What a session adds up to, for the figures over many sessions: money by
//! what moved it, the contracts that paid, the time in each ship.
//!
//! A [`Digest`] rides on the [`SessionSummary`](crate::SessionSummary) in
//! the history list, so a month reads as one small file and no timeline is
//! opened for it. It is derived from the filed session and nothing else:
//! when what it holds changes, raise [`DIGEST_REV`] and the shell builds
//! the older ones again from their files.
//!
//! Names stay the game's internal ones, as everywhere in the model.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::model::{Cause, EntryKind, MissionOutcome, Session};
use crate::names::vehicle_base;
use crate::time::Millis;

/// The version of what [`Session::digest`] reads out of a session.
pub const DIGEST_REV: u32 = 1;

/// A session's sums.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(default)]
pub struct Digest {
    /// [`DIGEST_REV`] of the version that built it; `0` = never built.
    pub rev: u32,
    /// What moved the balance, each cause once.
    pub money: Vec<MoneyFlow>,
    /// The contracts completed, each once.
    pub contracts: Vec<ContractTally>,
    /// The time in each ship, longest first.
    pub ships: Vec<ShipTime>,
    pub missions_failed: u32,
    pub missions_abandoned: u32,
    pub deaths: u32,
}

/// What moved the balance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum MoneyCause {
    Missions,
    /// Commodities bought and sold.
    Trade,
    /// Shop purchases and rentals.
    Shops,
    /// The vehicle terminal: claims and deliveries.
    Ships,
    /// Another log entry explains it (a fine, a refinery order).
    Other,
    /// No log entry explains it, or a cause this version does not know.
    #[default]
    #[serde(other)]
    Untracked,
}

/// One cause's money, in whole aUEC, both sides positive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(default)]
pub struct MoneyFlow {
    pub cause: MoneyCause,
    #[cfg_attr(feature = "specta", specta(type = f64))]
    pub gained: i64,
    #[cfg_attr(feature = "specta", specta(type = f64))]
    pub spent: i64,
}

/// The completed runs of one contract.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(default)]
pub struct ContractTally {
    /// The contract's record name, when a marker line tied one to it.
    pub contract: Option<String>,
    /// The title the HUD showed. Runs of one contract can differ (a
    /// target's name in it): the first one seen.
    pub title: Option<String>,
    pub completed: u32,
    /// What the balance gained from them.
    #[cfg_attr(feature = "specta", specta(type = f64))]
    pub paid: i64,
    /// The runs accepted and completed in this session, how long they took
    /// together and what they paid.
    pub timed: u32,
    #[cfg_attr(feature = "specta", specta(type = f64))]
    pub timed_ms: Millis,
    #[cfg_attr(feature = "specta", specta(type = f64))]
    pub timed_paid: i64,
}

/// The time seated in one ship.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(default)]
pub struct ShipTime {
    pub class_name: String,
    #[cfg_attr(feature = "specta", specta(type = f64))]
    pub ms: Millis,
    /// How often it was destroyed.
    pub lost: u32,
}

impl Session {
    /// What this session adds up to. A stay still open runs to the last
    /// thing the session saw.
    pub fn digest(&self) -> Digest {
        let mut paid: HashMap<u32, i64> = HashMap::new();
        let mut money: BTreeMap<MoneyCause, MoneyFlow> = BTreeMap::new();
        for change in &self.wallet.changes {
            let cause = match change.cause {
                Cause::Entry { seq } => {
                    *paid.entry(seq).or_default() += change.delta;
                    match self.entry(seq).map(|e| &e.kind) {
                        Some(EntryKind::MissionEnded { .. }) => MoneyCause::Missions,
                        Some(EntryKind::Trade { .. }) => MoneyCause::Trade,
                        Some(EntryKind::ShopPurchase { .. }) => MoneyCause::Shops,
                        Some(EntryKind::VehicleTerminal) => MoneyCause::Ships,
                        Some(_) => MoneyCause::Other,
                        // Dropped off a very long timeline.
                        None => MoneyCause::Untracked,
                    }
                }
                Cause::Untracked => MoneyCause::Untracked,
            };
            let flow = money.entry(cause).or_insert(MoneyFlow {
                cause,
                ..MoneyFlow::default()
            });
            if change.delta > 0 {
                flow.gained += change.delta;
            } else {
                flow.spent -= change.delta;
            }
        }

        let mut out = Digest {
            rev: DIGEST_REV,
            money: money.into_values().collect(),
            ..Digest::default()
        };
        let mut accepted: HashMap<&str, Millis> = HashMap::new();
        let mut contracts: Vec<ContractTally> = Vec::new();
        let mut ships: Vec<ShipTime> = Vec::new();
        let mut aboard: Option<(&str, Millis)> = None;
        for e in &self.timeline {
            match &e.kind {
                EntryKind::MissionAccepted {
                    mission_id: Some(id),
                    ..
                } => {
                    accepted.entry(id).or_insert(e.at);
                }
                EntryKind::MissionEnded {
                    mission_id,
                    title,
                    contract,
                    outcome,
                } => match outcome {
                    MissionOutcome::Completed => {
                        let at = contracts
                            .iter()
                            .position(|c| match (&c.contract, contract) {
                                (Some(a), Some(b)) => a == b,
                                (None, None) => c.title == *title,
                                _ => false,
                            })
                            .unwrap_or_else(|| {
                                contracts.push(ContractTally {
                                    contract: contract.clone(),
                                    ..ContractTally::default()
                                });
                                contracts.len() - 1
                            });
                        let tally = &mut contracts[at];
                        let pay = paid.get(&e.seq).copied().unwrap_or_default().max(0);
                        if tally.title.is_none() {
                            tally.title.clone_from(title);
                        }
                        tally.completed += 1;
                        tally.paid += pay;
                        let start = mission_id.as_deref().and_then(|id| accepted.remove(id));
                        if let Some(start) = start.filter(|s| e.at > *s) {
                            tally.timed += 1;
                            tally.timed_ms += e.at - start;
                            tally.timed_paid += pay;
                        }
                    }
                    MissionOutcome::Failed => out.missions_failed += 1,
                    MissionOutcome::Abandoned => out.missions_abandoned += 1,
                    MissionOutcome::Withdrawn | MissionOutcome::Ended => {}
                },
                EntryKind::VehicleEntered { class_name, .. } => {
                    if let Some((class, since)) = aboard.replace((class_name, e.at)) {
                        ship(&mut ships, class).ms += (e.at - since).max(0);
                    }
                }
                EntryKind::VehicleLeft { .. } => {
                    if let Some((class, since)) = aboard.take() {
                        ship(&mut ships, class).ms += (e.at - since).max(0);
                    }
                }
                EntryKind::ShipLost { class_name, .. } => ship(&mut ships, class_name).lost += 1,
                EntryKind::Died => out.deaths += 1,
                _ => {}
            }
        }
        if let Some((class, since)) = aboard {
            let end = self.ended_at.unwrap_or(self.last_activity_at);
            ship(&mut ships, class).ms += (end - since).max(0);
        }
        ships.sort_by(|a, b| b.ms.cmp(&a.ms).then(a.class_name.cmp(&b.class_name)));
        out.contracts = contracts;
        out.ships = ships;
        out
    }
}

/// `class`'s row, a new one the first time.
fn ship<'a>(ships: &'a mut Vec<ShipTime>, class: &str) -> &'a mut ShipTime {
    let base = vehicle_base(class);
    let at = ships
        .iter()
        .position(|s| s.class_name == base)
        .unwrap_or_else(|| {
            ships.push(ShipTime {
                class_name: base.to_owned(),
                ..ShipTime::default()
            });
            ships.len() - 1
        });
    &mut ships[at]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Entry, Wallet, WalletChange};

    const MIN: Millis = 60_000;

    fn entry(seq: u32, minute: i64, kind: EntryKind) -> Entry {
        Entry {
            seq,
            at: minute * MIN,
            kind,
            ..Entry::default()
        }
    }

    fn accepted(id: &str) -> EntryKind {
        EntryKind::MissionAccepted {
            mission_id: Some(id.into()),
            title: "Haul".into(),
        }
    }

    fn ended(id: &str, title: &str, outcome: MissionOutcome) -> EntryKind {
        EntryKind::MissionEnded {
            mission_id: Some(id.into()),
            title: Some(title.into()),
            contract: Some("Haul_Small".into()),
            outcome,
        }
    }

    fn entered(class: &str) -> EntryKind {
        EntryKind::VehicleEntered {
            class_name: class.into(),
            name: class.into(),
        }
    }

    fn change(delta: i64, cause: Cause) -> WalletChange {
        WalletChange {
            delta,
            cause,
            ..WalletChange::default()
        }
    }

    #[test]
    fn money_is_summed_by_what_moved_it() {
        let session = Session {
            timeline: vec![
                entry(1, 1, ended("a", "Haul", MissionOutcome::Completed)),
                entry(2, 2, EntryKind::VehicleTerminal),
            ],
            wallet: Wallet {
                changes: vec![
                    change(500, Cause::Entry { seq: 1 }),
                    change(-40, Cause::Entry { seq: 2 }),
                    change(-60, Cause::Entry { seq: 2 }),
                    change(7, Cause::Untracked),
                    // Its entry fell off the timeline.
                    change(-9, Cause::Entry { seq: 99 }),
                ],
                ..Wallet::default()
            },
            ..Session::default()
        };
        let flow = |cause, gained, spent| MoneyFlow {
            cause,
            gained,
            spent,
        };
        assert_eq!(
            session.digest().money,
            [
                flow(MoneyCause::Missions, 500, 0),
                flow(MoneyCause::Ships, 0, 100),
                flow(MoneyCause::Untracked, 7, 9),
            ]
        );
    }

    #[test]
    fn a_contracts_runs_are_one_tally_and_only_timed_ones_count_for_time() {
        let session = Session {
            timeline: vec![
                entry(1, 0, accepted("a")),
                entry(2, 10, ended("a", "Haul to Nox", MissionOutcome::Completed)),
                // Accepted before the session began.
                entry(3, 12, ended("b", "Haul to Vex", MissionOutcome::Completed)),
                entry(4, 13, ended("c", "Haul", MissionOutcome::Failed)),
                entry(5, 14, ended("d", "Haul", MissionOutcome::Abandoned)),
            ],
            wallet: Wallet {
                changes: vec![
                    change(300, Cause::Entry { seq: 2 }),
                    change(200, Cause::Entry { seq: 3 }),
                ],
                ..Wallet::default()
            },
            ..Session::default()
        };
        let digest = session.digest();
        assert_eq!(
            digest.contracts,
            [ContractTally {
                contract: Some("Haul_Small".into()),
                title: Some("Haul to Nox".into()),
                completed: 2,
                paid: 500,
                timed: 1,
                timed_ms: 10 * MIN,
                timed_paid: 300,
            }]
        );
        assert_eq!((digest.missions_failed, digest.missions_abandoned), (1, 1));
    }

    #[test]
    fn ship_time_adds_up_over_stays_and_an_open_one_runs_to_the_end() {
        let session = Session {
            last_activity_at: 60 * MIN,
            timeline: vec![
                entry(1, 0, entered("DRAK_Golem")),
                entry(
                    2,
                    10,
                    EntryKind::VehicleLeft {
                        class_name: "DRAK_Golem".into(),
                        name: String::new(),
                    },
                ),
                entry(3, 20, entered("RSI_Hermes")),
                // Straight into another: no line for leaving the first.
                entry(4, 25, entered("DRAK_Golem")),
                entry(
                    5,
                    59,
                    EntryKind::ShipLost {
                        class_name: "DRAK_Golem".into(),
                        reason: "Combat".into(),
                        by: None,
                    },
                ),
                entry(6, 59, EntryKind::Died),
            ],
            ..Session::default()
        };
        let digest = session.digest();
        let ship = |class: &str, minutes, lost| ShipTime {
            class_name: class.into(),
            ms: minutes * MIN,
            lost,
        };
        assert_eq!(
            digest.ships,
            [ship("DRAK_Golem", 45, 1), ship("RSI_Hermes", 5, 0)]
        );
        assert_eq!(digest.deaths, 1);
    }

    #[test]
    fn a_cause_from_a_newer_version_reads_as_untracked() {
        let flow: MoneyFlow = serde_json::from_str(r#"{"cause":"tips","gained":5}"#).unwrap();
        assert_eq!(flow.cause, MoneyCause::Untracked);
    }
}

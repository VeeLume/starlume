//! The throttle guide: what the instability wave means for how to fly the
//! laser on this rock, as points on the throttle scale.
//!
//! The tick (client code, LIVE 4.10; Firefly notes on the fracture model
//! and the instability wave): the rock drains each laser's queue of hits,
//! then subtracts the decay from the same accumulator, and only if that net
//! is positive multiplies it by `1 + f` (or divides by `1 - f`), `f =
//! instability * w * damping`, `w = sin(2π t / T) * a` with a fresh period
//! `T` and height `a ∈ 0..1` each cycle. A negative net is never multiplied:
//! the wave never speeds up the drain.
//!
//! The queue is drained at up to [`HIT_DRAIN`] times the tick time, so with
//! hits arriving unevenly one tick can carry up to 1.2× the mean gain (and
//! others less), and the wave would act even a little below the balance.
//! How hits arrive depends on the owner's frame rate and raycast latency,
//! which are not in the data. The calculator assumes even metering
//! ([`METERING`], as sc-mining's `simulate` does) so the plan and the
//! simulated rating are one model; [`throttle_guide_with`] at `HIT_DRAIN`
//! gives the uneven worst case.
//!
//! One positive half-wave at height 1 adds `net * (T/2 + A * T/π)` with
//! `A = instability * damping`. The guide uses the longest period
//! (`period + variance`) and the damping steady aim reaches after the
//! hit-consistency history window; the first seconds of firing wobble more.
//!
//! The window is kept the way people keep it (Valerie, 2026-10-18): a slight
//! rise in its lower half, a slight fall in its upper half. Just below the
//! balance the net change is negative and the wave never multiplies it, so
//! the fall is calm; just above, the rise is wave-lifted. The fall setting
//! is the grid step just under the balance. The rise setting sits a few
//! steps over it, so the charge still rises when a little of the power is
//! missing ([`KEEP_SHORTFALL`]), but no higher than a usual wave from the
//! switch point at mid-window (read within the player's misjudgement) stays
//! well inside the window ([`crate::player`] holds the player's reaction,
//! decision interval and misjudgement, so the plan and the rating share
//! them).
//!
//! The climb is at most two rows (playtest 2026-12-09): full power while
//! that is safe and lasts long enough to act on, then one setting up to the
//! window. A laser with too much power opens at one low setting instead.

use serde::Serialize;
use svc_data::mining::{Combined, ModifiedRock, Ruleset, SimConfig, hit_consistency};

/// How a rock and loadout fly, by the wave's peaks at the hold point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    /// Even a maximum peak cannot jump the window: hold and climb freely.
    Safe,
    /// An average peak stays within the window; the big ones can overshoot.
    Okay,
    /// Average peaks already jump the window and can overcharge hard.
    Dangerous,
    /// Too much power for the rock: even at the laser's minimum throttle
    /// the charge keeps climbing, so it cannot be held, only pulsed.
    TooMuchPower,
}

/// One row of the wave-lift table: at this throttle, how far one big wave
/// (full height, longest period) and one usual wave (half height, mean
/// period) lift the charge, as shares of the bar.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JumpRow {
    pub throttle: f32,
    /// What the throttle is: `"keep low"` (the rise setting, the window's
    /// lower half), `"keep high"` (the fall setting, its upper half),
    /// `"climb limit"`, `"minimum"`; `None` for the throttle where a usual
    /// wave starts to jump out of the window.
    pub label: Option<String>,
    pub big: f32,
    pub usual: f32,
}

/// One step of the climb between the full-power row and the climb limit:
/// this throttle is safe up to this charge (a maximum peak from there lands
/// at the window's top). The guide gives none (see [`ThrottleGuide::climb`]).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ClimbStep {
    pub until_charge: f32,
    pub throttle: f32,
}

/// How much faster than real time the rock drains a laser's hit queue
/// (`DAT_147f070b0` = 1.2, LIVE 4.10.196.36804): the strongest tick with
/// uneven hit metering.
pub const HIT_DRAIN: f32 = 1.2;

/// The strongest tick over the mean gain the calculator assumes: even
/// metering, as sc-mining's simulation does (unsettled; see the module docs).
pub const METERING: f32 = 1.0;

/// The share of the laser's power the rise setting can miss and still raise
/// the charge. Playtest 2026-12-09 (11,153 t of iron, balance 48.2 %): the
/// rock held at 50 to 52 %, and at 49 % the charge fell out of the window's
/// bottom (-0.22 %/s at 49 %, -0.13 %/s at 50 %: no change near 51.4 %,
/// about 6 % of the power missing). Two other rocks balanced where the model
/// says, so this is slack for a beam half a metre too far away, not a
/// correction of the power.
pub const KEEP_SHORTFALL: f32 = 0.07;

/// Too much power: the longest the climb to the window may take at the
/// opening setting, wave left out, s. Up to here the minimum throttle opens
/// (plan_probe, 2026-12-09: 2,800 t of iron needs 38 s there and cracked
/// loss-free in 100 of 100 tries; 1,500 t of laranite needs 66 s and a third
/// of the tries ran out of time; a rock just under the lasers' minimum
/// never arrives).
pub const OPENING_CLIMB_S: f32 = 40.0;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ThrottleGuide {
    /// The charge bar's optimal window (0..1 of the bar).
    pub window_low: f32,
    pub window_high: f32,
    /// The lowest throttle the lasers go to (the highest laser minimum).
    pub throttle_minimum: f32,
    /// Below this throttle no tick gains charge, so the wave cannot lift it:
    /// the charge only drains. `None` when even the minimum throttle can
    /// still be lifted.
    pub decline: Option<f32>,
    /// The throttle at which the mean gain equals the decay: the charge
    /// holds on average, jittering with the wave. `None` when even full
    /// throttle cannot raise the charge.
    pub balance: Option<f32>,
    /// The climb's setting up to the window: the highest throttle at which
    /// one maximum wave peak cannot carry the charge from the window's
    /// bottom past its top. With too much power, the opening setting: the
    /// lasers' minimum, or the lowest setting that reaches the window within
    /// [`OPENING_CLIMB_S`] (never over the wave's limit). `None` with
    /// `balance`.
    pub safe_climb: Option<f32>,
    /// The largest multiplier a wave peak puts on a tick's net gain (`1 + A`).
    pub wave_max: f32,
    /// The wave period's mean and longest length, s.
    pub wave_period_s: f32,
    pub wave_period_max_s: f32,
    /// Share of the wave steady aim removes (hit consistency).
    pub damping: f32,
    /// Charge (share of the bar) one maximum wave peak can add at the
    /// balance throttle — how far the held charge can jump.
    pub peak_jump_at_balance: Option<f32>,
    /// Charge one maximum wave peak can add at full throttle.
    pub peak_jump_full: f32,
    /// Mean charge lost per second at the minimum throttle; `None` when the
    /// charge rises there on average (it cannot be held: it overcharges).
    pub drain_at_minimum: Option<f32>,
    /// Seconds from empty to the window at full throttle, wave left out (it
    /// only shortens the climb).
    pub time_to_window_s: Option<f32>,
    /// Seconds in the window that crack the rock cleanly.
    pub time_in_window_s: Option<f32>,
    /// `None` when the rock cannot be cracked.
    pub category: Option<Category>,
    /// Charge an average peak (half height, mean period) can add at the
    /// balance throttle.
    pub peak_jump_avg_at_balance: Option<f32>,
    // ── When a jump overcharges ──
    /// Seconds above the window until the danger meter fills (an overcharge
    /// fracture), just above the window and at the top of the bar. The meter
    /// keeps what it gathered and only drains back in the window.
    pub danger_fill_edge_s: Option<f32>,
    pub danger_fill_top_s: Option<f32>,
    /// Seconds a full danger meter takes to drain once the charge is back in
    /// (or below) the window.
    pub danger_drain_s: Option<f32>,
    /// Seconds back inside the window that pay off one second above it
    /// (danger fill over danger drain), just above the window and at the top.
    pub payback_edge: Option<f32>,
    pub payback_top: Option<f32>,
    /// Seconds above the window that crack the rock anyway (the controlled
    /// meter keeps filling there, slower).
    pub crack_above_s: Option<f32>,
    /// The window's top with the beam off (the laser's modifiers dropped).
    pub window_high_off: f32,
    /// The window's bottom with the beam off: a pulse cuts the beam, and
    /// 0.25 s later the laser's modifiers (a Focus module's wider window)
    /// leave the rock.
    pub window_low_off: f32,
    /// Seconds from the top of the bar back into the window, beam off (the
    /// fastest way down: the wave never speeds up a fall).
    pub back_from_top_off_s: Option<f32>,
    /// The same at the minimum throttle; `None` when it does not fall there.
    pub back_from_top_min_s: Option<f32>,
    /// The highest charge a jump can reach and still be saved, danger meter
    /// empty: falling back from there fills the meter just to the brim.
    /// Beam off at once, and at the minimum throttle. `1.0` when even the
    /// top of the bar is saved; `None` when the charge does not fall.
    pub no_return_off: Option<f32>,
    pub no_return_min: Option<f32>,
    /// After a jump over the window: below this charge, dropping to the
    /// minimum throttle gathers less danger than cutting the beam (the laser
    /// keeps its window; a cut drops it to `window_high_off` and the charge
    /// has further to fall), above it cutting does (the faster fall wins).
    /// `1.0`: keep the laser on at any height. `None`: always cut (the charge
    /// does not fall at the minimum throttle, or cutting is never worse).
    pub keep_on_below: Option<f32>,
    // ── Advice along the charge bar ──
    /// Below this charge full throttle is safe: even a maximum peak lands no
    /// higher than the window's top. `None` when it is never safe, when the
    /// charge is through that stretch before a person can act, and with
    /// too much power.
    pub full_until: Option<f32>,
    /// Steps between the full-power row and `safe_climb`. Always empty: the
    /// climb is those two rows (playtest 2026-12-09: the steps of 10 % that
    /// stood here lasted 0.5 s, 0.3 s and 0.1 s, the wave delivering the
    /// charge in bursts).
    pub climb: Vec<ClimbStep>,
    /// Keeping the window: the rise setting for its lower half (over the
    /// balance by [`KEEP_SHORTFALL`] of the power, while a usual wave from
    /// mid-window stays well inside) and the fall setting for its upper
    /// half (the grid step just under the balance), in
    /// [`crate::player::STEP`]s.
    pub keep_low: Option<f32>,
    pub keep_high: Option<f32>,
    /// Room left at the rise setting: half the window, less the player's
    /// misjudgement, less a usual wave and the rise until they act (share
    /// of the bar). The rise setting is chosen to leave three quarters of
    /// that room free; less is left only where the first step over the
    /// balance already takes more.
    pub keep_margin: Option<f32>,
    /// The throttle in the window for one-throttle uses (a crew's lead in
    /// the wave rows): the rise setting, else the fall setting.
    pub hold_throttle: Option<f32>,
    /// The window can't be kept long enough to crack it cleanly. The
    /// simulated player decides it (`solve` sets it from the rating; the
    /// guide alone leaves it false), so the plan and the rating never
    /// disagree.
    pub unholdable: bool,
    /// The charge rises on average even at the minimum throttle (the
    /// balance lies below the laser's minimum): it cannot be held.
    pub too_much_power: bool,
    /// How fast it climbs there, share of the bar per second.
    pub climb_at_minimum: Option<f32>,
    /// Pulsing the beam to hold it: about this share of the time on at the
    /// minimum throttle (the wave makes the real share a little lower).
    pub pulse_on_share: Option<f32>,
    /// Seconds the charge takes to cross the window at the minimum throttle,
    /// wave left out (against `time_in_window_s` for a clean crack).
    pub window_cross_s: Option<f32>,
    /// From this charge on a jump is lost: the better way down (minimum
    /// throttle below `keep_on_below`, beam cut above) still fills the
    /// danger meter. `None` when every height can be saved.
    pub lost_from: Option<f32>,
    /// The wave-lift table: the throttles that matter, lowest first.
    pub jumps: Vec<JumpRow>,
    /// A beam off longer than this drops the laser's and modules' modifiers
    /// from the rock (resistance, instability and window change back).
    pub modifier_persistence_s: f32,
}

/// The wave's reach on one rock: the strongest tick's net gain and how far
/// one positive half-wave carries it. Shared by the guide and [`category`].
struct Peaks<'a> {
    rock: &'a ModifiedRock,
    ruleset: &'a Ruleset,
    hit_drain: f32,
    decay: f32,
    damping: f32,
    amplitude: f32,
    period_max: f32,
    /// Charge per unit of net gain over one positive half-wave at height 1,
    /// the longest period.
    half_wave: f32,
    /// The same for an average peak: half the height, the mean period.
    half_wave_avg: f32,
}

impl<'a> Peaks<'a> {
    fn new(rock: &'a ModifiedRock, ruleset: &'a Ruleset, hit_drain: f32) -> Self {
        let decay = rock.gain_rate(ruleset, 1.0) - rock.net_rate(ruleset, 1.0);
        let hc = &ruleset.hit_consistency;
        let steady = hit_consistency(hc, hc.history_window, SimConfig::default().aim_scatter_m);
        let damping = steady.min(hc.max_effect_on_instability);
        let amplitude = rock.instability * (1.0 - damping);
        let period_max = ruleset.instability_wave_period + ruleset.instability_wave_variance;
        let period = ruleset.instability_wave_period;
        Self {
            rock,
            ruleset,
            hit_drain,
            decay,
            damping,
            amplitude,
            period_max,
            half_wave: period_max / 2.0 + amplitude * period_max / std::f32::consts::PI,
            half_wave_avg: period / 2.0 + amplitude * 0.5 * period / std::f32::consts::PI,
        }
    }

    fn gain(&self, t: f32) -> f32 {
        self.rock.gain_rate(self.ruleset, t)
    }

    /// The strongest tick's net, per second.
    fn strong(&self, t: f32) -> f32 {
        self.hit_drain * self.gain(t) - self.decay
    }

    fn jump(&self, t: f32) -> f32 {
        self.strong(t).max(0.0) * self.half_wave
    }

    fn jump_avg(&self, t: f32) -> f32 {
        self.strong(t).max(0.0) * self.half_wave_avg
    }

    /// The category at `balance` (`None`: the rock cannot be cracked).
    fn category(&self, balance: Option<f32>) -> Option<Category> {
        let b = balance?;
        let window = self.rock.window.size();
        Some(if self.rock.net_rate(self.ruleset, 0.0) > 0.0 {
            Category::TooMuchPower
        } else if self.jump(b) <= window {
            Category::Safe
        } else if self.jump_avg(b) <= window {
            Category::Okay
        } else {
            Category::Dangerous
        })
    }
}

/// The category alone, without the rest of the guide: cheap enough to run
/// over thousands of rolled rocks. `None` when the rock cannot be cracked.
pub fn category(rock: &ModifiedRock, ruleset: &Ruleset) -> Option<Category> {
    Peaks::new(rock, ruleset, METERING).category(rock.balance_throttle(ruleset))
}

/// The guide for `rock` (the setup applied); `beam_off` is the rock with only
/// the gadgets on (what it is while the beam is off).
pub fn throttle_guide(
    rock: &ModifiedRock,
    beam_off: &ModifiedRock,
    ruleset: &Ruleset,
) -> ThrottleGuide {
    throttle_guide_with(rock, beam_off, ruleset, METERING)
}

/// The guide for the lead of a crew: `rock` has the supports folded in as
/// fixed gain (see `solve::plan`), so its throttle is the lead's alone and
/// the lowest it goes is the lead's `minimum`.
pub fn throttle_guide_lead(
    rock: &ModifiedRock,
    beam_off: &ModifiedRock,
    ruleset: &Ruleset,
    minimum: f32,
) -> ThrottleGuide {
    guide(rock, beam_off, ruleset, METERING, minimum)
}

/// How far one big and one usual wave lift the charge at `throttle` (shares
/// of the bar): the guide's wave-lift arithmetic for any operator's throttle,
/// the others folded into `rock` as fixed gain.
pub fn wave_lift(rock: &ModifiedRock, ruleset: &Ruleset, throttle: f32) -> (f32, f32) {
    let peaks = Peaks::new(rock, ruleset, METERING);
    (peaks.jump(throttle), peaks.jump_avg(throttle))
}

/// The highest throttle minimum among `rock`'s lasers.
fn highest_minimum(rock: &ModifiedRock) -> f32 {
    rock.lasers
        .iter()
        .map(|l| l.throttle_minimum)
        .fold(0.0, f32::max)
}

/// [`throttle_guide`] with the strongest tick at `hit_drain` × the mean gain.
/// `1.0` is sc-mining's even metering, which the tests check the wave
/// arithmetic against.
pub fn throttle_guide_with(
    rock: &ModifiedRock,
    beam_off: &ModifiedRock,
    ruleset: &Ruleset,
    hit_drain: f32,
) -> ThrottleGuide {
    guide(rock, beam_off, ruleset, hit_drain, highest_minimum(rock))
}

fn guide(
    rock: &ModifiedRock,
    beam_off: &ModifiedRock,
    ruleset: &Ruleset,
    hit_drain: f32,
    minimum: f32,
) -> ThrottleGuide {
    let peaks = Peaks::new(rock, ruleset, hit_drain);
    let gain = |t: f32| peaks.gain(t);
    let decay = peaks.decay;
    let strong = |t: f32| peaks.strong(t);
    let (damping, amplitude, period_max) = (peaks.damping, peaks.amplitude, peaks.period_max);
    let jump = |t: f32| peaks.jump(t);
    let jump_avg = |t: f32| peaks.jump_avg(t);

    // The breaking meters (client code): ship rocks all sit at the 0.1 floor
    // of the mass scale. The catastrophic additive term comes per tick.
    let scale = if ruleset.default_mass > 0.0 {
        ((ruleset.default_mass - rock.mass) / ruleset.default_mass + 1.0).max(0.1)
    } else {
        0.1
    };
    let ticks_per_s = 1.0 / SimConfig::default().tick_s;
    let danger_rate = |over: f32, cat: &Combined| {
        (over + 1.0).powf(ruleset.danger_breaking_fill_rate_exponent)
            * ruleset.danger_breaking_fill_rate
            * scale
            * cat.factor
            + cat.add * ticks_per_s
    };
    let danger_drain = ruleset.danger_breaking_decay_rate * scale;
    let seconds = |rate: f32| (rate > 0.0).then_some(1.0 / rate);
    let fall = |gain_now: f32, high: f32| {
        let rate = decay - gain_now;
        (rate > 0.0 && high < 1.0).then_some((1.0 - high) / rate)
    };
    // Danger gathered falling from charge `p` to `high` at `rate` per second.
    let gathered = |p: f32, high: f32, rate: f32, cat: &Combined| {
        const STEPS: usize = 200;
        let dp = (p - high) / STEPS as f32;
        (0..STEPS)
            .map(|k| {
                let charge = high + (k as f32 + 0.5) * dp;
                danger_rate((charge - high) / (1.0 - high), cat) * dp / rate
            })
            .sum::<f32>()
    };
    // Danger gathered falling back from charge `p`: beam off, and at the
    // minimum throttle (`None` where that does not fall).
    let gathered_off = |p: f32| {
        let high = beam_off.window.high;
        if p <= high || decay <= 0.0 {
            0.0
        } else {
            gathered(p, high, decay, &beam_off.catastrophic_rate)
        }
    };
    let gathered_min = |p: f32| {
        let (high, rate) = (rock.window.high, decay - gain(0.0));
        if p <= high {
            Some(0.0)
        } else {
            (rate > 0.0).then(|| gathered(p, high, rate, &rock.catastrophic_rate))
        }
    };
    let keep_on_below = {
        let from = rock.window.high.min(beam_off.window.high);
        const STEPS: usize = 400;
        let mut last_on = None;
        for k in 1..=STEPS {
            let p = from + (1.0 - from) * k as f32 / STEPS as f32;
            match gathered_min(p) {
                Some(on) if on <= gathered_off(p) => last_on = Some(p),
                _ => break,
            }
        }
        last_on.filter(|p| *p > rock.window.high)
    };
    let no_return = |gain_now: f32, high: f32, cat: &Combined| {
        let rate = decay - gain_now;
        if rate <= 0.0 || high >= 1.0 {
            return None;
        }
        if gathered(1.0, high, rate, cat) < 1.0 {
            return Some(1.0);
        }
        let (mut lo, mut hi) = (high, 1.0f32);
        for _ in 0..40 {
            let mid = (lo + hi) / 2.0;
            if gathered(mid, high, rate, cat) < 1.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Some(lo)
    };

    // `gain` grows with the throttle: bisect for `f(t) = target` on lo..hi.
    let solve = |f: &dyn Fn(f32) -> f32, target: f32, mut lo: f32, mut hi: f32| {
        for _ in 0..40 {
            let mid = (lo + hi) / 2.0;
            if f(mid) <= target {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    };

    let balance = rock.balance_throttle(ruleset);
    let window = rock.window.size();
    // The highest throttle whose maximum peak from the window's bottom
    // lands no higher than its top.
    let wave_limit = balance.map(|b| {
        if jump(1.0) <= window {
            1.0
        } else {
            // No tick gains below b / hit_drain, so the jump is 0 there.
            solve(&jump, window, b / hit_drain, 1.0)
        }
    });
    let decline = (strong(0.0) < 0.0).then(|| solve(&strong, 0.0, 0.0, balance.unwrap_or(1.0)));

    use crate::player::{CHARGE_UNCERTAINTY, DECIDE_S, REACTION_S, STEP};
    let (low, high) = (rock.window.low, rock.window.high);
    // The throttle cannot go below the lasers' minimum: when the charge
    // still rises there, there is no hold, only pulsing the beam.
    let climb_min = rock.net_rate(ruleset, 0.0);
    let too_much_power = balance.is_some() && climb_min > 0.0;
    // The climb, in rows a person can follow (playtest 2026-12-09: a ladder
    // of 10 % steps, each safe against the wave, had steps lasting 0.5 s,
    // 0.3 s and 0.1 s, because the wave delivers the charge in bursts). Two
    // rows at most: full power while even a maximum peak lands no higher
    // than the window's top, then the wave's limit up to the window.
    //
    // The full-power row is only given when it is longer than the charge
    // covers before the player can act: the player looks at the bar every
    // `DECIDE_S` at the slowest and acts `REACTION_S` later, and one usual
    // wave arrives as a single burst. A shorter row is flown past its end.
    // plan_probe, 2026-12-09, loss-free cracks of 100 with the row and
    // without: 5,500 t of iron (the row 2.4 s long) 83 and 99, 7,000 t of
    // laranite (one usual wave carries 13 % of the bar, the row ends at
    // 12 %) 95 and 100; each about 10 s slower without.
    let outrun = (rock.net_rate(ruleset, 1.0) * (DECIDE_S.1 + REACTION_S)).max(jump_avg(1.0));
    let full_until = (!too_much_power && balance.is_some() && high - jump(1.0) > 0.0)
        .then(|| (high - jump(1.0)).min(low))
        .filter(|c| *c >= outrun);
    // Too much power (playtest 2026-12-09): 1,831 t of iron cracked at the
    // minimum throttle without overcharge, where the ladder opened at 70 %
    // for 0.3 s and the simulated player overcharged every second try. So
    // the plan opens at the minimum and stays there. Only where the charge
    // would take too long to arrive (a rock just under the lasers' minimum
    // barely rises there) it opens at the lowest setting that gets it to
    // the window in `OPENING_CLIMB_S`, never over the wave's limit.
    let safe_climb = if too_much_power {
        let limit = wave_limit.unwrap_or(minimum).max(minimum);
        let needed = low / OPENING_CLIMB_S;
        Some(if climb_min >= needed {
            minimum
        } else {
            let net = |t: f32| gain(t) - decay;
            let t = solve(&net, needed, minimum, 1.0);
            ((t / STEP).ceil() * STEP).clamp(minimum, limit)
        })
    } else {
        wave_limit
    };
    let climb: Vec<ClimbStep> = vec![];
    // Keeping the window (see the module docs): the gentlest fall in the
    // upper half (the grid step just under the balance: calm, the wave
    // never lifts a falling charge). A steeper fall drops the charge out of
    // the window and every second below it cancels a second of crack
    // progress (band_probe, 2026-10-18: a fall 1.5 points under the balance
    // cost ~15 points of loss-free cracks against 0.6).
    //
    // The rise in the lower half has slack instead (playtest 2026-12-09:
    // the step just over the balance moved the charge by +0.03 %/s in the
    // model and let it fall out of the window in game). From that step it
    // goes up until the charge would still rise with `KEEP_SHORTFALL` of
    // the power missing, and stops earlier where the next step's usual
    // wave, plus the rise until the player acts, would take more than a
    // quarter of the room between mid-window (the switch point, read within
    // the player's misjudgement) and the window's top: even a big wave
    // (about 2.4 usual ones) then ends well under the top. A quarter,
    // because where the power is not short every step costs: on
    // danger_probe's laranite at 41 m (6,393 t, 2026-12-09, 1000 tries) one
    // to five steps over the balance cracked loss-free 80, 79, 77, 74 and
    // 72 times of 100, and a quarter stops at the third. On the playtest's
    // rock: 52 %, 1.3 % of the bar against a room of 6.7 %.
    // Whether the window can be kept is the simulation's call (the rating
    // sets `unholdable`); the margin is the wave arithmetic beside it.
    const ON_GRID: f32 = 1e-4;
    let room = window / 2.0 - CHARGE_UNCERTAINTY;
    let lift = |t: f32| jump_avg(t) + (gain(t) - decay).max(0.0) * REACTION_S;
    let keeping = balance.filter(|_| !too_much_power);
    let keep_high = keeping.map(|b| (((b - ON_GRID) / STEP).floor() * STEP).max(minimum));
    let keep_low = keeping.map(|b| {
        let mut step = ((b + ON_GRID) / STEP).ceil() as u32;
        let at = |step: u32| (step as f32 * STEP).min(1.0);
        while at(step) < 1.0
            && gain(at(step)) * (1.0 - KEEP_SHORTFALL) <= decay
            && lift(at(step + 1)) <= room / 4.0
        {
            step += 1;
        }
        at(step)
    });
    let keep_margin = keep_low.map(|t| room - lift(t));
    let unholdable = false;
    let hold_throttle = keep_low.or(keep_high);
    // The throttles that matter for the waves: the two keep settings (or
    // the minimum, when the laser has too much power), the climb limit, and
    // where a usual wave starts to jump out.
    let usual_out = balance.and_then(|b| {
        (jump_avg(1.0) > window).then(|| solve(&jump_avg, window, b / hit_drain, 1.0))
    });
    let mut jumps: Vec<JumpRow> = Vec::new();
    if balance.is_some() {
        let candidates = [
            too_much_power.then_some((minimum, Some("minimum"))),
            keep_high.map(|t| (t, Some("keep high"))),
            keep_low.map(|t| (t, Some("keep low"))),
            safe_climb
                .filter(|t| *t < 1.0)
                .map(|t| (t, Some("climb limit"))),
            usual_out.map(|t| (t, None)),
        ];
        for (t, label) in candidates.into_iter().flatten() {
            if jumps.iter().any(|j| (j.throttle - t).abs() < 0.005) {
                continue;
            }
            jumps.push(JumpRow {
                throttle: t,
                label: label.map(str::to_string),
                big: jump(t),
                usual: jump_avg(t),
            });
        }
        jumps.sort_by(|a, b| a.throttle.total_cmp(&b.throttle));
    }
    // Above the window: which way down is better, and where both fail.
    let lost_from = {
        const STEPS: usize = 400;
        (1..=STEPS)
            .map(|k| high + (1.0 - high) * k as f32 / STEPS as f32)
            .find(|&p| {
                let on = keep_on_below
                    .filter(|b| p <= *b)
                    .and_then(|_| gathered_min(p));
                on.unwrap_or_else(|| gathered_off(p)) >= 1.0
            })
    };

    ThrottleGuide {
        window_low: rock.window.low,
        window_high: rock.window.high,
        throttle_minimum: minimum,
        decline,
        balance,
        safe_climb,
        wave_max: 1.0 + amplitude,
        wave_period_s: ruleset.instability_wave_period,
        wave_period_max_s: period_max,
        damping,
        peak_jump_at_balance: balance.map(jump),
        peak_jump_full: jump(1.0),
        drain_at_minimum: (gain(0.0) < decay).then(|| decay - gain(0.0)),
        time_to_window_s: rock.time_to_window_s(ruleset),
        time_in_window_s: rock.time_in_window_s(ruleset),
        category: peaks.category(balance),
        peak_jump_avg_at_balance: balance.map(jump_avg),
        danger_fill_edge_s: seconds(danger_rate(0.0, &rock.catastrophic_rate)),
        danger_fill_top_s: seconds(danger_rate(1.0, &rock.catastrophic_rate)),
        danger_drain_s: seconds(danger_drain),
        payback_edge: (danger_drain > 0.0)
            .then(|| danger_rate(0.0, &rock.catastrophic_rate) / danger_drain),
        payback_top: (danger_drain > 0.0)
            .then(|| danger_rate(1.0, &rock.catastrophic_rate) / danger_drain),
        crack_above_s: seconds(
            rock.catastrophic_rate
                .apply(scale * ruleset.controlled_breaking_fill_rate_danger),
        ),
        window_high_off: beam_off.window.high,
        window_low_off: beam_off.window.low,
        back_from_top_off_s: fall(0.0, beam_off.window.high),
        back_from_top_min_s: fall(gain(0.0), rock.window.high),
        no_return_off: no_return(0.0, beam_off.window.high, &beam_off.catastrophic_rate),
        no_return_min: no_return(gain(0.0), rock.window.high, &rock.catastrophic_rate),
        keep_on_below,
        full_until,
        climb,
        keep_low,
        keep_high,
        keep_margin,
        hold_throttle,
        unholdable,
        too_much_power,
        climb_at_minimum: (climb_min > 0.0).then_some(climb_min),
        pulse_on_share: (too_much_power && gain(0.0) > 0.0).then(|| decay / gain(0.0)),
        window_cross_s: (climb_min > 0.0).then_some(window / climb_min),
        lost_from,
        jumps,
        modifier_persistence_s: ruleset.modifier_persistence_time,
    }
}

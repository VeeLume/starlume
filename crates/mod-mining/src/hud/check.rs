//! Cross-checks: the panel's numbers have to agree with each other, which
//! catches most digit mix-ups (0 / 6 / 8 / 9 differ by a pixel or two).
//!
//! 1. **Composition.** The rows (inert included) add up to 100 % less a
//!    rounding hair (the game shows 99.97..100.00). If they don't, swapping
//!    the weakest digits for their runner-up is tried, smallest change
//!    first; a lone unread row (usually inert) is the remainder.
//! 2. **Model.** The scanner's resistance and instability follow from the
//!    mass and the composition (the model matches the panel to two
//!    decimals), bare or with the beam on. If the read values match
//!    neither, alternative readings of mass, resistance and instability are
//!    tried the same way, never the mass and the instability together (the
//!    model ties one to the other, so a pair of swaps fits by chance).
//!
//! A fix is noted; what still disagrees is flagged unsure, never guessed.

use super::digits::Number;

/// The composition's sum as the game shows it.
pub const SUM_RANGE: (f32, f32) = (99.95, 100.01);

/// Two fixes whose costs (match margin given up) are closer than this are
/// equally plausible: neither is applied.
pub const AMBIGUOUS: f32 = 0.05;

/// The most read confidence (summed digit margins) a model correction may
/// overrule: a fix only swaps digits the reader was unsure of.
pub const MAX_FIX: f32 = 0.15;

/// A row's percent field: its read number (if any).
pub struct RowPct<'a> {
    pub number: Option<&'a Number>,
}

/// Outcome of the composition check: the percent per row (fixed where
/// needed), the rows changed, whether the sum agrees.
pub struct CompositionFix {
    pub percents: Vec<Option<f32>>,
    pub changed: Vec<usize>,
    pub derived: Option<usize>,
    pub agrees: bool,
}

pub fn composition(rows: &[RowPct<'_>]) -> CompositionFix {
    let read: Vec<Option<f32>> = rows
        .iter()
        .map(|r| r.number.and_then(Number::value))
        .collect();
    let missing: Vec<usize> = read
        .iter()
        .enumerate()
        .filter(|(_, v)| v.is_none())
        .map(|(i, _)| i)
        .collect();
    let sum: f32 = read.iter().flatten().sum();
    let ok = |s: f32| (SUM_RANGE.0..=SUM_RANGE.1).contains(&s);
    if missing.is_empty() && ok(sum) {
        return CompositionFix {
            percents: read,
            changed: vec![],
            derived: None,
            agrees: true,
        };
    }
    if missing.len() == 1 {
        // The lone gap is the remainder (rounded like the panel).
        let rest = ((100.0 - sum) * 100.0).round() / 100.0;
        if rest > 0.0 {
            let mut p = read.clone();
            p[missing[0]] = Some(rest);
            return CompositionFix {
                percents: p,
                changed: vec![],
                derived: Some(missing[0]),
                agrees: false,
            };
        }
    }
    if !missing.is_empty() {
        return CompositionFix {
            percents: read,
            changed: vec![],
            derived: None,
            agrees: false,
        };
    }
    // Every row read but the sum is off: try runner-up digits, cheapest
    // total change first.
    let alts: Vec<Vec<(f32, f32)>> = rows
        .iter()
        .map(|r| {
            r.number
                .map(|n| {
                    n.alternatives(2)
                        .into_iter()
                        .filter_map(|(t, c)| {
                            t.trim_end_matches('%').parse::<f32>().ok().map(|v| (v, c))
                        })
                        .take(6)
                        .collect()
                })
                .unwrap_or_default()
        })
        .collect();
    // Every fitting combination, to tell a clear fix from a guess.
    let mut fits: Vec<(f32, Vec<f32>)> = Vec::new();
    let mut idx = vec![0usize; alts.len()];
    loop {
        let vals: Vec<f32> = idx.iter().zip(&alts).map(|(&i, a)| a[i].0).collect();
        let cost: f32 = idx.iter().zip(&alts).map(|(&i, a)| a[i].1).sum();
        if ok(vals.iter().sum()) && cost <= MAX_FIX {
            fits.push((cost, vals));
        }
        // next combination
        let mut k = 0;
        loop {
            if k == idx.len() {
                break;
            }
            idx[k] += 1;
            if idx[k] < alts[k].len() {
                break;
            }
            idx[k] = 0;
            k += 1;
        }
        if k == idx.len() {
            break;
        }
    }
    fits.sort_by(|a, b| a.0.total_cmp(&b.0));
    // A fix only when one combination is clearly the cheapest: two that
    // are nearly as likely would be a guess.
    let clear = match fits.as_slice() {
        [only] => Some(only.clone()),
        [first, second, ..] if second.0 - first.0 >= AMBIGUOUS => Some(first.clone()),
        _ => None,
    };
    match clear {
        Some((_, vals)) => {
            let changed = vals
                .iter()
                .zip(&read)
                .enumerate()
                .filter(|(_, (v, r))| Some(**v) != **r)
                .map(|(i, _)| i)
                .collect();
            CompositionFix {
                percents: vals.into_iter().map(Some).collect(),
                changed,
                derived: None,
                agrees: true,
            }
        }
        None => CompositionFix {
            percents: read,
            changed: vec![],
            derived: None,
            agrees: false,
        },
    }
}

/// Which scanner values the panel showed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Basis {
    /// The rock on its own.
    Bare,
    /// With the calculator's loadout beaming it.
    Beam,
}

/// How far the model's instability may be from the panel's without a look
/// at the digits the panel cuts off ([`Span`]): the display's last digit,
/// or a ten-thousandth of the value where that is larger (a 47,638 t
/// savrilium rock under a Golem's beam, 2026-11-25: 656.206 against the
/// panel's 656.18, where a tonne moves it by 0.014; held to the last digit,
/// the check "corrected" a right mass to one that happened to land within
/// it).
pub const INSTABILITY_REL: f32 = 1e-4;

/// The instabilities the model reaches over the digits the panel doesn't
/// show. The panel cuts every figure off, it doesn't round: a row shown as
/// 3.37 % is anywhere in 3.37..3.38, the mass in M..M+1, and the rows add
/// up to 100. On iron (instability 50) that hides under 0.002; a hundredth
/// of a percent of aslarite (700) or savrilium (1000) moves a rock's
/// instability by 0.06 to 0.2, so a right reading of such a rock missed
/// the model by more than the last digit and was refused (10393 t at
/// 24.87 against the model's 24.81, playtest 2026-12-09).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    pub bare: (f32, f32),
    pub beam: Option<(f32, f32)>,
}

/// Slack on a [`Span`]'s ends: the model's f32 arithmetic.
const SPAN_EPS: f32 = 0.002;

/// A shown instability lies in a span when the value it was cut from can:
/// that value is in read..read+0.01. The slack is given at the top end
/// only; at the bottom it would take the digit below for the same value
/// (0.38 for a rock at 0.392, which then tied with the right 0.39).
fn in_span(read: f32, (lo, hi): (f32, f32)) -> bool {
    lo < read + 0.01 - SPAN_EPS && hi + SPAN_EPS >= read
}

/// [`agrees`], with the model's instability anywhere in `span`.
pub fn agrees_within(read: (f32, f32), v: &crate::ScannerValues, span: &Span) -> Option<Basis> {
    if (read.0 - v.bare_resistance_pct).abs() < 0.5 && in_span(read.1, span.bare) {
        return Some(Basis::Bare);
    }
    if let (Some(pr), Some(beam)) = (v.beam_resistance_pct, span.beam)
        && (read.0 - pr).abs() < 0.5
        && in_span(read.1, beam)
    {
        return Some(Basis::Beam);
    }
    None
}

/// The model's reach over a hidden share of `rest` percent, given what one
/// hidden hundredth on each row adds (`per_row`, 0 for inert) and what a
/// hidden tonne adds: the share goes to the rows that add the most (for
/// the top end) or the least.
pub fn reach(base: f32, per_row: &[f32], per_tonne: f32, rest: f32) -> (f32, f32) {
    let end = |mut d: Vec<f32>| {
        let mut left = (rest / 0.01).clamp(0.0, d.len() as f32);
        let mut sum = 0.0;
        for x in d.drain(..) {
            let part = left.min(1.0);
            sum += x * part;
            left -= part;
            if left <= 0.0 {
                break;
            }
        }
        sum
    };
    let mut up = per_row.to_vec();
    up.sort_by(|a, b| b.total_cmp(a));
    let mut down = per_row.to_vec();
    down.sort_by(f32::total_cmp);
    (
        base + end(down) + per_tonne.min(0.0),
        base + end(up) + per_tonne.max(0.0),
    )
}

fn instability_close(read: f32, model: f32) -> bool {
    (read - model).abs() <= 0.011f32.max(model.abs() * INSTABILITY_REL)
}

/// Whether (resistance %, instability) agree with the model's values, and
/// on which basis.
pub fn agrees(read: (f32, f32), v: &crate::ScannerValues) -> Option<Basis> {
    let close = |r: f32, i: f32, pr: f32, pi: f32| (r - pr).abs() < 0.5 && instability_close(i, pi);
    if close(read.0, read.1, v.bare_resistance_pct, v.bare_instability) {
        return Some(Basis::Bare);
    }
    if let (Some(pr), Some(pi)) = (v.beam_resistance_pct, v.beam_instability)
        && close(read.0, read.1, pr, pi)
    {
        return Some(Basis::Beam);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn beam(r: f32, i: f32) -> crate::ScannerValues {
        crate::ScannerValues {
            bare_resistance_pct: 83.0,
            bare_instability: 486.08,
            beam_resistance_pct: Some(r),
            beam_instability: Some(i),
        }
    }

    #[test]
    fn a_large_instability_agrees_within_the_models_error() {
        // 2026-11-25: the model's 656.206 for the panel's 656.18 (47,638 t)
        assert_eq!(
            agrees((100.0, 656.18), &beam(100.0, 656.2063)),
            Some(Basis::Beam)
        );
        // a misread digit stays out
        assert_eq!(agrees((100.0, 856.18), &beam(100.0, 656.2063)), None);
        assert_eq!(agrees((100.0, 656.18), &beam(100.0, 656.30)), None);
    }

    #[test]
    fn the_hidden_share_goes_where_it_moves_the_value_most() {
        // rows shown add up to 99.98: two hidden hundredths; aslarite adds
        // 0.03 per hundredth, agricium 0.015, titanium and inert nothing
        let (lo, hi) = reach(24.811, &[0.015, 0.03, 0.0, 0.0, 0.0], 0.002, 0.02);
        assert!((hi - 24.858).abs() < 1e-3, "{hi}");
        assert!((lo - 24.811).abs() < 1e-3, "{lo}");
        // nothing hidden: the tonne alone
        let (lo, hi) = reach(10.0, &[0.5], -0.01, 0.0);
        assert!((lo - 9.99).abs() < 1e-4 && (hi - 10.0).abs() < 1e-4);
    }

    #[test]
    fn a_reading_agrees_when_the_cut_off_value_is_in_reach() {
        let v = crate::ScannerValues {
            bare_resistance_pct: 20.0,
            bare_instability: 24.811,
            beam_resistance_pct: None,
            beam_instability: None,
        };
        // 2026-12-09: the panel's 24.87 against the model's 24.811
        assert_eq!(agrees((20.0, 24.87), &v), None);
        let span = Span {
            bare: (24.805, 24.876),
            beam: None,
        };
        assert_eq!(agrees_within((20.0, 24.87), &v, &span), Some(Basis::Bare));
        // the old joint "fix" stays out, and so does a wrong resistance
        assert_eq!(agrees_within((20.0, 24.67), &v, &span), None);
        assert_eq!(agrees_within((26.0, 24.87), &v, &span), None);
        // the digit below the cut-off value is another value
        let small = Span {
            bare: (0.392, 0.393),
            beam: None,
        };
        assert_eq!(agrees_within((20.0, 0.39), &v, &small), Some(Basis::Bare));
        assert_eq!(agrees_within((20.0, 0.38), &v, &small), None);
    }

    #[test]
    fn a_small_instability_keeps_the_displays_rounding() {
        assert_eq!(
            agrees((30.0, 12.13), &beam(30.0, 12.135)),
            Some(Basis::Beam)
        );
        assert_eq!(agrees((30.0, 12.13), &beam(30.0, 12.15)), None);
    }
}

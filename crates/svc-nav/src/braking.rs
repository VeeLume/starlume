//! How far a ship flies until it stands: its engines brake it, air does, and
//! air takes away from the engines.

/// One step of the sum, s.
const STEP: f64 = 0.1;
/// Where nobody knows a body's air it is taken to get denser by the factor e
/// every so many m down: 8,500 was measured on Nyx I and is about right from
/// top to bottom on Pyro II and VI.
const DENSER: f64 = 8_500.0;

/// What slows a ship down and drives it on that flies where its nose points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ship {
    /// The engines that brake it, without boost and in vacuum, m/s²,
    pub engines: f64,
    /// and those that push it up: they stop a fall.
    pub up: f64,
    /// The main engines, without boost and in vacuum, m/s²,
    pub ahead: f64,
    /// the fastest it flies, m/s,
    pub top: f64,
    /// and the fastest outside navigation mode.
    pub combat: f64,
    /// What air of 1 kg/m³ takes off at 1 m/s, m/s²: it grows with the
    /// density and the speed's square.
    pub drag: f64,
    /// The share of their pull the engines have left in air, at even steps of
    /// density from none to [`dense`](Self::dense); from there on the last.
    pub left: [f64; 9],
    /// kg/m³
    pub dense: f64,
}

impl Default for Ship {
    /// A ship nobody knows: weak engines and about half the drag of an RSI
    /// Hermes. What air leaves of the engines is the same on every ship.
    fn default() -> Self {
        Self {
            engines: 15.0,
            up: 30.0,
            ahead: 40.0,
            top: 1_000.0,
            combat: 250.0,
            drag: 0.0004,
            left: std::array::from_fn(|n| 1.0 - 0.44 * n as f64 / 8.0),
            dense: 1.5,
        }
    }
}

impl Ship {
    /// How hard the engines brake in air so dense, m/s², on a way of which
    /// `down` goes down (1: straight down).
    ///
    /// What holds the ship up is not taken off: recorded in thick air, an RSI
    /// Hermes stopped its falls with up to 13.7 m/s², which is all its brakes
    /// have left there, and a Constellation did as well. A fall counts with a
    /// fifth less, since the pilots may not have asked for more.
    pub(crate) fn pull(&self, air: f64, down: f64) -> f64 {
        let down = down.clamp(0.0, 1.0);
        self.engines.max(self.up * down) * self.left_in(air) * (1.0 - 0.2 * down)
    }

    /// The share of their pull the engines have left in air so dense.
    pub(crate) fn left_in(&self, air: f64) -> f64 {
        let last = self.left.len() - 1;
        let at = (air / self.dense).clamp(0.0, 1.0) * last as f64;
        let n = (at as usize).min(last - 1);
        self.left[n] + (self.left[n + 1] - self.left[n]) * (at - n as f64)
    }

    /// How far it flies until it stands, m: from so many m/s, `react` s after
    /// the word to brake. `air` has the density so many m on, `pull` how hard
    /// the engines brake at a speed in it. `None`: further than `most`.
    pub(crate) fn stopping(
        &self,
        mut speed: f64,
        react: f64,
        most: f64,
        air: impl Fn(f64) -> f64,
        pull: impl Fn(f64, f64) -> f64,
    ) -> Option<f64> {
        let wait = (react / STEP).round() as u32;
        let (mut way, mut n) = (0.0, 0);
        while way < most {
            let dense = air(way);
            let engines = if n < wait { 0.0 } else { pull(speed, dense) };
            let slower = engines + self.drag * dense * speed * speed;
            let next = speed - slower * STEP;
            if next <= 0.0 {
                way += speed * speed / (2.0 * slower);
                return (way < most).then_some(way);
            }
            way += (speed + next) / 2.0 * STEP;
            speed = next;
            n += 1;
        }
        None
    }
}

/// The density of a body's air, kg/m³, by the height over its radius, m.
pub type ByHeight<'a> = Option<&'a dyn Fn(f64) -> f64>;

/// The air around a ship.
#[derive(Clone, Copy)]
pub(crate) struct Air<'a> {
    altitude: f64,
    here: f64,
    body: ByHeight<'a>,
    /// What the ship measures over what the body's air should be.
    off: f64,
}

impl<'a> Air<'a> {
    pub(crate) fn new(altitude: f64, here: f64, body: ByHeight<'a>) -> Self {
        // The game had 15 % less than its data on one planet, and on moons it
        // is not confirmed: what the ship measures is right.
        let should = body.map_or(0.0, |f| f(altitude));
        let off = if should > 1e-4 && here > 1e-4 {
            (here / should).clamp(0.2, 2.0)
        } else {
            1.0
        };
        Self {
            altitude,
            here,
            body,
            off,
        }
    }

    /// The density at a height over the radius, m.
    pub(crate) fn at(&self, high: f64) -> f64 {
        self.below(self.altitude - high)
    }

    /// The density so many m below the ship.
    pub(crate) fn below(&self, down: f64) -> f64 {
        match self.body {
            Some(f) => f(self.altitude - down) * self.off,
            None => self.here * (down / DENSER).exp(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERMES: Ship = Ship {
        engines: 30.0,
        up: 40.0,
        ahead: 38.3,
        top: 1_200.0,
        combat: 250.0,
        drag: 0.000_73,
        left: [1.0, 0.95, 0.9, 0.84, 0.79, 0.73, 0.67, 0.62, 0.563],
        dense: 1.5,
    };

    fn way(ship: &Ship, speed: f64, air: f64) -> f64 {
        let pull = |_: f64, air: f64| ship.pull(air, 0.0);
        ship.stopping(speed, 2.0, 1e6, |_| air, pull).unwrap()
    }

    #[test]
    fn without_air_it_is_the_plain_sum() {
        assert!((way(&HERMES, 300.0, 0.0) - 2_100.0).abs() < 0.1);
        let pull = |_: f64, _: f64| 30.0;
        assert_eq!(HERMES.stopping(300.0, 2.0, 2_000.0, |_| 0.0, pull), None);
    }

    #[test]
    fn air_brakes_a_fast_ship_and_weakens_a_slow_one() {
        // At 300 m/s it takes off 98 m/s², at 50 not even 3.
        assert!(way(&HERMES, 300.0, 1.5) < 1_200.0);
        assert!(way(&HERMES, 50.0, 1.5) > way(&HERMES, 50.0, 0.0));
        assert!((HERMES.pull(5.0, 0.0) - 16.89).abs() < 1e-9);
        // Straight down the engines below it do more.
        assert!((HERMES.pull(5.0, 1.0) - 18.016).abs() < 1e-9);
    }

    #[test]
    fn what_the_ship_measures_sets_the_bodys_air_right() {
        let body = |high: f64| 2.0 * (-high / 2_000.0).exp();
        let half = body(4_000.0) * 0.5;
        let air = Air::new(4_000.0, half, Some(&body));
        assert!((air.below(4_000.0) - 1.0).abs() < 1e-9);
        // Over the air there is nothing to compare, and still air below.
        let air = Air::new(40_000.0, 0.0, Some(&body));
        assert!((air.below(40_000.0) - 2.0).abs() < 1e-9);
        assert_eq!(Air::new(4_000.0, 0.0, None).below(4_000.0), 0.0);
    }
}

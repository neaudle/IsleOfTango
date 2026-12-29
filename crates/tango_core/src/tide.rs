// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The tide. High water is the height the islands were built to, 0, and the
//! sea falls `RANGE` from there and comes back twice in a little over a day.
//! So nothing built by the shore ever floods, but twice a day there is more
//! island than there was, and whatever is driven out over it has to be
//! driven back in time.
//!
//! It is worked out from the clock alone: nothing about it is saved.

use crate::game::DAY;

/// How far it falls from high water to low, m.
pub const RANGE: f32 = 1.6;
/// From one low water to the next, s: twelve hours and twenty-five minutes,
/// so each day's tides are most of an hour later than the last's.
pub const TURN: f64 = 12.0 * 3600.0 + 25.0 * 60.0;
/// A low water: 15:20 on the first day anybody plays.
const LOW: f64 = 3.0 * DAY + 15.0 * 3600.0 + 20.0 * 60.0;

/// When the `n`th high water is. They are counted from the one after `LOW`.
pub fn high(n: i64) -> f64 {
    LOW + (n as f64 + 0.5) * TURN
}

/// Which high water comes next.
pub fn next_high(clock: f64) -> i64 {
    ((clock - LOW) / TURN - 0.5).ceil() as i64
}

/// How far through its turn it is: 0 low water, 0.5 high, 1 low again.
pub fn phase(clock: f64) -> f32 {
    ((clock - LOW) / TURN).rem_euclid(1.0) as f32
}

/// Height of the sea.
pub fn level(clock: f64) -> f32 {
    -RANGE * 0.5 * (1.0 + (phase(clock) * std::f32::consts::TAU).cos())
}

pub fn rising(clock: f64) -> bool {
    phase(clock) < 0.5
}

/// When ground at a height below high water next lies bare, from and to.
/// While it is bare now, that is the spell it is in.
pub fn bare(clock: f64, height: f32) -> (f64, f64) {
    let share = (-height / RANGE).clamp(0.0, 1.0);
    let half = TURN * ((2.0 * share - 1.0).acos() / std::f32::consts::TAU) as f64;
    let last = clock - ((clock - LOW) / TURN).rem_euclid(1.0) * TURN;
    let low = if clock < last + half { last } else { last + TURN };
    (low - half, low + half)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_comes_and_goes_twice_a_day() {
        assert!((level(LOW) + RANGE).abs() < 1e-3 && level(LOW + TURN / 2.0).abs() < 1e-3);
        for k in 0..400 {
            let t = k as f64 * 777.0;
            assert!((-RANGE - 1e-3..=1e-3).contains(&level(t)));
            let (from, to) = bare(t, -0.8);
            assert!(to > t && from < to && to - from < TURN);
            assert_eq!(from <= t, level(t) <= -0.8, "at {t}");
            assert!((level(from) + 0.8).abs() < 0.01 && (level(to) + 0.8).abs() < 0.01);
        }
    }
}

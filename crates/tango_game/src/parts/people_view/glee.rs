// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a goal does to a body: the poses somebody goes through when one goes
//! in, and when they have let one in. Who does which, and where it takes
//! them, is the island's (`people::glee`).
//!
//! Each is a short list of key poses. Somebody gets into one fast and then
//! stays in it long enough to be seen; `momentum` softens the corners and has
//! the tail, ears and hair arrive afterwards. To change how one goes, change its list.
//!
//! Lengths are in heights, seconds from when they believe it.

use bevy::prelude::*;
use std::f32::consts::{PI, TAU};
use tango_core::people::glee::{Glee, LONG, SKID, SULK};
use tango_core::people::{Doing, Resident};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Stance {
    /// Hips down from standing.
    pub drop: f32,
    /// Bent forwards, radians, and turned to the left.
    pub lean: f32,
    pub twist: f32,
    /// Down on their knees, 0 .. 1.
    pub kneel: f32,
    /// Knees up to the chest, 0 .. 1.
    pub tuck: f32,
    /// Each foot this much further out.
    pub wide: f32,
    /// How far up the face is, radians, and how much it is that and not whatever they were looking at.
    pub chin: f32,
    pub lost: f32,
    /// How far the neck goes along with a bent back, 0 .. 1.
    pub hang: f32,
    /// The hands, left and right: out to the side, up from the shoulder and behind it.
    pub hands: [Vec3; 2],
    pub curl: f32,
    /// Hands flat on the ground under them, 0 .. 1.
    pub floor: f32,
    /// The tail, up from how it is carried, radians.
    pub tail: f32,
    /// Held so hard that it shakes, 0 .. 1.
    pub shake: f32,
}

/// An arm hanging down.
const EASY: Vec3 = Vec3::new(0.06, -0.33, 0.0);
/// Fingers shut on nothing: right down onto the palm.
pub const FIST: f32 = 2.75;
const STOOD: Stance = Stance { drop: 0.0, lean: 0.0, twist: 0.0, kneel: 0.0, tuck: 0.0, wide: 0.0, chin: 0.0, lost: 0.0, hang: 0.0, hands: [EASY; 2], curl: 0.8, floor: 0.0, tail: 0.0, shake: 0.0 };

impl Stance {
    fn towards(self, to: Stance, k: f32) -> Stance {
        let f = |a: f32, b: f32| a.lerp(b, k);
        Stance {
            drop: f(self.drop, to.drop),
            lean: f(self.lean, to.lean),
            twist: f(self.twist, to.twist),
            kneel: f(self.kneel, to.kneel),
            tuck: f(self.tuck, to.tuck),
            wide: f(self.wide, to.wide),
            chin: f(self.chin, to.chin),
            lost: f(self.lost, to.lost),
            hang: f(self.hang, to.hang),
            hands: [0, 1].map(|n| self.hands[n].lerp(to.hands[n], k)),
            curl: f(self.curl, to.curl),
            floor: f(self.floor, to.floor),
            tail: f(self.tail, to.tail),
            shake: f(self.shake, to.shake),
        }
    }
}

/// Set off for a pose at the first time and be in it at the second.
type Key = (f32, f32, Stance);

/// Off the ground from when, for how long, how high and how many times over backwards.
struct Leap(f32, f32, f32, f32);

fn both(x: f32, y: f32, z: f32) -> [Vec3; 2] {
    [Vec3::new(x, y, z); 2]
}

/// The poses of each, and the leaps in it.
fn script(glee: Glee) -> (Vec<Key>, &'static [Leap]) {
    let high = both(0.2, 0.27, -0.02);
    match glee {
        Glee::Hop => (vec![], &[]),
        Glee::Flip => (
            vec![
                (0.0, 0.2, Stance { drop: 0.19, lean: 0.75, chin: 0.1, lost: 0.6, hands: both(0.07, -0.18, 0.27), curl: 0.6, ..STOOD }),
                (0.22, 0.29, Stance { drop: -0.02, lean: -0.3, chin: 0.35, lost: 1.0, hands: both(0.08, 0.33, 0.0), curl: 0.1, ..STOOD }),
                (0.32, 0.44, Stance { lean: 0.55, tuck: 1.0, chin: -0.3, lost: 1.0, hang: 0.5, hands: both(0.03, -0.24, -0.2), curl: 0.7, ..STOOD }),
                (0.68, 0.84, Stance { lean: 0.2, lost: 0.8, hands: both(0.3, 0.02, -0.05), curl: 0.1, ..STOOD }),
                (0.86, 0.93, Stance { drop: 0.21, lean: 0.55, wide: 0.05, chin: 0.1, lost: 0.6, hands: both(0.24, -0.08, 0.16), curl: 0.1, tail: 0.4, ..STOOD }),
                // There. Nothing to it.
                (1.1, 1.2, Stance { lean: -0.2, wide: 0.05, chin: 0.25, lost: 0.7, hands: high, curl: -0.05, tail: 0.3, ..STOOD }),
                (1.85, 2.15, STOOD),
            ],
            &[Leap(0.25, 0.62, 0.36, 1.0)],
        ),
        Glee::Plane => (
            vec![
                (0.0, 0.16, Stance { lean: 0.28, chin: 0.2, lost: 0.7, hands: both(0.33, 0.03, 0.05), curl: 0.0, tail: 0.35, ..STOOD }),
                (1.9, 2.15, STOOD),
            ],
            &[],
        ),
        Glee::Skid => {
            let down = Stance { drop: 0.3, lean: -0.42, kneel: 1.0, wide: 0.035, chin: 0.5, lost: 1.0, hands: both(0.28, -0.12, 0.17), curl: FIST, tail: 0.25, ..STOOD };
            (
                vec![
                    (SKID - 0.14, SKID + 0.06, down),
                    // It keeps coming.
                    (1.0, 1.1, Stance { lean: 0.12, chin: 0.1, hands: both(0.12, -0.12, -0.16), shake: 1.0, ..down }),
                    (1.4, 1.48, Stance { lean: -0.3, hands: high, curl: 0.0, ..down }),
                    (1.85, 2.15, STOOD),
                ],
                &[],
            )
        }
        Glee::Fist => {
            let wound = Stance { drop: 0.15, lean: 0.55, twist: -0.75, wide: 0.04, chin: -0.25, lost: 1.0, hands: [Vec3::new(0.02, -0.1, -0.27), Vec3::new(0.1, -0.24, 0.17)], curl: FIST, tail: -0.2, ..STOOD };
            let up = Stance { drop: -0.02, lean: -0.26, twist: 0.5, wide: 0.06, chin: 0.45, lost: 1.0, hands: [Vec3::new(0.09, -0.2, 0.08), Vec3::new(0.0, 0.37, -0.05)], curl: FIST, tail: 0.45, shake: 0.5, ..STOOD };
            let again = Stance { drop: 0.08, lean: 0.1, twist: 0.0, chin: 0.2, hands: [up.hands[0], Vec3::new(0.11, 0.05, -0.08)], shake: 0.0, ..up };
            (
                vec![(0.0, 0.2, wound), (0.32, 0.39, up), (1.15, 1.27, again), (1.33, 1.4, up), (1.55, 1.66, again), (1.72, 1.79, up), (1.9, 2.15, STOOD)],
                &[Leap(0.34, 0.24, 0.07, 0.0), Leap(1.35, 0.2, 0.05, 0.0), Leap(1.74, 0.2, 0.05, 0.0)],
            )
        }
        Glee::Roar => {
            let low = Stance { drop: 0.17, lean: 0.4, wide: 0.08, chin: -0.15, lost: 0.8, hands: both(0.1, -0.15, -0.19), curl: FIST, shake: 1.0, ..STOOD };
            let up = Stance { drop: -0.02, lean: -0.22, wide: 0.08, chin: 0.4, lost: 0.8, hands: high, curl: 0.0, ..STOOD };
            (
                vec![
                    (0.0, 0.17, Stance { lean: -0.12, chin: 0.2, lost: 0.6, hands: both(0.2, 0.06, -0.12), curl: 0.0, ..STOOD }),
                    (0.2, 0.28, low),
                    (0.8, 0.96, Stance { drop: 0.23, lean: 0.6, ..low }),
                    (1.0, 1.07, up),
                    (1.32, 1.4, Stance { drop: 0.14, lean: 0.2, hands: both(0.18, 0.08, -0.12), ..up }),
                    (1.46, 1.53, up),
                    (1.78, 1.86, Stance { drop: 0.1, ..up }),
                    (1.92, 2.17, STOOD),
                ],
                &[Leap(1.02, 0.34, 0.13, 0.0), Leap(1.48, 0.34, 0.13, 0.0)],
            )
        }
    }
}

/// Not that. Then down it all comes: `orz`.
fn sorry() -> Vec<Key> {
    let held = Stance { lean: -0.12, chin: 0.05, lost: 0.4, hands: both(0.02, 0.17, -0.07), curl: 0.6, ..STOOD };
    let knees = Stance { drop: 0.25, lean: 0.3, kneel: 1.0, chin: -0.35, lost: 1.0, hands: both(0.05, -0.3, -0.06), curl: 0.2, tail: -0.5, ..STOOD };
    let bowed = Stance { drop: 0.24, lean: 1.12, hang: 1.0, chin: -0.95, floor: 1.0, hands: [EASY; 2], curl: 0.1, tail: -0.7, ..knees };
    vec![(0.0, 0.1, held), (0.5, 0.68, knees), (0.76, 0.96, bowed), (2.05, 2.25, knees), (2.3, SULK, STOOD)]
}

/// Where a list of poses has got to.
fn at(keys: &[Key], t: f32) -> Stance {
    keys.iter().take_while(|key| key.0 < t).fold(STOOD, |now, &(from, to, stance)| {
        let k = (t - from) / (to - from);
        // Once there, there to the last digit.
        if k >= 1.0 { stance } else { now.towards(stance, k * k * (3.0 - 2.0 * k)) }
    })
}

/// All of somebody at one moment of it.
pub struct Turn {
    pub stance: Stance,
    /// Metres off the ground, and radians over backwards.
    pub up: f32,
    pub over: f32,
}

/// What they are in the middle of, if it is one of these.
pub fn turn(p: &Resident) -> Option<Turn> {
    let h = p.build.height;
    match p.doing {
        Doing::Sunk(t) => {
            let mut stance = at(&sorry(), t);
            // Twice, with the flat of the hand: slowly up and quickly down.
            let raised: f32 = [1.2, 1.55].map(|from| (((t - from) / 0.3).clamp(0.0, 1.0).powf(1.6) * PI).sin()).iter().sum();
            stance.hands[1].y += 0.17 * raised * stance.floor;
            Some(Turn { stance, up: 0.0, over: 0.0 })
        }
        Doing::Cheering(t) => {
            let (glee, t) = (p.glee(), t - p.slow_to_believe());
            let (keys, leaps) = script(glee);
            // Until its first pose a run-up is run with their own arms.
            if keys.first().is_none_or(|key| t <= key.0) || t > LONG {
                return None;
            }
            let (mut up, mut over) = (0.0, 0.0);
            for &Leap(from, long, high, turns) in leaps {
                let u = ((t - from) / long).clamp(0.0, 1.0);
                // Nobody jumps much higher for being taller.
                up += 4.0 * u * (1.0 - u) * high * h.min(1.4);
                let k = ((u - 0.06) / 0.86).clamp(0.0, 1.0);
                over += TAU * turns * k * k * (3.0 - 2.0 * k);
            }
            Some(Turn { stance: at(&keys, t), up, over })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_celebration_starts_and_ends_on_their_own_two_feet() {
        for glee in [Glee::Flip, Glee::Plane, Glee::Skid, Glee::Fist, Glee::Roar] {
            let (keys, leaps) = script(glee);
            // The slowest of them to believe it has to be done by the end as well.
            let last = LONG - 0.22;
            assert!(at(&keys, 0.0) == STOOD && at(&keys, last) == STOOD, "{glee:?}");
            assert!(keys.windows(2).all(|k| k[0].1 <= k[1].0), "{glee:?} sets off for a pose before it is in the last");
            assert!(leaps.iter().all(|l| l.0 + l.1 < last && l.3.fract() == 0.0), "{glee:?}");
        }
        assert_eq!(at(&sorry(), SULK), STOOD);
    }
}

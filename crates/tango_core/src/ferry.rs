// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The ferry across the Narrows. It keeps a timetable whether or not anybody
//! is waiting: where it is depends only on the time of day, so it is in the
//! right place after a save, a long wait or a night away.
//!
//! Its deck is ground ([`crate::world::Deck`]). Moving it means moving the
//! ground, and whatever stands on that ground goes with it: the rover, the
//! other cooler, loose cargo, the skipper.

use crate::world::Deck;
use glam::{Vec2, Vec3};

/// When it leaves the west slip, island minutes after midnight.
pub const SAILINGS: [f32; 4] = [6.0 * 60.0, 10.0 * 60.0, 14.0 * 60.0, 18.0 * 60.0];
/// How long after leaving the west slip it leaves the east one.
pub const TURNAROUND: f32 = 120.0;
/// Island minutes under way, slip to slip.
pub const CROSSING: f32 = 70.0;
/// The lamp on the wheelhouse flashes for this long before it sails.
pub const WARNING: f32 = 8.0;
/// Minutes the ramp takes to come up before sailing and go down on arrival.
const RAMP: f32 = 2.5;

/// Where the ferry is and what it is doing at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ferry {
    /// 0 at the west slip .. 1 at the east slip.
    pub across: f32,
    /// Lying at a slip with the ramp down: false west, true east.
    pub berth: Option<bool>,
    /// Bound for, or lying at, the east slip.
    pub eastbound: bool,
    /// Each ramp, 0 down .. 1 up: west end, east end.
    pub ramps: [f32; 2],
    /// The next time it leaves a slip: from the east one?, minute of the day.
    pub next: (bool, f32),
    /// Island minutes until then.
    pub leaves_in: f32,
    /// Speed over the water as a share of its cruising speed.
    pub way: f32,
}

/// The share of a crossing spent gathering way, and again losing it.
const EASE: f32 = 0.12;

/// Gentle away from a slip and gentle onto the next: distance made good,
/// and speed, for a share `t` of the crossing time.
fn ease(t: f32) -> (f32, f32) {
    const A: f32 = EASE;
    let top = 1.0 / (1.0 - A);
    if t < A {
        (top * t * t / (2.0 * A), t / A)
    } else if t > 1.0 - A {
        let u = 1.0 - t;
        (1.0 - top * u * u / (2.0 * A), u / A)
    } else {
        (top * (t - A * 0.5), 1.0)
    }
}

impl Ferry {
    /// The timetable, read at a minute of the day.
    pub fn at(minute: f32) -> Ferry {
        let minute = minute.rem_euclid(1440.0);
        // Every time it leaves a slip, in order: minute, from the east slip?
        let mut leaves: Vec<(f32, bool)> = SAILINGS.iter().flat_map(|&w| [(w, false), (w + TURNAROUND, true)]).collect();
        leaves.sort_by(|a, b| a.0.total_cmp(&b.0));
        let last = leaves.iter().rev().find(|(m, _)| *m <= minute).copied();
        let (next_at, next_east) = leaves.iter().find(|(m, _)| *m > minute).copied().unwrap_or(leaves[0]);
        let leaves_in = (next_at - minute).rem_euclid(1440.0);
        let next = (next_east, next_at);
        let ramp_up = |since_arrival: f32| (1.0 - since_arrival / RAMP).max(1.0 - leaves_in / RAMP).clamp(0.0, 1.0);
        match last {
            // Under way.
            Some((left, from_east)) if minute - left < CROSSING => {
                let (made, way) = ease((minute - left) / CROSSING);
                Ferry { across: if from_east { 1.0 - made } else { made }, berth: None, eastbound: !from_east, ramps: [1.0, 1.0], next, leaves_in, way }
            }
            // Arrived, and lying at the far slip from where it last left.
            Some((left, from_east)) => {
                let up = ramp_up(minute - left - CROSSING);
                let east = !from_east;
                Ferry { across: east as u8 as f32, berth: Some(east), eastbound: east, ramps: if east { [1.0, up] } else { [up, 1.0] }, next, leaves_in, way: 0.0 }
            }
            // Before the first sailing it lies where the last one of the day left it.
            None => Ferry { across: 0.0, berth: Some(false), eastbound: false, ramps: [ramp_up(600.0), 1.0], next, leaves_in, way: 0.0 },
        }
    }

    /// About to sail: the lamp is flashing.
    pub fn warning(&self) -> bool {
        self.berth.is_some() && self.leaves_in < WARNING
    }

    /// How fast the deck is moving over the ground right now, m per real second.
    pub fn velocity(&self, deck: &Deck) -> Vec2 {
        let crossing_s = CROSSING * 60.0 / crate::game::TIME_RATE as f32;
        let speed = deck.run() * self.way / ((1.0 - EASE) * crossing_s);
        deck.axis() * if self.eastbound { speed } else { -speed }
    }

    /// Put the deck where the timetable has it. Returns how far it moved.
    pub fn moor(&self, deck: &Deck) -> Vec2 {
        let before = deck.centre();
        deck.set(self.across * deck.run(), self.ramps[0], self.ramps[1]);
        deck.centre() - before
    }
}

/// The next time it leaves one slip, as a minute of the day.
pub fn next_from(east: bool, minute: f32) -> f32 {
    let minute = minute.rem_euclid(1440.0);
    let leaves = |w: &f32| w + if east { TURNAROUND } else { 0.0 };
    SAILINGS.iter().map(leaves).find(|m| *m > minute).unwrap_or(leaves(&SAILINGS[0]))
}

/// Is something at `p` standing on the deck, or riding on something that is?
pub fn aboard(deck: &Deck, p: Vec3) -> bool {
    deck.covers(Vec2::new(p.x, p.z)) && p.y > deck.height - 0.4 && p.y < deck.height + 3.5
}

/// "06:00" for a minute of the day.
pub fn hhmm(minute: f32) -> String {
    let m = minute.rem_euclid(1440.0) as u32;
    format!("{:02}:{:02}", m / 60, m % 60)
}

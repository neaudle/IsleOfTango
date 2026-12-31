// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The drays on the road (`crate::dray`): what each driver can see from the
//! seat, and all of them moving.

use super::{Game, STEP};
use crate::cargo;
use crate::dray::{Dray, Sight, Thing};
use crate::people::{Doing, Resident};
use glam::{Vec2, Vec3Swizzles};

/// How far off anything matters to somebody driving, m.
const SEES: f32 = 45.0;
/// Seconds a driver waits for whoever waved, and for somebody to climb on.
const WAITS: f32 = 14.0;
/// Left somewhere this long, or lying over this long, somebody has brought it
/// home by now, seconds. It happens where nobody is about to see it.
const LEFT: f32 = 900.0;
const FORLORN: f32 = 90.0;
const ALONE: f32 = 120.0;

/// How near a dray has to stand to somebody's door to be reckoned with when
/// they think where to go, and how far that is then worth going, m.
const TO_HAND: f32 = 75.0;
pub(crate) const DRIVEN: f32 = 2600.0;

impl Game {
    /// Whether there is one here to be had, for somebody setting out.
    pub(crate) fn dray_to_hand(&self, from: Vec2) -> bool {
        self.drays.iter().any(|d| d.free() && d.body.pos.xz().distance(from) < TO_HAND)
    }

    /// All of them where they live, and nobody in them.
    pub(super) fn garage(&mut self) {
        for d in &mut self.drays {
            *d = Dray::parked(&self.world, d.stand.0, d.stand.1);
        }
    }

    pub(super) fn move_drays(&mut self) {
        for k in 0..self.drays.len() {
            if self.drays[k].due() {
                self.look_from(k);
            }
            self.shove_off(k);
            let d = &mut self.drays[k];
            d.idle = if d.trip.is_some() { 0.0 } else { d.idle + STEP };
            let input = d.controls();
            d.body.step(&self.world, &input, STEP, self.sky.wet);
            let b = &d.body;
            let lost = !b.pos.is_finite() || !b.vel.is_finite() || !b.rot.is_finite();
            if lost || d.idle > FORLORN && self.forlorn(k) {
                let (at, heading) = self.drays[k].stand;
                self.drays[k] = Dray::parked(&self.world, at, heading);
            }
        }
    }

    /// Against the rover, the trailer or one another.
    fn shove_off(&mut self, k: usize) {
        let (before, rest) = self.drays.split_at_mut(k);
        let d = &mut rest[0].body;
        let trailer = self.trailer.as_mut().map(|t| &mut t.body);
        let others = before.iter_mut().map(|d| &mut d.body);
        for other in [&mut self.rover].into_iter().chain(trailer).chain(others) {
            let near = d.pos.distance(other.pos) < d.spec.reach() + other.spec.reach() + 0.4;
            if near && !(d.at_rest() && other.at_rest()) {
                cargo::bump(d, other);
            }
        }
    }

    /// Lying over, or left where nobody has wanted it for a good while, with
    /// nobody to see it fetched.
    fn forlorn(&self, k: usize) -> bool {
        let d = &self.drays[k];
        let away = d.body.pos.xz().distance(d.stand.0) > 25.0;
        let clear = |at: Vec2| {
            self.rover.pos.xz().distance(at) > ALONE
                && self.people.iter().all(|p| !p.outdoors() || p.at().distance(at) > 30.0)
        };
        let room = || (0..self.drays.len()).all(|o| o == k || self.drays[o].body.pos.xz().distance(d.stand.0) > 5.0);
        (!d.stands() || away && d.idle > LEFT) && clear(d.body.pos.xz()) && clear(d.stand.0) && room()
    }

    /// The driver of one looks up the road.
    fn look_from(&mut self, k: usize) {
        let d = &self.drays[k];
        let here = d.body.pos.xz();
        let dark = d.body.dusk(self.light());
        let Some(trip) = &d.trip else {
            // Left standing, there is nobody in it to look.
            if !d.body.at_rest() {
                self.drays[k].look(&Sight { world: &self.world, things: &[], wet: 0.0, dark, hold: true, hail: None, drops: &[] }, false);
            }
            return;
        };
        let near = |at: Vec2| at.distance_squared(here) < SEES * SEES;
        let aboard: Vec<&Resident> = self.people.iter().filter(|p| p.berth().is_some_and(|b| b.dray == k)).collect();
        let seated = aboard.iter().any(|p| p.driving());

        let walkers = self.people.iter().filter(|p| p.outdoors() && p.doing != Doing::Riding && near(p.at()));
        let mut things: Vec<Thing> = walkers.map(|p| Thing { at: p.at(), round: 0.3, vel: p.forward().xz() * p.speed }).collect();
        let small = [&self.rover].into_iter().chain(self.trailer.as_ref().map(|t| &t.body));
        things.extend(small.filter(|r| near(r.pos.xz())).map(|r| Thing { at: r.pos.xz(), round: 0.5, vel: r.vel.xz() }));
        for (_, other) in self.drays.iter().enumerate().filter(|(o, d)| *o != k && near(d.body.pos.xz())) {
            things.extend(other.covers());
        }

        // Somebody is halfway on or off, or still on the way over.
        let hold = aboard.iter().any(|p| {
            let Some(b) = p.berth() else { return false };
            if p.doing == Doing::Boarding { b.t < WAITS } else { b.t < 1.3 || b.down.is_some() }
        });
        let drops: Vec<usize> = aboard.iter().filter_map(|p| p.berth()).filter(|b| !b.drives()).map(|b| b.off).collect();
        // Until they have got on, or thought better of it, or been left behind.
        let hail = trip.hail.filter(|&(who, t)| {
            let p = &self.people[who];
            let waits = t < WAITS && matches!(p.doing, Doing::Walking | Doing::Carrying) && near(p.at());
            waits && (p.pos - d.body.pos).dot(d.body.forward()) > -4.0
        });
        let slow = d.body.vel.length() < 1.5;
        let hail = hail.map(|(who, t)| (who, if slow { t + 8.0 * STEP } else { t }));
        let sight = Sight {
            world: &self.world,
            things: &things,
            wet: self.sky.wet,
            dark,
            hold,
            hail: hail.map(|(who, _)| self.people[who].at()),
            drops: &drops,
        };
        let d = &mut self.drays[k];
        if let Some(trip) = &mut d.trip {
            if let (Some((who, _)), None) = (trip.hail, hail) {
                trip.gone_by = Some(who);
            }
            trip.hail = hail;
        }
        d.look(&sight, seated);
    }
}

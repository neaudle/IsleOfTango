// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Kept awake. An engine running under a bedroom window in the night gets
//! somebody out of bed: the lamp goes on and they stand at the glass until it
//! has gone or been shut off. They do not forget it by the morning.

use super::rooms::Place;
use super::*;
use crate::game::events::RacketEvent::Woke;
use crate::hearing;

/// Seconds of it anybody can sleep through.
const ROUSES: f32 = 7.0;
/// Seconds they stay up once it is quiet.
const STAYS: f32 = 14.0;
/// What a night's sleep is worth in grudges: it lasts well into the morning.
const SLEEP: f32 = 1.7;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) struct Racket {
    /// Seconds of it they have lain awake through.
    din: f32,
    /// Seconds more they will be up.
    up: f32,
    /// The window they went to, on the side it came from.
    at: Option<Place>,
    /// It is what they have against the rover.
    pub(super) minds: bool,
}

impl Resident {
    /// Out of bed because of the rover.
    pub fn kept_up(&self) -> bool {
        self.racket.up > 0.0
    }

    /// Still sore about being woken.
    pub fn lost_sleep(&self) -> bool {
        self.racket.minds && self.sour()
    }
}

/// Every step: who is lying there listening to it, and who has had enough.
pub(super) fn listen(people: &mut [Resident], a: &Around, dt: f32, events: &mut Vec<Event>) {
    let loud = a.rover.engine.running();
    for i in 0..people.len() {
        let p = &people[i];
        if !loud && p.racket.din == 0.0 && p.racket.up == 0.0 {
            continue;
        }
        let Some(house) = p.house.filter(|_| !p.young && p.doing == Doing::Indoors) else {
            people[i].racket = Racket { minds: p.racket.minds, ..Default::default() };
            continue;
        };
        let hears = loud && hearing::within(a.world, a.rover, a.world.obstacles[house].centre);
        let abed = p.room.as_ref().is_some_and(|r| r.upstairs);
        // One of them goes to see. The other says to come back to bed.
        let seen_to = people.iter().enumerate().any(|(k, q)| k != i && q.house == Some(house) && q.kept_up());
        let p = &mut people[i];
        if p.kept_up() {
            p.racket.up = if hears { STAYS } else { (p.racket.up - dt).max(0.0) };
        } else if hears && abed && !seen_to {
            p.racket.din += dt;
            if p.racket.din > ROUSES {
                p.racket = Racket { din: 0.0, up: STAYS, at: Some(rooms::lookout(&a.world.obstacles[house], a.rover.pos)), minds: true };
                p.grudge = (p.grudge + SLEEP).min(10.0);
                p.cross = p.cross.max(balance::SORE);
                events.push(Event::Racket(Woke(i)));
            }
        } else {
            p.racket.din = (p.racket.din - 0.3 * dt).max(0.0);
        }
    }
}

/// Get whoever is up on account of it to the window.
pub(super) fn rouse(people: &[Resident], plans: &mut [Option<(Place, Act)>]) {
    for (p, plan) in people.iter().zip(plans).filter(|(p, _)| p.kept_up()) {
        if plan.is_some_and(|(place, _)| place == Place::Stair) {
            *plan = Some((p.racket.at.unwrap_or(Place::Window), Act::Stand));
        }
    }
}

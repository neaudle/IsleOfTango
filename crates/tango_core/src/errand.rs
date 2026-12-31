// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Somebody seeing to one thing: going for it, picking it up and putting it
//! where it goes. A place that wants things brought to it (`supper`,
//! `siding`) keeps its own [`Errands`], decides who goes for what, and hands
//! them out as chores. What makes anybody give one up is the same for all.

use crate::cargo::Item;
use crate::game::Game;
use crate::people::{Chore, Doing, Put, Resident};
use glam::{Vec3, Vec3Swizzles};

/// With nothing else to go out for, and no reason not to.
pub(crate) fn idle(p: &Resident) -> bool {
    !p.sheltering && p.carrying.is_none() && p.chase.is_none() && p.body.is_none() && p.drawn.is_none()
}

/// Somebody who has not got on with it for this long has let it go, s.
const PATIENCE: f32 = 40.0;
/// And nobody tries longer than this to get their hands on one, near by and a
/// walk away, s. Near by, every metre there is to go allows them some more.
const FIDDLY: f32 = 60.0;
const METRE: f32 = 1.5;
const LOST: f32 = 420.0;

#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Errand {
    pub who: usize,
    pub item: usize,
    pub to: Put,
    /// They had to go and get it.
    pub far: bool,
    /// Seconds they have been doing something else, and seconds they have been
    /// after it without having it.
    idle: f32,
    after: f32,
}

impl Errand {
    pub fn new(who: usize, item: usize, to: Put, far: bool) -> Errand {
        Errand { who, item, to, far, idle: 0.0, after: 0.0 }
    }

    pub fn chore(&self) -> Chore {
        Chore { who: self.who, item: self.item, to: self.to, far: self.far }
    }
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Errands {
    pub all: Vec<Errand>,
    /// Things nobody could get at, and where. Moved, they are worth another try.
    wedged: Vec<(usize, Vec3)>,
}

impl Errands {
    /// Drop whatever has come to nothing. `gone` is whether something nobody
    /// has in their hands yet is no longer there to be fetched.
    pub fn keep(&mut self, people: &[Resident], items: &[Item], dt: f32, gone: impl Fn(&Errand) -> bool) {
        let wedged = &mut self.wedged;
        wedged.retain(|&(i, at)| items[i].pos.distance(at) < 0.3);
        self.all.retain_mut(|e| {
            let (p, it) = (&people[e.who], &items[e.item]);
            // Out of reach, and they have gone home: that is not seeing to it.
            let at_it = p.after() == Some(e.item) && matches!(p.doing, Doing::Fetching | Doing::Lifting(_) | Doing::Carrying | Doing::Setting(_) | Doing::Boarding | Doing::Riding);
            e.idle = if at_it { 0.0 } else { e.idle + dt };
            if p.carrying == Some(e.item) {
                return e.idle < PATIENCE;
            }
            e.after += dt;
            let beaten = e.after > if e.far { LOST } else { FIDDLY + METRE * p.at().distance(it.pos.xz()) };
            if beaten || e.idle >= PATIENCE && p.after() == Some(e.item) {
                wedged.push((e.item, it.pos));
            }
            e.idle < PATIENCE && !beaten && !it.carried && !gone(e)
        });
    }

    /// Whether somebody is seeing to this already, or it is no use trying.
    pub fn spoken(&self, item: usize) -> bool {
        self.all.iter().any(|e| e.item == item) || self.wedged.iter().any(|w| w.0 == item)
    }

    pub fn busy(&self, who: usize) -> bool {
        self.all.iter().any(|e| e.who == who)
    }
}

impl Game {
    /// Somebody of this household who could go and see to it.
    pub(crate) fn spare_hands(&self, errands: &Errands, house: usize, fit: impl Fn(&Resident) -> bool) -> Option<usize> {
        (0..self.people.len()).find(|&i| {
            let p = &self.people[i];
            p.house == Some(house)
                && !p.young
                && p.carrying.is_none()
                && p.chase.is_none()
                && p.body.is_none()
                && matches!(p.doing, Doing::Indoors | Doing::Walking | Doing::At(_))
                && !errands.busy(i)
                && !self.engaged(i)
                && fit(p)
        })
    }

    /// Whether somebody has something to see to already.
    pub fn engaged(&self, who: usize) -> bool {
        self.chores.iter().any(|c| c.who == who) || self.supper.busy(who) || self.berries.busy(who) || self.siding.errands.busy(who) || self.simmer.busy(who) || self.calls.busy(who) || self.boats.busy(who)
    }
}

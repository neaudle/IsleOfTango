// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Fish, in at a door. One that turns up by a door, in the arms of whoever rowed
//! out for it (`boats.rs`), on the rack of a rover or straight out of a claw, is
//! taken in there, whoever caught it. Nobody counts what a house has, and nobody
//! goes short.

use crate::cargo::{ADRIFT, ItemKind};
use crate::errand::{Errand, Errands};
use crate::game::Game;
use crate::homes;
use crate::people::{Put, Resident};
use crate::world::World;
use glam::{Quat, Vec2, Vec3Swizzles};
use std::sync::Arc;

/// A fish this near a door has been brought to it, m.
const HERE: f32 = 8.0;

/// A house with somebody in it, to take things in at.
#[derive(Clone, Debug)]
pub struct Kitchen {
    pub house: usize,
    pub door: Vec2,
    /// In over the step.
    pub into: Put,
}

impl Kitchen {
    pub fn all(world: &World, people: &[Resident]) -> Vec<Kitchen> {
        let houses: std::collections::BTreeSet<usize> = people.iter().filter_map(|p| p.house).collect();
        let half = ItemKind::Fish.build().0;
        let one = |house: usize| {
            let ob = &world.obstacles[house];
            let door = homes::doorstep(ob);
            let sill = door.lerp(ob.centre.xz(), 0.6 / door.distance(ob.centre.xz()).max(0.6));
            Kitchen { house, door, into: Put { at: sill.extend(world.height(door.x, door.y) + half.y).xzy(), stand: door, lie: Quat::IDENTITY, fix: 0.0 } }
        };
        houses.into_iter().map(one).collect()
    }
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Supper {
    pub(crate) errands: Errands,
    #[serde(skip)]
    pub kitchens: Arc<Vec<Kitchen>>,
}

impl Supper {
    pub fn new(world: &World, people: &[Resident]) -> Supper {
        let mut supper = Supper::default();
        supper.see(world, people);
        supper
    }

    /// Everything about it that follows from the island.
    pub(crate) fn see(&mut self, world: &World, people: &[Resident]) {
        self.kitchens = Kitchen::all(world, people).into();
    }

    pub(crate) fn of(&self, house: usize) -> Option<usize> {
        self.kitchens.iter().position(|k| k.house == house)
    }

    pub fn busy(&self, who: usize) -> bool {
        self.errands.busy(who)
    }

    /// Home with it, on their own two feet.
    pub(crate) fn carry_home(&mut self, who: usize, house: usize, item: usize) {
        if let Some(k) = self.of(house) {
            self.errands.all.push(Errand::new(who, item, self.kitchens[k].into));
        }
    }
}

impl Game {
    /// Ten times a second, with the rest of what there is to do (`works.rs`).
    pub(crate) fn step_supper(&mut self, dt: f32) {
        let kitchens = self.supper.kitchens.clone();
        self.take_in(&kitchens);
        self.meet_fish(&kitchens, dt);
        self.chores.extend(self.supper.errands.all.iter().map(Errand::chore));
    }

    /// Whoever has got as far as the door with one is in with it.
    fn take_in(&mut self, kitchens: &[Kitchen]) {
        let home = |e: &Errand| {
            let k = kitchens.iter().position(|k| k.into == e.to)?;
            let p = &self.people[e.who];
            (p.carrying == Some(e.item) && p.at().distance(kitchens[k].door) < 0.45).then_some((k, e.who, e.item))
        };
        let Some((k, who, item)) = self.supper.errands.all.iter().find_map(home) else { return };
        self.supper.errands.all.retain(|e| e.item != item);
        self.people[who].hand_over();
        self.taken_in(item, kitchens[k].house, crate::pasts::Hand::Person(who));
        self.eaten(item);
    }

    /// There are always more where that came from.
    pub(crate) fn eaten(&mut self, item: usize) {
        self.items[item].stand(ADRIFT, Quat::IDENTITY);
        self.items[item].carried = true;
        self.items[item].favour = 0.0;
    }

    /// Take in what has turned up at a door, whoever brought it.
    fn meet_fish(&mut self, kitchens: &[Kitchen], dt: f32) {
        let mut errands = std::mem::take(&mut self.supper.errands);
        let still = self.rover.vel.length() < 0.3;
        let by_door = |at: Vec2| (0..kitchens.len()).filter(|&k| kitchens[k].door.distance(at) < HERE).min_by(|&a, &b| kitchens[a].door.distance(at).total_cmp(&kitchens[b].door.distance(at)));
        errands.keep(&self.people, &self.items, dt, |e| self.aboard(e.item) && !(still && by_door(self.items[e.item].pos.xz()).is_some_and(|k| kitchens[k].into == e.to)));
        for i in 0..self.items.len() {
            let it = &self.items[i];
            if it.kind != ItemKind::Fish || it.carried || errands.spoken(i) || self.aboard(i) && !still {
                continue;
            }
            let Some(k) = by_door(it.pos.xz()) else { continue };
            if let Some(who) = self.spare_hands(&errands, kitchens[k].house, |p| !p.sheltering) {
                errands.all.push(Errand::new(who, i, kitchens[k].into));
            }
        }
        self.supper.errands = errands;
    }
}

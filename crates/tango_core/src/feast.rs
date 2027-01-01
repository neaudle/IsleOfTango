// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Supper out of doors. When there is a finished table near by (`makings.rs`) and the evening is
//! dry, a house with fish in takes the pot out to it instead of having people in (`supper.rs`).
//!
//! The pot is a thing like any other. Somebody carries it there in both arms, it stands on the
//! table by its own weight, and a rover can make off with it or have it over. Whoever has a seat
//! has a bowl out of it (`people/sup.rs`), and that there is a pot on the table is a good reason to
//! go and take one (`sitting.rs`). When it is done with it goes home the way it came.

use crate::cargo::{ADRIFT, ItemKind};
use crate::errand::{Errand, Errands};
use crate::game::Game;
use crate::island::moor::same_shore;
use crate::island::plans::TABLE;
use crate::pasts::{Event, Hand};
use crate::people::{Act, Chore, Put, Spot, has_room, heading_to};
use crate::sitting::{Kind, seated};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use std::collections::BTreeMap;

/// What the pot is called.
pub const POT: &str = "cookpot";

/// How far anybody carries it, m, and the rain they eat out in.
const OUT: f32 = 170.0;
const DRY: f32 = 0.1;
/// Bowls to a kilo of fish, the most the pot holds, and what each weighs, kg.
const EACH: f32 = 1.2;
const HOLDS: f32 = 9.0;
const BOWL: f32 = 0.45;
/// What a full pot has in it, kg.
pub const FULL: f32 = HOLDS * BOWL;
/// How many anybody has, and how long they leave between them, s.
const SECONDS: u8 = 2;
const BETWEEN: f32 = 9.0;
/// How far from the middle of the table it can be and still be on it, m.
const ON: f32 = 0.95;
/// Off it, somebody goes and gets it from this near, m, or off a rover that has stopped this near.
const FETCHED: f32 = 30.0;
const HANDED: f32 = 8.0;
/// How far past the end of the table they stand with it, m.
const CLEAR: f32 = 0.42;
/// With nothing left in it they sit on for so long, s, and nobody waits longer than this for any of it.
const LINGERS: f32 = 40.0;
const FORGOTTEN: f32 = 600.0;
/// How far off a rover gets a wave for the fish, m, and how far it has to be for the pot to be tidied away.
const THANKS: f32 = 24.0;
const UNSEEN: f32 = 45.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Stage {
    /// On its way to the table.
    Out,
    Served,
    /// Everybody has had enough.
    Back,
}

#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Feast {
    /// Whose supper it is, and which table it is at.
    pub house: usize,
    pub at: Vec2,
    pub item: usize,
    pub stage: Stage,
    /// What is left in it.
    pub bowls: u8,
    /// The rover brought the fish.
    helped: bool,
    /// Who has the carrying of it.
    pub cook: usize,
    /// Who has had some, how many bowls, and how long since the last, s.
    pub had: BTreeMap<usize, (u8, f32)>,
    errands: Errands,
    /// Seconds of this stage, and of the pot being empty.
    t: f32,
    empty: f32,
}

impl Feast {
    pub(crate) fn busy(&self, who: usize) -> bool {
        self.errands.busy(who) || self.stage == Stage::Back && self.cook == who
    }

    pub(crate) fn chores(&self) -> impl Iterator<Item = Chore> {
        self.errands.all.iter().map(Errand::chore)
    }
}

impl Game {
    /// Whether there is something to eat on the table here.
    pub fn served(&self, at: Vec2) -> Option<&Feast> {
        self.supper.feast.as_ref().filter(|f| f.stage == Stage::Served && f.bowls > 0 && f.at.distance(at) < 1.0 && self.on_table(f))
    }

    /// Whoever is bringing the pot to this table, or has just put it down there, and has yet to sit.
    pub(crate) fn keeps_seat(&self, at: Vec2) -> Option<usize> {
        let f = self.supper.feast.as_ref().filter(|f| f.stage != Stage::Back && f.at.distance(at) < 1.0)?;
        (!f.had.contains_key(&f.cook) && !self.sitting.busy(f.cook)).then_some(f.cook)
    }

    fn on_table(&self, f: &Feast) -> bool {
        let it = &self.items[f.item];
        let floor = self.world.height(f.at.x, f.at.y);
        it.pos.xz().distance(f.at) < ON
            && it.pos.y > floor + TABLE - 0.05
            && self.arm.held.is_none_or(|h| h.item != f.item)
            && !self.people.iter().any(|p| p.carrying == Some(f.item))
    }

    /// The top of the table, from whichever end of it is nearer to here.
    fn table_end(&self, at: Vec2, from: Vec2) -> Option<Put> {
        let place = &self.sitting.places[self.sitting.near(at)?];
        let Kind::Table(n) = place.kind else { return None };
        let plan = self.makings.all[n].plan();
        let far = plan.wants.build().0.z + CLEAR;
        let ends = [far, -far].map(|x| plan.spot(Vec2::new(x, 0.0)));
        let open = ends.into_iter().filter(|&e| has_room(&self.world, e, 0.36));
        let stand = open.min_by(|a, b| a.distance(from).total_cmp(&b.distance(from)))?;
        let half = ItemKind::Cookpot.build().0;
        Some(Put { at: plan.place(&self.world, Vec3::Y * (TABLE + half.y + 0.004)), stand, lie: plan.rot(), fix: 0.0 })
    }

    /// Somebody with fish in, near enough to a table, takes it out there.
    pub(crate) fn lay_the_table(&mut self) {
        let Some(item) = self.items.iter().position(|it| it.kind == ItemKind::Cookpot && it.carried && it.pos == ADRIFT) else { return };
        let kitchens = self.supper.kitchens.clone();
        let near = |house: usize| {
            let door = kitchens.iter().find(|k| k.house == house)?.door;
            let ready = |p: &&crate::sitting::Place| matches!(p.kind, Kind::Table(k) if self.makings.all[k].done()) && same_shore(p.at, door) && self.sky_at(p.at).rain <= DRY;
            let tables = self.sitting.places.iter().filter(ready).map(|p| (p.at.distance(door), p.at));
            let (far, at) = tables.min_by(|a, b| a.0.total_cmp(&b.0))?;
            (far < OUT && self.guests(house).next().is_none()).then_some((far, house, at, door))
        };
        // One outdoor pot. If both islands have fish and a table, put it out
        // on this shore first. The other household can still have guests in.
        let ready = self.supper.pots.iter().filter(|(_, pot)| pot.kg > 0.0).filter_map(|(&house, _)| near(house));
        let away = |at| !same_shore(at, self.rover.pos.xz());
        let Some((_, house, at, door)) = ready.min_by(|a, b| away(a.2).cmp(&away(b.2)).then_with(|| a.0.total_cmp(&b.0))) else { return };
        let Some(cook) = self.spare_hands(&self.supper.errands, house, |p| !p.sheltering && !p.outdoors()) else {
            // Sat about with nothing in front of them, and the fish at home.
            for p in self.people.iter_mut().filter(|p| p.house == Some(house) && !p.young && p.drawn.is_some_and(|d| matches!(d.act, Act::Table | Act::Bench))) {
                p.drawn = None;
            }
            return;
        };
        let Some(put) = self.table_end(at, door) else { return };
        let Some(pot) = self.supper.pots.get_mut(&house) else { return };
        pot.served = true;
        let (bowls, helped) = (((pot.kg + pot.fruit) * EACH).round().clamp(2.0, HOLDS) as u8, pot.brought);
        let mut errands = Errands::default();
        errands.all.push(Errand::new(cook, item, put));
        self.people[cook].take_up(&self.world, cook, item, put);
        let (hands, lie) = (self.people[cook].hands(), Quat::from_rotation_y(-self.people[cook].heading));
        self.items[item].stand(hands, lie);
        self.fill(item, bowls);
        self.supper.feast = Some(Feast { house, at, item, stage: Stage::Out, bowls, helped, cook, had: BTreeMap::new(), errands, t: 0.0, empty: 0.0 });
    }

    /// It weighs what is in it.
    fn fill(&mut self, item: usize, bowls: u8) {
        self.items[item].mass = ItemKind::Cookpot.build().1 + BOWL * bowls as f32;
    }

    /// Ten times a second. `late` is any time but the evening.
    pub(crate) fn step_feast(&mut self, late: bool, dt: f32) {
        let Some(mut f) = self.supper.feast.clone() else { return self.put_the_pot_away() };
        f.t += dt;
        // On a rover it is out of their hands, until that has stopped beside the table with it.
        let still = self.rover.vel.length() < 0.3;
        f.errands.keep(&self.people, &self.items, dt, |e| self.aboard(e.item) && !(still && self.items[e.item].pos.xz().distance(f.at) < HANDED));
        let it = &self.items[f.item];
        if !it.carried && (it.rot * Vec3::Y).y < 0.5 && f.bowls > 0 {
            // All over the ground.
            f.bowls = 0;
            self.fill(f.item, 0);
        }
        let on = self.on_table(&f);
        if on {
            // Nobody has to go and get it any more.
            f.errands.all.clear();
        }
        let rains = self.sky_at(f.at).rain > DRY;
        match f.stage {
            Stage::Out if on => {
                (f.stage, f.t) = (Stage::Served, 0.0);
                if let Some(n) = self.sitting.near(f.at) {
                    let family = (0..self.people.len()).filter(|&i| self.people[i].house == Some(f.house));
                    self.sitting.places[n].mind.knows.extend(family);
                }
            }
            Stage::Served if on => {
                self.dish_out(&mut f, dt);
                f.empty = if f.bowls == 0 { f.empty + dt } else { 0.0 };
                let eating = self.people.iter().any(|p| p.bowl.is_some());
                let left = f.t > LINGERS && self.sitting.near(f.at).is_none_or(|n| self.sitting.places[n].sitters.is_empty());
                if !eating && (late || rains || left || f.empty > LINGERS) {
                    (f.stage, f.t) = (Stage::Back, 0.0);
                }
            }
            // Knocked off it, or taken away and left somewhere: back it goes, if there is anything in it.
            Stage::Out | Stage::Served => {
                if f.bowls == 0 || late || rains || f.t > FORGOTTEN {
                    (f.stage, f.t) = (Stage::Back, 0.0);
                } else if let Some(put) = self.table_end(f.at, self.items[f.item].pos.xz()) {
                    self.fetch_pot(&mut f, put);
                }
            }
            Stage::Back => {
                if self.take_the_pot_home(&mut f, on) || f.t > FORGOTTEN {
                    self.supper.feast = None;
                    return self.ate(&f);
                }
            }
        }
        self.supper.feast = Some(f);
    }

    /// Whether whoever has the carrying of it can get on with that, up from the table if need be.
    fn free_the_cook(&mut self, f: &mut Feast) -> bool {
        let sits = self.sitting.busy(f.cook);
        let p = &mut self.people[f.cook];
        if p.drawn.is_some_and(|d| d.act == Act::Table) {
            if p.bowl.is_none() {
                p.drawn = None;
            }
            return false;
        }
        if p.perched() || p.carrying.is_some() {
            return false;
        }
        if sits || p.drawn.is_some() || p.body.is_some() {
            // Something else has come up: whoever else there is.
            if let Some(who) = self.spare_hands(&f.errands, f.house, |p| p.drawn.is_none()) {
                f.cook = who;
            }
            return false;
        }
        true
    }

    fn fetch_pot(&mut self, f: &mut Feast, to: Put) {
        // It may be wanted somewhere else than when they went for it.
        f.errands.all.iter_mut().for_each(|e| e.to = to);
        let it = &self.items[f.item];
        let far = it.pos.xz().distance(f.at);
        let handed = !self.aboard(f.item) || self.rover.vel.length() < 0.3 && far < HANDED;
        if it.carried || it.vel.length() > 0.3 || far > FETCHED || !handed || f.errands.spoken(f.item) {
            return;
        }
        if self.free_the_cook(f) {
            f.errands.all.push(Errand::new(f.cook, f.item, to));
        }
    }

    /// A bowl for whoever is sat there with none.
    fn dish_out(&mut self, f: &mut Feast, dt: f32) {
        f.had.values_mut().for_each(|h| h.1 += dt);
        let Some(n) = self.sitting.near(f.at) else { return };
        // One at a time over the pot.
        if f.bowls == 0 || self.people.iter().any(|p| p.bowl.is_some_and(|b| b.at_pot())) {
            return;
        }
        let hungry = |&who: &usize| {
            let p = &self.people[who];
            let (bowls, since) = f.had.get(&who).copied().unwrap_or((0, f32::MAX));
            seated(p) && p.bowl.is_none() && p.wave <= 0.0 && bowls < SECONDS && since > BETWEEN
        };
        // Whoever has had least, and guests before the house.
        let turn = |who: &usize| (f.had.get(who).map_or(0, |h| h.0), self.people[*who].lives_at() == Some(f.house), *who);
        let Some(who) = self.sitting.places[n].sat().filter(hungry).min_by_key(turn) else { return };
        let first = !f.had.contains_key(&who);
        let bowls = f.had.get(&who).map_or(0, |h| h.0) + 1;
        f.had.insert(who, (bowls, 0.0));
        f.bowls -= 1;
        self.fill(f.item, f.bowls);
        let pot = self.items[f.item].pos;
        self.people[who].help_to(pot);
        if first && f.helped && self.rover.pos.xz().distance(f.at) < THANKS {
            self.people[who].grateful();
        }
    }

    /// True once it is in at the door.
    fn take_the_pot_home(&mut self, f: &mut Feast, on: bool) -> bool {
        let Some(kitchen) = self.supper.of(f.house).map(|k| self.supper.kitchens[k].clone()) else { return true };
        let p = &self.people[f.cook];
        if p.carrying == Some(f.item) {
            let home = p.at().distance(kitchen.door) < 0.45;
            if home {
                self.people[f.cook].hand_over();
                self.eaten(f.item);
            }
            return home;
        }
        if !on {
            self.fetch_pot(f, kitchen.into);
            return false;
        }
        // From the end of the table, where there is room to stand.
        let Some(put) = self.table_end(f.at, kitchen.door) else { return true };
        let there = Spot { at: put.stand, face: heading_to(put.at.xz() - put.stand), act: Act::Stand };
        if self.people[f.cook].drawn == Some(there) {
            let p = &mut self.people[f.cook];
            if p.act() == Some(Act::Stand) && p.at().distance(put.stand) < 0.5 {
                p.drawn = None;
                p.take_up(&self.world, f.cook, f.item, kitchen.into);
                self.items[f.item].carried = true;
                f.errands.all.push(Errand::new(f.cook, f.item, kitchen.into));
            }
        } else if self.free_the_cook(f) {
            self.people[f.cook].drawn = Some(there);
        }
        false
    }

    /// Everybody who had some knows the others better for it.
    fn ate(&mut self, f: &Feast) {
        let clock = self.clock;
        self.supper.pots.remove(&f.house);
        let cook = &mut self.people[f.cook];
        if cook.drawn.is_some_and(|d| d.act == Act::Stand) {
            cook.drawn = None;
        }
        let sat: Vec<usize> = f.had.keys().copied().collect();
        let came: Vec<usize> = sat.iter().copied().filter(|&i| self.people[i].lives_at() != Some(f.house)).collect();
        if let Some(&first) = came.iter().find(|&&i| !self.people[i].young) {
            self.at_house(f.house, Hand::Person(first), Event::CameRound { more: came.len() - 1 });
        }
        for &i in &sat {
            for &k in &sat {
                if self.people[k].lives_at() != self.people[i].lives_at() {
                    self.people[i].news.had_word(k, clock);
                }
            }
        }
    }

    /// Left lying about with nobody's supper in it, it is taken in when there is no rover to see.
    fn put_the_pot_away(&mut self) {
        let Some(i) = self.items.iter().position(|it| it.kind == ItemKind::Cookpot && it.pos != ADRIFT) else { return };
        let away = self.items[i].pos.distance(self.rover.pos) > UNSEEN;
        if away && !self.aboard(i) && !self.people.iter().any(|p| p.carrying == Some(i)) {
            self.eaten(i);
        }
    }
}

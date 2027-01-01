// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Fish, in at a door. One that turns up by a door, in the arms of whoever rowed
//! out for it (`boats.rs`), on the rack of a rover or straight out of a claw, is
//! taken in there, whoever caught it, and is supper that evening.
//!
//! More than a household can eat is a reason to have people round. The neighbours they have had
//! most to say to come over at dusk, as many as there is fish for, and go home to bed. Under one
//! roof they hear all there is to hear (`people::news`), and know one another better afterwards.
//! Nobody goes short without: a house that has had no fish has its supper by itself.
//!
//! With a table to have it at near by, they take it out there instead (`feast.rs`).

use crate::cargo::{ADRIFT, ItemKind};
use crate::errand::{Errand, Errands};
use crate::feast::Feast;
use crate::game::Game;
use crate::homes;
use crate::island::moor::same_shore;
use crate::pasts::{Event, Hand};
use crate::people::{Doing, Put, Resident};
use crate::world::World;
use glam::{Quat, Vec2, Vec3Swizzles};
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

/// A fish this near a door has been brought to it, m.
const HERE: f32 = 8.0;

/// When people set off to supper, and when they go home again, minutes of the day.
const DUSK: Range<f32> = 1020.0..1170.0;
const LATE: f32 = 1290.0;
/// How far anybody goes for it, m, how much further for a friend, and the rain they do it in.
const ROUND: f32 = 200.0;
const FRIEND: f32 = 12.0;
const DRY: f32 = 0.12;
/// Guests to a kilo of fish, and the most there is room for.
const EACH: f32 = 0.8;
const ROOM: f32 = 6.0;
/// Seconds between one look at who might come and the next.
const LOOK: f32 = 2.0;

/// What there is for supper at a house.
#[derive(Clone, Copy, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Pot {
    pub kg: f32,
    /// Salmonberries to share after the meal.
    #[serde(default, skip_serializing_if = "no_fruit")]
    pub fruit: f32,
    /// It is on the table. What comes in after that is for tomorrow.
    pub(crate) served: bool,
    /// The rover had something to do with it.
    #[serde(default)]
    pub(crate) brought: bool,
}

fn no_fruit(kg: &f32) -> bool { *kg == 0.0 }

impl Pot {
    pub fn of(kg: f32) -> Pot {
        Pot { kg, ..Pot::default() }
    }

    /// How many there is enough for, besides whoever lives there.
    pub fn seats(&self) -> usize {
        ((self.kg + self.fruit) * EACH).round().clamp(1.0, ROOM) as usize
    }
}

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
#[serde(default)]
pub struct Supper {
    pub(crate) errands: Errands,
    /// Which houses have enough to share.
    pub pots: BTreeMap<usize, Pot>,
    /// The one that is eaten out of doors, if any is.
    pub feast: Option<Feast>,
    look: f32,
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

    /// What lasts of it since the game changed. Whoever was out is at home.
    pub(crate) fn follow(&mut self, was: Supper, to: &crate::game::save::since::Moves) {
        let pots = was.pots.into_iter().filter(|(_, pot)| pot.kg.is_finite() && pot.fruit.is_finite());
        self.pots = pots.filter_map(|(house, pot)| Some((to.house(house)?, pot))).collect();
    }

    pub(crate) fn of(&self, house: usize) -> Option<usize> {
        self.kitchens.iter().position(|k| k.house == house)
    }

    pub fn busy(&self, who: usize) -> bool {
        self.errands.busy(who) || self.feast.as_ref().is_some_and(|f| f.busy(who))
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
    pub(crate) fn step_supper(&mut self, minute: f32, dt: f32) {
        let kitchens = self.supper.kitchens.clone();
        self.take_in(&kitchens);
        self.meet_fish(&kitchens, dt);
        self.step_feast(!(DUSK.start..LATE).contains(&minute), dt);
        self.supper.look -= dt;
        if self.supper.look <= 0.0 {
            self.supper.look = LOOK;
            if (DUSK.start..LATE).contains(&minute) {
                if DUSK.contains(&minute) && self.supper.feast.is_none() {
                    self.lay_the_table();
                }
                self.have_round(minute);
            } else {
                self.clear_the_table();
            }
        }
        self.chores.extend(self.supper.errands.all.iter().map(Errand::chore));
        self.chores.extend(self.supper.feast.iter().flat_map(Feast::chores));
    }

    /// This house has its supper out at a table.
    pub fn eats_out(&self, house: usize) -> bool {
        self.supper.feast.as_ref().is_some_and(|f| f.house == house)
    }

    /// Whether somebody is round at a neighbour's for supper, or on their way. Staying over the
    /// sound is something else (`crossing.rs`).
    pub fn round(&self, who: usize) -> bool {
        self.people[who].guest.is_some_and(|g| same_shore(g.door(), self.people[who].door))
    }

    /// Everybody who has come to supper at this house, or is coming.
    pub fn guests(&self, house: usize) -> impl Iterator<Item = usize> {
        (0..self.people.len()).filter(move |&i| self.people[i].house == Some(house) && self.round(i))
    }

    /// In, with nothing to go out for.
    fn in_for_the_evening(&self, who: usize) -> bool {
        let p = &self.people[who];
        p.doing == Doing::Indoors && p.drawn.is_none() && !p.sheltering && !self.engaged(who)
    }

    /// One household at a time sets off to somebody who has enough for them.
    fn have_round(&mut self, minute: f32) {
        if !DUSK.contains(&minute) {
            return;
        }
        self.supper.pots.values_mut().for_each(|pot| pot.served = true);
        let mut lives: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (i, p) in self.people.iter().enumerate() {
            lives.entry(p.lives_at().unwrap_or(usize::MAX)).or_default().push(i);
        }
        let kitchens = self.supper.kitchens.clone();
        let step = |house: usize| kitchens.iter().find(|k| k.house == house).map(|k| k.door);
        for (&house, pot) in self.supper.pots.iter().filter(|(house, _)| !self.eats_out(**house)) {
            let (Some(hosts), Some(door)) = (lives.get(&house), step(house)) else { continue };
            // Somebody has to be in to open the door.
            let free = pot.seats().saturating_sub(self.guests(house).count());
            if free == 0 || !hosts.iter().any(|&i| self.people[i].house == Some(house) && self.people[i].doing == Doing::Indoors) {
                continue;
            }
            let much = |home: usize, party: &[usize]| {
                let from = step(home)?;
                let far = from.distance(door);
                let grown = party.iter().any(|&i| !self.people[i].young);
                // Everybody goes or nobody does, and not if they have fish or company of their own.
                let can = home != house && grown && party.len() <= free && far < ROUND && same_shore(from, door)
                    && !self.supper.pots.contains_key(&home) && self.guests(home).next().is_none()
                    && party.iter().all(|&i| self.people[i].guest.is_none() && self.in_for_the_evening(i))
                    && self.sky_at(from).rain <= DRY;
                let words: u32 = party.iter().flat_map(|&i| hosts.iter().map(move |&k| (i, k))).map(|(i, k)| self.people[i].news.words(k)).sum();
                can.then_some(far - FRIEND * words.min(10) as f32)
            };
            let who = lives.iter().filter_map(|(&home, party)| Some((much(home, party)?, home)));
            let Some((_, home)) = who.min_by(|a, b| a.0.total_cmp(&b.0)) else { continue };
            let world = self.world.clone();
            for &i in &lives[&home] {
                self.people[i].set_off_to(&world, door, house, self.clock);
            }
            return;
        }
    }

    /// It is late: everybody who came goes home, better friends than they were.
    fn clear_the_table(&mut self) {
        let clock = self.clock;
        let done: Vec<usize> = self.supper.pots.iter().filter(|(house, pot)| pot.served && !self.eats_out(**house)).map(|(&house, _)| house).collect();
        for house in done {
            self.supper.pots.remove(&house);
            let sat: Vec<usize> = (0..self.people.len()).filter(|&i| self.people[i].house == Some(house) && self.people[i].doing == Doing::Indoors).collect();
            let came: Vec<usize> = sat.iter().copied().filter(|&i| self.round(i)).collect();
            if let Some(&first) = came.iter().find(|&&i| !self.people[i].young) {
                self.at_house(house, Hand::Person(first), Event::CameRound { more: came.len() - 1 });
            }
            for &i in &sat {
                let own = self.people[i].lives_at();
                for &k in &sat {
                    if self.people[k].lives_at() != own {
                        self.people[i].news.had_word(k, clock);
                    }
                }
            }
        }
        let world = self.world.clone();
        for i in 0..self.people.len() {
            if !self.round(i) {
                continue;
            }
            if self.in_for_the_evening(i) {
                self.people[i].set_off_home(&world);
            } else if self.people[i].doing == Doing::Walking && !self.engaged(i) {
                // It got late before they were there.
                self.people[i].go_back();
            }
        }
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
        let brought = self.items[item].brought;
        self.taken_in(item, kitchens[k].house, Hand::Person(who));
        let pot = self.supper.pots.entry(kitchens[k].house).or_default();
        // Late in the evening it keeps until the next.
        pot.kg += self.items[item].mass;
        pot.brought |= brought;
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

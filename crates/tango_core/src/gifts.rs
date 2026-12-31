// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Things sent from one house to another. A household with more than it needs
//! of something, fish or firewood, sends some to one that has run out. What is
//! sent comes out of the one store and goes into the other, and on the way there
//! it is a loose thing like any other.
//!
//! Near by, somebody walks round with it. Further than that it wants wheels. If
//! there is a rover standing outside they put it on the rack, point the way and
//! mark the house on the driver's map. Otherwise it goes out by the gate with a
//! name on it, for whoever comes along. Nobody has to take it: after a while it
//! is anybody's.
//!
//! Over the sound there is nobody to carry it. But a rover stood at the door with floats
//! on is as good as a boat, and that is when people think of whoever lives there.
//!
//! Whoever was sent something sends something back, once they have it to spare.
//!
//! Another sort of thing to send wants an arm in `spare`, `lacks`, `welcomes`,
//! `take_out` and `set_off`. Whatever takes it in asks [`Gifts::meant_for`]
//! first and calls `Game::gift_reached` after.

use crate::cargo::{self, Item, ItemKind};
use crate::chompy::Task;
use crate::errand::{Errand, Errands};
use crate::fishing::sized;
use crate::game::Game;
use crate::homes;
use crate::island::clear_of_things;
use crate::island::moor::same_shore;
use crate::people::{Doing, Put};
use crate::woodpiles::idle;
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};

/// What people send one another.
const GOODS: [ItemKind; 3] = [ItemKind::Fish, ItemKind::Driftwood, ItemKind::Peat];
/// Nobody walks further than this with something for somebody else, m.
const WALKS: f32 = 130.0;
/// With a rover at the door, anything further than this may as well go on it, m.
const ROUND_THE_CORNER: f32 = 45.0;
/// A rover this near the front step is standing outside, m.
const OUTSIDE: f32 = 14.0;
/// Days' worth of food a house keeps for itself, and has less than when it is short.
const KEEPS: f32 = 0.9;
const SHORT: f32 = 0.12;
/// The same of wood, in lengths.
const KEEPS_WOOD: f32 = 1.8;
const SHORT_WOOD: f32 = 0.05;
/// The least and the most fish worth sending, kg. Chompy can lift the most with ease.
const FISH: (f32, f32) = (1.2, 3.5);
/// Minutes of the day when anybody goes out with something.
const DAYTIME: std::ops::Range<f32> = 450.0..1230.0;
/// Seconds between one household thinking of it and the next.
const ASK: f32 = 8.0;
/// A house sends no more than one thing in this long, and remembers what it
/// was sent for this long, island seconds.
const AGAIN: f64 = 18.0 * 3600.0;
const REMEMBERS: f64 = 96.0 * 3600.0;
/// A house sees to itself first: down to the shore, or in by a neighbour's
/// fire. Without for this long, others have got to hear of it, island seconds.
const HEARD: f64 = 5.0 * 3600.0;
/// Left lying this long it is anybody's, island seconds.
const LEFT: f64 = 15.0 * 3600.0;
/// How many may be stood by gates at once, waiting for wheels.
const WAITING: usize = 3;

/// How whoever brought it out is getting rid of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Leg {
    /// On to the rack of the rover outside.
    Rack,
    /// Down by the gate.
    Gate,
    /// All the way there on foot, or it is out of their hands.
    Sent,
}

#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Gift {
    pub item: usize,
    /// The houses it goes from and to.
    pub from: usize,
    pub to: usize,
    pub who: usize,
    pub leg: Leg,
    /// Island seconds.
    since: f64,
    /// In return for something: nobody owes anybody for that.
    back: bool,
    /// The house it is for has been put on the driver's map.
    marked: bool,
}

/// One household has another to thank.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Debt {
    pub by: usize,
    pub to: usize,
    since: f64,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Gifts {
    pub all: Vec<Gift>,
    pub owed: Vec<Debt>,
    /// Who sent something lately, and when.
    gave: Vec<(usize, f64)>,
    /// Who has been without what, and since when.
    #[serde(default)]
    pub bare: Vec<(usize, ItemKind, f64)>,
    pub(crate) errands: Errands,
    ask: f32,
}

impl Gifts {
    pub fn of(&self, item: usize) -> Option<&Gift> {
        self.all.iter().find(|g| g.item == item)
    }

    /// This house has something of that one's to be thankful for.
    pub(crate) fn owe(&mut self, by: usize, to: usize, now: f64) {
        if !self.owed.iter().any(|d| d.by == by && d.to == to) {
            self.owed.push(Debt { by, to, since: now });
        }
    }

    /// Whether this house may take this in. A thing with no name on it is anybody's.
    pub(crate) fn meant_for(&self, item: usize, house: usize) -> bool {
        self.of(item).is_none_or(|g| g.to == house)
    }

    /// Every house that anything here goes by, for the save to keep the address of.
    pub(crate) fn homes(&self) -> impl Iterator<Item = usize> {
        let sent = self.all.iter().flat_map(|g| [g.from, g.to]);
        sent.chain(self.owed.iter().flat_map(|d| [d.by, d.to])).chain(self.gave.iter().map(|g| g.0)).chain(self.bare.iter().map(|b| b.0))
    }

    /// Houses have other numbers than when this was saved.
    pub(crate) fn rehouse(&mut self, house: impl Fn(usize) -> Result<usize, &'static str>) -> Result<(), String> {
        for g in &mut self.all {
            (g.from, g.to) = (house(g.from)?, house(g.to)?);
        }
        for d in &mut self.owed {
            (d.by, d.to) = (house(d.by)?, house(d.to)?);
        }
        for g in &mut self.gave {
            g.0 = house(g.0)?;
        }
        for b in &mut self.bare {
            b.0 = house(b.0)?;
        }
        Ok(())
    }
}

impl Game {
    /// What a house is called.
    pub fn house_name(&self, house: usize) -> &'static str {
        let at = self.world.obstacles[house].centre.xz();
        self.world.plots.all.iter().find(|p| p.centre.distance(at) < 0.5).map_or("", |p| p.name)
    }

    fn step_of(&self, house: usize) -> Vec2 {
        homes::doorstep(&self.world.obstacles[house])
    }

    /// Ten times a second, before anything that takes things in.
    pub(crate) fn step_gifts(&mut self, minute: f32, dt: f32) {
        self.see_gifts_off(dt);
        self.gifts.ask -= dt;
        if self.gifts.ask <= 0.0 {
            self.gifts.ask = ASK;
            let now = self.clock;
            self.gifts.gave.retain(|g| now - g.1 < AGAIN);
            self.gifts.owed.retain(|d| now - d.since < REMEMBERS);
            self.note_the_bare();
            if DAYTIME.contains(&minute) && self.sky.rain < 0.1 {
                self.think_of_neighbours();
            }
        }
        self.chores.extend(self.gifts.errands.all.iter().map(Errand::chore));
    }

    /// Whether this house has one of these over.
    fn spare(&self, kind: ItemKind, house: usize) -> bool {
        match kind {
            ItemKind::Fish => self.supper.of(house).is_some_and(|k| self.supper.larders[k] > self.supper.kitchens[k].eats * KEEPS + FISH.0),
            _ => self.fuel(house) == Some(kind) && self.woodpiles.left(house).is_some_and(|wood| wood >= KEEPS_WOOD + 1.0),
        }
    }

    /// What there is on this house's pile.
    fn fuel(&self, house: usize) -> Option<ItemKind> {
        let yard = self.woodpiles.of(house)?;
        Some(if self.woodpiles.yards[yard].peat { ItemKind::Peat } else { ItemKind::Driftwood })
    }

    /// Whether anything can be got from one of these houses to the other: by land, or
    /// on a rover that swims.
    fn can_reach(&self, from: usize, to: usize, outside: bool) -> bool {
        same_shore(self.step_of(from), self.step_of(to)) || outside && self.rover.spec.buoyant > 1.5
    }

    /// Who is without, and who no longer is.
    fn note_the_bare(&mut self) {
        let was = std::mem::take(&mut self.gifts.bare);
        for house in self.supper.kitchens.iter().map(|k| k.house) {
            // What is sent has to say where it goes.
            if self.house_name(house).is_empty() {
                continue;
            }
            for kind in GOODS {
                if !self.lacks(kind, house) {
                    continue;
                }
                let since = was.iter().find(|b| b.0 == house && b.1 == kind).map_or(self.clock, |b| b.2);
                self.gifts.bare.push((house, kind, since));
            }
        }
    }

    /// Whether this house has been without for long enough that others know.
    fn in_want(&self, kind: ItemKind, house: usize) -> bool {
        self.gifts.bare.iter().any(|b| b.0 == house && b.1 == kind && self.clock - b.2 >= HEARD)
    }

    /// Whether this house has next to none, and none is on its way.
    fn lacks(&self, kind: ItemKind, house: usize) -> bool {
        let short = match kind {
            ItemKind::Fish => self.supper.of(house).is_some_and(|k| self.in_hand(k, house) < self.supper.kitchens[k].eats * SHORT),
            _ => self.woodpiles.left(house).is_some_and(|wood| wood < SHORT_WOOD),
        };
        let same = |other: ItemKind| (other == ItemKind::Fish) == (kind == ItemKind::Fish);
        short && !self.gifts.all.iter().any(|g| g.to == house && same(self.items[g.item].kind))
    }

    /// Whether a house with some already would still find a use for it.
    fn welcomes(&self, kind: ItemKind, house: usize) -> bool {
        match kind {
            ItemKind::Fish => self.supper.of(house).is_some_and(|k| self.supper.larders[k] < self.supper.kitchens[k].eats * 1.5),
            _ => self.woodpiles.left(house).is_some_and(|wood| wood < crate::woodpiles::FULL - 1.5),
        }
    }

    /// Out of the store, as a thing somebody can carry.
    fn take_out(&mut self, kind: ItemKind, from: usize, to: usize) -> Option<usize> {
        if kind == ItemKind::Fish {
            let (k, other) = (self.supper.of(from)?, self.supper.of(to)?);
            let i = self.items.iter().position(Game::uncaught)?;
            let over = self.supper.larders[k] - self.supper.kitchens[k].eats * KEEPS;
            let kg = self.supper.kitchens[other].eats.min(over).clamp(FISH.0, FISH.1);
            self.supper.larders[k] = (self.supper.larders[k] - kg).max(0.0);
            (self.items[i].half, self.items[i].mass) = (sized(kg), kg);
            return Some(i);
        }
        let k = self.woodpiles.of(from)?;
        if kind == ItemKind::Peat {
            let i = self.items.iter().position(crate::peat::uncut)?;
            self.woodpiles.piles[k].wood -= 1.0;
            self.items[i].mass = crate::peat::weighs(0.0);
            return Some(i);
        }
        let i = (0..self.items.len()).find(|&i| self.items[i].kind == kind && self.flotsam.has(i))?;
        self.woodpiles.piles[k].wood -= 1.0;
        self.flotsam.back_from_sea(i);
        Some(i)
    }

    /// The rover is standing where somebody at this house could put something on it.
    fn waits_outside(&self, house: usize) -> bool {
        self.parked() && self.step_of(house).distance(self.rover.pos.xz()) < OUTSIDE && self.rack_free(None)
    }

    /// Nothing is on the rack but this, and Chompy is not busy over it.
    pub(crate) fn rack_free(&self, but: Option<usize>) -> bool {
        self.arm.held.is_none() && self.arm.chompy.task == Task::Rest && (0..self.items.len()).all(|i| Some(i) == but || self.items[i].carried || !self.on_rover(i))
    }

    /// Somebody in this house who could go out now, and will go near the rover if it comes to that.
    fn sender(&self, house: usize, rover: bool) -> Option<usize> {
        self.spare_hands(&self.gifts.errands, house, false, |p| !p.outdoors() && idle(p) && !(rover && p.news.rover() == Some(false)))
    }

    /// One household at a time.
    fn think_of_neighbours(&mut self) {
        let mut lived: Vec<usize> = self.supper.kitchens.iter().map(|k| k.house).collect();
        // Whoever has a rover outside thinks of it first.
        let here = self.rover.pos.xz();
        lived.sort_by(|&a, &b| self.step_of(a).distance(here).total_cmp(&self.step_of(b).distance(here)));
        let waiting = self.gifts.all.iter().filter(|g| self.items[g.item].pos.xz().distance(self.step_of(g.from)) < OUTSIDE).count();
        for &from in &lived {
            if self.gifts.gave.iter().any(|g| g.0 == from) || !GOODS.iter().any(|&k| self.spare(k, from)) {
                continue;
            }
            let door = self.step_of(from);
            let far = |to: usize| self.step_of(to).distance(door);
            let outside = self.waits_outside(from);
            // What they owe comes before what they could do for anybody.
            let owed = self.gifts.owed.iter().filter(|d| d.by == from && !self.house_name(d.to).is_empty() && self.can_reach(from, d.to, outside)).find_map(|d| {
                let kind = GOODS.into_iter().find(|&k| self.spare(k, from) && self.welcomes(k, d.to))?;
                Some((d.to, kind, true))
            });
            let needed = || {
                GOODS.into_iter().filter(|&k| self.spare(k, from)).find_map(|kind| {
                    let short = lived.iter().copied().filter(|&to| to != from && self.in_want(kind, to) && self.can_reach(from, to, outside));
                    // On wheels it may as well be whoever is hardest to get to. On foot it is whoever is nearest.
                    let nearer = |a: &usize, b: &usize| far(*a).total_cmp(&far(*b));
                    let to = if outside { short.max_by(nearer) } else { short.min_by(nearer) };
                    to.map(|to| (to, kind, false))
                })
            };
            let Some((to, kind, back)) = owed.or_else(needed) else { continue };
            let walk = far(to) <= WALKS;
            // They would sooner have nothing to do with one that knocks people over.
            let loader = if outside && far(to) > ROUND_THE_CORNER { self.sender(from, true) } else { None };
            if loader.is_none() && !walk && waiting >= WAITING {
                continue;
            }
            // Nobody stands a thing by the gate for a boat that may never come.
            if loader.is_none() && !same_shore(door, self.step_of(to)) {
                continue;
            }
            let Some(who) = loader.or_else(|| self.sender(from, false)) else { continue };
            let leg = if loader.is_some() { Leg::Rack } else if walk { Leg::Sent } else { Leg::Gate };
            if self.send(who, from, to, kind, leg, back) {
                return;
            }
        }
    }

    /// Out they come with it. False if there is nothing to send or nowhere to put it.
    fn send(&mut self, who: usize, from: usize, to: usize, kind: ItemKind, leg: Leg, back: bool) -> bool {
        if leg == Leg::Gate && self.by_the_gate(kind, from).is_none() {
            return false;
        }
        let Some(item) = self.take_out(kind, from, to) else { return false };
        let p = &mut self.people[who];
        p.bring_out(&self.world, item);
        let it = &mut self.items[item];
        it.stand(p.hands(), Quat::IDENTITY);
        (it.carried, it.favour) = (true, 0.0);
        self.gifts.all.push(Gift { item, from, to, who, leg, since: self.clock, back, marked: false });
        self.gifts.gave.push((from, self.clock));
        if back {
            self.gifts.owed.retain(|d| !(d.by == from && d.to == to));
        }
        self.set_off(self.gifts.all.len() - 1);
        self.sent_off(who, from, to, kind);
        true
    }

    /// Have one household send another something here and now, if anybody is in
    /// to see to it (tools and tests, not play).
    pub fn send_gift(&mut self, from: usize, to: usize, kind: ItemKind) -> bool {
        let wheels = self.waits_outside(from);
        let near = self.step_of(from).distance(self.step_of(to)) <= WALKS;
        let leg = if wheels { Leg::Rack } else if near { Leg::Sent } else { Leg::Gate };
        self.sender(from, wheels).is_some_and(|who| self.send(who, from, to, kind, leg, false))
    }

    /// Where this one goes on this leg of it, as an errand for whoever has it.
    fn set_off(&mut self, n: usize) {
        let g = self.gifts.all[n];
        self.gifts.errands.all.retain(|e| e.item != g.item);
        let kind = self.items[g.item].kind;
        let to = match g.leg {
            Leg::Rack => self.over_the_rack(g.who, g.item),
            Leg::Gate => self.by_the_gate(kind, g.from),
            Leg::Sent => None,
        };
        // Or all the way there, and in at the door like any other.
        let fish = kind == ItemKind::Fish;
        let door = || if fish { self.supper.of(g.to).map(|k| self.supper.kitchens[k].into) } else { self.woodpiles.of(g.to).map(|y| self.woodpiles.yards[y].onto) };
        let Some(put) = to.or_else(door) else { return };
        let errand = Errand::new(g.who, g.item, put, true);
        self.people[g.who].see_to(errand.chore());
        // Listed at once: with no such chore they would think they had none.
        self.chores.push(errand.chore());
        let errands = match to {
            Some(_) => &mut self.gifts.errands,
            None if fish => &mut self.supper.errands,
            None => &mut self.woodpiles.errands,
        };
        errands.all.push(errand);
        if to.is_none() {
            self.gifts.all[n].leg = Leg::Sent;
        }
    }

    /// On to the middle of the rack, from whichever side they come to first.
    pub(crate) fn over_the_rack(&self, who: usize, item: usize) -> Option<Put> {
        let (r, p, half) = (&self.rover, &self.people[who], self.items[item].half);
        let side = (r.rot * Vec3::X).xz().normalize_or(Vec2::X);
        let middle = cargo::rack_centre(r).xz();
        let stands = [side, -side].map(|s| middle + s * (r.spec.body_half.x + 0.55));
        let gap = |s: &Vec2| s.distance(p.at());
        let stand = stands.into_iter().filter(|s| p.can_stand(&self.world, *s)).min_by(|a, b| gap(a).total_cmp(&gap(b)))?;
        Some(Put { at: cargo::on_rack(r, half), stand, lie: r.rot, fix: 0.0 })
    }

    /// On the ground to one side of the foot of the steps.
    fn by_the_gate(&self, kind: ItemKind, house: usize) -> Option<Put> {
        let at = self.world.obstacles[house].centre.xz();
        let plot = self.world.plots.all.iter().find(|p| p.centre.distance(at) < 0.5)?;
        let foot = plot.local(plot.gate());
        let spots = [1.5, -1.5, 2.1, -2.1].into_iter().flat_map(|x| [0.0, -0.6, 0.5].map(|z| plot.out(foot + Vec2::new(x, z))));
        let clear = |s: &Vec2| {
            clear_of_things(&self.world, *s, 0.35)
                && self.world.slope_at(s.x, s.y) < 0.35
                && self.world.dry(s.x, s.y)
                && self.items.iter().all(|it| it.pos.xz().distance(*s) > 0.6)
        };
        let spot = spots.into_iter().find(clear)?;
        let lies = Item::on_ground(kind, &self.world, spot.x, spot.y, plot.yaw);
        let stand = spot.lerp(plot.gate(), 0.6 / spot.distance(plot.gate()).max(0.6));
        Some(Put { at: lies.pos, stand, lie: lies.rot, fix: 0.0 })
    }

    /// Keep up with everything that has been sent.
    fn see_gifts_off(&mut self, dt: f32) {
        for n in (0..self.gifts.all.len()).rev() {
            let g = self.gifts.all[n];
            let held = self.people[g.who].carrying == Some(g.item);
            if self.items[g.item].pos == crate::flotsam::ADRIFT {
                // The sea has it, name and all.
                self.gifts.all.remove(n);
                continue;
            }
            if g.leg == Leg::Rack && held {
                self.follow_the_rack(n);
            } else if g.leg != Leg::Sent && !held {
                self.let_go_of(n);
            }
            // Whoever takes it on can read who it is for.
            if !g.marked && self.on_rover(g.item) {
                self.gifts.all[n].marked = true;
                self.atlas.mark(self.step_of(g.to));
            }
            let it = &self.items[g.item];
            let lies = !it.carried && !self.aboard(g.item) && it.pos.distance(self.rover.pos) > 30.0;
            if lies && self.clock - g.since > LEFT {
                self.gifts.all.remove(n);
                if self.items[g.item].kind == ItemKind::Fish {
                    self.supper.ashore(g.item, None, self.clock);
                }
            }
        }
        let mut errands = std::mem::take(&mut self.gifts.errands);
        errands.keep(&self.people, &self.items, dt, |_| false);
        self.gifts.errands = errands;
    }

    /// The rover may have rolled on a bit since they came out, or gone altogether.
    fn follow_the_rack(&mut self, n: usize) {
        let g = self.gifts.all[n];
        let there = self.parked() && self.people[g.who].at().distance(self.rover.pos.xz()) < OUTSIDE + 4.0 && self.rack_free(Some(g.item));
        if !there {
            let near = self.step_of(g.from).distance(self.step_of(g.to)) <= WALKS;
            self.gifts.all[n].leg = if near { Leg::Sent } else { Leg::Gate };
            self.set_off(n);
            return;
        }
        let Some(put) = self.over_the_rack(g.who, g.item) else { return };
        if let Some(e) = self.gifts.errands.all.iter_mut().find(|e| e.item == g.item && e.to.at.distance(put.at) > 0.05) {
            e.to = put;
        }
    }

    /// Set down, or knocked out of their hands. Either way it is a loose thing again.
    fn let_go_of(&mut self, n: usize) {
        let g = self.gifts.all[n];
        self.gifts.all[n].leg = Leg::Sent;
        self.gifts.errands.all.retain(|e| e.item != g.item);
        let it = &mut self.items[g.item];
        if !it.carried {
            return;
        }
        it.carried = false;
        it.vel = Vec3::ZERO;
        it.wake();
        if g.leg == Leg::Rack {
            let door = self.step_of(g.to);
            let p = &mut self.people[g.who];
            p.show_way(Vec3::new(door.x, p.pos.y + 1.0, door.y));
        }
    }

    /// It is in, or on the pile. Whoever lives there will not forget it.
    pub(crate) fn gift_reached(&mut self, item: usize) {
        let Some(n) = self.gifts.all.iter().position(|g| g.item == item) else { return };
        let g = self.gifts.all.remove(n);
        if !g.back {
            self.gifts.owe(g.to, g.from, self.clock);
        }
    }

    /// Whether somebody is on their way out with something, or seeing it off.
    pub(crate) fn sending(&self, who: usize) -> bool {
        self.gifts.errands.busy(who) || matches!(self.people[who].doing, Doing::Showing(_))
    }
}

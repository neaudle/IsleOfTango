// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Salmonberries. They ripen on thickets in the damp shelter of the hills
//! (`island/brambles.rs`), and what has been picked takes days to come again.
//! A household with a basket that has not been lately walks out with it by
//! day, children too, fills it and carries it home. Nobody knows a thicket is bare until they have stood
//! in front of it.
//!
//! A basket is open, and a loose thing like any other: what it weighs over
//! `EMPTY` is what is in it. Berries stay in for as long as whatever carries
//! them goes gently ([`Game::jolt_baskets`]). That is worked out from what the
//! basket itself feels, so a corner, a kerb, a slope and a clumsy claw all count.
//!
//! A basket that turns up at a door is taken in there, whoever picked them.

use crate::cargo::{self, Item, ItemKind};
use crate::chompy::Task;
use crate::errand::{Errand, Errands, idle};
use crate::game::save::since::Moves;
use crate::game::{DAY, Game, TIME_RATE};
use crate::people::{Act, Doing, Put, Resident, Spot, heading_to, lift};
use crate::rover::{GRAVITY, STEP};
use crate::supper::Kitchen;
use crate::world::{Look, World};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use std::sync::Arc;

/// What a basket weighs with nothing in it, and how much it holds heaped up, kg.
pub const EMPTY: f32 = 0.7;
pub const HEAPED: f32 = 3.6;
/// What Chompy can gather in one bite, kg.
pub const MOUTHFUL: f32 = HEAPED / 8.0;
/// Where the baskets are while they hang indoors.
pub const STOWED: Vec3 = Vec3::new(24.0, -50.0, 24.0);
/// What there is on one bush with every berry ripe, kg, and how long a bare one takes, days.
const BUSH: f32 = 2.2;
const RIPENS: f32 = 3.0;
/// Kg a second into the basket from the lead picker and a young helper.
const PICKS: f32 = 0.084;
const PICKS_YOUNG: f32 = 0.035;
/// With less than this on it a thicket is bare, kg.
const BARE: f32 = 0.35;
/// Seconds at one side of a bush before they try another.
const SHIFTS: f32 = 17.0;
/// Minutes of the day for setting out, and for being on the way home.
const DAYTIME: std::ops::Range<f32> = 500.0..1010.0;
const LATE: f32 = 1150.0;
/// How far anybody walks for them, m from the door as the gull flies.
const AFIELD: f32 = 420.0;
/// How many thickets they try before they make do with what they have.
const TRIES: u32 = 3;
/// How many households are out at once, and how long before one goes again, island seconds.
const OUT: usize = 2;
const AGAIN: f64 = 2.0 * DAY;
/// A thicket somebody found bare is not worth the walk for this long, island seconds.
const REMEMBERS: f64 = 40.0 * 3600.0;
/// A basket this near a door has been brought to it, m.
const HERE: f32 = 8.0;
/// A rover this near the basket could carry it, m, if home is further than that.
const BY: f32 = 20.0;
/// Leave room for the basket to roll downhill while they fill it.
pub const PARK_BY_PATCH: f32 = BY - 4.0;
const FAR: f32 = 60.0;
/// Seconds between one household thinking of it and the next.
const ASK: f32 = 5.0;
/// Left lying this long the gulls have them, island seconds.
const GULLS: f64 = 12.0 * 3600.0;
/// Seconds before anybody who cannot get on with it gives it up.
const ASTRAY: f32 = 480.0;

/// Some bushes growing together.
#[derive(Clone, Debug)]
pub struct Thicket {
    pub at: Vec2,
    /// Which of the world's obstacles they are.
    pub bushes: Vec<usize>,
    /// Where to stand and pick, all round it.
    pub spots: Vec<Spot>,
}

impl Thicket {
    /// Every one there is, as they were planted: the bushes of one have the same tint.
    pub fn all(world: &World, people: &[Resident]) -> Vec<Thicket> {
        let Some(broad) = people.iter().max_by(|a, b| a.build.bulk.total_cmp(&b.build.bulk)) else { return Vec::new() };
        let mut groups: std::collections::BTreeMap<u8, Vec<usize>> = Default::default();
        for (i, ob) in world.obstacles.iter().enumerate().filter(|(_, o)| o.look == Look::Salmonberry) {
            groups.entry(ob.tint).or_default().push(i);
        }
        let one = |bushes: Vec<usize>| {
            let at = bushes.iter().map(|&b| world.obstacles[b].centre.xz()).sum::<Vec2>() / bushes.len() as f32;
            let round = |b: &usize| {
                let middle = world.obstacles[*b].centre.xz();
                (0..10).filter_map(move |k| {
                    let way = Vec2::from_angle(k as f32 * std::f32::consts::TAU / 10.0);
                    // Up against the leaf, whichever side of it that is.
                    let edge = (1..30).map(|n| middle + way * n as f32 * 0.1).find(|p| broad.can_stand(world, *p))?;
                    let fits = world.dry(edge.x, edge.y) && world.slope_at(edge.x, edge.y) < 0.6;
                    fits.then(|| Spot { at: edge, face: heading_to(-way), act: Act::Pick })
                })
            };
            let mut spots: Vec<Spot> = Vec::new();
            for s in bushes.iter().flat_map(round) {
                if spots.iter().all(|o| o.at.distance(s.at) > 0.75) {
                    spots.push(s);
                }
            }
            Thicket { at, bushes, spots }
        };
        groups.into_values().map(one).filter(|t| t.spots.len() >= 4).collect()
    }

    /// Kg on it with every berry ripe.
    pub fn holds(&self) -> f32 {
        self.bushes.len() as f32 * BUSH
    }

    /// The place to stand on the side they come from.
    fn nearest(&self, from: Vec2) -> Spot {
        *self.spots.iter().min_by(|a, b| a.at.distance(from).total_cmp(&b.at.distance(from))).expect("somewhere to stand")
    }
}

/// A basket, and which house it hangs in.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Basket {
    pub item: usize,
    pub house: usize,
    /// How much was in it when its pickers last had it, kg.
    pub filled: f32,
    /// How fast it was going, and what it feels of its own weight, m/s and m/s².
    was: Vec3,
    felt: Vec3,
    /// Since when it has been left lying, island seconds.
    left: Option<f64>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Leg {
    /// On the way there with an empty basket.
    Out,
    Picking,
    /// On to a rover that is stood by.
    Rack,
    Home,
}

/// Somebody out with a basket.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Trip {
    pub who: usize,
    /// A child who came too.
    pub with: Option<usize>,
    pub basket: usize,
    pub house: usize,
    pub thicket: usize,
    pub leg: Leg,
    #[serde(default)]
    pub(crate) heard: Option<Leg>,
    tries: u32,
    /// Seconds of this leg, and at this side of the bush.
    t: f32,
    here: f32,
}

/// Some lying on the ground where they fell.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Spill {
    pub at: Vec3,
    pub kg: f32,
    when: f64,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Berries {
    /// How much is ripe on each thicket, kg.
    pub ripe: Vec<f32>,
    pub baskets: Vec<Basket>,
    pub trips: Vec<Trip>,
    pub spilt: Vec<Spill>,
    pub(crate) errands: Errands,
    /// Which house went when, and which found which thicket bare when.
    pub went: Vec<(usize, f64)>,
    bare: Vec<(usize, usize, f64)>,
    ask: f32,
    #[serde(skip)]
    pub thickets: Arc<Vec<Thicket>>,
}

/// How much is in this basket, kg.
pub fn inside(it: &Item) -> f32 {
    (it.mass - EMPTY).max(0.0)
}

impl Berries {
    // Before stock is bound, a checkpoint from before baskets must still round-trip.
    pub(crate) fn absent(&self) -> bool {
        self.baskets.is_empty() && self.ripe.is_empty() && self.went.is_empty()
    }

    pub fn new(world: &World, people: &[Resident], items: &[Item], kitchens: &[Kitchen]) -> Berries {
        let mut all = Berries::default();
        all.see(world, people, items, kitchens);
        all
    }

    /// Everything about it that follows from the island, and whatever an
    /// island from before there were any is missing.
    pub(crate) fn see(&mut self, world: &World, people: &[Resident], items: &[Item], kitchens: &[Kitchen]) {
        self.thickets = Thicket::all(world, people).into();
        if self.ripe.len() != self.thickets.len() {
            let luck = |t: &Thicket| world.scatter(t.at.x as i32, t.at.y as i32, 1601);
            self.ripe = self.thickets.iter().map(|t| t.holds() * (0.45 + 0.55 * luck(t))).collect();
            self.trips.clear();
            self.bare.clear();
        }
        let baskets: Vec<usize> = (0..items.len()).filter(|&i| items[i].kind == ItemKind::Basket).collect();
        if self.baskets.len() == baskets.len() {
            return;
        }
        // Whoever has least far to go keeps one, and children to help count for a good deal.
        let far = |k: &Kitchen| {
            let walk = self.thickets.iter().map(|t| t.at.distance(k.door)).fold(f32::MAX, f32::min);
            walk - if people.iter().any(|p| p.young && p.house == Some(k.house)) { 90.0 } else { 0.0 }
        };
        let mut keepers: Vec<&Kitchen> = kitchens.iter().collect();
        keepers.sort_by(|a, b| far(a).total_cmp(&far(b)));
        let basket = |(item, k): (usize, &Kitchen)| Basket { item, house: k.house, filled: 0.0, was: Vec3::ZERO, felt: Vec3::Y * GRAVITY, left: None };
        self.baskets = baskets.into_iter().zip(keepers).map(basket).collect();
    }

    /// What lasts of how it was before the game changed.
    pub(crate) fn follow(&mut self, was: Berries, to: &Moves) {
        self.went = was.went.into_iter().filter_map(|(house, when)| Some((to.house(house)?, when))).collect();
        self.spilt = was.spilt;
        // Thickets have nothing to tell them by, only how many there are.
        if was.ripe.len() == self.ripe.len() {
            self.ripe = was.ripe;
            self.bare = was.bare.into_iter().filter_map(|(house, thicket, when)| Some((to.house(house)?, thicket, when))).collect();
        }
        for b in was.baskets {
            let now = to.item(b.item).and_then(|item| self.baskets.iter_mut().find(|n| n.item == item));
            if let (Some(now), Some(house)) = (now, to.house(b.house)) {
                (now.house, now.filled, now.left) = (house, b.filled, b.left);
            }
        }
    }

    pub fn busy(&self, who: usize) -> bool {
        self.trips.iter().any(|t| t.who == who || t.with == Some(who)) || self.errands.busy(who)
    }

    /// Off somebody's basket and on to the ground.
    fn spill(&mut self, at: Vec3, kg: f32, when: f64) {
        /// How many heaps there can be about before the oldest has gone, and how wide one is, m.
        const MOST: usize = 70;
        const WIDE: f32 = 0.45;
        if let Some(s) = self.spilt.iter_mut().rev().find(|s| s.at.distance_squared(at) < WIDE * WIDE) {
            s.kg += kg;
            return;
        }
        if self.spilt.len() >= MOST {
            self.spilt.remove(0);
        }
        self.spilt.push(Spill { at, kg, when });
    }
}

/// Share of what is over the brim that goes in a second, and how far the pull on
/// it can be off square to the basket before any does, as a slope: heaped, and
/// with only a layer in the bottom.
const POURS: f32 = 1.5;
const BRIM: (f32, f32) = (0.44, 1.5);
/// Knocked upwards harder than this, they jump, in weights.
const JUMPS: f32 = 2.6;

impl Game {
    /// Every step: what is in each basket feels what the basket does.
    pub(crate) fn jolt_baskets(&mut self) {
        for n in 0..self.berries.baskets.len() {
            let b = &mut self.berries.baskets[n];
            let it = &mut self.items[b.item];
            if it.carried || it.asleep {
                // In somebody's arms, or lying where it was put.
                (b.was, b.felt) = (it.vel, Vec3::Y * GRAVITY);
                if it.carried || (it.rot * Vec3::Y).y > 0.8 {
                    continue;
                }
            }
            let pull = (it.vel - std::mem::replace(&mut b.was, it.vel)) / STEP + Vec3::Y * GRAVITY;
            // They roll about for a moment before they go over the edge.
            b.felt = b.felt.lerp(pull.clamp_length_max(8.0 * GRAVITY), 1.0 - (-14.0 * STEP).exp());
            let kg = inside(it);
            if kg <= 0.0 {
                continue;
            }
            let felt = it.rot.inverse() * b.felt;
            let full = (kg / HEAPED).min(1.0);
            let lean = felt.xz().length() / felt.y.max(0.15 * GRAVITY);
            let over = (lean - (BRIM.1 + (BRIM.0 - BRIM.1) * full.sqrt())).clamp(0.0, 2.0) + 0.5 * (felt.y / GRAVITY - JUMPS).clamp(0.0, 3.0) * full;
            let wet = it.sunk > 0.3;
            let lost = if wet { STEP } else { over * POURS * (0.3 + kg) * STEP }.min(kg);
            if lost <= 0.0 {
                continue;
            }
            it.mass -= lost;
            let (x, z) = (it.pos.x, it.pos.z);
            if !wet {
                let at = Vec3::new(x, self.world.height(x, z), z);
                self.berries.spill(at, lost, self.clock);
            }
        }
    }

    /// Ten times a second, with the rest of what there is to do (`works.rs`).
    pub(crate) fn step_berries(&mut self, minute: f32, dt: f32) {
        let island = dt * TIME_RATE as f32;
        let thickets = self.berries.thickets.clone();
        for (ripe, t) in self.berries.ripe.iter_mut().zip(thickets.iter()) {
            *ripe = (*ripe + t.holds() * island / (RIPENS * DAY as f32)).min(t.holds());
        }
        let now = self.clock;
        self.berries.spilt.retain(|s| now - s.when < GULLS);
        let kitchens = self.supper.kitchens.clone();
        self.take_berries_in(&kitchens);
        let mut trips = std::mem::take(&mut self.berries.trips);
        trips.retain_mut(|t| {
            t.t += dt;
            let on = self.see_to_trip(t, &kitchens, &thickets, minute, dt);
            if !on {
                self.done_picking(t);
            }
            on
        });
        self.berries.trips = trips;
        self.see_to_baskets(&kitchens, dt);
        self.berries.ask -= dt;
        if self.berries.ask <= 0.0 {
            self.berries.ask = ASK;
            self.berries.went.retain(|w| now - w.1 < AGAIN);
            self.berries.bare.retain(|b| now - b.2 < REMEMBERS);
            self.send_picking(&kitchens, &thickets, minute);
        }
        self.chores.extend(self.berries.errands.all.iter().map(Errand::chore));
    }

    /// Nothing out there draws them any more.
    fn done_picking(&mut self, t: &Trip) {
        for who in [Some(t.who), t.with].into_iter().flatten() {
            if self.people[who].drawn.is_some_and(|d| d.act == Act::Pick) {
                self.people[who].drawn = None;
            }
        }
    }

    /// Whoever has a basket at home, has not been lately and can think of a thicket.
    fn send_picking(&mut self, kitchens: &[Kitchen], thickets: &[Thicket], minute: f32) {
        if !DAYTIME.contains(&minute) || self.sky.rain > 0.1 || self.weather.threatens(self.clock, 3.0) || self.berries.trips.len() >= OUT {
            return;
        }
        // Leave plenty of people free in town. A second party can still go later in the day.
        let today = self.berries.went.iter().filter(|(_, when)| (*when / DAY) as u32 == self.day()).count();
        if today >= OUT || self.berries.went.iter().any(|(_, when)| self.clock - when < 3600.0) {
            return;
        }
        let could = |b: &&Basket| !self.supper.pots.contains_key(&b.house) && self.items[b.item].pos == STOWED && !self.berries.went.iter().any(|w| w.0 == b.house);
        let all: Vec<_> = self.berries.baskets.iter().filter(could).filter_map(|b| Some((kitchens.iter().position(|k| k.house == b.house)?, b.item))).collect();
        // Give children first pick across households before sending an adult on foot.
        let mut adult = None;
        for (k, basket) in all {
            let Some(thicket) = self.likely(kitchens[k].house, kitchens[k].door, AFIELD, thickets) else { continue };
            let house = kitchens[k].house;
            if let Some(who) = self.young_picker(house, None) {
                self.go_picking(who, basket, thicket);
                return;
            }
            if adult.is_none() {
                adult = self.spare_hands(&self.berries.errands, house, |p| !p.outdoors() && idle(p))
                    .map(|who| (who, basket, thicket));
            }
        }
        if let Some((who, basket, thicket)) = adult {
            self.go_picking(who, basket, thicket);
        }
    }

    /// The nearest thicket that this house has no reason to think is bare.
    fn likely(&self, house: usize, from: Vec2, far: f32, thickets: &[Thicket]) -> Option<usize> {
        let gap = |t: &usize| thickets[*t].at.distance(from);
        let known = |t: &usize| self.berries.bare.iter().any(|b| b.0 == house && b.1 == *t);
        // Nobody crowds a neighbour off one.
        let taken = |t: &usize| self.berries.trips.iter().any(|o| o.thicket == *t && o.house != house);
        (0..thickets.len()).filter(|t| gap(t) < far && !known(t) && !taken(t)).min_by(|a, b| gap(a).total_cmp(&gap(b)))
    }

    fn young_picker(&self, house: usize, except: Option<usize>) -> Option<usize> {
        (0..self.people.len()).find(|&i| {
            let p = &self.people[i];
            Some(i) != except && p.young && p.house == Some(house) && !p.outdoors() && idle(p) && !self.engaged(i)
        })
    }

    /// Off they go with a basket and, if available, a young helper.
    pub fn go_picking(&mut self, who: usize, basket: usize, thicket: usize) {
        let Some(house) = self.people[who].house else { return };
        let with = self.young_picker(house, Some(who));
        let p = &mut self.people[who];
        p.bring_out(&self.world, basket);
        self.items[basket].stand(p.hands(), Quat::IDENTITY);
        self.items[basket].carried = true;
        self.items[basket].favour = 0.0;
        self.berries.went.push((house, self.clock));
        let mut t = Trip { who, with, basket, house, thicket, leg: Leg::Out, heard: None, tries: 1, t: 0.0, here: 0.0 };
        self.set_out(&mut t);
        self.berries.trips.push(t);
    }

    /// To the thicket they have in mind, the child as well.
    fn set_out(&mut self, t: &mut Trip) {
        let thickets = self.berries.thickets.clone();
        let there = &thickets[t.thicket];
        let spot = there.nearest(self.people[t.who].at());
        (t.leg, t.t) = (Leg::Out, 0.0);
        // To one side of where they will stand, out from under their feet.
        let side = Vec2::new(spot.face.cos(), spot.face.sin());
        let p = &self.people[t.who];
        let at = [side, -side].map(|s| spot.at + s * 0.6).into_iter().find(|s| p.can_stand(&self.world, *s)).unwrap_or(spot.at - side.perp() * 0.6);
        let lies = Item::on_ground(ItemKind::Basket, &self.world, at.x, at.y, 0.0);
        self.basket_to(t, Put { at: lies.pos, stand: spot.at, lie: lies.rot, fix: 0.0 });
        if let Some(child) = t.with {
            let beside = there.spots.iter().filter(|s| s.at.distance(spot.at) > 0.95 && s.at.distance(at) > 0.6).min_by(|a, b| a.at.distance(spot.at).total_cmp(&b.at.distance(spot.at)));
            self.people[child].drawn = beside.copied();
        }
    }

    /// The basket goes there, whether it is in their hands or has to be picked up first.
    fn basket_to(&mut self, t: &Trip, to: Put) {
        self.berries.errands.all.retain(|e| e.item != t.basket);
        let errand = Errand::new(t.who, t.basket, to);
        let p = &mut self.people[t.who];
        if p.carrying == Some(t.basket) {
            p.see_to(errand.chore());
            if matches!(p.doing, Doing::Walking | Doing::At(_)) {
                p.doing = Doing::Carrying;
            }
        }
        // Listed at once: with no such chore they would think they had none.
        self.chores.push(errand.chore());
        self.berries.errands.all.push(errand);
    }

    /// How one of them is getting on. False when there is no more to it.
    fn see_to_trip(&mut self, t: &mut Trip, kitchens: &[Kitchen], thickets: &[Thicket], minute: f32, dt: f32) -> bool {
        let Some(k) = kitchens.iter().position(|k| k.house == t.house) else { return false };
        let has = self.people[t.who].carrying == Some(t.basket);
        if self.people[t.who].body.is_some() {
            // First things first.
            return true;
        }
        let kg = inside(&self.items[t.basket]);
        if !has && self.aboard(t.basket) && t.leg != Leg::Rack {
            // Somebody has seen a use for a rover.
            self.berries.errands.all.retain(|e| e.item != t.basket);
            self.trust_the_rover(t, kitchens[k].door, kg);
            return false;
        }
        let spoken = self.berries.errands.all.iter().any(|e| e.item == t.basket);
        let enough = minute > LATE || self.weather.threatens(self.clock, 1.5) || self.people[t.who].sheltering || t.t > ASTRAY;
        match t.leg {
            Leg::Picking => return self.pick(t, &kitchens[k], thickets, enough, dt),
            Leg::Out | Leg::Home if !has && !self.items[t.basket].carried => {
                // It went out of their hands on the way: back for it.
                if !spoken {
                    if t.t > ASTRAY || self.berries.errands.spoken(t.basket) {
                        return false;
                    }
                    self.carry_home(t, &kitchens[k]);
                }
            }
            Leg::Out if !has => {
                // Down it goes, and it is a loose thing again.
                self.set_loose(t.basket);
                self.berries.errands.all.retain(|e| e.item != t.basket);
                (t.leg, t.t, t.here) = (Leg::Picking, 0.0, 0.0);
                self.people[t.who].drawn = Some(thickets[t.thicket].nearest(self.people[t.who].at()));
            }
            Leg::Out if enough || !spoken => self.carry_home(t, &kitchens[k]),
            Leg::Rack if !has => {
                if self.items[t.basket].carried {
                    self.set_loose(t.basket);
                    self.berries.errands.all.retain(|e| e.item != t.basket);
                    self.trust_the_rover(t, kitchens[k].door, kg);
                    return false;
                }
                // Dropped half way over.
                if !spoken {
                    self.carry_home(t, &kitchens[k]);
                }
            }
            Leg::Rack => {
                let near = self.rover.pos.xz().distance(self.people[t.who].at()) < BY + 3.0;
                match self.over_the_rack(t.who, t.basket).filter(|_| near && self.parked() && self.rack_free(Some(t.basket)) && spoken) {
                    Some(put) => {
                        if let Some(e) = self.berries.errands.all.iter_mut().find(|e| e.item == t.basket && e.to.at.distance(put.at) > 0.05) {
                            e.to = put;
                        }
                    }
                    None => self.carry_home(t, &kitchens[k]),
                }
            }
            // Something kept them from it too long. It still has to get home.
            Leg::Home if has && !spoken => self.basket_to(t, kitchens[k].into),
            // Taken in (`take_berries_in`), or set down and left.
            Leg::Home if !has => return false,
            _ => {}
        }
        true
    }

    fn set_loose(&mut self, item: usize) {
        let it = &mut self.items[item];
        (it.carried, it.vel, it.ang) = (false, Vec3::ZERO, Vec3::ZERO);
        it.wake();
    }

    /// Home on their own feet. A child has had enough of it as well.
    fn carry_home(&mut self, t: &mut Trip, kitchen: &Kitchen) {
        self.done_picking(t);
        (t.leg, t.t) = (Leg::Home, 0.0);
        self.basket_to(t, kitchen.into);
    }

    /// It is on the rover. They show the driver where it goes, and walk after it.
    fn trust_the_rover(&mut self, t: &Trip, door: Vec2, kg: f32) {
        let p = &mut self.people[t.who];
        if p.pos.distance(self.rover.pos) > 25.0 {
            return;
        }
        if kg < 0.3 {
            // An empty basket, and somebody has driven off with it.
            p.shrug = 1.9;
            return;
        }
        p.show_way(Vec3::new(door.x, p.pos.y + 1.0, door.y));
        if let Some(b) = self.berries.baskets.iter_mut().find(|b| b.item == t.basket) {
            b.filled = kg;
        }
    }

    /// A basket carrier close enough to offer the empty bed to.
    pub fn picker_nearby(&self) -> Option<usize> {
        self.berries.trips.iter().find_map(|t| {
            let p = &self.people[t.who];
            (p.young && t.leg == Leg::Out && p.carrying == Some(t.basket) && p.lift().is_none()
                && p.news.rover() != Some(false) && p.pos.distance(self.rover.pos) < lift::HAILS
                && p.at().distance(self.berries.thickets[t.thicket].at) > lift::NEAR)
                .then_some(t.who)
        })
    }

    pub fn bed_passenger(&self) -> bool {
        self.people.iter().any(lift::on_rack)
    }

    pub fn can_take_picker(&self) -> Option<usize> {
        self.picker_nearby().filter(|&who| self.parked() && self.rover.spec.has_bed()
            && self.trailer.as_ref().is_none_or(|t| !t.hitched && !t.could_hitch(&self.rover))
            && self.rack_free(None) && lift::can_board(&self.people[who], &self.world, &self.rover))
    }

    pub fn take_picker(&mut self) -> bool {
        let Some(who) = self.can_take_picker() else { return false };
        let Some(e) = self.berries.errands.all.iter().find(|e| e.who == who) else { return false };
        lift::board_rack(&mut self.people[who], &self.world, &self.rover, e.to.stand);
        true
    }

    /// Only while travelling together. Leave the driver's own map marks alone.
    pub fn berry_ride(&self) -> Option<(usize, Vec2)> {
        self.berries.trips.iter().find_map(|t| {
            let p = &self.people[t.who];
            let ride = p.lift()?;
            (t.leg == Leg::Out && p.carrying == Some(t.basket)).then_some((t.who, ride.to))
        })
    }

    /// Nothing is on the rack but this, and Chompy is not busy over it.
    pub(crate) fn rack_free(&self, but: Option<usize>) -> bool {
        self.arm.held.is_none() && self.arm.chompy.task == Task::Rest && !self.bed_passenger()
            && (0..self.items.len()).all(|i| Some(i) == but || self.items[i].carried || !self.on_rover(i))
    }

    /// On to the middle of the rack, from whichever side they come to first.
    fn over_the_rack(&self, who: usize, item: usize) -> Option<Put> {
        let (r, p, half) = (&self.rover, &self.people[who], self.items[item].half);
        let side = (r.rot * Vec3::X).xz().normalize_or(Vec2::X);
        let middle = cargo::rack_centre(r).xz();
        let stands = [side, -side].map(|s| middle + s * (r.spec.body_half.x + 0.55));
        let gap = |s: &Vec2| s.distance(p.at());
        let stand = stands.into_iter().filter(|s| p.can_stand(&self.world, *s)).min_by(|a, b| gap(a).total_cmp(&gap(b)))?;
        Some(Put { at: cargo::on_rack(r, half), stand, lie: r.rot, fix: 0.0 })
    }

    /// At the bush, berry by berry.
    fn pick(&mut self, t: &mut Trip, kitchen: &Kitchen, thickets: &[Thicket], enough: bool, dt: f32) -> bool {
        let there = &thickets[t.thicket];
        let basket = self.items[t.basket].pos;
        if !there.spots.iter().any(|s| s.at.distance(basket.xz()) < 2.0) {
            // It has rolled off, or been shoved.
            if self.berries.errands.spoken(t.basket) {
                return false;
            }
            self.set_out(t);
            return true;
        }
        t.here += dt;
        for (who, rate) in [(Some(t.who), PICKS), (t.with, PICKS_YOUNG)] {
            let Some(who) = who else { continue };
            let p = &self.people[who];
            if p.doing != Doing::At(Act::Pick) || p.talk.is_some_and(|t| !t.passing()) {
                continue;
            }
            let eats = if p.young { 2.0 } else { 1.05 };
            let kg = (rate * dt).min(self.berries.ripe[t.thicket] / eats);
            self.berries.ripe[t.thicket] -= kg * eats;
            let it = &mut self.items[t.basket];
            it.mass = (it.mass + kg).min(EMPTY + HEAPED);
        }
        if t.here > SHIFTS {
            t.here = 0.0;
            // On round the bush, a step or two at a time, and not on to each other's feet.
            for (who, turn) in [(Some(t.who), 0), (t.with, 1)] {
                let Some(who) = who else { continue };
                let at = self.people[who].at();
                let mut near: Vec<Spot> = there.spots.iter().copied().filter(|s| s.at.distance(at) > 0.5 && (0.5..3.4).contains(&s.at.distance(basket.xz()))).collect();
                near.sort_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)));
                let free = |s: &&Spot| [Some(t.who), t.with].into_iter().flatten().all(|o| o == who || self.people[o].drawn.is_none_or(|d| d.at.distance(s.at) > 0.95));
                let next = near.iter().filter(free).nth((t.t as usize / 7 + turn) % 2).copied();
                if next.is_some() {
                    self.people[who].drawn = next;
                }
            }
        }
        let kg = inside(&self.items[t.basket]);
        let arrived = self.people[t.who].doing == Doing::At(Act::Pick);
        let bare = arrived && self.berries.ripe[t.thicket] < BARE;
        if bare {
            self.berries.bare.push((t.house, t.thicket, self.clock));
        }
        if !(kg > HEAPED * 0.96 || enough || bare) {
            return true;
        }
        if let Some(b) = self.berries.baskets.iter_mut().find(|b| b.item == t.basket) {
            b.filled = kg;
        }
        // Stood in front of a bare one: on to another, if there is time and one near enough.
        if bare && !enough && kg < HEAPED * 0.5 && t.tries < TRIES {
            let from = self.people[t.who].at();
            if let Some(next) = self.likely(t.house, from, AFIELD * 0.6, thickets) {
                if kg < 0.3 {
                    self.people[t.who].shrug = 1.9;
                }
                (t.thicket, t.tries) = (next, t.tries + 1);
                self.set_out(t);
                return true;
            }
        }
        let wheels = kitchen.door.distance(basket.xz()) > FAR && self.parked() && self.rover.pos.xz().distance(basket.xz()) < BY && self.rack_free(None) && self.people[t.who].news.rover() != Some(false);
        if let Some(put) = self.over_the_rack(t.who, t.basket).filter(|_| wheels) {
            self.done_picking(t);
            (t.leg, t.t) = (Leg::Rack, 0.0);
            self.basket_to(t, put);
        } else {
            self.carry_home(t, kitchen);
        }
        true
    }

    /// Whoever has got as far as their door with a basket is in with it.
    fn take_berries_in(&mut self, kitchens: &[Kitchen]) {
        let home = |b: &Basket| {
            let who = self.people.iter().position(|p| p.carrying == Some(b.item))?;
            let k = kitchens.iter().position(|k| self.people[who].house == Some(k.house))?;
            let bound = self.berries.errands.all.iter().any(|e| e.item == b.item && e.to == kitchens[k].into);
            (bound && self.people[who].at().distance(kitchens[k].door) < 0.45).then_some((who, k, b.item))
        };
        let Some((who, k, item)) = self.berries.baskets.iter().find_map(home) else { return };
        self.people[who].hand_over();
        self.berries.errands.all.retain(|e| e.item != item);
        for t in self.berries.trips.clone().iter().filter(|t| t.basket == item) {
            self.done_picking(t);
        }
        self.berries.trips.retain(|t| t.basket != item);
        let to = kitchens[k].house;
        let fruit = inside(&self.items[item]);
        if fruit >= BARE {
            let pot = self.supper.pots.entry(to).or_default();
            pot.fruit += fruit;
            pot.brought |= self.items[item].brought;
        }
        self.taken_in(item, to, crate::pasts::Hand::Person(who));
        self.hang_up(item);
        let Some(b) = self.berries.baskets.iter_mut().find(|b| b.item == item) else { return };
        // The basket stays where it ended up.
        b.house = to;
    }

    /// Emptied, and back on its nail.
    fn hang_up(&mut self, item: usize) {
        let it = &mut self.items[item];
        it.stand(STOWED, Quat::IDENTITY);
        (it.carried, it.favour, it.mass) = (true, 0.0, EMPTY);
    }

    /// Baskets that nobody is out with: brought to a door, or left lying.
    fn see_to_baskets(&mut self, kitchens: &[Kitchen], dt: f32) {
        let still = self.rover.vel.length() < 0.3;
        let by_door = |at: Vec2| {
            let near = |k: &usize| kitchens[*k].door.distance(at);
            (0..kitchens.len()).min_by(|a, b| near(a).total_cmp(&near(b))).filter(|k| near(k) < HERE)
        };
        let mut errands = std::mem::take(&mut self.berries.errands);
        let out: Vec<usize> = self.berries.trips.iter().map(|t| t.basket).collect();
        // Driven off with, it is nobody's to fetch.
        errands.keep(&self.people, &self.items, dt, |e| {
            self.aboard(e.item) && !(still && by_door(self.items[e.item].pos.xz()).is_some_and(|k| kitchens[k].into == e.to))
        });
        for n in 0..self.berries.baskets.len() {
            let b = self.berries.baskets[n];
            let it = &self.items[b.item];
            let (at, aboard) = (it.pos.xz(), self.aboard(b.item));
            // They have just got it into their hands: how much of it is there?
            let short = it.carried && b.left.is_some() && b.filled > 1.0 && inside(it) < b.filled * 0.4;
            let lies = !it.carried && !out.contains(&b.item);
            if short && let Some(p) = self.people.iter_mut().find(|p| p.carrying == Some(b.item)) {
                (p.shrug, p.wave) = (1.9, 0.0);
            }
            self.berries.baskets[n].left = lies.then(|| b.left.unwrap_or(self.clock));
            if !lies || errands.spoken(b.item) || aboard && !still {
                continue;
            }
            if let Some(k) = by_door(at) {
                if let Some(who) = self.spare_hands(&errands, kitchens[k].house, |p| !p.sheltering || aboard) {
                    errands.all.push(Errand::new(who, b.item, kitchens[k].into));
                }
            } else if b.left.is_some_and(|t| self.clock - t > GULLS) && self.rover.pos.xz().distance(at) > 30.0 {
                // Somebody comes across it in the end, and the gulls have had the rest.
                self.hang_up(b.item);
                self.berries.baskets[n].left = None;
            }
        }
        self.berries.errands = errands;
    }
}

impl Game {
    /// Use what's on the bed first. On an empty bed open a spare from the
    /// circulating stock. Never borrow one already promised to a picking party.
    pub fn picking_basket(&self) -> Option<usize> {
        let mut spare = None;
        for b in &self.berries.baskets {
            if self.on_rover(b.item) {
                // As for residents, a little space under the brim keeps a
                // parked rover on a bank from endlessly topping up spills.
                return (inside(&self.items[b.item]) <= HEAPED * 0.96).then_some(b.item);
            }
            if self.items[b.item].pos == STOWED && !self.berries.trips.iter().any(|t| t.basket == b.item) {
                spare = Some(b.item);
            }
        }
        spare.filter(|_| self.rover.spec.has_bed() && self.rack_free(None))
    }

    pub fn pick_cluster(&mut self, thicket: usize, at: Vec3) {
        let Some(basket) = self.picking_basket() else { return };
        let it = &mut self.items[basket];
        if self.arm.chompy.task != Task::Rest || self.arm.held.is_some() || self.arm.solve(&self.rover, at).is_none() {
            return;
        }
        let Some(t) = self.berries.thickets.get(thicket) else { return };
        if self.berries.ripe[thicket] <= 0.0 || !t.bushes.iter().any(|&i| self.world.obstacles[i].centre.distance_squared(at) < 4.0) {
            return;
        }
        if it.pos == STOWED {
            it.stand(cargo::on_rack(&self.rover, it.half), self.rover.rot);
            it.carried = false;
            it.vel = self.rover.vel;
        }
        self.arm.chompy.start(Task::Pluck { at, thicket, basket });
    }

    pub(crate) fn pluck(&mut self) {
        let Task::Pluck { thicket, basket, .. } = self.arm.chompy.task else { return };
        self.arm.chompy.start(Task::Rest);
        let Some(ripe) = self.berries.ripe.get_mut(thicket) else { return };
        let Some(it) = self.items.get(basket).filter(|it| it.kind == ItemKind::Basket && !it.carried) else { return };
        let kg = ripe.min(MOUTHFUL).min(HEAPED - inside(it));
        if kg > 0.0 {
            *ripe -= kg;
            self.arm.chompy.start(Task::Pour { basket, kg });
        }
    }

    pub(crate) fn pour(&mut self) {
        let Task::Pour { basket, kg } = self.arm.chompy.task else { return };
        let at = self.arm.grip(&self.rover);
        self.arm.chompy.start(Task::Rest);
        let mut lost = kg;
        if let Some(it) = self.items.get_mut(basket).filter(|it| it.kind == ItemKind::Basket && !it.carried)
            && (it.rot * Vec3::Y).y > 0.7
            && (at - it.pos).xz().length() < it.half.x
            && at.y > it.pos.y + it.half.y
        {
            let add = kg.min((HEAPED - inside(it)).max(0.0));
            it.mass += add;
            lost -= add;
        }
        if lost > 0.0 {
            self.berries.spill(at.with_y(self.world.height(at.x, at.z)), lost, self.clock);
        }
    }
}

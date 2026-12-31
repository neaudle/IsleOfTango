// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Firewood by the houses. A house with a woodpile heats itself off it, and
//! every hour the stove is in there is less of it. Whoever lives there goes down
//! to the shore for more while there is still some left. Driftwood is
//! driftwood: a length that turns up in the yard, on the rack of a rover or
//! straight out of a claw, goes on the pile like any other.
//!
//! On the other island there is no driftwood, and the pile is peat out of the moss
//! (`peat.rs`). A stove does not mind which it gets.
//!
//! With none left there is no fire and no smoke, and nobody sits in a cold
//! house all evening, or one with nothing to eat (`supper.rs`), if a neighbour has
//! a fire in and a pot on it. They go round there, and come home to bed, or as
//! soon as home has what it was short of.
//!
//! [`Yard`] is where a pile is, worked out from the island. [`Pile`] is what
//! changes. The tides that bring the wood are in `flotsam.rs`.

use crate::cargo::{Item, ItemKind};
use crate::errand::{Errand, Errands};
use crate::game::Game;
use crate::game::drays::DRIVEN;
use crate::homes;
use crate::pasts::Hand;
use crate::peat;
use crate::people::{Act, Doing, Put, Resident, Spot};
use crate::world::{Look, World};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};

/// The most lengths a pile holds.
pub const FULL: f32 = 6.0;
/// How long one keeps a stove in, island seconds.
const LASTS: f32 = 16.0 * 3600.0;
/// How much the most careful household likes to have in hand. The least
/// careful goes for more when there is none.
const CAREFUL: f32 = 1.8;
/// Minutes of the day: for going down to the shore, for seeing to wood that
/// has turned up, and for sitting with the neighbours.
const DAYTIME: std::ops::Range<f32> = 480.0..990.0;
const AWAKE: std::ops::Range<f32> = 390.0..1350.0;
const EVENING: std::ops::Range<f32> = 1000.0..1335.0;
/// Wood this near a pile, or the front door, has been brought to it, m.
const HERE: f32 = 8.0;
/// How far anybody goes for a length, m from their house as the gull flies.
const AFIELD: f32 = 320.0;
/// How far off a neighbour still is one, m, and how many a room is full with.
const ROUND: f32 = 130.0;
const COMPANY: usize = 4;
/// Seconds between one person thinking of going somewhere and the next.
const ASK: f32 = 5.0;

/// A woodpile, and the house it is there for.
#[derive(Clone, Debug)]
pub struct Yard {
    /// Which of the world's obstacles they are.
    pub house: usize,
    pub rack: usize,
    /// On to the top of it.
    pub onto: Put,
    door: Vec2,
    /// It is over the sound, and burns peat.
    pub peat: bool,
    /// With less than this left, somebody goes for more.
    low: f32,
    /// Some are down there before breakfast is cleared, and some get round to it
    /// after lunch: minutes of the day. With none at all it does not wait.
    ready: f32,
}

impl Yard {
    /// Every one that belongs to a house with somebody in it.
    pub fn all(world: &World, people: &[Resident]) -> Vec<Yard> {
        let homes: std::collections::BTreeSet<usize> = people.iter().filter_map(|p| p.house).collect();
        let racks = world.obstacles.iter().enumerate().filter(|(_, o)| o.look == Look::Woodpile);
        let mut all: Vec<Yard> = Vec::new();
        for (rack, ob) in racks {
            let gap = |h: &usize| world.obstacles[*h].centre.xz().distance(ob.centre.xz());
            let Some(house) = (0..world.obstacles.len()).filter(|&h| world.obstacles[h].look == Look::House).min_by(|a, b| gap(a).total_cmp(&gap(b))) else { continue };
            if !homes.contains(&house) || all.iter().any(|y| y.house == house) {
                continue;
            }
            // From the side that is not against the wall.
            let out = -ob.to_local(world.obstacles[house].centre).x.signum();
            let side = |along: f32| (ob.centre + ob.dir_to_world(Vec3::new(out * (ob.half.x + 0.5), 0.0, along))).xz();
            let stand = [0.0, 0.7, -0.7, 1.2, -1.2].map(side).into_iter().find(|s| world.slope_at(s.x, s.y) < 0.6).unwrap_or(side(0.0));
            let across = ob.centre + ob.dir_to_world(ob.to_local(Vec3::new(stand.x, ob.centre.y, stand.y)) * Vec3::Z);
            let half = ItemKind::Driftwood.build().0;
            all.push(Yard {
                house,
                rack,
                onto: Put {
                    at: across.with_y(ob.centre.y + ob.half.y + half.y),
                    stand,
                    lie: Quat::from_rotation_y(ob.yaw + std::f32::consts::FRAC_PI_2),
                    fix: 0.0,
                },
                door: homes::doorstep(&world.obstacles[house]),
                peat: ob.centre.z > crate::island::sound::SHORE,
                low: (world.scatter(ob.centre.x as i32, ob.centre.z as i32, 1402) * 1.5 - 0.5).max(0.01) * CAREFUL,
                ready: DAYTIME.start + 390.0 * world.scatter(ob.centre.x as i32, ob.centre.z as i32, 1403),
            });
        }
        all
    }

    /// How far this is from the pile or the door, whichever is nearer.
    fn off(&self, at: Vec2) -> f32 {
        self.onto.at.xz().distance(at).min(self.door.distance(at))
    }

    /// Whether this thing is lying on top of it.
    fn topped(&self, world: &World, it: &Item) -> bool {
        let ob = &world.obstacles[self.rack];
        let q = ob.to_local(it.pos);
        q.x.abs() < ob.half.x + 0.1 && q.z.abs() < ob.half.z + 0.1 && (-0.05..0.35).contains(&(q.y - ob.half.y))
    }
}

#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Pile {
    /// How much there is, in lengths of driftwood.
    pub wood: f32,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Woodpiles {
    /// One to a yard, in the same order.
    pub piles: Vec<Pile>,
    pub(crate) errands: Errands,
    ask: f32,
    #[serde(skip)]
    pub yards: std::sync::Arc<Vec<Yard>>,
}

impl Woodpiles {
    pub fn new(world: &World, people: &[Resident]) -> Woodpiles {
        let yards = Yard::all(world, people);
        // Some have been down to the shore lately, and some have been putting it off.
        let had = |y: &Yard| {
            let at = world.obstacles[y.rack].centre;
            Pile { wood: (world.scatter(at.x as i32, at.z as i32, 1401) * 4.6 - 0.6).max(0.0) }
        };
        Woodpiles { piles: yards.iter().map(had).collect(), yards: yards.into(), ..Default::default() }
    }

    pub(crate) fn of(&self, house: usize) -> Option<usize> {
        self.yards.iter().position(|y| y.house == house)
    }

    /// How much this house has left, if it burns wood.
    pub fn left(&self, house: usize) -> Option<f32> {
        self.of(house).map(|k| self.piles[k].wood)
    }

    /// Whether this house has nothing to light.
    pub fn cold(&self, house: usize) -> bool {
        self.left(house).is_some_and(|wood| wood <= 0.0)
    }

    /// Whether the household of this yard would still go out for more.
    pub(crate) fn short(&self, yard: usize) -> bool {
        self.piles[yard].wood < self.yards[yard].low
    }

    /// Somebody is seeing to this length for their own pile.
    pub fn wants(&self, item: usize) -> bool {
        self.errands.spoken(item)
    }
}

/// With nothing else to go out for, and no reason not to.
pub(crate) fn idle(p: &Resident) -> bool {
    !p.sheltering && p.carrying.is_none() && p.chase.is_none() && p.body.is_none() && p.drawn.is_none()
}

/// On the way to a neighbour's, or sat there.
fn visiting(p: &Resident) -> Option<Vec2> {
    p.drawn.filter(|s| s.act == Act::Visit).map(|s| s.at)
}

impl Game {
    /// Ten times a second, with the rest of what there is to do (`works.rs`).
    pub(crate) fn step_woodpiles(&mut self, minute: f32, dt: f32) {
        let yards = self.woodpiles.yards.clone();
        for (yard, pile) in yards.iter().zip(&mut self.woodpiles.piles) {
            if self.lit.contains(&yard.house) {
                pile.wood = (pile.wood - dt * crate::game::TIME_RATE as f32 / LASTS).max(0.0);
            }
        }
        self.pile_up(&yards);
        self.fetch_wood(&yards, minute, dt);
        self.woodpiles.ask -= dt;
        let ask = self.woodpiles.ask <= 0.0;
        if ask {
            self.woodpiles.ask = ASK;
            self.send_for_wood(&yards, minute);
        }
        self.sit_with_neighbours(minute, ask);
        self.chores.extend(self.woodpiles.errands.all.iter().map(Errand::chore));
    }

    /// Whatever has got as far as the top of a pile is part of it.
    fn pile_up(&mut self, yards: &[Yard]) {
        for i in 0..self.items.len() {
            let it = &self.items[i];
            if !peat::burns(it) || peat::uncut(it) || self.flotsam.has(i) || self.people.iter().any(|p| p.carrying == Some(i)) {
                continue;
            }
            let put = |y: &Yard| if it.carried { it.pos.distance(y.onto.at) < 0.05 } else { it.vel.length() < 0.3 && y.topped(&self.world, it) };
            let Some(k) = yards.iter().position(put) else { continue };
            if self.woodpiles.piles[k].wood > FULL - 0.5 || self.aboard(i) || !self.gifts.meant_for(i, yards[k].house) {
                continue;
            }
            let by = match self.woodpiles.errands.all.iter().find(|e| e.item == i) {
                _ if self.items[i].favour > 0.0 => Hand::Rover,
                Some(e) => Hand::Person(e.who),
                None => Hand::Nobody,
            };
            self.good_turn(i);
            self.taken_in(i, yards[k].house, by);
            self.gift_reached(i);
            self.woodpiles.piles[k].wood = (self.woodpiles.piles[k].wood + 1.0).min(FULL);
            self.woodpiles.errands.all.retain(|e| e.item != i);
            self.cast_adrift(i);
        }
    }

    /// See to what has turned up in the yard, and keep up with who is out for some.
    fn fetch_wood(&mut self, yards: &[Yard], minute: f32, dt: f32) {
        let mut errands = std::mem::take(&mut self.woodpiles.errands);
        let still = self.rover.vel.length() < 0.3;
        // A load that has driven off again is nobody's, and neither is one on
        // the shore that a rover got to first.
        errands.keep(&self.people, &self.items, dt, |e| self.aboard(e.item) && !(still && yards.iter().any(|y| y.onto == e.to && y.off(self.items[e.item].pos.xz()) < HERE)));
        if AWAKE.contains(&minute) {
            for i in 0..self.items.len() {
                let it = &self.items[i];
                if !peat::burns(it) || it.carried || errands.spoken(i) || self.put_by(i) || !(still || !self.aboard(i)) {
                    continue;
                }
                let at = it.pos.xz();
                let near = |y: &Yard| y.off(at);
                let Some((k, yard)) = yards.iter().enumerate().filter(|(_, y)| self.gifts.meant_for(i, y.house)).min_by(|a, b| near(a.1).total_cmp(&near(b.1))) else { continue };
                let coming = errands.all.iter().filter(|e| e.to == yard.onto).count() as f32;
                if near(yard) > HERE || self.woodpiles.piles[k].wood + coming > FULL - 0.5 {
                    continue;
                }
                if let Some(who) = self.spare_hands(&errands, yard.house, true, |p| p.at().distance(at) < ROUND) {
                    errands.all.push(Errand::new(who, i, yard.onto, true));
                    continue;
                }
                // Or whoever has set off for some further away turns back for it.
                let nearer = |e: &&mut Errand| {
                    let (p, other) = (&self.people[e.who], self.items[e.item].pos.xz());
                    e.to == yard.onto && p.carrying.is_none() && yard.off(other) > HERE && p.at().distance(at) < p.at().distance(other)
                };
                if let Some(e) = errands.all.iter_mut().find(nearer) {
                    *e = Errand::new(e.who, i, yard.onto, true);
                }
            }
        }
        self.woodpiles.errands = errands;
    }

    /// Somebody of this household who could go and see to it.
    /// Only wood arriving at home can interrupt a search along the shore.
    pub(crate) fn spare_hands(&self, errands: &Errands, house: usize, wood_delivery: bool, fit: impl Fn(&Resident) -> bool) -> Option<usize> {
        (0..self.people.len()).find(|&i| {
            let p = &self.people[i];
            p.house == Some(house)
                && !p.young
                && p.carrying.is_none()
                && p.chase.is_none()
                && p.body.is_none()
                && matches!(p.doing, Doing::Indoors | Doing::Walking | Doing::At(_))
                && !errands.busy(i)
                && (!self.engaged(i) || wood_delivery && self.gleaning.busy(i))
                && fit(p)
        })
    }

    /// Whoever has least left goes first, to see what there is (`gleaning.rs`).
    fn send_for_wood(&mut self, yards: &[Yard], minute: f32) {
        if !DAYTIME.contains(&minute) || self.sky.rain > 0.1 {
            return;
        }
        let mut low: Vec<usize> = (0..yards.len()).filter(|&k| self.woodpiles.short(k) && (minute > yards[k].ready || self.woodpiles.piles[k].wood <= 0.0) && !self.gleaning.has(k) && !self.peats.out.iter().any(|o| o.yard == k) && !self.woodpiles.errands.all.iter().any(|e| e.to == yards[k].onto)).collect();
        low.sort_by(|&a, &b| self.woodpiles.piles[a].wood.total_cmp(&self.woodpiles.piles[b].wood));
        for k in low {
            if let Some(who) = self.spare_hands(&self.woodpiles.errands, yards[k].house, false, |p| !p.outdoors() && idle(p))
                && if yards[k].peat { self.go_cutting(who, k) } else { self.go_gleaning(who, k, AFIELD) }
            {
                return;
            }
        }
    }

    /// Who goes round to a neighbour with a fire in, and when they go home.
    fn sit_with_neighbours(&mut self, minute: f32, ask: bool) {
        let evening = EVENING.contains(&minute);
        for p in &mut self.people {
            if let Some(there) = visiting(p) {
                let warm = self.lit.iter().any(|&h| homes::doorstep(&self.world.obstacles[h]).distance(there) < 0.1);
                if !evening || !warm || p.house.is_none_or(|h| !self.woodpiles.cold(h) && !self.supper.bare(h)) {
                    p.drawn = None;
                }
            }
        }
        if !evening || !ask {
            return;
        }
        let shivers = |p: &&Resident| !p.outdoors() && p.guest.is_none() && idle(p) && p.after().is_none() && p.house.is_some_and(|h| self.woodpiles.cold(h) || self.supper.bare(h));
        // A fire, and something in the pot.
        let warm: Vec<(usize, Vec2)> = self.lit.iter().filter(|h| !self.supper.bare(**h)).map(|&h| (h, homes::doorstep(&self.world.obstacles[h]))).collect();
        let found = self.people.iter().enumerate().filter(|(_, p)| shivers(p)).find_map(|(i, p)| {
            let far = |at: Vec2| {
                // Wherever the rest of the household has gone, for choice.
                let family = self.people.iter().any(|q| q.house == p.house && visiting(q).is_some_and(|v| v.distance(at) < 0.1));
                p.door.distance(at) - if family { ROUND } else { 0.0 }
            };
            let room = |h: usize, at: Vec2| {
                let in_or_coming = |q: &Resident| visiting(q).map_or(q.house == Some(h), |v| v.distance(at) < 0.1);
                self.people.iter().filter(|q| in_or_coming(q)).count() < COMPANY
            };
            // With nobody lit up near by, there are wheels.
            let wheels = self.dray_to_hand(p.door);
            // Not where the tide would keep them for the night.
            let home = |at: Vec2| self.world.drive(p.door, at).iter().all(|q| self.world.height(q.x, q.y) > 0.2);
            let near = |at: Vec2| crate::island::moor::same_shore(p.door, at) && (p.door.distance(at) < ROUND || wheels && p.door.distance(at) < DRIVEN && home(at));
            warm.iter().filter(|(h, at)| room(*h, *at) && near(*at)).min_by(|a, b| far(a.1).total_cmp(&far(b.1))).map(|&(h, at)| (i, h, at))
        });
        if let Some((i, h, at)) = found {
            let ob = &self.world.obstacles[h];
            self.people[i].drawn = Some(Spot { at, face: crate::people::heading_to(ob.dir_to_world(Vec3::NEG_Z).xz()), act: Act::Visit });
        }
    }
}

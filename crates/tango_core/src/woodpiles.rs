// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Firewood by the houses. A house with a woodpile heats itself off it, and
//! every hour the stove is in there is less of it. Whoever lives there goes down
//! to the shore for more while there is still some left. Driftwood is
//! driftwood: a length that turns up in the yard, on the rack of a rover or
//! straight out of a claw, goes on the pile like any other.
//!
//! With none left there is no fire and no smoke, and nobody sits in a cold
//! house all evening if a neighbour has one in. They go round there, and come
//! home to bed, or as soon as there is something to burn.
//!
//! [`Yard`] is where a pile is, worked out from the island. [`Pile`] is what
//! changes. The wood itself is `hearth`'s, and so are the tides that bring it.

use crate::cargo::{Item, ItemKind};
use crate::errand::{Errand, Errands};
use crate::game::Game;
use crate::hearth::idle;
use crate::homes;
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
/// While there is not much by the evening fire, this many of the lengths
/// nearest it are left for whoever sees to that.
const SPARED: usize = 3;
/// Minutes of the day: for going down to the shore, for seeing to wood that
/// has turned up, and for sitting with the neighbours.
const DAYTIME: std::ops::Range<f32> = 480.0..1020.0;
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
    /// With less than this left, somebody goes for more.
    low: f32,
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
                low: (world.scatter(ob.centre.x as i32, ob.centre.z as i32, 1402) * 1.5 - 0.5).max(0.01) * CAREFUL,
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

    fn of(&self, house: usize) -> Option<usize> {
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

    /// Somebody is seeing to this length for their own pile.
    pub fn wants(&self, item: usize) -> bool {
        self.errands.spoken(item)
    }
}

/// On the way to a neighbour's, or sat there.
fn visiting(p: &Resident) -> Option<Vec2> {
    p.drawn.filter(|s| s.act == Act::Visit).map(|s| s.at)
}

impl Game {
    /// Before the evening fire has its pick of what there is (`hearth.rs`).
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
            if it.kind != ItemKind::Driftwood || self.hearth.at_sea(i) || self.swaps.minds(i) || self.people.iter().any(|p| p.carrying == Some(i)) {
                continue;
            }
            let put = |y: &Yard| if it.carried { it.pos.distance(y.onto.at) < 0.05 } else { it.vel.length() < 0.3 && y.topped(&self.world, it) };
            let Some(k) = yards.iter().position(put) else { continue };
            if self.woodpiles.piles[k].wood > FULL - 0.5 || self.aboard(i) {
                continue;
            }
            self.good_turn(i);
            self.woodpiles.piles[k].wood = (self.woodpiles.piles[k].wood + 1.0).min(FULL);
            self.woodpiles.errands.all.retain(|e| e.item != i);
            self.hearth.spend(&mut self.items, i);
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
            let fire = self.hearth.site.as_ref().map(|s| s.rim.xz());
            for i in 0..self.items.len() {
                let it = &self.items[i];
                if it.kind != ItemKind::Driftwood || it.carried || errands.spoken(i) || self.hearth.errands.spoken(i) || self.swaps.bespoke(i, &self.items) || self.put_by(i) || !(still || !self.aboard(i)) {
                    continue;
                }
                let at = it.pos.xz();
                let near = |y: &Yard| y.off(at);
                let Some((k, yard)) = yards.iter().enumerate().min_by(|a, b| near(a.1).total_cmp(&near(b.1))) else { return };
                let coming = errands.all.iter().filter(|e| e.to == yard.onto).count() as f32;
                if near(yard) > HERE || fire.is_some_and(|f| f.distance(at) < near(yard)) || self.woodpiles.piles[k].wood + coming > FULL - 0.5 {
                    continue;
                }
                if let Some(who) = self.spare_hands(&errands, yard.house, |p| p.at().distance(at) < ROUND) {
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
    pub(crate) fn spare_hands(&self, errands: &Errands, house: usize, fit: impl Fn(&Resident) -> bool) -> Option<usize> {
        (0..self.people.len()).find(|&i| {
            let p = &self.people[i];
            p.house == Some(house)
                && !p.young
                && p.carrying.is_none()
                && p.basket.is_none()
                && p.body.is_none()
                && matches!(p.doing, Doing::Indoors | Doing::Walking | Doing::At(_))
                && !errands.busy(i)
                && !self.engaged(i)
                && fit(p)
        })
    }

    /// Whoever has least left goes first, for the nearest there is.
    fn send_for_wood(&mut self, yards: &[Yard], minute: f32) {
        if !DAYTIME.contains(&minute) || self.sky.rain > 0.1 {
            return;
        }
        let tide = self.world.tide();
        let lies = |i: &usize| {
            let it = &self.items[*i];
            it.kind == ItemKind::Driftwood && !it.carried && it.asleep && !self.on_trailer(*i) && it.pos.y > tide && it.pos.distance(self.rover.pos) > 5.0 && !self.woodpiles.wants(*i) && !self.swaps.bespoke(*i, &self.items) && !self.hearth.errands.spoken(*i)
                // What is by the evening fire is everybody's, and stays there.
                && self.hearth.site.as_ref().is_none_or(|s| s.rim.distance(it.pos) > 15.0)
        };
        let mut lying: Vec<usize> = (0..self.items.len()).filter(lies).collect();
        if let Some(site) = self.hearth.site.as_ref().filter(|_| self.hearth.store(&self.items) < crate::hearth::ENOUGH) {
            let gap = |i: &usize| self.items[*i].pos.distance(site.rim);
            lying.sort_by(|a, b| gap(a).total_cmp(&gap(b)));
            lying.drain(..SPARED.min(lying.len()));
        }
        let mut low: Vec<usize> = (0..yards.len()).filter(|&k| self.woodpiles.piles[k].wood < yards[k].low && !self.woodpiles.errands.all.iter().any(|e| e.to == yards[k].onto)).collect();
        low.sort_by(|&a, &b| self.woodpiles.piles[a].wood.total_cmp(&self.woodpiles.piles[b].wood));
        for k in low {
            let gap = |i: &usize| self.items[*i].pos.xz().distance(yards[k].door);
            let Some(item) = lying.iter().copied().filter(|i| gap(i) < AFIELD).min_by(|a, b| gap(a).total_cmp(&gap(b))) else { continue };
            if let Some(who) = self.spare_hands(&self.woodpiles.errands, yards[k].house, |p| !p.outdoors() && idle(p)) {
                self.woodpiles.errands.all.push(Errand::new(who, item, yards[k].onto, true));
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
                if !evening || !warm || p.house.is_none_or(|h| !self.woodpiles.cold(h)) {
                    p.drawn = None;
                }
            }
        }
        if !evening || !ask {
            return;
        }
        let shivers = |p: &&Resident| !p.outdoors() && p.guest.is_none() && idle(p) && p.after().is_none() && p.house.is_some_and(|h| self.woodpiles.cold(h));
        let warm: Vec<(usize, Vec2)> = self.lit.iter().map(|&h| (h, homes::doorstep(&self.world.obstacles[h]))).collect();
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
            warm.iter().filter(|(h, at)| p.door.distance(*at) < ROUND && room(*h, *at)).min_by(|a, b| far(a.1).total_cmp(&far(b.1))).map(|&(h, at)| (i, h, at))
        });
        if let Some((i, h, at)) = found {
            let ob = &self.world.obstacles[h];
            self.people[i].drawn = Some(Spot { at, face: crate::people::heading_to(ob.dir_to_world(Vec3::NEG_Z).xz()), act: Act::Visit });
        }
    }
}

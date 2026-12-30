// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The evening fire, and what it burns. Every length of driftwood is a thing
//! in the world: high water leaves it along the shore, somebody brings it up,
//! it is stacked by the barrel and in the end it goes on. How it got there is
//! nobody's business, so a load off the rover is as good as an armful.
//!
//! The rest follows from how much wood there is. With none, nobody sits out in
//! the dark round a cold barrel. With a little, those whose evening it is have
//! a fire. With plenty it is a blaze: neighbours who had no plans come out to
//! it, and whoever is there stays on.
//!
//! [`Site`] is where everything goes, worked out from the island. [`Hearth`]
//! is what changes.

use crate::cargo::{Item, ItemKind};
use crate::game::Game;
use crate::people::{Chore, Doing, Put, Resident, Spot};
use crate::rover::STEP;
use crate::tide;
use crate::world::{Look, World};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use std::sync::Arc;

/// How long one length lasts by itself, island seconds. More on at once is a
/// bigger fire, and goes faster.
const LASTS: f32 = 100.0 * 60.0;
/// The most the barrel holds.
pub const FULL: f32 = 3.0;
/// With this much on it, it is worth coming out for.
const BLAZE: f32 = 1.5;
/// Minutes of the day: when the fire is built up for the evening, and when it
/// is let go down.
const EVENING: std::ops::Range<f32> = 990.0..1385.0;
/// When anybody goes down to the shore for wood.
const DAYTIME: std::ops::Range<f32> = 480.0..1050.0;
/// How much there should be by the fire before nobody bothers going for more,
/// and how many go at once.
const ENOUGH: usize = 5;
const PARTY: usize = 2;
/// Wood this near the fire has arrived, and somebody there will see to it, m.
const HERE: f32 = 13.0;
/// How far anybody goes for it, m from the fire.
const AFIELD: f32 = 230.0;
/// How far a neighbour comes for a blaze, m.
const DRAWS: f32 = 170.0;
/// When whoever stayed on at the fire means to be indoors, and how long the
/// walk is, island minutes for each metre as the gull flies.
const BEDTIME: f32 = 1400.0;
const AMBLE: f32 = 0.5;
/// Somebody who has not got on with it for this long has let it go, s.
const PATIENCE: f32 = 40.0;
/// And nobody tries longer than this to get their hands on one, near by and
/// down at the shore, s.
const FIDDLY: f32 = 25.0;
const LOST: f32 = 420.0;
/// How many a tide brings in, and what a gale adds.
const FLOTSAM: usize = 3;
const GALE: f32 = 8.0;
/// Where wood is while it is still out at sea: under all of it.
const ADRIFT: Vec3 = Vec3::new(20.0, -60.0, 20.0);

/// Along the shore, x and about how far down: where wood fetches up. By the
/// jetty first, within a walk of the fire, then out on Wrack Sands.
const STRAND: [(f32, f32); 14] = [
    (2614.0, 2539.0),
    (2670.0, 2534.0),
    (2908.0, 2570.0),
    (2601.0, 2539.0),
    (2684.0, 2530.0),
    (2921.0, 2573.0),
    (2586.0, 2539.0),
    (2896.0, 2567.0),
    (2657.0, 2536.0),
    (2934.0, 2574.0),
    (2572.0, 2538.0),
    (2703.0, 2525.0),
    (2882.0, 2561.0),
    (2946.0, 2575.0),
];

/// Where the fire is and where its wood goes.
#[derive(Clone, Debug)]
pub struct Site {
    /// The middle of the top of the barrel.
    pub rim: Vec3,
    /// On to the fire.
    pub onto: Put,
    /// The stack beside it: a row on the ground, then one on that.
    pub stack: Vec<Put>,
    /// Everywhere to sit or stand round it.
    pub seats: Vec<Spot>,
    /// Where the sea leaves things, and how they lie there.
    pub strand: Vec<(Vec3, Quat)>,
}

impl Site {
    pub fn of(world: &World) -> Option<Site> {
        let fire = world.obstacles.iter().find(|o| o.look == Look::Brazier)?;
        let rim = fire.centre + Vec3::Y * fire.half.y;
        let out = |x: f32, z: f32| fire.centre.xz() + fire.dir_to_world(Vec3::new(x, 0.0, z)).xz();
        let half = ItemKind::Driftwood.build().0;
        let lie = Quat::from_rotation_y(fire.yaw);
        // Off the end of a bench, clear of the way in at the open corner.
        let stack = [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (3.0, 0.0), (0.5, 1.0), (1.5, 1.0), (2.5, 1.0)].map(|(along, up)| {
            let at = out(2.15 + along * (half.x * 2.0 + 0.015), -1.25);
            let level = (0..4).map(|k| out(2.15 + k as f32 * (half.x * 2.0 + 0.015), -1.25)).map(|p| world.height(p.x, p.y)).fold(f32::MIN, f32::max);
            Put { at: Vec3::new(at.x, level + half.y * (1.0 + 2.0 * up) + 0.004, at.y), stand: out(2.35, -0.35), lie, fix: 0.0 }
        });
        Some(Site {
            rim,
            onto: Put { at: rim + Vec3::Y * 0.09, stand: out(0.85, 0.5), lie: lie * Quat::from_rotation_y(0.8), fix: 0.0 },
            stack: stack.to_vec(),
            seats: (0..7).map(|k| crate::island::fireside(world, k)).collect(),
            strand: STRAND.iter().enumerate().map(|(k, &(x, z))| ashore(world, x, z, k as f32 * 1.7)).collect(),
        })
    }

    /// Whether this spot is round the fire.
    pub fn round(&self, at: Vec2) -> bool {
        at.distance(self.rim.xz()) < 2.4
    }

    fn stacked(&self, it: &Item) -> bool {
        it.pos.xz().distance((self.stack[0].at.xz() + self.stack[3].at.xz()) * 0.5) < 0.75
    }

    /// The first place in the stack with nothing in it.
    fn gap(&self, items: &[Item], spoken: &[Put]) -> Option<Put> {
        let free = |put: &&Put| {
            !spoken.contains(put) && !items.iter().any(|it| it.kind == ItemKind::Driftwood && it.pos.distance(put.at) < 0.1)
        };
        self.stack.iter().find(free).copied()
    }
}

/// Just above high water, on this line down the beach.
fn ashore(world: &World, x: f32, z: f32, turn: f32) -> (Vec3, Quat) {
    let down = (-24..24).map(|k| z + k as f32 * 0.5).find(|&z| world.height(x, z) < 0.3).unwrap_or(z);
    // Along the tide line more or less, as the last wave rolled it.
    let it = Item::on_ground(ItemKind::Driftwood, world, x, down, std::f32::consts::FRAC_PI_2 + 0.5 * turn.sin());
    (it.pos, it.rot)
}

/// Somebody seeing to one length of wood.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
struct Errand {
    who: usize,
    item: usize,
    to: Put,
    /// They had to go and get it.
    far: bool,
    /// Seconds they have been doing something else, and seconds they have been
    /// after it without having it.
    idle: f32,
    after: f32,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Hearth {
    /// How much is on the fire, in lengths of wood.
    pub wood: f32,
    pub lit: bool,
    /// Which lengths are still out at sea.
    adrift: Vec<usize>,
    /// The last high water that brought any in.
    tide: i64,
    errands: Vec<Errand>,
    /// Lengths nobody could get at, and where. Moved, they are worth another try.
    wedged: Vec<(usize, Vec3)>,
    /// Who has been down for wood lately, the last of them last.
    been: Vec<usize>,
    /// Seconds with nobody round it, and until anybody else thinks of coming.
    alone: f32,
    ask: f32,
    #[serde(skip)]
    pub site: Option<Arc<Site>>,
}

impl Hearth {
    pub fn new(world: &World, clock: f64) -> Hearth {
        Hearth { wood: 0.7, tide: high_waters(clock), site: Site::of(world).map(Arc::new), ..Default::default() }
    }

    /// How many lengths are by the fire or on it.
    pub fn store(&self, items: &[Item]) -> usize {
        let Some(site) = &self.site else { return 0 };
        items.iter().filter(|it| it.kind == ItemKind::Driftwood && !it.carried && site.stacked(it)).count() + self.wood.round() as usize
    }

    fn burn(&mut self, items: &mut [Item], item: usize) {
        self.wood += 1.0;
        self.adrift.push(item);
        items[item].stand(ADRIFT, Quat::IDENTITY);
        items[item].carried = true;
    }
}

/// How many high waters there have been.
fn high_waters(clock: f64) -> i64 {
    ((clock - tide::high(0)) / tide::TURN).floor() as i64
}

/// At home with nothing to go out for, and no reason not to.
fn idle(p: &Resident, minute: f32) -> bool {
    !p.sheltering && p.carrying.is_none() && !p.out_for_the_evening() && p.body.is_none() && p.planned_home(minute)
}

/// Whether it is time they set off, to be in by bedtime.
fn late(p: &Resident, fire: Vec2, minute: f32) -> bool {
    minute + p.door.distance(fire) * AMBLE > BEDTIME
}

impl Game {
    /// Ten times a second, with the rest of what there is to do (`works.rs`).
    pub(crate) fn step_hearth(&mut self, dt: f32) {
        let Some(site) = self.hearth.site.clone() else { return };
        let minute = self.minute_of_day();
        self.flotsam(&site);
        self.burning(&site, minute, dt);
        self.see_to_wood(&site, minute, dt);
        self.round_the_fire(&site, minute, dt);
    }

    /// High water brings in some of what is out there, where nobody is stood
    /// to see it set down.
    fn flotsam(&mut self, site: &Site) {
        let now = high_waters(self.clock);
        if now == self.hearth.tide {
            return;
        }
        self.hearth.tide = now;
        let mut brings = FLOTSAM + if self.sky.wind.length() > GALE { 2 } else { 0 };
        // A different stretch of the shore each time.
        let start = self.world.scatter(now as i32, 0, 1201);
        for k in 0..site.strand.len() {
            if brings == 0 || self.hearth.adrift.is_empty() {
                break;
            }
            let (at, lie) = site.strand[(k * 5 + (start * site.strand.len() as f32) as usize) % site.strand.len()];
            let clear = self.items.iter().all(|it| it.pos.distance(at) > 1.0) && self.rover.pos.distance(at) > 30.0;
            if !clear {
                continue;
            }
            let i = self.hearth.adrift.remove(0);
            let it = &mut self.items[i];
            it.home = (at, lie);
            it.carried = false;
            it.send_home();
            brings -= 1;
        }
    }

    fn burning(&mut self, site: &Site, minute: f32, dt: f32) {
        let company = self.people.iter().any(|p| p.at_fire(site.rim.xz()));
        let h = &mut self.hearth;
        h.alone = if company { 0.0 } else { h.alone + dt };
        // Whoever comes to it lights it, and the last to go bank it.
        h.lit = h.wood > 0.0 && (company || h.lit && h.alone < 20.0) && minute > 300.0;
        if h.lit {
            let fierce = 0.5 + 0.5 * h.wood.max(1.0);
            h.wood = (h.wood - dt * crate::game::TIME_RATE as f32 / LASTS * fierce).max(0.0);
        }
    }

    /// Who does what about which length of wood.
    fn see_to_wood(&mut self, site: &Site, minute: f32, dt: f32) {
        let fire = site.rim.xz();
        let mut errands = std::mem::take(&mut self.hearth.errands);
        // What has got where it was going.
        for i in 0..self.items.len() {
            let it = &self.items[i];
            if it.kind != ItemKind::Driftwood || !it.carried || self.hearth.adrift.contains(&i) || self.people.iter().any(|p| p.carrying == Some(i)) {
                continue;
            }
            if it.pos.distance(site.onto.at) < 0.05 {
                self.hearth.burn(&mut self.items, i);
            } else {
                // In the stack, or let go of on the way: either way it lies there.
                let (at, lie) = (it.pos, it.rot);
                self.items[i].carried = false;
                self.items[i].stand(at, lie);
            }
            errands.retain(|e| e.item != i);
        }
        let near = |it: &Item| it.pos.xz().distance(fire) < HERE;
        errands.retain_mut(|e| {
            let p = &self.people[e.who];
            e.idle = if p.after() == Some(e.item) { 0.0 } else { e.idle + dt };
            let theirs = p.carrying == Some(e.item);
            // Somebody else got it there first, or got it aboard.
            let gone = !theirs && (self.items[e.item].carried || e.far && (near(&self.items[e.item]) || self.aboard(e.item)));
            e.after += if theirs { 0.0 } else { dt };
            let beaten = !theirs && e.after > if e.far { LOST } else { FIDDLY };
            if beaten {
                self.hearth.wedged.push((e.item, self.items[e.item].pos));
            }
            e.idle < PATIENCE && !gone && !beaten
        });
        self.hearth.wedged.retain(|&(i, at)| self.items[i].pos.distance(at) < 0.3);
        let spoken = |errands: &[Errand], i: usize| errands.iter().any(|e| e.item == i);
        let wood: Vec<usize> = (0..self.items.len()).filter(|&i| self.items[i].kind == ItemKind::Driftwood && !self.items[i].carried && !self.hearth.wedged.iter().any(|w| w.0 == i)).collect();
        let still = self.rover.vel.length() < 0.3;
        let by: Vec<usize> = wood.iter().copied().filter(|&i| near(&self.items[i]) && (still || !self.aboard(i)) && !spoken(&errands, i)).collect();
        // The nearest pair of hands about the place.
        let hands = |errands: &[Errand], at: Vec2, far: f32| {
            let gap = |i: &usize| self.people[*i].at().distance(at);
            let fit = |i: &usize| {
                let p = &self.people[*i];
                p.outdoors() && !p.young && !p.sheltering && p.basket.is_none() && matches!(p.doing, Doing::Walking | Doing::At(_)) && p.talk.is_none() && !errands.iter().any(|e| e.who == *i) && !self.chores.iter().any(|c| c.who == *i)
            };
            (0..self.people.len()).filter(fit).filter(|i| gap(i) < far).min_by(|a, b| gap(a).total_cmp(&gap(b)))
        };
        // On to the fire, while there is anybody round it to want one.
        let want = if EVENING.contains(&minute) { FULL } else if minute < EVENING.start { 0.7 } else { 0.0 };
        let feeding = errands.iter().any(|e| e.to == site.onto);
        if self.hearth.wood + 0.6 < want && !feeding && self.hearth.alone == 0.0
            // Off the top of the stack first.
            && let Some(&i) = by.iter().max_by(|&&a, &&b| (site.stacked(&self.items[a]), self.items[a].pos.y).partial_cmp(&(site.stacked(&self.items[b]), self.items[b].pos.y)).unwrap())
            && let Some(who) = hands(&errands, fire, 3.0)
        {
            errands.push(Errand { who, item: i, to: site.onto, far: false, idle: 0.0, after: 0.0 });
        }
        // What has been brought, on to the stack.
        for &i in &by {
            if spoken(&errands, i) || site.stacked(&self.items[i]) {
                continue;
            }
            let taken: Vec<Put> = errands.iter().map(|e| e.to).collect();
            let Some(to) = site.gap(&self.items, &taken) else { break };
            let Some(who) = hands(&errands, self.items[i].pos.xz(), 24.0) else { break };
            errands.push(Errand { who, item: i, to, far: false, idle: 0.0, after: 0.0 });
        }
        // And down to the shore, when there is not much left.
        let out = errands.iter().filter(|e| e.far).count();
        if DAYTIME.contains(&minute) && out < PARTY && self.hearth.store(&self.items) + out < ENOUGH && self.sky.rain < 0.1 {
            let lies = |i: &&usize| {
                let it = &self.items[**i];
                it.asleep && !near(it) && it.pos.xz().distance(fire) < AFIELD && it.pos.distance(self.rover.pos) > 5.0 && !spoken(&errands, **i) && self.world.tide() < it.pos.y
            };
            let nearest = |i: &&usize| self.items[**i].pos.xz().distance(fire);
            let taken: Vec<Put> = errands.iter().map(|e| e.to).collect();
            let free = |i: &usize| {
                let p = &self.people[*i];
                // It is most of two hours there and back.
                !p.outdoors() && !p.young && idle(p, minute) && p.planned_home(minute + 90.0) && !self.hearth.been.contains(i) && !errands.iter().any(|e| e.who == *i)
            };
            let walk = |i: &usize| self.people[*i].door.distance(fire);
            if let Some(&item) = wood.iter().filter(lies).min_by(|a, b| nearest(a).total_cmp(&nearest(b)))
                && let Some(to) = site.gap(&self.items, &taken)
                && let Some(who) = (0..self.people.len()).filter(free).min_by(|a, b| walk(a).total_cmp(&walk(b)))
            {
                errands.push(Errand { who, item, to, far: true, idle: 0.0, after: 0.0 });
                self.hearth.been.push(who);
                if self.hearth.been.len() > 9 {
                    self.hearth.been.remove(0);
                }
            }
        }
        self.chores.extend(errands.iter().map(|e| Chore { who: e.who, item: e.item, to: e.to, far: e.far }));
        self.hearth.errands = errands;
    }

    /// Who the fire brings out, who it keeps, and who does not bother.
    fn round_the_fire(&mut self, site: &Site, minute: f32, dt: f32) {
        let fire = site.rim.xz();
        let stock = self.hearth.store(&self.items);
        let cold = EVENING.contains(&minute) && self.hearth.wood == 0.0 && stock == 0;
        let warm = EVENING.contains(&minute) && self.hearth.lit;
        for p in &mut self.people {
            p.cold = cold && p.due(minute).is_some_and(|at| site.round(at));
        }
        // Whoever's evening it is has first claim on a seat.
        let due: Vec<Option<Vec2>> = self.people.iter().map(|p| if p.planned_home(minute) { None } else { p.due(minute) }).collect();
        let claimed = |at: Vec2| due.iter().flatten().any(|d| d.distance(at) < 0.1);
        for (i, p) in self.people.iter_mut().enumerate() {
            if p.drawn.is_some_and(|s| !warm || late(p, fire, minute) || due[i].is_some() || claimed(s.at)) {
                p.drawn = None;
            }
        }
        if !warm {
            return;
        }
        // Their time is up, and they are comfortable where they are.
        for i in 0..self.people.len() {
            let p = &self.people[i];
            if p.drawn.is_none() && due[i].is_none() && p.at_fire(fire) && !p.young && !late(p, fire, minute) {
                let here = p.at();
                let seat = site.seats.iter().find(|s| s.at.distance(here) < 0.4 && !claimed(s.at)).copied();
                self.people[i].drawn = seat;
            }
        }
        self.hearth.ask -= dt;
        if self.hearth.wood < BLAZE || self.hearth.ask > 0.0 {
            return;
        }
        self.hearth.ask = 9.0;
        let free = |s: &&Spot| !claimed(s.at) && !self.people.iter().any(|p| p.drawn.is_some_and(|d| d.at.distance(s.at) < 0.1));
        let Some(&seat) = site.seats.iter().find(free) else { return };
        let gap = |i: &usize| self.people[*i].at().distance(seat.at);
        let fit = |i: &usize| {
            let p = &self.people[*i];
            // Worth it only with the walk there and an hour by it still to come.
            idle(p, minute) && !late(p, fire, minute + 60.0 + p.at().distance(fire) * AMBLE) && p.drawn.is_none() && !p.keeps_bar && !p.young && gap(i) < DRAWS && !self.hearth.errands.iter().any(|e| e.who == *i)
        };
        if let Some(i) = (0..self.people.len()).filter(fit).min_by(|a, b| gap(a).total_cmp(&gap(b))) {
            self.people[i].drawn = Some(seat);
        }
    }
}

/// How often the island looks to its fire, s. It goes by the same clock as `works`.
pub(crate) const BEAT: f32 = 0.1;
const _: () = assert!(BEAT > STEP);

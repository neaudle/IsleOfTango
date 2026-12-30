// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The cabbage patch behind the stall. Every cabbage on the island comes up
//! here, and is the same thing from a seedling to somebody's kitchen table
//! (`people/shopping.rs`). Eaten, it is a seedling again: that is all the seed
//! there is, so what the village has for dinner is what has been grown.
//!
//! Left to itself the ground is poor. Kelp off the tide line is what does it
//! good: what it is laid by comes on several times as fast and goes on growing
//! after it is ripe. The gardener fetches it a hank at a time and takes what is
//! ripe down to the stall. Nobody minds who does either, so a hank dropped on a
//! bed by a claw is as good as one laid there by hand, and a cabbage off the
//! hill put down by the stall is as good as one that never left.
//!
//! [`Site`] is where everything goes, worked out from the island. [`Garden`]
//! is what changes. `tango_game/src/parts/garden_view.rs` draws both.

use crate::cargo::{Item, ItemKind};
use crate::game::Game;
use crate::people::{Chore, Doing, Put};
use crate::tide;
use crate::world::{Look, Obstacle, World};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use std::sync::Arc;

/// Whose patch it is.
pub const GARDENER: &str = "Kaede";
const BEDS: usize = 2;
const ROW: usize = 4;
/// How many it has room for.
pub const PLANTS: usize = BEDS * ROW;
/// From one plant to the next, m.
const APART: f32 = 0.62;
/// Half a bed along the row, how far it stands above the ground (half of
/// that), and half of it across, m.
const BED: Vec3 = Vec3::new(1.27, 0.07, 0.34);
/// How far behind the stall each row is, m. A rover fits between them.
const BACK: [f32; BEDS] = [2.2, 3.9];
/// How many plants one hank of kelp does for.
pub const SHARE: usize = 2;

/// How big a seedling is, one that is ready, and the biggest there has ever
/// been, as a radius, m. That last is as much as Chompy can get his jaws round.
const SEEDLING: f32 = 0.022;
pub const RIPE: f32 = 0.11;
pub const PRIZE: f32 = 0.147;
/// Island hours from the one to the other in poor ground.
const SLOW: f32 = 60.0;
/// How many times as fast it goes with kelp round it, and in the rain.
const FED: f32 = 4.0;
const WATERED: f32 = 1.4;
/// How many island hours a hank is good for, and the most that helps.
pub const LASTS: f32 = 16.0;
const MOST: f32 = 40.0;
/// What was in the ground when the island was found, by size, m.
const SOWN: [f32; PLANTS] = [0.112, 0.045, 0.092, 0.07, 0.03, 0.082, 0.056, 0.102];

/// Hours of the day the gardener is at it, and those for going down to the shore.
const AWAKE: std::ops::Range<f32> = 6.5..20.0;
const SHORE: std::ops::Range<f32> = 8.0..17.0;
/// Things this near the patch have arrived, m.
const HERE: f32 = 13.0;
/// How far down the shore is worth it for one hank, m from the patch.
const AFIELD: f32 = 230.0;
/// Seconds of doing something else before a job has been let go, and the
/// longest anybody tries to get their hands on a thing: near by, from
/// indoors, and down at the shore.
const PATIENCE: f32 = 40.0;
const FIDDLY: f32 = 60.0;
const LOST: f32 = 420.0;
/// How many hanks a tide brings in, and what a gale adds.
const FLOTSAM: usize = 3;
const GALE: f32 = 8.0;
/// One that nobody has wanted for this long is slugs by now, island s.
const ROTS: f64 = 20.0 * 3600.0;
/// Where things are while they are nowhere: under all of it.
const NOWHERE: Vec3 = Vec3::new(24.0, -60.0, 20.0);

/// Along the shore, x and about how far down. By the jetty first, then a good
/// deal more of it out on Wrack Sands, which is too far to go on foot.
const STRAND: [(f32, f32); 12] = [
    (2608.0, 2539.0),
    (2664.0, 2535.0),
    (2903.0, 2568.0),
    (2915.0, 2571.0),
    (2579.0, 2539.0),
    (2928.0, 2573.0),
    (2890.0, 2564.0),
    (2678.0, 2532.0),
    (2939.5, 2574.0),
    (2594.0, 2539.0),
    (2876.0, 2558.0),
    (2694.0, 2527.0),
];

/// Where the patch is and where things go in it.
#[derive(Clone, Debug)]
pub struct Site {
    /// The beds, the one nearest the stall first.
    pub beds: Vec<Obstacle>,
    /// The soil under each plant.
    pub places: Vec<Vec3>,
    /// Where a hank goes for each share of a bed.
    pub feeds: Vec<Put>,
    /// The boards of the stall under each cabbage, and where to stand to put one there.
    pub shelf: Vec<Vec3>,
    stall: Vec<Vec2>,
    pub middle: Vec2,
    /// Where the sea leaves kelp, and how it lies there.
    pub strand: Vec<(Vec3, Quat)>,
}

/// The beds and the wall round them for a stall standing here and facing this
/// way: what, where, half size, facing and tint, for `island::furnish` to
/// stand on the ground.
pub(crate) fn beds(stall: Vec2, yaw: f32) -> Vec<(Look, Vec2, Vec3, f32, u8)> {
    let (s, c) = yaw.sin_cos();
    let out = |x: f32, z: f32| stall + Vec2::new(c * x + s * z, c * z - s * x);
    let mut all: Vec<_> = BACK.iter().enumerate().map(|(k, back)| (Look::Bed, out(0.0, -back), BED, yaw, k as u8)).collect();
    // Dry stone, along the top and down the weather side, in lengths that
    // step with the hill.
    for k in 0..3 {
        all.push((Look::Drystone, out(-1.5 + 1.5 * k as f32, -5.2), Vec3::new(0.77, 0.36, 0.17), yaw, k));
    }
    for k in 0..3 {
        all.push((Look::Drystone, out(-2.55, -4.75 + 1.24 * k as f32), Vec3::new(0.17, 0.36, 0.63), yaw, 3 + k));
    }
    all
}

impl Site {
    pub fn of(world: &World) -> Option<Site> {
        let stall = world.obstacles.iter().find(|o| o.look == Look::Stall)?;
        let beds: Vec<Obstacle> = world.obstacles.iter().filter(|o| o.look == Look::Bed).cloned().collect();
        if beds.is_empty() {
            return None;
        }
        let top = |ob: &Obstacle, x: f32, z: f32| ob.centre + ob.dir_to_world(Vec3::new(x, 0.0, z)) + Vec3::Y * ob.half.y;
        let along = |k: usize| (k as f32 - (ROW - 1) as f32 * 0.5) * APART;
        let kelp = ItemKind::Kelp.build().0;
        let feed = |b: &Obstacle, s: usize| {
            let x = (along(s * SHARE) + along(s * SHARE + SHARE - 1)) * 0.5;
            Put { at: top(b, x, 0.0) + Vec3::Y * kelp.y, stand: top(b, x, BED.z + 0.42).xz(), lie: Quat::from_rotation_y(b.yaw), fix: 0.0 }
        };
        let ashore = |k: usize, x: f32, z: f32| {
            let down = (-24..24).map(|n| z + n as f32 * 0.5).find(|&z| world.height(x, z) < 0.34).unwrap_or(z);
            let it = Item::on_ground(ItemKind::Kelp, world, x, down, k as f32 * 2.3);
            (it.pos, it.rot)
        };
        Some(Site {
            places: beds.iter().flat_map(|b| (0..ROW).map(move |k| top(b, along(k), 0.0))).collect(),
            feeds: beds.iter().flat_map(|b| (0..ROW / SHARE).map(move |s| feed(b, s))).collect(),
            shelf: (0..4).map(|k| top(stall, -0.45 + 0.3 * k as f32, 0.06)).collect(),
            stall: (0..4).map(|k| top(stall, -0.45 + 0.3 * k as f32, stall.half.z + 0.5).xz()).collect(),
            middle: stall.centre.xz() + stall.dir_to_world(Vec3::Z * -2.0).xz(),
            strand: STRAND.iter().enumerate().map(|(k, &(x, z))| ashore(k, x, z)).collect(),
            beds,
        })
    }

    /// Where the `k`th of them would be left by somebody who had found it.
    pub fn found(&self, world: &World, k: usize) -> Vec3 {
        let b = &self.beds[0];
        let at = b.centre + b.dir_to_world(Vec3::new((k as f32 - 5.5) * 0.31, 0.0, 0.85));
        Vec3::new(at.x, world.height(at.x, at.z) + RIPE, at.z)
    }

    /// Which place on the stall this cabbage is in.
    pub fn on_stall(&self, it: &Item) -> Option<usize> {
        let under = it.pos - Vec3::Y * it.half.y;
        self.shelf.iter().position(|s| it.carried && s.distance(under) < 0.06)
    }
}

/// One place in a bed.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Plant {
    /// Which cabbage is coming up here, and its radius, m.
    pub item: Option<usize>,
    pub size: f32,
    /// Island hours of good left in the kelp round it.
    pub feed: f32,
}

/// The gardener seeing to one thing.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
struct Errand {
    item: usize,
    to: Put,
    far: bool,
    /// Seconds of doing something else, and of being after it without having it.
    idle: f32,
    after: f32,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Garden {
    pub plants: Vec<Plant>,
    /// Which hanks are out at sea, and the last high water that brought any in.
    adrift: Vec<usize>,
    tide: i64,
    errand: Option<Errand>,
    /// Things there was no getting at, and where. Moved, or in the morning,
    /// they are worth another try.
    wedged: Vec<(usize, Vec3)>,
    /// Cabbages nobody is minding, and since when.
    strays: Vec<(usize, f64)>,
    #[serde(skip)]
    pub site: Option<Arc<Site>>,
}

impl Garden {
    /// The patch as it is found, with the first few cabbages set in it.
    pub fn new(world: &World, items: &mut [Item], clock: f64) -> Garden {
        let site = Site::of(world).map(Arc::new);
        let mut garden = Garden { tide: tide::high_waters(clock), site, ..Default::default() };
        let Some(site) = garden.site.clone() else { return garden };
        let green: Vec<usize> = (0..items.len()).filter(|&i| items[i].kind == ItemKind::Cabbage).collect();
        for ((&i, &place), size) in green.iter().zip(&site.places).zip(SOWN) {
            garden.plants.push(Plant { item: Some(i), size, feed: 0.0 });
            set(&mut items[i], place, size);
        }
        garden
    }

    /// Whether this one is still in the ground.
    pub fn growing(&self, item: usize) -> bool {
        self.plants.iter().any(|p| p.item == Some(item))
    }
}

/// Where the thing in a place sits at this size: half in the soil to begin
/// with, and on top of it by the time it can be pulled.
fn sits(place: Vec3, size: f32) -> Vec3 {
    place + Vec3::Y * size * (0.4 + 0.6 * (size / RIPE).min(1.0))
}

/// This big, and in the ground. Once it is ready it is only resting there,
/// and anything can have it out.
fn set(it: &mut Item, place: Vec3, size: f32) {
    let (half, kg) = ItemKind::Cabbage.build();
    it.half = Vec3::splat(size);
    it.mass = kg * (size / half.y).powi(3);
    let ready = size >= RIPE;
    if !ready || it.carried || it.asleep {
        it.stand(sits(place, size), it.rot);
        (it.carried, it.asleep) = (!ready, ready);
    }
}

fn bury(it: &mut Item) {
    it.stand(NOWHERE, it.rot);
    it.carried = true;
}

fn buried(it: &Item) -> bool {
    it.pos.distance(NOWHERE) < 1.0
}

impl Game {
    /// Ten times a second, after the rest of what there is to do (`works.rs`).
    pub(crate) fn step_garden(&mut self, dt: f32) {
        let Some(site) = self.garden.site.clone() else { return };
        // Off the table before anybody takes it for one lying about.
        for &i in &self.shopping.eaten {
            if !buried(&self.items[i]) {
                bury(&mut self.items[i]);
            }
        }
        self.kelp_ashore(&site);
        self.come_up(&site, dt);
        self.let_lie(&site);
        self.lay_kelp(&site);
        self.rot(&site);
        self.tend(&site, dt);
    }

    /// High water leaves some of what is out there, where nobody is stood to
    /// see it set down.
    fn kelp_ashore(&mut self, site: &Site) {
        let now = tide::high_waters(self.clock);
        if now == self.garden.tide {
            return;
        }
        self.garden.tide = now;
        let mut brings = FLOTSAM + if self.sky.wind.length() > GALE { 3 } else { 0 };
        let n = site.strand.len();
        let start = (self.world.scatter(now as i32, 0, 1301) * n as f32) as usize;
        for k in 0..n {
            if brings == 0 || self.garden.adrift.is_empty() {
                break;
            }
            let (at, lie) = site.strand[(k * 5 + start) % n];
            if self.rover.pos.distance(at) < 30.0 || self.items.iter().any(|it| it.pos.distance(at) < 0.8) {
                continue;
            }
            let it = &mut self.items[self.garden.adrift.remove(0)];
            it.home = (at, lie);
            it.carried = false;
            it.send_home();
            brings -= 1;
        }
    }

    /// Everything in the ground, a little bigger.
    fn come_up(&mut self, site: &Site, dt: f32) {
        let hours = dt * crate::game::TIME_RATE as f32 / 3600.0;
        let rain = if self.sky_at(site.middle).rain > 0.05 { WATERED } else { 1.0 };
        let held = self.arm.held.map(|h| h.item);
        for (plant, &place) in self.garden.plants.iter_mut().zip(&site.places) {
            plant.feed = (plant.feed - hours).max(0.0);
            // Out of the ground, whoever or whatever had it out.
            if let Some(i) = plant.item {
                let it = &self.items[i];
                if plant.size >= RIPE && (it.carried || held == Some(i) || it.pos.distance(sits(place, plant.size)) > 0.09) {
                    plant.item = None;
                }
            }
            if plant.item.is_none() && !self.shopping.eaten.is_empty() {
                let i = self.shopping.eaten.remove(0);
                (plant.item, plant.size) = (Some(i), SEEDLING);
            }
            let Some(i) = plant.item else { continue };
            let fed = plant.feed > 0.0;
            let most = if fed { PRIZE } else { RIPE.max(plant.size) };
            let pace = (RIPE - SEEDLING) / SLOW * rain * if fed { FED } else { 1.0 };
            plant.size = (plant.size + pace * hours).min(most);
            set(&mut self.items[i], place, plant.size);
        }
    }

    /// Anything of the garden's that somebody let go of half way there is
    /// only lying about.
    fn let_lie(&mut self, site: &Site) {
        for i in 0..self.items.len() {
            let it = &self.items[i];
            let ours = matches!(it.kind, ItemKind::Kelp | ItemKind::Cabbage);
            if !ours || !it.carried || buried(it) || self.people.iter().any(|p| p.carrying == Some(i)) || self.garden.errand.is_some_and(|e| e.item == i && it.pos.distance(e.to.at) < 0.02) {
                continue;
            }
            if it.kind == ItemKind::Kelp || self.stray(site, i) {
                self.items[i].carried = false;
                self.items[i].wake();
            }
        }
    }

    /// A hank that has come to rest on a bed is as good as dug in.
    fn lay_kelp(&mut self, site: &Site) {
        for i in 0..self.items.len() {
            let it = &self.items[i];
            if it.kind != ItemKind::Kelp || it.carried || it.vel.length() > 0.4 || it.pos.xz().distance(site.middle) > 8.0 || self.aboard(i) {
                continue;
            }
            let at = it.pos;
            let on = site.beds.iter().any(|b| {
                let q = b.to_local(at);
                q.x.abs() < b.half.x + 0.08 && q.z.abs() < b.half.z + 0.12 && (0.0..0.5).contains(&(q.y - b.half.y))
            });
            if on {
                self.feed(site, i, at);
            }
        }
    }

    /// Dig this hank in at the share of a bed it is nearest.
    fn feed(&mut self, site: &Site, item: usize, at: Vec3) {
        let near = |s: &usize| site.feeds[*s].at.distance(at);
        let Some(s) = (0..site.feeds.len()).min_by(|a, b| near(a).total_cmp(&near(b))) else { return };
        for plant in &mut self.garden.plants[s * SHARE..(s + 1) * SHARE] {
            plant.feed = (plant.feed + LASTS).min(MOST);
        }
        bury(&mut self.items[item]);
        self.garden.adrift.push(item);
        // The rover's doing, if it is stood there, and that gets a wave.
        if self.rover.pos.xz().distance(site.middle) < 6.0
            && let Some(p) = self.people.iter_mut().find(|p| p.name == GARDENER && p.outdoors() && p.at().distance(at.xz()) < 20.0 && p.carrying.is_none())
        {
            p.wave = 1.8;
        }
    }

    /// Lost on the hill and nobody the wiser: sooner or later it is only good
    /// for seed.
    fn rot(&mut self, site: &Site) {
        let mut strays = std::mem::take(&mut self.garden.strays);
        strays.retain(|&(i, _)| self.stray(site, i));
        for i in 0..self.items.len() {
            if self.items[i].kind == ItemKind::Cabbage && !strays.iter().any(|s| s.0 == i) && self.stray(site, i) {
                strays.push((i, self.clock));
            }
        }
        strays.retain(|&(i, since)| {
            let gone = self.clock - since > ROTS && self.items[i].pos.distance(self.rover.pos) > 40.0;
            if gone {
                bury(&mut self.items[i]);
                self.shopping.eaten.push(i);
            }
            !gone
        });
        self.garden.strays = strays;
    }

    /// Whether this cabbage is out in the world and nobody's.
    fn stray(&self, site: &Site, i: usize) -> bool {
        let it = &self.items[i];
        !buried(it) && !self.garden.growing(i) && !self.shopping.minds(i) && site.on_stall(it).is_none()
    }

    /// What the gardener does next, or is in the middle of.
    fn tend(&mut self, site: &Site, dt: f32) {
        let Some(who) = self.people.iter().position(|p| p.name == GARDENER) else { return };
        let hour = self.minute_of_day() / 60.0;
        let night = !AWAKE.contains(&hour);
        self.garden.wedged.retain(|&(i, at)| !night && self.items[i].pos.distance(at) < 0.3);
        if let Some(mut e) = self.garden.errand.take() {
            let (it, p) = (&self.items[e.item], &self.people[who]);
            let theirs = p.carrying == Some(e.item);
            if it.carried && !theirs && it.pos.distance(e.to.at) < 0.02 {
                if it.kind == ItemKind::Kelp {
                    self.feed(site, e.item, e.to.at);
                }
            } else {
                e.idle = if p.after() == Some(e.item) { 0.0 } else { e.idle + dt };
                e.after += if theirs { 0.0 } else { dt };
                // Somebody else has it, or the rover is off with it.
                let gone = !theirs && (it.carried || self.aboard(e.item) && (e.far || self.rover.vel.length() > 0.5));
                // The walk there from home is not time wasted.
                let beaten = !theirs && e.after > if e.far { LOST } else { FIDDLY + 1.5 * p.at().distance(it.pos.xz()) };
                if beaten {
                    self.garden.wedged.push((e.item, it.pos));
                }
                if e.idle < PATIENCE && !gone && !beaten {
                    self.garden.errand = Some(e);
                }
            }
        }
        let p = &self.people[who];
        if self.garden.errand.is_none()
            && !night
            && !p.sheltering
            && p.carrying.is_none()
            && p.basket.is_none()
            && matches!(p.doing, Doing::Indoors | Doing::Walking | Doing::At(_))
            && let Some((item, to, far)) = self.next_job(site, hour)
        {
            self.garden.errand = Some(Errand { item, to, far, idle: 0.0, after: 0.0 });
        }
        if let Some(e) = self.garden.errand {
            self.chores.push(Chore { who, item: e.item, to: e.to, far: true });
        }
    }

    /// What wants doing most: what, where it goes, and whether it is a walk.
    fn next_job(&self, site: &Site, hour: f32) -> Option<(usize, Put, bool)> {
        let still = self.rover.vel.length() < 0.3;
        let held = self.arm.held.map(|h| h.item);
        let to_hand = |i: &usize| {
            let it = &self.items[*i];
            !it.carried && it.vel.length() < 0.3 && held != Some(*i) && (still || !self.aboard(*i)) && !self.garden.wedged.iter().any(|w| w.0 == *i)
        };
        let of = |kind: ItemKind| (0..self.items.len()).filter(move |&i| self.items[i].kind == kind).filter(to_hand);
        let away = |i: &usize| self.items[*i].pos.xz().distance(site.middle);
        // A gap on the stall: what has turned up near by first, then the best
        // there is in the ground.
        let full = |k: &usize| self.items.iter().any(|it| it.kind == ItemKind::Cabbage && site.on_stall(it) == Some(*k));
        if let Some(k) = (0..site.shelf.len()).find(|k| !full(k)) {
            let found = of(ItemKind::Cabbage).filter(|&i| self.stray(site, i) && away(&i) < HERE).min_by(|a, b| away(a).total_cmp(&away(b)));
            let size = |i: &usize| self.items[*i].half.y;
            let best = || of(ItemKind::Cabbage).filter(|&i| self.garden.growing(i)).max_by(|a, b| size(a).total_cmp(&size(b)));
            if let Some(i) = found.or_else(best) {
                return Some((i, Put { at: site.shelf[k] + Vec3::Y * size(&i), stand: site.stall[k], lie: self.items[i].rot, fix: 0.0 }, false));
            }
        }
        // The hungriest share of a bed with anything in it to feed.
        let share = |s: usize| &self.garden.plants[s * SHARE..(s + 1) * SHARE];
        let left = |s: usize| share(s).iter().map(|p| p.feed).fold(0.0, f32::max);
        let wants = |s: &usize| left(*s) < 1.0 && share(*s).iter().any(|p| p.item.is_some() && p.size < RIPE);
        let s = (0..site.feeds.len()).filter(wants).min_by(|&a, &b| left(a).total_cmp(&left(b)))?;
        let nearest = of(ItemKind::Kelp).min_by(|a, b| away(a).total_cmp(&away(b)))?;
        if away(&nearest) < HERE {
            return Some((nearest, site.feeds[s], false));
        }
        let it = &self.items[nearest];
        let going = SHORE.contains(&hour) && self.sky.rain < 0.1 && away(&nearest) < AFIELD;
        let lying = !self.aboard(nearest) && self.world.tide() < it.pos.y && it.pos.distance(self.rover.pos) > 5.0;
        (going && lying).then(|| (nearest, site.feeds[s], true))
    }
}

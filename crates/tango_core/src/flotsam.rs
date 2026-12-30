// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the sea has, and gives back. Whatever goes under, or floats about on it,
//! is out there until the next high water, and then it lies on the beach nearest
//! to where it went in, for somebody to find. Nothing lost goes back to where it came from by itself.
//! What is burnt or dug in goes the same way, and may come ashore anywhere.

use crate::cargo::{Item, ItemKind};
use crate::game::Game;
use crate::tide;
use crate::trailer::Trailer;
use crate::world::World;
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use std::sync::Arc;

/// Where things are while they are out there: under all of it.
pub const ADRIFT: Vec3 = Vec3::new(20.0, -60.0, 20.0);
/// Seconds under water before the sea has a thing.
const TAKEN: f32 = 8.0;

/// Along the shore, x and about how far down: where things fetch up. By the
/// jetty first, within a walk of the village, and on Wrack Sands. The rest is all
/// round the coast by the roads, where what comes in lies until somebody with
/// wheels goes for it. Their number must not divide by 5 (`step_flotsam`).
const STRAND: [(f32, f32); 34] = [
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
    // Either side of the village.
    (2494.0, 2524.0),
    (2742.0, 2510.0),
    (2465.0, 2510.0),
    (2790.0, 2511.0),
    (2443.0, 2493.0),
    (2813.0, 2524.0),
    (2415.0, 2474.0),
    (2841.0, 2541.0),
    // By the house at the end of the Far Road, and by the Lamp.
    (2950.0, 886.0),
    (2127.0, 3167.0),
    (2980.0, 900.0),
    (2080.0, 3163.0),
    // Nobody's: west along the bay, out to the headland, and down the Nab side.
    (2344.0, 2486.0),
    (2976.0, 2605.0),
    (3010.0, 2675.0),
    (3071.0, 2958.0),
    (3132.0, 2970.0),
    (2116.0, 2872.0),
    (3001.0, 2731.0),
    (2119.0, 2912.0),
];

/// Every one of those on this island, and how a length of wood lies there.
pub fn strand(world: &World) -> Vec<(Vec3, Quat)> {
    if world.places.is_empty() {
        return Vec::new();
    }
    STRAND.iter().enumerate().map(|(k, &(x, z))| ashore(world, x, z, k as f32 * 1.7)).collect()
}

/// Just above high water, on this line down the beach.
pub(crate) fn ashore(world: &World, x: f32, z: f32, turn: f32) -> (Vec3, Quat) {
    // Not on the lip of a bank, or it is in the sea again directly.
    let firm = |z: f32| [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].iter().all(|d| world.height(x + d.x * 1.3, z + d.y * 1.3) > -0.15);
    let line = |z: &f32| (0.12..0.45).contains(&world.height(x, *z)) && firm(*z);
    let down = (0..48).flat_map(|k| [z + k as f32 * 0.25, z - k as f32 * 0.25]).find(line).unwrap_or(z);
    // Along the tide line more or less, as the last wave rolled it.
    let it = Item::on_ground(ItemKind::Driftwood, world, x, down, std::f32::consts::FRAC_PI_2 + 0.5 * turn.sin());
    (it.pos, it.rot)
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Flotsam {
    /// Each thing out there, and where it went in if anybody could say.
    all: Vec<(usize, Option<Vec2>)>,
    /// The last high water that brought anything in.
    tide: i64,
    /// Where it leaves them.
    #[serde(skip)]
    pub strand: Arc<Vec<(Vec3, Quat)>>,
}

impl Flotsam {
    pub fn new(world: &World, items: &[Item], clock: f64) -> Flotsam {
        let out = (0..items.len()).filter(|&i| items[i].pos == ADRIFT);
        Flotsam { all: out.map(|i| (i, None)).collect(), tide: tide::high_waters(clock), strand: strand(world).into() }
    }

    /// Whether the sea has this one.
    pub fn has(&self, item: usize) -> bool {
        self.all.iter().any(|a| a.0 == item)
    }
}

impl Game {
    /// Away out to sea with it.
    pub fn cast_adrift(&mut self, item: usize, from: Option<Vec2>) {
        self.items[item].stand(ADRIFT, Quat::IDENTITY);
        self.items[item].carried = true;
        self.flotsam.all.push((item, from));
    }

    /// Whatever has been under water for long enough. A load the rover still
    /// has is the rover's.
    pub(crate) fn lose_the_sunk(&mut self, dt: f32) {
        for i in 0..self.items.len() {
            let it = &self.items[i];
            if it.carried {
                continue;
            }
            let broken = !it.pos.is_finite() || !it.vel.is_finite() || !it.rot.is_finite();
            let deep = !broken && self.world.water_level(it.pos.x, it.pos.z) > it.pos.y + 0.3 && !self.aboard(i);
            let sunk = if deep { it.sunk + dt } else { 0.0 };
            self.items[i].sunk = sunk;
            if broken || sunk > TAKEN {
                if self.arm.held.is_some_and(|h| h.item == i) {
                    self.arm.open();
                }
                let from = self.items[i].pos.xz();
                self.cast_adrift(i, (!broken).then_some(from));
            }
        }
    }

    /// High water sets down what is out there, where nobody is stood to see it.
    pub(crate) fn step_flotsam(&mut self) {
        let now = tide::high_waters(self.clock);
        if now == self.flotsam.tide {
            return;
        }
        self.flotsam.tide = now;
        let shore = self.flotsam.strand.clone();
        if shore.is_empty() {
            return;
        }
        // What floats has been in sight until now. A pool on the hill is not the sea.
        for i in 0..self.items.len() {
            let at = self.items[i].pos;
            let sea = self.world.height(at.x, at.z) < -0.3 && at.y < 0.5 && self.world.water_level(at.x, at.z) <= self.world.tide() + 0.01;
            if sea && !self.items[i].carried && !self.aboard(i) && self.rover.pos.distance(at) > 30.0 {
                self.cast_adrift(i, Some(at.xz()));
            }
        }
        let garden = self.garden.site.clone();
        // A different stretch of the shore each time.
        let gale = self.sky.wind.length() > 8.0;
        let mut wood = if gale { 15 } else { 13 };
        let mut kelp = if gale { 6 } else { 3 };
        for (i, from) in std::mem::take(&mut self.flotsam.all) {
            let spot = if let Some(p) = from {
                self.nearest_beach(&shore, p)
            } else {
                // Only replenishment is rationed. Lost cargo can always come back.
                let (strand, quota, salt) = match self.items[i].kind {
                    ItemKind::Kelp => (garden.as_ref().map_or(&*shore, |g| &g.strand), Some(&mut kelp), 1301),
                    ItemKind::Driftwood => (&*shore, Some(&mut wood), 1201),
                    _ => (&*shore, None, 1201),
                };
                if quota.as_deref() == Some(&0) {
                    self.flotsam.all.push((i, from));
                    continue;
                }
                let start = self.world.scatter(now as i32, 0, salt);
                let n = strand.len();
                let spot = (0..n).map(|k| strand[(k * 5 + (start * n as f32) as usize) % n]).find(|s| self.clear_beach(s.0));
                if let (Some(left), Some(_)) = (quota, spot) {
                    *left -= 1;
                }
                spot
            };
            let Some((at, lie)) = spot else {
                self.flotsam.all.push((i, from));
                continue;
            };
            let it = &mut self.items[i];
            // The strand is where a length of wood lies. This may be fatter.
            let lift = if from.is_none() && it.kind == ItemKind::Kelp { 0.0 } else { it.half.y - ItemKind::Driftwood.build().0.y };
            it.stand(at + lie * Vec3::Y * lift, lie);
            (it.carried, it.asleep) = (false, true);
        }
        if let Some(t) = self.trailer.as_ref().filter(|t| t.at_sea(&self.world) && t.body.pos.distance(self.rover.pos) > 30.0) {
            if let Some((at, _)) = self.nearest_beach(&shore, t.body.pos.xz()) {
                let mut trailer = Trailer::parked(&self.world, at.xz(), t.body.heading());
                trailer.taken = true;
                self.trailer = Some(trailer);
            }
        }
    }

    fn nearest_beach(&self, strand: &[(Vec3, Quat)], from: Vec2) -> Option<(Vec3, Quat)> {
        let mut near: Vec<Vec3> = strand.iter().map(|s| s.0).collect();
        near.sort_by(|a, b| a.xz().distance_squared(from).total_cmp(&b.xz().distance_squared(from)));
        near.iter()
            .flat_map(|s| [0.0, 1.6, -1.6, 3.2, -3.2].map(|by| (s.x + by, s.z)))
            .map(|(x, z)| ashore(&self.world, x, z, x))
            .find(|(at, _)| at.y > 0.0 && self.clear_beach(*at))
    }

    fn clear_beach(&self, at: Vec3) -> bool {
        self.rover.pos.distance(at) > 30.0
            && self.trailer.as_ref().is_none_or(|t| t.body.pos.distance(at) > 1.5)
            && self.items.iter().all(|it| it.pos.distance(at) > 1.0)
    }
}

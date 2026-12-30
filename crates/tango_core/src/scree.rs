// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Stones come down onto the hill roads. Where an unsealed road is cut
//! under a steep bank, a few loose stones sit on the bank above it. A good
//! soaking brings them down, one here and one there, and each lies where it
//! landed until somebody moves it: there is nobody whose job that is.
//!
//! Nothing here is a hazard with rules of its own. A stone is a loose thing
//! like any other (`cargo`): a wheel climbs it or is turned by it, a low
//! belly grounds on it, the claw lifts it and a bumper shoves it. The same
//! stones a driver saw perched above a bend on a dry day are the ones lying
//! in it after the storm, so the banks say where to look when it has rained.
//!
//! A stone only comes down while the rover is well away. Nobody is shown a
//! stone appearing, and one that has been touched is left alone for good.

use crate::cargo::{Item, ItemKind};
use crate::game::events::ScreeEvent::{Cleared, Fell};
use crate::game::{Event, Game};
use crate::noise::rand01;
use crate::world::{Surface, World};
use glam::{Vec2, Vec3, Vec3Swizzles};

/// A bank has to rise this steeply above the road's edge to shed stones.
const STEEP: f32 = 0.5;
/// Banks that shed are at least this far apart along the roads, m.
const APART: f32 = 130.0;
/// The most banks on both islands.
const SITES: usize = 10;
/// How full the hill's run-off has to be before anything moves (see
/// `Weather::runoff`), and the chance a perched stone goes in any quarter
/// of an hour that wet.
const SOAKED: f32 = 0.5;
const CHANCE: f32 = 0.12;
/// A stone comes down only with the rover at least this far off, m.
const UNSEEN: f32 = 140.0;
/// A stone within this of where it was perched has not been touched, m.
const UNTOUCHED: f32 = 0.3;
/// The rover is given the credit for a stone leaving the road within this, m.
const HANDY: f32 = 6.0;

const TAGS: [[&str; 3]; SITES] = [
    ["scree-0-rock", "scree-0-stone-a", "scree-0-stone-b"],
    ["scree-1-rock", "scree-1-stone-a", "scree-1-stone-b"],
    ["scree-2-rock", "scree-2-stone-a", "scree-2-stone-b"],
    ["scree-3-rock", "scree-3-stone-a", "scree-3-stone-b"],
    ["scree-4-rock", "scree-4-stone-a", "scree-4-stone-b"],
    ["scree-5-rock", "scree-5-stone-a", "scree-5-stone-b"],
    ["scree-6-rock", "scree-6-stone-a", "scree-6-stone-b"],
    ["scree-7-rock", "scree-7-stone-a", "scree-7-stone-b"],
    ["scree-8-rock", "scree-8-stone-a", "scree-8-stone-b"],
    ["scree-9-rock", "scree-9-stone-a", "scree-9-stone-b"],
];

/// One stone: where it sits on its bank and where on the road below it
/// fetches up when it goes.
#[derive(Clone, Copy, Debug)]
pub struct Lie {
    pub tag: &'static str,
    pub kind: ItemKind,
    pub perch: Vec2,
    pub fall: Vec2,
    pub yaw: f32,
    /// Already down when the island is first met: it rained in the night.
    pub down: bool,
}

/// A place on a road with a shedding bank over it: the middle of the
/// carriageway, the way the road runs, the way the bank rises and how wide
/// the road is.
struct Site {
    at: Vec2,
    along: Vec2,
    up: Vec2,
    half_width: f32,
    steep: f32,
    /// Where on the bank each of its three stones has found a lodging.
    ledges: [Vec2; 3],
}

/// How far along the road from the middle of the site each stone lodges, m.
const LODGED: [f32; 3] = [0.0, 1.8, -1.7];
/// A stone stays put on turf no steeper than this.
const HOLDS: f32 = 0.36;

/// The nearest spot up the bank from the road's edge where a stone would
/// stay of its own accord: a step or a hollow in the slope, clear of the
/// road and above it.
fn ledge(world: &World, from: Vec2, up: Vec2, half_width: f32) -> Option<Vec2> {
    let road = world.land_height(from.x, from.y);
    (0..24).map(|k| from + up * (half_width + 1.4 + 0.3 * k as f32)).find(|p| {
        let n = world.normal(p.x, p.y);
        let slope = (1.0 - n.y * n.y).max(0.0).sqrt() / n.y.max(0.01);
        slope < HOLDS && world.land_height(p.x, p.y) > road + 0.5 && world.off_road(p.x, p.y, 0.5) && world.land(p.x, p.y).water.is_none()
    })
}

fn sites(world: &World) -> Vec<Site> {
    let mut found = Vec::new();
    for road in &world.roads {
        // Sealed roads are kept, and so is the way up to a bath. A yard is
        // not a cutting, and the crags are steep enough to be all cutting:
        // they would have every stone on the island.
        if road.kind == Surface::Asphalt || [crate::island::SPRING_TRACK, crate::island::kettle::CRAG_TRACK].contains(&road.name) || road.half_width > 3.0 || road.pts.len() < 3 {
            continue;
        }
        for i in 1..road.pts.len() - 1 {
            let at = road.pts[i].xz();
            let along = (road.pts[i + 1].xz() - road.pts[i - 1].xz()).normalize_or_zero();
            if along == Vec2::ZERO || world.settled(at) || road.pts[i].y < 4.0 {
                continue;
            }
            for side in [-1.0, 1.0] {
                let up = Vec2::new(-along.y, along.x) * side;
                let foot = at + up * (road.half_width + 1.5);
                let top = at + up * (road.half_width + 6.5);
                let steep = (world.land_height(top.x, top.y) - world.land_height(foot.x, foot.y)) / 5.0;
                if steep < STEEP {
                    continue;
                }
                let lodge = |n: usize| ledge(world, at + along * LODGED[n], up, road.half_width);
                if let (Some(a), Some(b), Some(c)) = (lodge(0), lodge(1), lodge(2)) {
                    found.push(Site { at, along, up, half_width: road.half_width, steep, ledges: [a, b, c] });
                }
            }
        }
    }
    // The steepest banks first, and no two close together.
    found.sort_by(|a, b| b.steep.total_cmp(&a.steep));
    let mut kept: Vec<Site> = Vec::new();
    for site in found {
        if kept.len() < SITES && kept.iter().all(|k| k.at.distance(site.at) > APART) {
            kept.push(site);
        }
    }
    kept
}

/// Every stone on the island, in the order of `TAGS`.
pub fn lies(world: &World) -> Vec<Lie> {
    let mut all = Vec::new();
    for (k, site) in sites(world).iter().enumerate() {
        let r = |n: i32| rand01(k as i32, n, world.seed ^ 0x5c7e_e000);
        let hw = site.half_width;
        // The rock stops in the wheel track under the bank; the stones roll
        // further, one about the middle and one over to the far side. They
        // are strung out along the road, so there is a line through them
        // for anybody who is looking.
        let spots = [
            (ItemKind::Rock, 0.5 + 0.2 * r(1), -0.4 + 0.8 * r(2), k % 3 == 0),
            (ItemKind::Stone, -0.05 + 0.3 * r(4), 2.2 + 1.6 * r(5), k % 2 == 0),
            (ItemKind::Stone, -0.6 + 0.25 * r(7), -3.6 + 1.4 * r(8), k % 4 == 1),
        ];
        for (n, (kind, across, ahead, down)) in spots.into_iter().enumerate() {
            all.push(Lie {
                tag: TAGS[k][n],
                kind,
                perch: site.ledges[n],
                fall: site.at + site.up * (hw * across) + site.along * ahead,
                yaw: r(10 + n as i32) * std::f32::consts::TAU,
                down,
            });
        }
    }
    all
}

/// What the game remembers between looks, none of it worth saving.
pub struct Scree {
    lies: Vec<Lie>,
    /// Which thing in the game's list each stone is, once looked up.
    items: Vec<Option<usize>>,
    /// Whether each was lying on a carriageway at the last look.
    on_road: Vec<Option<bool>>,
    turn: usize,
}

impl Scree {
    pub fn new(world: &World) -> Scree {
        let lies = lies(world);
        let n = lies.len();
        Scree { lies, items: Vec::new(), on_road: vec![None; n], turn: 0 }
    }
}

fn lying_on_road(world: &World, it: &Item) -> bool {
    !it.carried && !world.off_road(it.pos.x, it.pos.z, 0.0) && it.pos.y - world.height(it.pos.x, it.pos.z) < it.half.max_element() + 0.08
}

impl Game {
    /// Whether this thing is one of the bank's stones still sitting where
    /// the island left it, waiting for rain.
    pub fn perched(&self, item: usize) -> bool {
        let it = &self.items[item];
        self.scree.lies.iter().any(|lie| lie.tag == it.tag && !lie.down && it.pos.xz().distance(lie.perch) < UNTOUCHED)
    }

    /// Once a real second: one stone is asked whether the rain has loosened
    /// it, and any the rover has just got off a road are written down.
    pub(crate) fn step_scree(&mut self) {
        let n = self.scree.lies.len();
        if n == 0 {
            return;
        }
        if self.scree.items.len() != n || self.scree.items.iter().flatten().any(|&i| self.items.get(i).is_none_or(|it| !it.tag.starts_with("scree-"))) {
            self.scree.items = self.scree.lies.iter().map(|lie| crate::island::tagged(&self.items, lie.tag)).collect();
            self.scree.on_road = vec![None; n];
        }
        let rover = self.rover.pos.xz();
        for k in 0..n {
            let Some(i) = self.scree.items[k] else { continue };
            if self.items[i].pos.xz().distance(rover) > HANDY * 3.0 && self.scree.on_road[k].is_some() {
                continue;
            }
            let now = lying_on_road(&self.world, &self.items[i]);
            let held = self.arm.held.is_some_and(|h| h.item == i);
            let still = self.items[i].vel.length() < 0.15;
            if self.scree.on_road[k] == Some(true) && !now && !held && still && !self.aboard(i) && self.items[i].pos.xz().distance(rover) < HANDY {
                self.events.push(Event::Scree(Cleared(i)));
            }
            if !held && still {
                self.scree.on_road[k] = Some(now || (self.scree.on_road[k] == Some(true) && self.aboard(i)));
            }
        }

        self.scree.turn = (self.scree.turn + 1) % n;
        let k = self.scree.turn;
        let lie = self.scree.lies[k];
        let Some(i) = self.scree.items[k] else { return };
        if !self.perched(i) || lie.fall.distance(rover) < UNSEEN {
            return;
        }
        let quarter = (self.clock / 900.0) as i32;
        if self.weather.runoff(self.clock, lie.fall) < SOAKED || rand01(k as i32, quarter, self.world.seed ^ 0x0fa1_1e57) > CHANCE {
            return;
        }
        let fresh = Item::on_ground(lie.kind, &self.world, lie.fall.x, lie.fall.y, lie.yaw + 1.3);
        let it = &mut self.items[i];
        (it.pos, it.rot) = (fresh.pos, fresh.rot);
        (it.vel, it.ang) = (Vec3::ZERO, Vec3::ZERO);
        it.wake();
        self.scree.on_road[k] = Some(true);
        self.events.push(Event::Scree(Fell(i)));
    }
}

/// A line for a stone's card about how it comes to be where it is.
pub fn about(game: &Game, item: usize) -> Option<String> {
    let it = &game.items[item];
    if !matches!(it.kind, ItemKind::Stone | ItemKind::Rock) {
        return None;
    }
    Some(if game.perched(item) {
        "Loose on the bank above the road. A good soaking will bring it down.".into()
    } else if lying_on_road(&game.world, it) {
        "It lies where it stopped, and will until somebody shifts it.".into()
    } else {
        "Out of the way of anybody's wheels.".into()
    })
}

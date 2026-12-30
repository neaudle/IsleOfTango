// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Board walls give way. A cooler driven hard into a lean-to or a shed
//! goes through the boards and leaves a hole, and the hole is still there
//! tomorrow: nothing closes it but somebody nailing boards over it.
//!
//! Each of them has a keeper, the nearest neighbour with a house of their
//! own. The keeper has to find out, and thinks what they have reason to
//! think about who did it. They mend it with a bundle of boards from the
//! nearest stack, which they will walk for themselves the morning after
//! unless a bundle comes to them first. Until then they have no time for
//! the rover they blame.

use crate::game::events::WallEvent::{Broke, Mended, Noticed};
use crate::cargo::ItemKind;
use crate::game::{Event, Game, DAY};
use crate::inspect::{self, cap, compass, stamp, who, Card};
use crate::ledger::Deed;
use crate::roster::{Map, Remap};
use crate::people::{heading_to, Act, Chore, Doing, Put, Resident, Spot};
use crate::world::{Look, Obstacle, World};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use serde::{Deserialize, Serialize};

/// Closing speed that takes the boards out, m/s (a little over 14 km/h).
pub const BREAK: f32 = 4.0;
/// Real seconds of hammering to close a hole.
pub const MEND: f32 = 36.0;
/// How wide and how tall the gap is, m.
pub const GAP: Vec2 = Vec2::new(0.8, 0.72);
/// Boards in the patch over one.
pub const PATCH: usize = 4;
/// A bundle lying this near the foot of a wall is for the hole in it, m.
const HANDY: f32 = 1.3;
/// They leave the rover to it this long after it last put a nail in, island s.
const LEAVES: f64 = 6.0 * 60.0;
/// Somebody out of doors this near saw it happen.
const SEEN: f32 = 45.0;
/// The keeper heard it from this near, indoors or out.
const HEARD: f32 = 24.0;
/// A wall this far from anybody's door is nobody's to mind.
const KEEP: f32 = 200.0;
/// How long the keeper stands and looks at it once they have got there,
/// and how long they will go on trying to get there, island s.
const LOOK: f64 = 8.0 * 60.0;
const SEEK: f64 = 3.0 * 3600.0;
/// The most holes the island remembers.
const ROOM: usize = 48;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Fix {
    Open,
    /// A bundle of boards is lying at its foot: which thing.
    Boards { item: usize },
    /// Boarded over, at this island time.
    Mended { t: f64 },
}

/// One place where the boards were stove in.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Hole {
    /// Which building, in the world's own list.
    pub ob: usize,
    /// Which wall: +x, -x, +z, -z in the building's own frame.
    pub face: u8,
    /// How far along that wall from its middle, m.
    pub along: f32,
    pub t: f64,
    pub kmh: f32,
    pub keeper: Option<usize>,
    /// Somebody who was out of doors and near enough to see.
    pub seen_by: Option<usize>,
    /// When the keeper found out.
    pub known: Option<f64>,
    /// When the keeper first stood in front of it.
    #[serde(default)]
    pub looked: Option<f64>,
    /// The boards that closed it rode there on the player's rover.
    pub brought: bool,
    pub fix: Fix,
    /// How much of it is boarded over, 0 to 1.
    pub progress: f32,
    /// How many times this wall has been gone through.
    pub times: u32,
    /// How much of it the rover has nailed up itself, 0 to 1, and when it
    /// last put a nail in (`game/hammer.rs`).
    #[serde(default)]
    pub nailed: f32,
    #[serde(default)]
    pub struck: Option<f64>,
}

pub fn breakable(look: Look) -> bool {
    matches!(look, Look::Leanto | Look::Shed)
}

/// The height of a building's floor, where its boards start.
pub fn floor(ob: &Obstacle) -> f32 {
    ob.centre.y + ob.half.y - if ob.look == Look::Leanto { 2.0 } else { 2.2 }
}

/// Who minds a building: the nearest neighbour who has a house of their
/// own on the same island.
pub fn keeper(world: &World, people: &[Resident], ob: &Obstacle) -> Option<usize> {
    let at = ob.centre.xz();
    let housed = |p: &Resident| {
        p.station.is_none()
            && world.obstacles.iter().any(|o| o.look == Look::House && (o.centre.xz() + o.dir_to_world(Vec3::Z).xz() * (o.half.z + 0.9)).distance(p.door) < 0.6)
    };
    people
        .iter()
        .enumerate()
        .filter(|(_, p)| housed(p) && p.door.distance(at) < KEEP && (p.door.x > 4500.0) == (at.x > 4500.0))
        .min_by(|a, b| a.1.door.distance(at).total_cmp(&b.1.door.distance(at)))
        .map(|(i, _)| i)
}

/// Is it built onto the keeper's own house?
pub fn own(people: &[Resident], who: usize, ob: &Obstacle) -> bool {
    people[who].door.distance(ob.centre.xz()) < 10.0
}

fn axes(face: u8) -> (Vec3, Vec3) {
    match face {
        0 => (Vec3::X, Vec3::Z),
        1 => (Vec3::NEG_X, Vec3::Z),
        2 => (Vec3::Z, Vec3::X),
        _ => (Vec3::NEG_Z, Vec3::X),
    }
}

/// The breakable wall a blow landed on, if it landed on one: which
/// building, which face, how far along.
pub fn wall_at(world: &World, p: Vec3, n: Vec3) -> Option<(usize, u8, f32)> {
    world.obstacles.iter().enumerate().filter(|(_, o)| breakable(o.look) && o.centre.distance(p) < 8.0).find_map(|(k, ob)| {
        let q = ob.to_local(p);
        let local = Vec2::new(n.dot(ob.dir_to_world(Vec3::X)), n.dot(ob.dir_to_world(Vec3::Z)));
        let face = if local.x.abs() > local.y.abs() { (local.x < 0.0) as u8 } else { 2 + (local.y < 0.0) as u8 };
        let (out, run) = axes(face);
        let (depth, length) = ((ob.half * out).length(), (ob.half * run).length());
        let on_wall = (q.dot(out) - depth).abs() < 0.5 && q.dot(run).abs() < length + 0.3;
        // Low on the tub is still boards if the lid is up among them. A
        // footing that stands higher than that is concrete, and concrete wins.
        let boards = p.y > floor(ob) - 0.3 && p.y < floor(ob) + 1.6;
        (on_wall && boards && length > GAP.x * 0.5 + 0.05).then(|| (k, face, q.dot(run).clamp(-(length - GAP.x * 0.5 - 0.05), length - GAP.x * 0.5 - 0.05)))
    })
}

impl Hole {
    /// Which way the wall faces, and which way it runs, in the world.
    pub fn facing(&self, ob: &Obstacle) -> (Vec3, Vec3) {
        let (out, run) = axes(self.face);
        (ob.dir_to_world(out), ob.dir_to_world(run))
    }

    /// The middle of the gap, on the wall, at floor height.
    pub fn sill(&self, ob: &Obstacle) -> Vec3 {
        let (out, run) = axes(self.face);
        let local = out * (ob.half * out).length() + run * self.along;
        let at = ob.centre + ob.dir_to_world(local);
        Vec3::new(at.x, floor(ob), at.z)
    }

    /// The ground in front of it.
    pub fn foot(&self, world: &World) -> Vec3 {
        let ob = &world.obstacles[self.ob];
        let at = self.sill(ob) + self.facing(ob).0 * 0.4;
        Vec3::new(at.x, world.height(at.x, at.z), at.z)
    }

    /// Where somebody stands to look at it or work on it, and which way they face.
    pub fn stand(&self, world: &World) -> Spot {
        let ob = &world.obstacles[self.ob];
        let (out, _) = self.facing(ob);
        let at = self.sill(ob) + out * 1.05;
        Spot { at: at.xz(), face: heading_to(-out.xz()), act: Act::Stand }
    }

    /// Where the boards are put down, and how they lie: along the wall.
    pub fn lay(&self, world: &World) -> (Vec3, Quat) {
        let ob = &world.obstacles[self.ob];
        let (out, run) = self.facing(ob);
        let at = self.sill(ob) + out * 0.45 + run * 0.15;
        let h = ItemKind::Boards.build().0;
        (Vec3::new(at.x, world.height(at.x, at.z) + h.y + 0.004, at.z), Quat::from_rotation_y(run.x.atan2(run.z)))
    }

    /// Where the next nail goes, on the face of the wall, or the one at the
    /// other end of the same board. They go up one board at a time.
    pub fn nail(&self, ob: &Obstacle, other: usize) -> Vec3 {
        let (out, run) = self.facing(ob);
        let done = (self.progress * PATCH as f32).clamp(0.0, PATCH as f32 - 0.01);
        let end = if (done.fract() < 0.5) == (other == 0) { -1.0 } else { 1.0 };
        self.sill(ob) + run * (end * (GAP.x * 0.5 - 0.06)) + Vec3::Y * (0.11 + 0.2 * done.floor()) + out * 0.03
    }

    /// Most of the patch over it is the rover's own work.
    pub fn yours(&self) -> bool {
        self.nailed > 0.5
    }

    pub fn open(&self) -> bool {
        !matches!(self.fix, Fix::Mended { .. })
    }

    /// The keeper knows, and nothing has been done about it.
    pub fn sore(&self) -> bool {
        self.open() && self.known.is_some() && !self.brought
    }

    /// When the keeper gives up waiting and goes for boards themselves:
    /// eight the next morning, or the one after if that is too soon.
    pub fn fetch_at(&self) -> Option<f64> {
        let known = self.known?;
        let eight = (known / DAY).floor() * DAY + 8.0 * 3600.0;
        Some(if eight >= known + 6.0 * 3600.0 { eight } else { eight + DAY })
    }

    /// When word of it reaches the keeper if they did not see or hear it:
    /// the next morning if somebody saw, the one after if nobody did.
    fn told_at(&self) -> f64 {
        let seven = (self.t / DAY).floor() * DAY + 7.0 * 3600.0;
        let next = if seven > self.t { seven } else { seven + DAY };
        if self.seen_by.is_some() { next } else { next + DAY }
    }
}

impl Game {
    /// The oldest hole a keeper still has to deal with.
    pub fn hole_of(&self, who: usize) -> Option<usize> {
        (0..self.holes.len()).filter(|&h| self.holes[h].open() && self.holes[h].known.is_some() && self.holes[h].keeper == Some(who)).min_by(|&a, &b| self.holes[a].t.total_cmp(&self.holes[b].t))
    }

    /// The hole a bundle of boards aboard would be for: the oldest that
    /// its keeper knows of and has no boards for yet.
    pub fn wants_boards(&self) -> Option<usize> {
        (0..self.holes.len()).filter(|&h| self.holes[h].fix == Fix::Open && self.holes[h].known.is_some() && self.holes[h].keeper.is_some()).min_by(|&a, &b| self.holes[a].t.total_cmp(&self.holes[b].t))
    }

    /// Stove a wall in. Returns which hole it made, or nothing if the
    /// boards there are already out.
    pub fn break_wall(&mut self, ob: usize, face: u8, along: f32, kmh: f32) -> Option<usize> {
        let world = self.world.clone();
        let building = world.obstacles.get(ob).filter(|o| breakable(o.look))?;
        let old = self.holes.iter().position(|h| h.ob == ob && h.face == face);
        if old.is_some_and(|h| self.holes[h].open()) || (old.is_none() && self.holes.len() >= ROOM) {
            return None;
        }
        let keeper = keeper(&world, &self.people, building);
        let mut hole = Hole { ob, face, along, t: self.clock, kmh, keeper, seen_by: None, known: None, looked: None, brought: false, fix: Fix::Open, progress: 0.0, times: old.map_or(1, |h| self.holes[h].times + 1), nailed: 0.0, struck: None };
        let foot = hole.foot(&world);
        let near = |p: &Resident| p.at().distance(foot.xz());
        hole.seen_by = self
            .people
            .iter()
            .enumerate()
            .filter(|(_, p)| p.outdoors() && p.station.is_none() && near(p) < SEEN && (p.pos.y - foot.y).abs() < 8.0)
            .min_by(|a, b| near(a.1).total_cmp(&near(b.1)))
            .map(|(i, _)| i);
        // The keeper saw it, or was near enough to hear the boards go.
        if let Some(k) = keeper {
            let p = &self.people[k];
            let from = if p.outdoors() { p.at() } else { p.door };
            if hole.seen_by == Some(k) || from.distance(foot.xz()) < HEARD {
                hole.known = Some(self.clock);
            }
        }
        let h = match old {
            Some(h) => {
                self.holes[h] = hole;
                h
            }
            None => {
                self.holes.push(hole);
                self.holes.len() - 1
            }
        };
        self.events.push(Event::Wall(Broke(h)));
        self.write_down(foot.xz(), Deed::Broke(h, kmh));
        if let Some(k) = keeper.filter(|_| hole.known.is_some()) {
            self.events.push(Event::Wall(Noticed(h)));
            self.write_down(foot.xz(), Deed::Noticed(k, h));
        }
        Some(h)
    }

    /// See whether the rover has just gone through a wall.
    pub(crate) fn strike(&mut self) {
        let Some((p, n, v)) = self.rover.struck.filter(|s| s.2 >= BREAK) else {
            return;
        };
        let Some((ob, face, along)) = wall_at(&self.world, p, n) else {
            return;
        };
        if self.break_wall(ob, face, along, v * 3.6).is_some() {
            // The boards took most of what it was carrying.
            self.rover.vel.x *= 0.35;
            self.rover.vel.z *= 0.35;
        }
    }

    /// Work out what each keeper means to do about their wall this
    /// instant: what to carry, where to go, and whether they are sore.
    pub(crate) fn plan_walls(&mut self) {
        let n = self.people.len();
        self.tasks.clear();
        self.tasks.resize(n, None);
        self.sore.clear();
        self.sore.resize(n, None);
        if !self.holes.iter().any(Hole::open) {
            return;
        }
        let world = self.world.clone();
        let spoken_for: Vec<usize> = self.holes.iter().filter_map(|h| if let Fix::Boards { item } = h.fix { Some(item) } else { None }).collect();
        for k in 0..n {
            let Some(h) = self.hole_of(k) else {
                continue;
            };
            let hole = self.holes[h];
            let known = hole.known.unwrap_or(self.clock);
            let stand = hole.stand(&world);
            if hole.sore() {
                self.sore[k] = Some(hole.sill(&world.obstacles[hole.ob]) + Vec3::Y * 0.4);
            }
            // First they go and look at it, whatever the hour.
            if hole.looked.map_or(self.clock < known + SEEK, |t| self.clock < t + LOOK) {
                self.tasks[k] = Some((stand, true));
            }
            match hole.fix {
                Fix::Open => {
                    let (at, _) = hole.lay(&world);
                    // A bundle that has come to them they take at once. One still
                    // on the stack waits until they have given up on that.
                    let fetching = hole.fetch_at().is_some_and(|t| self.clock >= t);
                    let free = |i: &usize| {
                        let it = &self.items[*i];
                        let stacked = it.pos.distance(it.home.0) < 0.5;
                        it.kind == ItemKind::Boards && !spoken_for.contains(i) && (self.people[k].carrying == Some(*i) || (!it.carried && (fetching || !stacked)))
                    };
                    let bundles: Vec<usize> = (0..self.items.len()).filter(free).collect();
                    for &item in &bundles {
                        self.chores.push(Chore { who: k, item, to: Put { at, stand: stand.at, lie: glam::Quat::IDENTITY } });
                    }
                    // Nobody brought any: off to the stack for a bundle.
                    if self.tasks[k].is_none() && fetching && self.people[k].carrying.is_none() {
                        let me = self.people[k].door;
                        let stack = bundles
                            .iter()
                            .map(|&i| self.items[i].pos)
                            .filter(|p| (p.x > 4500.0) == (me.x > 4500.0) && !self.aboard_at(*p) && world.high_water(p.x, p.z) < p.y)
                            .min_by(|a, b| a.xz().distance(me).total_cmp(&b.xz().distance(me)));
                        if let Some(p) = stack {
                            let off = (me - p.xz()).normalize_or_zero() * 1.1;
                            self.tasks[k] = Some((Spot { at: p.xz() + off, face: heading_to(-off), act: Act::Stand }, false));
                        }
                    }
                }
                // The rover is seeing to it: they stand to one side and watch.
                Fix::Boards { .. } if hole.struck.is_some_and(|t| self.clock - t < LEAVES) => {
                    let (out, run) = hole.facing(&world.obstacles[hole.ob]);
                    let at = stand.at + (run * 1.5 + out * 0.3).xz();
                    self.tasks[k] = Some((Spot { at, face: heading_to(hole.sill(&world.obstacles[hole.ob]).xz() - at), act: Act::Stand }, false));
                }
                Fix::Boards { .. } if self.tasks[k].is_none() => self.tasks[k] = Some((Spot { act: Act::Mend, ..stand }, false)),
                _ => {}
            }
        }
    }

    /// Is this spot on the player's rack?
    fn aboard_at(&self, p: Vec3) -> bool {
        p.distance(self.rover.pos) < 0.9
    }

    /// Boards arrive, and get nailed up while somebody is nailing.
    pub(crate) fn work_walls(&mut self, dt: f32) {
        if !self.holes.iter().any(Hole::open) {
            return;
        }
        let world = self.world.clone();
        for h in 0..self.holes.len() {
            let hole = self.holes[h];
            let Some(k) = hole.keeper else {
                continue;
            };
            if hole.looked.is_none() && hole.known.is_some() && matches!(self.people[k].doing, Doing::At(_)) && self.people[k].at().distance(hole.stand(&world).at) < 1.2 {
                self.holes[h].looked = Some(self.clock);
            }
            match hole.fix {
                Fix::Open => {
                    let (at, lie) = hole.lay(&world);
                    let set = (0..self.items.len()).find(|&i| {
                        let it = &self.items[i];
                        it.kind == ItemKind::Boards && it.carried && it.pos.distance(at) < 0.06 && !self.people.iter().any(|p| p.carrying == Some(i))
                    });
                    if let Some(item) = set {
                        self.items[item].rot = lie;
                        // Did the rover have a hand in getting them here?
                        let brought = self.ledger.entries.iter().any(|e| e.t >= hole.t && matches!(e.deed, Deed::Lifted(i) | Deed::Stowed(i) if i == item));
                        self.holes[h].brought = brought;
                        self.holes[h].fix = Fix::Boards { item };
                        if brought {
                            self.people[k].nod = 1.4;
                        }
                    }
                }
                Fix::Boards { .. } => {
                    let p = &self.people[k];
                    if p.doing == Doing::At(Act::Mend) && p.at().distance(hole.stand(&world).at) < 1.0 {
                        self.holes[h].progress = (hole.progress + dt / MEND).min(1.0);
                    }
                    self.board_over(h);
                }
                Fix::Mended { .. } => {}
            }
        }
    }

    /// The last nail is in, if it is.
    fn board_over(&mut self, h: usize) {
        let hole = self.holes[h];
        let Fix::Boards { item } = hole.fix else { return };
        if hole.progress < 1.0 {
            return;
        }
        self.holes[h].fix = Fix::Mended { t: self.clock };
        // The bundle is in the wall now; the stack has another.
        if let Some(it) = self.items.get_mut(item) {
            it.carried = false;
            it.send_home();
        }
        if let Some(last) = self.ledger.last.get_mut(item) {
            *last = crate::ledger::Whereabouts::Loose;
        }
        let foot = hole.foot(&self.world);
        self.events.push(Event::Wall(Mended(h)));
        match hole.keeper.filter(|_| !hole.yours()) {
            Some(k) => self.write_down(foot.xz(), Deed::Mended(k, h)),
            None => self.write_down(foot.xz(), Deed::Nailed(h)),
        }
        let Some(k) = hole.keeper.filter(|_| hole.known.is_some()) else { return };
        if hole.yours() {
            // Whoever broke it, it is as good as it was.
            self.people[k].make_up();
        }
        if (hole.brought || hole.yours()) && self.rover.pos.distance(foot) < 14.0 {
            self.people[k].wave = 2.0;
        }
    }

    /// A bundle of boards lying loose at the foot of a hole, nearest first.
    pub(crate) fn boards_by(&self, h: usize) -> Option<usize> {
        let foot = self.holes[h].foot(&self.world);
        let held = self.arm.held.map(|held| held.item);
        let off = |i: usize| self.items[i].pos.distance(foot);
        (0..self.items.len())
            .filter(|&i| self.items[i].kind == ItemKind::Boards && !self.items[i].carried && held != Some(i) && !self.aboard(i) && off(i) < HANDY)
            .min_by(|&a, &b| off(a).total_cmp(&off(b)))
    }

    /// The rover puts a nail in: so much more of the hole is boarded over.
    pub(crate) fn nail(&mut self, h: usize, by: f32) {
        if self.holes[h].fix == Fix::Open {
            let Some(item) = self.boards_by(h) else { return };
            let (at, lie) = self.holes[h].lay(&self.world);
            let it = &mut self.items[item];
            (it.pos, it.rot, it.vel, it.ang, it.carried) = (at, lie, Vec3::ZERO, Vec3::ZERO, true);
            self.holes[h].fix = Fix::Boards { item };
            self.holes[h].brought = true;
        }
        let hole = &mut self.holes[h];
        if !hole.open() {
            return;
        }
        let was = hole.progress;
        hole.progress = if was + by > 0.999 { 1.0 } else { was + by };
        hole.nailed += hole.progress - was;
        hole.struck = Some(self.clock);
        self.board_over(h);
    }

    /// Once a second: who has found out about what, and boards nobody is
    /// holding any more.
    pub(crate) fn mind_walls(&mut self) {
        let world = self.world.clone();
        for h in 0..self.holes.len() {
            let hole = self.holes[h];
            let (true, None, Some(k)) = (hole.open(), hole.known, hole.keeper) else {
                continue;
            };
            let foot = hole.foot(&world);
            let p = &self.people[k];
            let passing = p.outdoors() && p.at().distance(foot.xz()) < 15.0;
            if passing || self.clock >= hole.told_at() {
                self.holes[h].known = Some(self.clock);
                self.events.push(Event::Wall(Noticed(h)));
                self.write_down(foot.xz(), Deed::Noticed(k, h));
            }
        }
        // A bundle left in mid-air by somebody who was called away drops.
        for i in 0..self.items.len() {
            let it = &self.items[i];
            if it.kind != ItemKind::Boards || !it.carried {
                continue;
            }
            let held = self.people.iter().any(|p| p.carrying == Some(i));
            let laid = self.holes.iter().any(|h| h.fix == Fix::Boards { item: i } || (h.fix == Fix::Open && h.lay(&world).0.distance(it.pos) < 0.06));
            if !held && !laid {
                self.items[i].carried = false;
                self.items[i].wake();
            }
        }
    }

    /// After a load: take up a save's holes, each on the building that
    /// stands where its own stood (`sites`, where the save gave them),
    /// forget those this island cannot have, and put the boards that were
    /// lying at a wall back there. Says where each saved hole now is.
    pub(crate) fn fit_walls(&mut self, saved: Vec<Hole>, sites: &[[f32; 2]], now: &Remap) -> Map {
        let world = self.world.clone();
        let mut to = vec![None; saved.len()];
        self.holes.clear();
        for (was, mut h) in saved.into_iter().enumerate() {
            // A building is the one standing on the same spot, wherever it
            // has got to in the island's list.
            if let Some(site) = sites.get(was) {
                let site = Vec2::from(*site);
                let Some(ob) = world.obstacles.iter().position(|o| breakable(o.look) && o.centre.xz().distance(site) < 0.5) else {
                    continue;
                };
                h.ob = ob;
            }
            // Without its keeper nobody minds it; without its witness it
            // simply went unseen.
            if let Some(k) = h.keeper {
                let Some(k) = now.people.get(k) else {
                    continue;
                };
                h.keeper = Some(k);
            }
            h.seen_by = h.seen_by.and_then(|k| now.people.get(k));
            if let Fix::Boards { item } = h.fix {
                let Some(item) = now.items.get(item) else {
                    continue;
                };
                h.fix = Fix::Boards { item };
            }
            if self.holes.len() < ROOM && world.obstacles.get(h.ob).is_some_and(|o| breakable(o.look)) && h.face < 4 && h.along.is_finite() {
                to[was] = Some(self.holes.len());
                self.holes.push(h);
            }
        }
        self.put_boards_back();
        Map::placed(to, self.holes.len())
    }

    fn put_boards_back(&mut self) {
        let world = self.world.clone();
        for h in 0..self.holes.len() {
            if let Fix::Boards { item } = self.holes[h].fix {
                if self.items[item].kind != ItemKind::Boards {
                    self.holes[h].fix = Fix::Open;
                    continue;
                }
                let (at, lie) = self.holes[h].lay(&world);
                let it = &mut self.items[item];
                (it.pos, it.rot, it.vel, it.ang, it.carried) = (at, lie, Vec3::ZERO, Vec3::ZERO, true);
            }
        }
    }
}

/// What a building is called on a card.
pub fn name(game: &Game, ob: usize) -> String {
    let o = &game.world.obstacles[ob];
    let sort = if o.look == Look::Leanto { "lean-to" } else { "shed" };
    match keeper(&game.world, &game.people, o).filter(|&k| own(&game.people, k, o)) {
        Some(k) if game.people[k].met => format!("{}'s {sort}", game.people[k].name),
        Some(_) => format!("somebody's {sort}"),
        None if o.look == Look::Leanto => "the lean-to on an empty house".into(),
        None => "an old shed".into(),
    }
}

/// What a wall has its keeper doing right now, if it has them doing anything.
pub fn line(game: &Game, who: usize) -> Option<String> {
    let (spot, urgent) = game.tasks.get(who).copied().flatten()?;
    let hole = game.holes[game.hole_of(who)?];
    let p = &game.people[who];
    let what = name(game, hole.ob);
    let there = matches!(p.doing, Doing::At(_)) && p.at().distance(spot.at) < 1.5;
    if !there && p.doing != Doing::Walking {
        return None;
    }
    Some(match (spot.act, urgent, there) {
        (Act::Mend, _, true) => format!("nailing boards over the hole in {what}"),
        (Act::Mend, _, false) => format!("going to mend {what}"),
        (_, true, true) => format!("looking at the hole in {what}"),
        (_, true, false) => format!("going to see what happened to {what}"),
        (_, false, _) => format!("going for boards to mend {what}"),
    })
}

/// How a hole stands with its keeper: what they know, what they think,
/// and what happens next.
pub fn keeper_lines(game: &Game, hole: &Hole, out: &mut Vec<String>) {
    let Some(k) = hole.keeper else {
        out.push("Nobody lives near enough to mind it.".into());
        return;
    };
    let keeper = cap(&who(game, k));
    let what = name(game, hole.ob);
    if hole.known.is_none() {
        out.push(format!("{keeper} looks after it, and has not found out yet."));
        return;
    }
    out.push(match hole.seen_by {
        Some(w) if w == k => format!("{keeper} saw you go through {what}."),
        Some(w) => format!("{} saw you go through {what}, and {keeper} knows.", cap(&who(game, w))),
        None => format!("Nobody saw who went through {what}. {keeper} takes it for your doing."),
    });
    match hole.fix {
        Fix::Open => {
            let at = game.world.obstacles[hole.ob].centre.xz();
            let far = |it: &crate::cargo::Item| it.home.0.xz().distance(at);
            let stack = game.items.iter().filter(|it| it.kind == ItemKind::Boards && (it.home.0.x > 4500.0) == (at.x > 4500.0)).min_by(|a, b| far(a).total_cmp(&far(b))).map(|it| inspect::whereabouts(game, it.home.0.xz()));
            let stack = stack.map_or(String::new(), |at| format!(" off the timber stack {at}"));
            match hole.fetch_at() {
                Some(t) if game.clock < t => out.push(format!("It wants a bundle of boards{stack}. {keeper} means to walk for one on the morning of day {} unless one turns up first.", (t / DAY) as u32)),
                _ => out.push(format!("It wants a bundle of boards{stack}. {keeper} is seeing to that.")),
            }
        }
        Fix::Boards { .. } => {
            out.push(if hole.struck.is_some() { "You have been nailing the boards up.".into() } else if hole.brought { "The boards came on your rack.".into() } else { format!("{keeper} carried the boards over.") });
            out.push(format!("About {:.0}% boarded over.", (hole.progress * 100.0).clamp(0.0, 99.0)));
        }
        Fix::Mended { .. } => {}
    }
    if hole.sore() {
        out.push(format!("{keeper} has no wave for you until something is done about it."));
    }
}

/// The card for a lean-to or a shed.
pub fn card(game: &Game, ob: usize, card: &mut Card) {
    let o = &game.world.obstacles[ob];
    card.title = cap(&name(game, ob));
    card.kind = "Upright boards under a tin roof".into();
    let side = |h: &Hole| compass(o.centre.xz(), h.sill(o).xz());
    let mut any = false;
    for h in game.holes.iter().filter(|h| h.ob == ob) {
        any = true;
        match h.fix {
            Fix::Mended { t } => {
                card.now.push(format!("Boarded over on the {} side, {}.", side(h), stamp(t)));
                let by = h.keeper.map_or("Somebody".into(), |k| cap(&who(game, k)));
                card.about.push(if h.yours() {
                    match h.keeper {
                        Some(k) if h.known.is_none() => format!("You nailed the boards up yourself, and {} never knew.", who(game, k)),
                        _ => "You nailed the boards up yourself.".into(),
                    }
                } else if h.brought { format!("You brought the boards and {by} nailed them up.") } else { format!("{by} fetched the boards and nailed them up.") });
            }
            _ => {
                card.now.push(format!("A hole in the boards on the {} side, since {}.", side(h), stamp(h.t)));
                keeper_lines(game, h, &mut card.about);
            }
        }
        if h.times > 1 {
            card.about.push(format!("That wall has been gone through {} times.", h.times));
        }
    }
    if !any {
        card.now.push("Sound.".into());
        if let Some(k) = keeper(&game.world, &game.people, o) {
            card.about.push(format!("{} looks after it.", cap(&who(game, k))));
        }
        card.about.push("The boards are thin and old. They would not stop a cooler going at any speed.".into());
    }
}

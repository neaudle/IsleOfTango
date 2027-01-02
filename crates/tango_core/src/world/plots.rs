// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The ground a house stands on. Its floor goes in at a height its own front
//! door can be reached from: the hill is dug out behind and beside it, what
//! falls away is walled in under the floor, and a landing and steps come down
//! to where the ground is. From there a path is worn to the nearest road, or
//! into a neighbour's path if that is nearer.
//!
//! Landings and steps are floor, for feet and for wheels; `Look::Porch` boxes under them are what a wheel meets from the side.

use super::halls::Hall;
use crate::homes::Kind;
use super::near::Near;
use super::{Look, Obstacle, Surface, World};
use crate::noise::smoothstep;
use glam::{Vec2, Vec3, Vec3Swizzles};

/// How far the ground in front of a house's boards is below its floor, m.
const LIP: f32 = 0.2;
/// The furthest a front door is put above the foot of its steps, m.
pub const CLIMB: f32 = 1.15;
/// The same for a house a rover can drive into, m: a doorstep, low enough to go without rails.
const DRIVEN: f32 = 0.4;
/// How far out from the front wall the landing comes, m.
pub const LANDING: f32 = 1.5;
/// Half the width of a flight of steps, m.
pub const STEPS: f32 = 0.75;
/// Half the width of the boardwalk along the front of the store, m.
pub const STOOP: f32 = 3.3;
/// How far a flight goes out for each metre it comes down: gently enough for
/// a rover to get up a low one, or as steeply as a stair is made at all.
const GOING: f32 = 1.9;
const STEEP: f32 = 1.3;
/// Level ground kept beside a house and behind it, m.
const APRON: Vec2 = Vec2::new(2.4, 1.2);
/// How steeply the cut bank rises beyond that, and how far out it can reach, m.
/// Past `STEEPENS` it gets steeper as it goes, so that it comes out at the top
/// of any hill before it has to end.
const BANK: f32 = 1.4;
const REACH: f32 = 11.0;
const STEEPENS: f32 = 4.0;
/// The same of a bank down from the edge of a road.
const VERGE: f32 = 1.6;
/// The least step that has a side to it, m. A wheel rolls over less.
const KERB: f32 = 0.1;
/// What anybody can squeeze by a rail with, m.
const SNUG: f32 = 0.28;
/// Half the width of a trodden path, m.
pub const TROD: f32 = 0.42;

/// One house's ground.
#[derive(Clone, Copy, Debug)]
pub struct Plot {
    /// What the house is called, if it is called anything.
    pub name: &'static str,
    pub centre: Vec2,
    /// Half the house's footprint, across the front and front to back.
    pub half: Vec2,
    pub yaw: f32,
    /// The height of the house's floor.
    pub floor: f32,
    /// How high the foot of the steps is, and how far out from the landing.
    pub foot: f32,
    pub run: f32,
    /// Half the width of the landing.
    pub wide: f32,
    /// Which modelled house stands on it, if it is one that can be gone into.
    pub kind: Option<Kind>,
}

impl Plot {
    /// Find the floor's height for a house here. The door is on local +z.
    /// One that can be gone into is dug in lower, with a long easy flight,
    /// so that a rover can get up to its door as well as anybody on foot.
    pub fn new(world: &World, centre: Vec2, half: Vec2, yaw: f32, kind: Option<Kind>) -> Plot {
        let mut plot = Plot { name: "", centre, half, yaw, floor: 0.0, foot: 0.0, run: 0.5, wide: STEPS, kind };
        let (climb, goings) = if kind.is_some() { (DRIVEN, [3.4, 2.8, GOING]) } else { (CLIMB, [GOING, 1.7, 1.5]) };
        let at = |p: Vec2| world.untrodden(p.x, p.y);
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, z)| at(plot.out(Vec2::new(x, z) * half)));
        let middling = corners.iter().sum::<f32>() / 4.0;
        // The lower the ground at the foot, the further out the foot is.
        for _ in 0..4 {
            plot.foot = at(plot.out(Vec2::new(0.0, half.y + LANDING + plot.run)));
            plot.floor = middling.clamp(plot.foot + LIP, plot.foot + climb);
            // Gentle, unless that would have the foot of it out in the road.
            let foot = |run: f32| plot.out(Vec2::new(0.0, half.y + LANDING + run + 0.3));
            let clear = |run: &f32| {
                let p = foot(*run);
                world.roads.iter().all(|r| r.pts.windows(2).all(|l| to_leg(p, l[0].xz(), l[1].xz()).0 > r.half_width))
            };
            let rise = plot.rise();
            plot.run = goings.map(|g| rise * g).into_iter().find(clear).unwrap_or(rise * STEEP);
        }
        if plot.railed() {
            plot.wide = 1.3;
        }
        // The store has a boardwalk across its whole front, for what is set out under the awning.
        if kind.is_some_and(|k| k.architecture().boardwalk) {
            plot.wide = STOOP;
        }
        plot
    }

    /// How far the floor is above the foot of the steps.
    pub fn rise(&self) -> f32 {
        self.floor - self.foot
    }

    /// High enough to be built as a porch and not as a doorstep.
    pub fn railed(&self) -> bool {
        self.rise() > 0.42
    }

    /// From the house's own frame to the world.
    pub fn out(&self, p: Vec2) -> Vec2 {
        let (s, c) = self.yaw.sin_cos();
        self.centre + Vec2::new(c * p.x + s * p.y, -s * p.x + c * p.y)
    }

    pub fn local(&self, p: Vec2) -> Vec2 {
        let (s, c) = self.yaw.sin_cos();
        let d = p - self.centre;
        Vec2::new(c * d.x - s * d.y, s * d.x + c * d.y)
    }

    /// Where the steps meet the ground, and a pace beyond.
    pub fn gate(&self) -> Vec2 {
        self.out(Vec2::new(0.0, self.half.y + LANDING + self.run + 0.25))
    }

    /// The highest the ground is left standing here.
    fn ceiling(&self, p: Vec2) -> f32 {
        let past = (self.local(p).abs() - self.half - APRON).max(Vec2::ZERO).length();
        if past > REACH { f32::MAX } else { self.floor - LIP + BANK * past + 0.25 * (past - STEEPENS).max(0.0).powi(2) }
    }

    pub fn step_count(&self) -> usize {
        (self.rise() / 0.18).ceil().max(1.0) as usize
    }

    /// Whether this is on the floor inside the house.
    pub fn inside(&self, p: Vec2) -> bool {
        let Some(kind) = self.kind else { return false };
        let q = self.local(p);
        q.abs().cmple(self.half).all() && kind.layout().on_floor(q + kind.layout().middle())
    }

    /// The landing or the steps here, if they are here, or the floor inside.
    fn deck(&self, p: Vec2) -> Option<f32> {
        if self.inside(p) {
            return Some(self.floor);
        }
        let q = self.local(p);
        let (x, z) = (q.x.abs(), q.y - self.half.y);
        if z < 0.0 || z > LANDING + self.run || x > self.wide {
            None
        } else if z <= LANDING {
            Some(self.floor)
        } else {
            (x <= STEPS).then(|| self.floor - self.rise() * (z - LANDING) / self.run)
        }
    }

    /// How far out the rails of the steps end.
    fn open(&self) -> f32 {
        LANDING + self.run * (1.0 - 0.25 / self.rise())
    }

    /// Whether a stride goes in between the rails, or out, any way but well
    /// inside the open end of them.
    fn crossed(&self, a: Vec2, b: Vec2) -> bool {
        let within = |p: Vec2| self.deck(p).is_some() && self.local(p).y - self.half.y < self.open();
        if !self.railed() || within(a) == within(b) {
            return false;
        }
        let (a, b) = (self.local(a), self.local(b));
        let end = self.half.y + self.open();
        (a.y < end) == (b.y < end) || a.lerp(b, (end - a.y) / (b.y - a.y)).x.abs() > STEPS - 0.2
    }

    /// Which way, and how far, somebody this close to the rail of a porch has
    /// to move to be clear of it, on whichever side of it they are. The lowest
    /// of the steps are open: anybody can step onto those from beside them.
    fn aside(&self, p: Vec2, room: f32) -> Option<Vec2> {
        let q = self.local(p);
        let (x, z) = (q.x.abs(), q.y - self.half.y);
        let open = self.open();
        if !self.railed() || z < 0.0 || z >= open {
            return None;
        }
        // The rails take hold by degrees, for somebody coming at their ends.
        let hold = room * ((open - z) / 0.4).min(1.0);
        let shorter = |v: Vec2| if v.min_element() <= 0.0 { Vec2::ZERO } else if v.x < v.y { Vec2::new(v.x, 0.0) } else { Vec2::new(0.0, v.y) };
        let by = if self.deck(p).is_none() {
            let landing = shorter(Vec2::new(self.wide + room - x, LANDING + room - z));
            let steps = if z > LANDING { STEPS + hold - x } else { 0.0 };
            landing.max(Vec2::new(steps, 0.0))
        } else if z > LANDING {
            Vec2::new((STEPS - hold - x).min(0.0), 0.0)
        } else {
            // Up on the landing: its side, and the front beside the steps.
            let front = shorter(Vec2::new(x - (STEPS - hold), z - (LANDING - room)));
            -front.max(Vec2::new(x - (self.wide - room), 0.0))
        };
        if by == Vec2::ZERO {
            return None;
        }
        let (s, c) = self.yaw.sin_cos();
        let by = Vec2::new(by.x * q.x.signum(), by.y);
        Some(Vec2::new(c * by.x + s * by.y, -s * by.x + c * by.y))
    }

    /// The solid part of a porch or a doorstep: the landing, and the upper half
    /// of its steps. A wheel meets the side of it as a kerb. Without one it
    /// would be in under the boards before the floor threw it up again.
    pub fn boxes(&self) -> Vec<Obstacle> {
        if self.rise() < KERB {
            return Vec::new();
        }
        let solid = |top: f32, half: Vec2, z: f32, tint: u8| {
            let (at, bottom) = (self.out(Vec2::new(0.0, self.half.y + z)), self.foot.min(self.floor - self.rise()) - 0.5);
            let tall = (top - bottom) * 0.5;
            Obstacle { building: None, look: Look::Porch, centre: Vec3::new(at.x, bottom + tall, at.y), half: Vec3::new(half.x, tall, half.y), yaw: self.yaw, tint }
        };
        vec![
            solid(self.floor - 0.08, Vec2::new(self.wide, LANDING * 0.5), LANDING * 0.5, 0),
            solid(self.floor - self.rise() * 0.5 - 0.08, Vec2::new(STEPS, self.run * 0.25), LANDING + self.run * 0.25, 1),
        ]
    }
}

/// Every house's ground, and the paths between them and the roads.
#[derive(Clone, Default)]
pub struct Plots {
    pub all: Vec<Plot>,
    /// The buildings that can be driven into.
    pub halls: Vec<Hall>,
    near: Near<u16, 4>,
    /// Each a line of points: from a house's steps to where it comes out, or where people work.
    pub paths: Vec<Vec<Vec2>>,
    legs: Vec<(Vec2, Vec2)>,
    trodden: Near<u16, 4>,
}

impl Plots {
    pub fn new(all: Vec<Plot>, halls: Vec<Hall>) -> Plots {
        let mut near = Near::default();
        for (k, plot) in all.iter().enumerate() {
            let r = plot.half.length() + APRON.x + REACH;
            near.add(plot.centre - r, plot.centre + r, k as u16);
        }
        Plots { all, halls, near, ..Default::default() }
    }

    /// The ground here once whatever is too high for a house has been dug
    /// away, this far from the edge of the nearest road. The digging starts
    /// from nothing at the road, or that would be left standing on a wall.
    pub(super) fn dug(&self, p: Vec2, h: f32, off_road: f32) -> f32 {
        let low = self.halls.iter().fold(h, |h, hall| h.min(hall.ceiling(p)));
        let low = self.near.at(p).iter().fold(low, |h, &k| h.min(self.all[k as usize].ceiling(p)));
        low.max(h - VERGE * off_road.max(0.0))
    }

    /// The landing or the step somebody stands on here.
    pub(super) fn deck(&self, p: Vec2) -> Option<f32> {
        self.slab(p).or_else(|| self.near.at(p).iter().find_map(|&k| self.all[k as usize].deck(p)))
    }

    /// The boards are level even though wheels and the walker's centre
    /// travel on a ramp through their midpoints.
    pub fn tread_height(&self, p: Vec2) -> Option<f32> {
        self.near.at(p).iter().find_map(|&k| {
            let plot = &self.all[k as usize];
            let ramp = plot.deck(p)?;
            if ramp >= plot.floor {
                return Some(plot.floor);
            }
            let n = plot.step_count() as f32;
            let rise = plot.rise() / n;
            let step = ((plot.floor - ramp) / rise).floor().min(n - 1.0);
            Some(plot.floor - (step + 0.5) * rise)
        })
    }

    /// The floor of a hall, if this is on one.
    pub fn slab(&self, p: Vec2) -> Option<f32> {
        self.halls.iter().find_map(|h| h.slab(p))
    }

    /// The way out from against the rail of a porch, for somebody on foot.
    pub fn aside(&self, p: Vec2, room: f32) -> Option<Vec2> {
        self.near.at(p).iter().find_map(|&k| self.all[k as usize].aside(p, room.min(SNUG)))
    }

    /// Whether a way on foot is too near a rail here. Up on a porch people
    /// make do with less room.
    pub fn railing(&self, p: Vec2, room: f32) -> bool {
        self.near.at(p).iter().any(|&k| {
            let plot = &self.all[k as usize];
            plot.aside(p, if plot.deck(p).is_some() { room.min(SNUG) } else { room }).is_some()
        })
    }

    /// Whether one stride from here to there would go over a rail.
    pub fn rail_between(&self, a: Vec2, b: Vec2) -> bool {
        self.near.at(a).iter().any(|&k| self.all[k as usize].crossed(a, b))
    }

    /// How far inside the edge of a trodden path this is, m. Less than
    /// nothing beside one.
    pub fn trodden(&self, p: Vec2) -> f32 {
        self.trodden
            .at(p)
            .iter()
            .map(|&k| {
                let (a, b) = self.legs[k as usize];
                TROD - to_leg(p, a, b).0
            })
            .fold(f32::MIN, f32::max)
    }

    /// How much of the turf is gone here, 0..1.
    pub(super) fn bare(&self, p: Vec2) -> f32 {
        smoothstep(-0.1, 0.25, self.trodden(p))
    }

    fn wear(&mut self, way: Vec<Vec2>) {
        for leg in way.windows(2) {
            let id = self.legs.len() as u16;
            self.legs.push((leg[0], leg[1]));
            self.trodden.add(leg[0].min(leg[1]) - TROD - 0.6, leg[0].max(leg[1]) + TROD + 0.6, id);
        }
        self.paths.push(way);
    }

    /// Wear a path from every front door to the road, and wherever else people go.
    pub(super) fn tread(world: &World) -> Plots {
        let mut plots = (*world.plots).clone();
        // The nearest to a road go first, so that the rows behind can join them.
        let road = |from: Vec2| {
            world
                .roads
                .iter()
                .flat_map(|r| r.pts.windows(2).map(move |p| (r.half_width, p[0].xz(), p[1].xz())))
                .map(|(half, a, b)| {
                    let (d, on) = to_leg(from, a, b);
                    (d - half, on + (from - on).normalize_or_zero() * (half - 0.3))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
        };
        let mut gates: Vec<(f32, Vec2, Vec2)> = plots.all.iter().filter_map(|p| road(p.gate()).map(|(d, to)| (d, p.gate(), to))).collect();
        gates.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, from, to) in gates {
            let long = |way: &[Vec2]| way.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
            let walk = |to: Vec2| {
                let mut way = crate::people::footway(world, from, to)?;
                way.insert(0, from);
                way.dedup_by(|a, b| a.distance(*b) < 0.05);
                (way.len() > 1).then_some(way)
            };
            let joined = plots.legs.iter().map(|&(a, b)| to_leg(from, a, b)).min_by(|a, b| a.0.total_cmp(&b.0)).filter(|j| j.0 < from.distance(to)).and_then(|j| walk(j.1));
            let own = walk(to);
            let Some(way) = [joined, own].into_iter().flatten().min_by(|a, b| long(a).total_cmp(&long(b))) else {
                continue;
            };
            plots.wear(eased(way));
        }
        for way in crate::island::swing::worn(world) {
            plots.wear(way);
        }
        plots
    }
}

/// How far a point is from a line between two others, and where on it.
fn to_leg(p: Vec2, a: Vec2, b: Vec2) -> (f32, Vec2) {
    let ab = b - a;
    let on = a + ab * ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (p.distance(on), on)
}

/// Nobody turns a corner square: cut each one twice.
fn eased(mut way: Vec<Vec2>) -> Vec<Vec2> {
    for _ in 0..2 {
        let mut next = vec![way[0]];
        for k in 1..way.len() - 1 {
            // Never more than a stride off the corner, or it is in the wall.
            let cut = |to: Vec2| way[k] + (to - way[k]).clamp_length_max(1.2) * 0.5;
            next.extend([cut(way[k - 1]), cut(way[k + 1])]);
        }
        next.push(way[way.len() - 1]);
        way = next;
    }
    way
}

impl World {
    /// The landing or doorstep over the land here, if it stands clear of it.
    pub(super) fn doorstep(&self, x: f32, z: f32) -> Option<f32> {
        self.plots.deck(Vec2::new(x, z))
    }

    /// The house somebody is in here, if this is inside one that can be gone into.
    pub fn home_at(&self, p: Vec2) -> Option<&Plot> {
        self.plots.near.at(p).iter().map(|&k| &self.plots.all[k as usize]).find(|plot| plot.inside(p))
    }

    /// Under a roof: in a hall or in a house.
    pub fn indoors(&self, p: Vec2) -> bool {
        self.hall_at(p).is_some() || self.home_at(p).is_some()
    }

    /// The ground of the house that is called this.
    pub fn plot_named(&self, name: &str) -> Option<&Plot> {
        self.plots.all.iter().find(|p| p.name == name)
    }

    /// Whose ground a house is on: found by where it stands.
    pub fn plot_of(&self, ob: &Obstacle) -> Option<&Plot> {
        let at = ob.centre.xz();
        self.plots.near.at(at).iter().map(|&k| &self.plots.all[k as usize]).find(|p| p.centre.distance(at) < 0.1)
    }

    /// Anything but turf underfoot because people walk there.
    pub(super) fn path_here(&self, x: f32, z: f32) -> Option<Surface> {
        (self.plots.trodden(Vec2::new(x, z)) > 0.1).then_some(Surface::Dirt)
    }
}

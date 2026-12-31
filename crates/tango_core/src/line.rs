// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Chompy's grapnel. A little folding one sits in his throat, on a cable from
//! the drum under his foot. He turns to face where it is wanted and spits it
//! out, and it catches in the first thing it meets. It goes straight if it can,
//! and over the top of whatever is in the way if not. Then he bites on the
//! cable, the winch pulls the two ends together, and whichever gives comes.
//! His head stays on his neck throughout: he is somebody, and not a missile.
//!
//! What it catches in may be the island, a loose thing or the trailer standing
//! by itself. None of them is a case of its own beyond where the end is and
//! what a pull does to it. The cable only ever pulls. It lies round whatever
//! corner it is drawn across, and pulls from there.
//!
//! The winch has the strength to lift the rover and not much besides, and the
//! cable holds far more than the winch can pull. So a swing on it is held
//! where a winch alone would give, and a load it cannot lift stays put.

use crate::arm::Arm;
use crate::cargo::Item;
use crate::chompy::wrist_for;
use crate::people::Resident;
use crate::rover::{GRAVITY, Rover};
use crate::touch::outside;
use crate::trailer::Trailer;
use crate::world::{Look, Obstacle, Surface, World};
use glam::{Quat, Vec3, Vec3Swizzles};

/// How far it goes, and how much cable there is on the drum altogether, m.
pub const REACH: f32 = 15.0;
const DRUM: f32 = 24.0;
/// How high in the rover the drum sits, m.
const DRUM_HIGH: f32 = 0.02;
/// How fast it goes out, and comes home, m/s.
pub(crate) const FLIES: f32 = 34.0;
const RETURNS: f32 = 42.0;
/// What the winch pulls with from a standstill, N, and how fast it winds in
/// with nothing to pull, m/s. In between it is a straight line, as with any motor.
pub const WINCH: f32 = 430.0;
const WINDS: f32 = 3.6;
/// How much of its own weight the rover holds with its lever on.
const STANDS: f32 = 0.55;
/// How sharply it is made to come down, m/s²: flat first, and then lobbed
/// higher and higher.
const LOBS: [f32; 4] = [0.0, 30.0, 80.0, 170.0];
/// Bare ground nearer than this is no use to be pulled by, m.
const AHEAD: f32 = 5.0;
/// How fast it is let out when the driver backs off, m/s.
const PAYS_OUT: f32 = 2.2;
/// It stops winding with the end this near, m. A loose thing comes all the way
/// to the end of the boom, which takes it from this near.
const STOPS: f32 = 0.6;
const TAKES: f32 = 0.08;
/// How long it takes to put its weight on, s.
const LEANS: f32 = 0.12;
/// He faces what he spits at to within this, radians, still swinging round to
/// it, unless that takes longer than this, s: something may be in the boom's way.
const SQUARE: f32 = 0.7;
const WINDUP: f32 = 0.45;
/// How wide his mouth is for the grapnel to leave by, and shut on the cable, m.
const SPITS: f32 = 0.08;
const BITES: f32 = 0.014;
/// The head comes down to take a loose thing from this near, m.
const SNATCH: f32 = 0.5;
/// What it takes to pull the grapnel off something solid, off a trailer and off a
/// loose thing, N. What is said of the pull is evened out over a moment, s.
const FIRM: f32 = 2400.0;
const TOWED: f32 = 900.0;
const LOOSE: f32 = 230.0;
const MOMENT: f32 = 0.04;
/// The most the cable itself is let pull in one step, N.
const TAUT: f32 = 4000.0;
/// How far off a surface the cable and the grapnel lie, m.
const OFF: f32 = 0.03;
/// The most corners it goes round.
const CORNERS: usize = 12;

/// What the grapnel has caught in.
#[derive(Clone, Copy, Debug, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum End {
    /// The island, and what it takes to tear it out of there, N.
    Island { at: Vec3, holds: f32 },
    /// A loose thing, and where on it, in its own frame.
    Item { i: usize, on: Vec3 },
    /// The trailer, let go of.
    Trailer { on: Vec3 },
}

impl End {
    /// Something that stands up by itself, and not a hookful of ground.
    pub fn solid(&self) -> bool {
        !matches!(self, End::Island { holds, .. } if *holds < FIRM)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Stage {
    /// On the way out.
    Out { at: Vec3, going: Vec3, drops: f32, left: f32 },
    Fast(End),
    /// On the way back with nothing.
    Home { at: Vec3 },
    /// Still in his mouth, while he turns to face where it is to go.
    Aim { to: Vec3 },
}

#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Line {
    pub stage: Stage,
    /// The corners it lies round, from the rover outwards.
    pub bends: Vec<Vec3>,
    /// How much of it is off the drum, m.
    pub paid: f32,
    /// How hard it is pulling, N.
    pub pull: f32,
    /// Seconds since it was asked for, spat out or caught.
    pub since: f32,
    /// It has the lever on: to bring something in, or because the rover is
    /// nearly there and going faster than it needs to.
    pub brakes: bool,
}

/// Everything the grapnel and the cable can meet.
pub struct Around<'a> {
    pub world: &'a World,
    pub rover: &'a Rover,
    pub items: &'a [Item],
    pub trailer: Option<&'a Trailer>,
    pub people: &'a [Resident],
}

/// Where in a box a straight line from `a` to `b` is, as shares of the way.
fn through(a: Vec3, b: Vec3, half: Vec3) -> Option<(f32, f32)> {
    let way = (b - a).map(|v| if v.abs() < 1e-6 { 1e-6 } else { v });
    let (s, t) = ((-half - a) / way, (half - a) / way);
    let (near, far) = (s.min(t).max_element().max(0.0), s.max(t).min_element().min(1.0));
    (near < far).then_some((near, far))
}

fn crosses(ob: &Obstacle, a: Vec3, b: Vec3) -> Option<(f32, f32)> {
    let (near, far) = through(ob.to_local(a), ob.to_local(b), ob.half)?;
    if ob.look != Look::Rock {
        return Some((near, far));
    }
    // A rock is rounder than its box.
    let inside = |t: &f32| outside(ob, a.lerp(b, *t)).0 < 0.0;
    let steps = (a.distance(b) * (far - near) / 0.03).ceil().max(1.0) as usize;
    let at = |k: usize| near + (far - near) * k as f32 / steps as f32;
    let first = (0..=steps).map(at).find(inside)?;
    Some((first, (0..=steps).rev().map(at).find(inside)?))
}

/// What stands anywhere near a line no longer than one square of the map.
fn beside(world: &World, a: Vec3, b: Vec3) -> impl Iterator<Item = &Obstacle> {
    let (low, high) = (a.min(b), a.max(b));
    [(a.x, a.z), (b.x, b.z), (a.x, b.z), (b.x, a.z)].into_iter().flat_map(|(x, z)| world.solids_near(x, z)).filter(move |ob| {
        let (c, r) = (ob.centre, ob.half.xz().length());
        c.x + r > low.x && c.x - r < high.x && c.z + r > low.z && c.z - r < high.z
    })
}

/// What a hookful of it takes before it tears out, N. On paving there is nothing to catch in.
fn bites(surface: Surface) -> Option<f32> {
    match surface {
        Surface::Asphalt | Surface::Deck => None,
        Surface::Rock => Some(1500.0),
        Surface::Grass => Some(340.0),
        Surface::Dirt | Surface::Gravel => Some(240.0),
        _ => Some(200.0),
    }
}

impl Around<'_> {
    /// Loose, and not on the rover already or on what it has in tow.
    fn loose(&self) -> impl Iterator<Item = (usize, &Item)> {
        let r = self.rover;
        let ours = |p: Vec3| r.spec.over_lid(r.rot.inverse() * (p - r.pos)) || self.trailer.is_some_and(|t| t.hitched && t.holds(p));
        self.items.iter().enumerate().filter(move |(_, it)| !it.carried && !ours(it.pos))
    }

    /// The first thing on a straight way: where, and what the grapnel
    /// would catch in, if it is anything it can.
    pub fn first(&self, a: Vec3, b: Vec3) -> Option<(Vec3, Option<End>)> {
        let far = a.distance(b);
        let mut best = 1.0;
        let mut met = None;
        for ob in beside(self.world, a, b) {
            if let Some((t, _)) = crosses(ob, a, b).filter(|c| c.0 < best) {
                (best, met) = (t, Some(Some(End::Island { at: a.lerp(b, t) - (b - a) / far * OFF, holds: FIRM })));
            }
        }
        // Small things are met a little wide of where they are.
        let grown = Vec3::splat(0.05);
        for (i, it) in self.loose() {
            let to = it.rot.inverse();
            let (from, dest) = (to * (a - it.pos), to * (b - it.pos));
            if let Some((t, _)) = through(from, dest, it.half + grown).filter(|c| c.0 < best) {
                let on = from.lerp(dest, t).clamp(-it.half, it.half);
                (best, met) = (t, Some(Some(End::Item { i, on })));
            }
        }
        if let Some(t) = self.trailer.filter(|t| !t.hitched) {
            let (o, h) = t.body.spec.hull();
            let to = t.body.rot.inverse();
            let (from, dest) = (to * (a - t.body.pos) - o, to * (b - t.body.pos) - o);
            if let Some((s, _)) = through(from, dest, h + Vec3::new(0.08, 0.1, 0.08)).filter(|c| c.0 < best) {
                (best, met) = (s, Some(Some(End::Trailer { on: o + from.lerp(dest, s).clamp(-h, h) })));
            }
        }
        // It never catches in anybody.
        for p in self.people.iter().filter(|p| p.outdoors()) {
            let tall = p.build.height * 0.5;
            let middle = p.pos + Vec3::Y * tall;
            if let Some((t, _)) = through(a - middle, b - middle, Vec3::new(0.3, tall, 0.3)).filter(|c| c.0 < best) {
                (best, met) = (t, Some(None));
            }
        }
        // And the ground, or the water over it.
        let under = |t: f32| {
            let p = a.lerp(b, t);
            p.y < self.world.height(p.x, p.z) || p.y < self.world.water_level(p.x, p.z)
        };
        let steps = (far / 0.2).ceil().max(1.0);
        let step = (1..=steps as usize).map(|k| k as f32 / steps).take_while(|t| t - 1.0 / steps < best).find(|t| under(*t));
        if let Some(t) = step {
            let (mut above, mut below) = (t - 1.0 / steps, t);
            for _ in 0..5 {
                let mid = (above + below) * 0.5;
                if under(mid) { below = mid } else { above = mid }
            }
            if above < best {
                let at = a.lerp(b, above);
                let ground = self.world.ground(at.x, at.z);
                let holds = if ground.water.is_some() { None } else { bites(ground.surface) };
                (best, met) = (above, Some(holds.map(|holds| End::Island { at, holds })));
            }
        }
        met.map(|end| (a.lerp(b, best), end))
    }

    /// Where an end is.
    pub fn end(&self, end: End) -> Vec3 {
        match end {
            End::Island { at, .. } => at,
            End::Item { i, on } => self.items.get(i).map_or(Vec3::ZERO, |it| it.pos + it.rot * on),
            End::Trailer { on } => self.trailer.map_or(Vec3::ZERO, |t| t.body.pos + t.body.rot * on),
        }
    }

    /// What somebody looking this way from `eye` most likely means, and what
    /// the grapnel would catch in if it were sent there from `from`. Thin things
    /// and small ones need not be looked at squarely.
    pub fn meant(&self, (eye, way): (Vec3, Vec3), from: Vec3) -> Option<(Vec3, End)> {
        // Past the rover itself.
        let skip = (from - eye).dot(way).max(0.0) + 0.35;
        let straight = self.first(eye + way * skip, eye + way * (skip + REACH));
        let mut may: Vec<(f32, Vec3)> = Vec::new();
        if let Some((at, Some(end))) = straight
            && end.solid()
        {
            may.push((0.0, at + way * 0.05));
        }
        // By how far round it is. The view looks a little down past the rover, so
        // how high counts for less.
        let mut near = |at: Vec3, cone: f32| {
            let to = at - eye;
            let off = to.xz().angle_to(way.xz()).abs();
            let high = (to.y / to.xz().length().max(0.1)).atan() - way.y.asin();
            if to.dot(way) > skip && off < cone && high.abs() < 0.5 && at.distance(from) < REACH {
                may.push((off + high.abs() * 0.2 + at.distance(from) * 0.004, at));
            }
        };
        for ob in beside(self.world, from - Vec3::splat(REACH), from + Vec3::splat(REACH)) {
            // The part of it nearest to where they are looking.
            let look = eye + way * (ob.centre - eye).dot(way).max(0.0);
            let floor = self.world.height(ob.centre.x, ob.centre.z) - ob.centre.y + 0.25;
            let mut q = ob.to_local(look).clamp(-ob.half, ob.half);
            q.y = q.y.max(floor).min(ob.half.y * 0.95);
            near(ob.centre + ob.dir_to_world(q), 0.11);
        }
        for (_, it) in self.loose() {
            near(it.pos, 0.13);
        }
        if let Some(t) = self.trailer.filter(|t| !t.hitched) {
            near(t.body.pos, 0.14);
        }
        may.sort_by(|a, b| a.0.total_cmp(&b.0));
        // It counts only if the grapnel can be got there.
        let sent = |at: Vec3| self.throw(from, at).map(|(_, hit, end)| (hit, end));
        let bare = straight.map(|s| s.0);
        let ahead = || {
            // Up a bank they are looking at the foot of it, and mean the top.
            bare.filter(|at| at.distance(from) < AHEAD)?;
            let level = way.with_y(0.0).try_normalize()?;
            [12.0, 9.0, 6.0].into_iter().find_map(|far| {
                let p = from + level * far;
                sent(p.with_y(self.world.height(p.x, p.z)))
            })
        };
        may.into_iter().take(6).find_map(|(_, at)| sent(at)).or_else(ahead).or_else(|| sent(bare?))
    }

    /// How to send it to a place, how fast it sets off and how it comes
    /// down, and what it would catch in there. The flattest way that gets there.
    pub(crate) fn throw(&self, from: Vec3, to: Vec3) -> Option<((Vec3, f32), Vec3, End)> {
        let far = from.distance(to);
        if !(0.1..REACH).contains(&far) {
            return None;
        }
        let takes = far / FLIES;
        LOBS.into_iter().find_map(|drops| {
            let going = (to - from) / takes + Vec3::Y * drops * takes * 0.5;
            let at = |t: f32| from + going * t - Vec3::Y * drops * t * t * 0.5;
            let bits = if drops == 0.0 { 1 } else { 8 };
            // And a little further, so as to run into it.
            let whole = takes + 0.2 / FLIES;
            let (hit, end) = (0..bits).find_map(|k| self.first(at(whole * k as f32 / bits as f32), at(whole * (k + 1) as f32 / bits as f32)))?;
            Some(((going, drops), hit, end?)).filter(|(_, hit, _)| hit.distance(to) < 0.45)
        })
    }
}

/// How much speed along `way` a pull on it at `p` gives it there, per N s.
fn yields(rover: &Rover, p: Vec3, way: Vec3) -> f32 {
    let r = p - rover.centre_of_mass();
    1.0 / rover.spec.mass + rover.turned_by(r.cross(way)).cross(r).dot(way)
}

fn item_yields(it: &Item, p: Vec3, way: Vec3) -> f32 {
    let r = p - it.pos;
    let turned = it.rot * (it.rot.inverse() * r.cross(way) / it.inertia());
    1.0 / it.mass + turned.cross(r).dot(way)
}

impl Line {
    /// Meant for a place, and not on its way yet.
    pub(crate) fn aimed(to: Vec3) -> Line {
        Line { stage: Stage::Aim { to }, bends: Vec::new(), paid: 0.0, pull: 0.0, since: 0.0, brakes: false }
    }

    /// Off towards a place, or that way at least.
    fn spat(around: &Around, from: Vec3, to: Vec3) -> Stage {
        let (going, drops) = around.throw(from, to).map_or(((to - from).normalize_or(Vec3::NEG_Z) * FLIES, 0.0), |t| t.0);
        Stage::Out { at: from, going, drops, left: REACH }
    }

    pub fn fast(&self) -> Option<End> {
        if let Stage::Fast(end) = self.stage { Some(end) } else { None }
    }

    /// Let go of whatever it has. It comes home from there.
    pub(crate) fn let_go(&mut self, at: Vec3) {
        (self.stage, self.pull, self.brakes) = (Stage::Home { at }, 0.0, false);
        self.bends.clear();
    }

    /// Where the cable has to go round something between two places.
    fn corner(world: &World, a: Vec3, b: Vec3) -> Option<Vec3> {
        let long = a.distance(b);
        if long < 0.3 {
            return None;
        }
        let solid = beside(world, a, b)
            .filter_map(|ob| crosses(ob, a, b).filter(|(s, t)| (t - s) * long > 0.02).map(|c| (ob, c)))
            .min_by(|x, y| x.1.0.total_cmp(&y.1.0));
        if let Some((ob, (s, t))) = solid {
            // Out by the nearest side, which at a corner is round it.
            let at = a.lerp(b, (s + t) * 0.5);
            if ob.look == Look::Rock {
                let (deep, out) = outside(ob, at);
                return Some(at + out * (OFF - deep));
            }
            // But not by one it goes in or comes out at: through a wall is not round it.
            let (q, way) = (ob.to_local(at), (ob.to_local(b) - ob.to_local(a)) / long);
            let sides = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z, Vec3::Y];
            let past = |n: Vec3| n.abs().dot(ob.half) - n.dot(q);
            let n = sides.into_iter().filter(|n| n.dot(way).abs() < 0.71).min_by(|m, n| past(*m).total_cmp(&past(*n)))?;
            return Some(at + ob.dir_to_world(n) * (past(n) + OFF));
        }
        let steps = (long / 0.3).ceil() as usize;
        let mut worst = (0.06, None);
        for k in 1..steps {
            let p = a.lerp(b, k as f32 / steps as f32);
            // Either end may lie on the ground.
            if p.distance(a).min(p.distance(b)) < 0.45 {
                continue;
            }
            let over = world.height(p.x, p.z) + OFF - p.y;
            if over > worst.0 {
                worst = (over, Some(p + Vec3::Y * over));
            }
        }
        worst.1
    }

    /// Lay it round what it is drawn across, and straighten it where it has come clear.
    fn lie(&mut self, world: &World, from: Vec3, end: Vec3, moves: bool) {
        let first = self.bends.first().copied().unwrap_or(end);
        if self.bends.len() < CORNERS
            && let Some(at) = Self::corner(world, from, first)
        {
            self.bends.insert(0, at);
        } else if !self.bends.is_empty() && Self::corner(world, from, self.bends.get(1).copied().unwrap_or(end)).is_none() {
            self.bends.remove(0);
        }
        // The other end may be on the move as well.
        let Some(&last) = self.bends.last().filter(|_| moves) else { return };
        if self.bends.len() < CORNERS
            && let Some(at) = Self::corner(world, last, end)
        {
            self.bends.push(at);
        } else if self.bends.len() > 1 && Self::corner(world, self.bends[self.bends.len() - 2], end).is_none() {
            self.bends.pop();
        }
    }

    /// From one end to the other, the way it lies, m.
    fn length(&self, from: Vec3, end: Vec3) -> f32 {
        let (mut last, mut sum) = (from, 0.0);
        for p in self.bends.iter().copied().chain([end]) {
            sum += last.distance(p);
            last = p;
        }
        sum
    }
}

/// How far a place is from the rover's body and wheels, m.
fn clear_of(rover: &Rover, at: Vec3) -> f32 {
    let (o, h) = rover.spec.hull();
    // A little way up something, there is the rest of it to run into below.
    let at = if (0.0..1.0).contains(&(at.y - rover.pos.y)) { at.with_y(rover.pos.y) } else { at };
    let q = rover.rot.inverse() * (at - rover.pos) - o;
    (q.abs() - h - Vec3::new(rover.spec.outrigger.max(0.14), 0.0, 0.02)).max(Vec3::ZERO).length()
}

/// Where the cable pulls on the rover: the drum, under the foot of the arm and
/// level with its balance. Pulled by the top of the crane it would go over.
pub fn root(arm: &Arm, rover: &Rover) -> Vec3 {
    rover.pos + rover.rot * arm.spec.base.with_y(DRUM_HIGH)
}

/// Where the grapnel leaves from: the top of the crane, whichever way it points.
pub fn head(arm: &Arm, rover: &Rover) -> Vec3 {
    rover.pos + rover.rot * (arm.spec.base + Vec3::Y * 0.2)
}

/// One step of it: the grapnel on the move, or the winch and the cable between
/// what they join. True once it has brought a loose thing in and the claw has it.
pub(crate) fn step(arm: &mut Arm, world: &World, rover: &mut Rover, items: &mut [Item], trailer: Option<&mut Trailer>, people: &[Resident], dt: f32) -> bool {
    let Some(mut line) = arm.line.take() else { return false };
    // A loose thing is drawn to the end of the boom: up off the ground, and
    // clear of the wheels and the bed.
    let from = if let Stage::Fast(End::Item { .. }) = line.stage { arm.grip(rover) } else { root(arm, rover) };
    line.since += dt;
    let around = Around { world, rover, items, trailer: trailer.as_deref(), people };
    match line.stage {
        Stage::Aim { to } => {
            if line.since > WINDUP || faces(arm, rover, to) {
                (line.stage, line.since) = (Line::spat(&around, head(arm, rover), to), 0.0);
            }
        }
        Stage::Out { at, going, drops, left } => {
            let next = at + going * dt - Vec3::Y * drops * dt * dt * 0.5;
            match around.first(at, next) {
                Some((_, Some(end))) => {
                    line.stage = Stage::Fast(end);
                    (line.since, line.paid) = (0.0, from.distance(around.end(end)));
                }
                Some((hit, None)) => line.let_go(hit),
                None if left <= 0.0 => line.let_go(next),
                None => line.stage = Stage::Out { at: next, going: going - Vec3::Y * drops * dt, drops, left: left - FLIES * dt },
            }
        }
        Stage::Home { at } => {
            let to = from - at;
            if to.length() < RETURNS * dt + 0.3 {
                return false;
            }
            line.stage = Stage::Home { at: at + (to.normalize() * RETURNS + rover.vel) * dt };
        }
        Stage::Fast(end) => {
            let at = around.end(end);
            let gone = match end {
                End::Island { .. } => false,
                End::Item { i, .. } => items.get(i).is_none_or(|it| it.carried),
                End::Trailer { .. } => trailer.as_ref().is_none_or(|t| t.hitched),
            };
            if gone || !at.is_finite() {
                line.let_go(from);
                arm.line = Some(line);
                return false;
            }
            let island = matches!(end, End::Island { .. });
            // The corners need no more than sixty looks a second.
            if (line.since / dt).round() as u32 % 4 == 0 {
                line.lie(world, from, at, !island);
            }
            let whole = line.length(from, at);
            if let End::Item { i, .. } = end
                && line.bends.is_empty()
                && whole < TAKES
            {
                // It is between the jaws, and they shut on it.
                arm.wrist = wrist_for(arm, rover, &items[i], arm.swing).unwrap_or(arm.wrist);
                arm.take(&items[i], i, rover);
                return true;
            }
            // The hook works along it on the way in, and ends up by the middle.
            if let Stage::Fast(End::Item { on, .. }) = &mut line.stage
                && whole < 3.0
            {
                *on *= 1.0 - 5.0 * dt;
            }
            let out = (line.bends.first().copied().unwrap_or(at) - from).normalize_or_zero();
            let back = (line.bends.last().copied().unwrap_or(from) - at).normalize_or_zero();
            // How fast the two are parting, along it, and how readily they come.
            let (theirs, give) = match (end, &trailer) {
                (End::Item { i, .. }, _) => (items[i].point_vel(at), item_yields(&items[i], at, back)),
                (End::Trailer { .. }, Some(t)) => (t.body.point_vel(at), yields(&t.body, at, back)),
                _ => (Vec3::ZERO, 0.0),
            };
            let parting = -rover.point_vel(from).dot(out) - theirs.dot(back);
            let kg = 1.0 / (yields(rover, from, out) + give);
            let holds = match end {
                End::Island { holds, .. } => holds,
                End::Trailer { .. } => TOWED,
                End::Item { .. } => LOOSE,
            };
            // It pulls no harder on something with wheels than the rover can
            // stand up to, or it is the rover that goes.
            let stands = if let End::Trailer { .. } = end { rover.spec.mass * GRAVITY * STANDS } else { WINCH };
            // Backing off lets it out. Anything else winds it in.
            let backs = island && rover.throttle < -0.2;
            // How far it has still to come: until any part of the rover is there.
            let left = match end {
                End::Item { .. } => whole,
                End::Island { .. } if line.bends.is_empty() => (whole - STOPS).min(clear_of(rover, at) - 0.15),
                _ => whole - STOPS,
            };
            let winds = !backs && left > 0.0 && line.bends.first().is_none_or(|b| b.distance(from) > 0.3);
            if backs && line.paid < DRUM {
                line.paid = line.paid.max((line.paid + PAYS_OUT * dt).min(whole + 0.05));
            } else {
                line.paid = line.paid.min(whole);
            }
            // Whatever is coming is slowed as it gets here: a loose thing to be
            // caught, and the rover not to run into what it is fast to.
            let near = if island { 0.3 + left.max(0.0) * 1.2 } else { 0.6 + left.max(0.0) * 2.5 };
            let pace = (1.0 + parting / near.min(WINDS)).max(0.0);
            // A driver with a foot down means to go by.
            // And with something else to bring in, the rover stands its ground.
            line.brakes = rover.throttle.abs() < 0.05 && (!island || left < 2.4 && rover.vel.length() > near.min(WINDS));
            let winch = if winds {
                // It pulls no harder than what the grapnel is in will take.
                (WINCH * pace.min(1.0)).min(stands).min(kg * near.min(WINDS) * pace / dt * 0.2).min(holds * 0.85) * (line.since / LEANS).min(1.0)
            } else {
                0.0
            };
            let over = whole - line.paid;
            let taut = if over >= 0.0 { (parting + 0.2 * over / dt) * kg / dt * 0.5 } else { 0.0 };
            let pull = winch.max(taut).clamp(0.0, TAUT);
            // The drum slips before the grapnel is torn out, for as long as there
            // is any more on it.
            let most = holds * 0.9;
            if pull > most {
                line.paid = line.paid.max(whole);
            }
            if !pull.is_finite() || pull > most && whole > DRUM {
                line.let_go(at);
                arm.line = Some(line);
                return false;
            }
            let pull = pull.min(most);
            line.pull += (pull - line.pull) * (dt / MOMENT).min(1.0);
            rover.shove(from, out * pull);
            // Its wheels are let roll for it, unless it is the other that is to come.
            rover.hauled |= island && winds && pace > 0.0;
            match (end, trailer) {
                (End::Item { i, .. }, _) => items[i].shove(at, back * pull),
                (End::Trailer { .. }, Some(t)) => {
                    t.body.shove(at, back * pull);
                    t.body.hauled = winds && pace > 0.0;
                    t.body.stir();
                }
                _ => {}
            }
        }
    }
    arm.line = Some(line);
    false
}

/// The boom points more or less at a place, or that is straight up or down.
fn faces(arm: &Arm, rover: &Rover, to: Vec3) -> bool {
    let d = rover.rot.inverse() * (to - rover.pos) - arm.spec.base;
    let off = d.x.atan2(-d.z) - arm.swing;
    d.xz().length() < 0.5 || off.sin().atan2(off.cos()).abs() < SQUARE
}

/// Turn the boom and the head along the cable. True for as long as it is out.
pub(crate) fn point(arm: &mut Arm, around: &Around, rover: &Rover, dt: f32) -> bool {
    let Some(line) = &arm.line else { return false };
    let from = rover.pos + rover.rot * arm.spec.base;
    let to = match line.stage {
        Stage::Aim { to } => to,
        Stage::Out { at, going, .. } => at + going / FLIES,
        Stage::Home { at } => at,
        Stage::Fast(end) => line.bends.first().copied().unwrap_or_else(|| around.end(end)),
    };
    let d = rover.rot.inverse() * (to - from);
    let swing = d.x.atan2(-d.z);
    let load = if let Stage::Fast(End::Item { i, .. }) = line.stage { around.items.get(i) } else { None };
    let clear = line.bends.is_empty();
    // He reaches out for what is nearly there, and further if the bed is in between.
    let reaches = load.is_some() && clear && d.length() < 1.6;
    let takes = load.filter(|_| clear && arm.grip(rover).distance(to) < SNATCH);
    // Over the rails, if it goes back across the bed, and with a loose thing
    // high enough to have it up off the ground and over the wheels.
    let least = if load.is_some() { 0.6 } else if swing.abs() > 1.0 { 0.4 } else { crate::arm::ELEV_MIN };
    // Flung out after what he spits. Then he bites, and hauls like a dog on a
    // rope: the harder it is, the further he sits back, in heaves.
    let hauls = if load.is_none() { (line.pull / WINCH).min(1.0) } else { 0.0 };
    let since = line.since;
    let (out, mouth) = match line.stage {
        Stage::Aim { .. } => (0.0, SPITS),
        Stage::Out { .. } => (0.2, SPITS),
        Stage::Home { .. } => (0.05, 0.07),
        Stage::Fast(_) => {
            let long = if swing.abs() > 1.9 { 0.85 } else { 0.5 };
            let out = if reaches { long - arm.spec.min_len } else { 0.12 + hauls * (0.06 * (since * 11.0).sin() - 0.06) };
            // Open again in time to take what is coming.
            let wide = |it| arm.grasp_width(it, rover).map_or(arm.spec.jaw, |w| (w + 0.05).min(arm.spec.jaw));
            (out, takes.map_or(BITES, wide))
        }
    };
    let wrist = takes.and_then(|it| wrist_for(arm, rover, it, arm.swing)).unwrap_or(arm.want_wrist);
    // Shaking his head at it.
    let look = Quat::from_rotation_y(0.14 * hauls * (since * 23.0).sin()) * d.normalize_or(Vec3::NEG_Z);
    let hangs = takes.is_some();
    arm.aim(swing, d.y.atan2(d.xz().length()).max(least));
    (arm.want_len, arm.mouth) = (arm.spec.min_len + out, mouth);
    (arm.want_bow, arm.want_wrist) = ([0.0; 2], wrist);
    arm.wary.clear();
    let ease = |rate: f32| 1.0 - (-rate * dt).exp();
    arm.regard = arm.regard.lerp(look, ease(30.0)).normalize_or(Vec3::NEG_Z);
    arm.gaze += (if hangs { 0.0 } else { 1.0 } - arm.gaze) * ease(22.0);
    true
}

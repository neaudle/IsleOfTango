// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The helper drone: a small foam-bodied quadcopter that rides on a perch at
//! a rover's tail. It has a claw on a short cord, and rotors that will lift a
//! dinner tin or a lamp bar and not a battery.
//!
//! Whatever hangs from it is a loose thing with its own weight, on a cord.
//! It swings, it lands on whatever is under it, and something too heavy stays
//! where it is with the cord taut. Wind pushes it about. Knocked hard, it
//! drops what it has and has to catch itself.
//!
//! It is flown by hand (`Stick`) or finds its own way (`towards`): home when it
//! is called, or runs low, or gets too far off to hear the rover. The depot's
//! cooler has one that only ever does the second (`bot.rs`).

use crate::cargo::{Item, Solid};
use crate::rover::{GRAVITY, Rover};
use crate::world::World;
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};

pub const KG: f32 = 0.9;
/// The most the four rotors can pull, N.
pub const THRUST: f32 = 34.0;
/// How far from its rover it still hears it, m, and where that starts to go.
pub const RANGE: f32 = 120.0;
pub const FAINT: f32 = 85.0;
/// Below this much charge it turns for home by itself, and so much more for each metre off.
const RESERVE: f32 = 0.08;
const RESERVE_M: f32 = 0.0008;
/// How long a full charge hovers with nothing on the cord, and how long it takes to fill, s.
const HOVER_S: f32 = 260.0;
pub const FILL_S: f32 = 70.0;
/// What a full charge takes out of the rover, Wh.
pub const FULL_WH: f32 = 8.0;
const SPEED: f32 = 6.5;
const CLIMB: f32 = 2.6;
/// Half as wide as it is to the tips of its rotors, m.
pub const RADIUS: f32 = 0.14;
/// The cord with a load wound up to it, and the furthest the claw goes down for one, m.
const SHORT: f32 = 0.16;
pub const CORD: f32 = 0.75;
/// How far to one side of the drone a thing can be and still be caught.
const ASIDE: f32 = 0.28;
/// Hit something faster than this and it loses itself for a moment, m/s.
const HARD: f32 = 3.2;
const DAZED: f32 = 0.7;
/// Seconds of getting nowhere before it gives a trip up.
const PATIENCE: f32 = 6.0;

/// What the pilot asks for, held until it is asked again.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stick {
    /// Right and ahead, each -1 to 1, going by `yaw`.
    pub go: Vec2,
    pub lift: f32,
    /// Compass heading, radians.
    pub yaw: f32,
}

/// What it has on its cord.
#[derive(Clone, Copy, Debug)]
pub struct Load {
    pub item: usize,
    /// Where the claw has hold of it, in its own frame.
    anchor: Vec3,
    /// Which way it lies, going by the drone's heading.
    lies: Quat,
    cord: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Phase {
    #[default]
    Home,
    Out,
    /// On its way back: whatever it has goes on the lid first.
    Homing,
}

/// Its place on a rover, and how that is moving.
#[derive(Clone, Copy, Debug)]
pub struct Perch {
    pub at: Vec3,
    pub rot: Quat,
    pub vel: Vec3,
    /// Where on the lid a load is put down.
    pub lid: Vec3,
}

impl Perch {
    pub fn on(rover: &Rover) -> Perch {
        let at = rover.pos + rover.rot * crate::kit::Fitting::Drone.room(&rover.spec).0;
        Perch { at, rot: rover.rot, vel: rover.vel, lid: crate::cargo::rack_centre(rover) }
    }
}

/// What became of it in one step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    /// It turned for home by itself, short of charge or out of hearing.
    Low,
    Faint,
    Knocked,
    /// It let go of this over the lid.
    Set(usize),
    Slipped(usize),
    Landed,
}

/// Somewhere it is going by itself.
#[derive(Clone, Copy, Debug)]
struct Trip {
    /// The height it crosses at, once that has been worked out.
    over: Option<f32>,
    /// Seconds without getting any nearer, and how near it has been.
    lost: f32,
    nearest: f32,
}

const SETTING_OUT: Trip = Trip { over: None, lost: 0.0, nearest: f32::MAX };

#[derive(Clone, Debug)]
pub struct Drone {
    pub phase: Phase,
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    /// How it leans: the way it is being pushed, m/s2.
    pub lean: Vec3,
    /// 0..1.
    pub charge: f32,
    pub load: Option<Load>,
    /// How much of its lift it is using, 0..1.
    pub strain: f32,
    /// How well it hears the rover, 0..1.
    pub signal: f32,
    /// Turns of the rotors, for drawing.
    pub turns: f32,
    /// Seconds until it has hold of itself after a knock.
    pub dazed: f32,
    /// The pilot's hands. Without any it hangs where it is.
    pub stick: Option<Stick>,
    trip: Trip,
    /// What the load pulled on it with at the last step, N.
    pull: Vec3,
}

impl Default for Drone {
    fn default() -> Self {
        Drone {
            phase: Phase::Home,
            pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            yaw: 0.0,
            lean: Vec3::ZERO,
            charge: 1.0,
            load: None,
            strain: 0.0,
            signal: 1.0,
            turns: 0.0,
            dazed: 0.0,
            stick: None,
            trip: SETTING_OUT,
            pull: Vec3::ZERO,
        }
    }
}

impl Drone {
    pub fn out(&self) -> bool {
        self.phase != Phase::Home
    }

    pub fn rot(&self) -> Quat {
        let up = (self.lean + Vec3::Y * 14.0).normalize_or(Vec3::Y);
        let roll = if self.dazed > 0.0 { (self.dazed * 9.0).sin() * 0.7 } else { 0.0 };
        Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_rotation_y(-self.yaw) * Quat::from_rotation_z(roll)
    }

    /// Off the perch, straight up.
    pub fn launch(&mut self, perch: &Perch) {
        self.phase = Phase::Out;
        self.pos = perch.at + Vec3::Y * 0.05;
        self.vel = perch.vel + Vec3::Y * 1.6;
        let ahead = perch.rot * Vec3::NEG_Z;
        self.yaw = ahead.x.atan2(-ahead.z);
        (self.dazed, self.strain, self.pull, self.trip) = (0.0, 0.0, Vec3::ZERO, SETTING_OUT);
    }

    pub fn recall(&mut self) {
        if self.phase == Phase::Out {
            self.phase = Phase::Homing;
            self.trip = SETTING_OUT;
        }
    }

    /// In the pilot's hands again on the way back.
    pub fn resume(&mut self) {
        if self.phase == Phase::Homing {
            self.phase = Phase::Out;
        }
    }

    /// Back on the perch, with nothing on the cord.
    pub fn dock(&mut self) {
        *self = Drone::charged(self.charge);
    }

    /// On its perch with this much in it.
    pub fn charged(charge: f32) -> Drone {
        Drone { charge, ..Drone::default() }
    }

    /// Where the claw hangs with nothing in it.
    pub fn claw(&self) -> Vec3 {
        self.pos - Vec3::Y * SHORT
    }

    /// Where the claw has hold of what it has.
    pub fn hook(&self, items: &[Item]) -> Option<Vec3> {
        let load = self.load?;
        items.get(load.item).map(|it| it.pos + it.rot * load.anchor)
    }

    /// The thing the claw would come down on from here.
    pub fn under(&self, items: &[Item]) -> Option<usize> {
        let claw = self.claw();
        let near = |it: &Item| {
            let q = it.rot.inverse() * (claw - it.pos);
            let to = it.pos + it.rot * q.clamp(-it.half, it.half) - claw;
            let flat = to.xz().length();
            (flat < ASIDE && to.y < 0.12 && to.y > SHORT - CORD).then(|| flat + to.y.abs() * 0.3)
        };
        let loose = items.iter().enumerate().filter(|(_, it)| !it.carried && !it.planted);
        loose.filter_map(|(i, it)| Some((i, near(it)?))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
    }

    /// Close the claw on it: by the top, whichever way up it lies.
    pub fn take(&mut self, i: usize, items: &mut [Item]) {
        let it = &mut items[i];
        let up = it.rot.inverse() * Vec3::Y;
        let reach = (0..3).filter(|&k| up[k].abs() > 1e-3).map(|k| it.half[k] / up[k].abs()).fold(f32::MAX, f32::min);
        let anchor = up * reach;
        let at = it.pos + it.rot * anchor;
        it.wake();
        self.load = Some(Load { item: i, anchor, lies: Quat::from_rotation_y(self.yaw) * it.rot, cord: self.pos.distance(at).max(SHORT) });
    }

    pub fn let_go(&mut self) -> Option<usize> {
        self.pull = Vec3::ZERO;
        self.load.take().map(|l| l.item)
    }

    /// How fast to go to get to `to` by itself: up over whatever stands
    /// between, across, and down on it. None once it has given up.
    fn towards(&mut self, world: &World, to: Vec3, dt: f32) -> Option<Vec3> {
        let away = to - self.pos;
        let flat = away.xz().length();
        let trip = &mut self.trip;
        if away.length() < trip.nearest - 0.05 {
            (trip.nearest, trip.lost) = (away.length(), 0.0);
        } else {
            trip.lost += dt;
            if trip.lost > PATIENCE {
                return None;
            }
        }
        if flat < 0.25 || (flat < 0.6 && trip.over.is_none()) {
            return Some((away * 2.4).clamp_length_max(1.4));
        }
        let from = self.pos.xz();
        let over = *trip.over.get_or_insert_with(|| {
            let steps = (flat / 0.5).ceil() as usize;
            let top = |k: usize| {
                let p = from.lerp(to.xz(), k as f32 / steps as f32);
                let ground = world.height(p.x, p.y).max(world.water_level(p.x, p.y));
                let stands = world.solids_near(p.x, p.y).filter(|ob| {
                    let q = ob.to_local(Vec3::new(p.x, ob.centre.y, p.y)).abs();
                    q.x < ob.half.x + 0.5 && q.z < ob.half.z + 0.5
                });
                stands.map(|ob| ob.centre.y + ob.half.y * 1.35).fold(ground, f32::max)
            };
            (0..=steps).map(top).fold(to.y, f32::max) + 1.1
        });
        // Up first, then across.
        let rise = over - self.pos.y;
        let across = if rise > 0.6 { Vec2::ZERO } else { away.xz() / flat * (flat * 1.5).min(5.0) };
        if rise > 0.6 {
            // That is not getting it any nearer, but it is getting somewhere.
            trip.lost = (trip.lost - dt * 0.8).max(0.0);
        }
        Some(Vec3::new(across.x, (rise * 2.0).clamp(-1.5, 2.4), across.y))
    }

    /// One trip for the depot's cooler: fetch `item` and set it down with its
    /// middle at `to`, on something moving at `still`. Some(true) once it
    /// has, and None if it cannot.
    pub fn fetch(&mut self, world: &World, items: &mut [Item], item: usize, to: Vec3, still: Vec3, dt: f32) -> Option<bool> {
        let top = Vec3::Y * items[item].half.y;
        if self.load.is_none() {
            let over = items[item].pos + top + Vec3::Y * (SHORT + 0.1);
            let go = self.towards(world, over, dt)?;
            if over.distance(self.pos) < 0.07 {
                items[item].carried = false;
                self.take(item, items);
                self.trip = SETTING_OUT;
            }
            self.auto(go, world, items, Vec3::ZERO, dt);
            return Some(false);
        }
        let go = self.towards(world, to + top + Vec3::Y * (SHORT + 0.02), dt)?;
        let there = items[item].pos.distance(to) < 0.07 && items[item].vel.distance(still) < 0.25;
        if there {
            self.let_go();
            self.trip = SETTING_OUT;
        }
        self.auto(go + still, world, items, Vec3::ZERO, dt);
        Some(there)
    }

    /// Fly home and settle. True once it is on its perch. It never fails to
    /// get there: shut out, it is fetched in by hand.
    pub fn go_home(&mut self, world: &World, items: &mut [Item], perch: &Perch, wind: Vec3, dt: f32) -> bool {
        let go = self.towards(world, perch.at, dt).filter(|_| self.pos.distance(perch.at) > 0.06);
        match go {
            Some(go) => self.auto(go + perch.vel, world, items, wind, dt),
            None => self.dock(),
        }
        go.is_none()
    }

    fn auto(&mut self, go: Vec3, world: &World, items: &mut [Item], wind: Vec3, dt: f32) {
        if go.xz().length() > 0.6 {
            let turn = (go.x.atan2(-go.z) - self.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            self.yaw += turn * (3.0 * dt).min(1.0);
        }
        // It knows what the wind is doing to it, and leans into it.
        self.fly(go, world, items, &[], wind * 0.08, dt);
    }

    /// One step beside its rover. `solids` are what the rover is made of.
    /// Wind is m/s.
    pub fn step(&mut self, world: &World, items: &mut [Item], solids: &[Solid], perch: &Perch, wind: Vec3, dt: f32) -> Option<Change> {
        let far = self.pos.distance(perch.at);
        self.signal = 1.0 - crate::noise::smoothstep(FAINT, RANGE + 10.0, far);
        match self.phase {
            Phase::Home => None,
            Phase::Homing => self.home_with_load(world, items, perch, wind, dt),
            Phase::Out if self.charge < RESERVE + far * RESERVE_M => {
                self.recall();
                Some(Change::Low)
            }
            Phase::Out if far > RANGE => {
                self.recall();
                Some(Change::Faint)
            }
            Phase::Out => {
                let stick = self.stick.unwrap_or(Stick { yaw: self.yaw, ..Stick::default() });
                self.yaw = stick.yaw;
                let go = Quat::from_rotation_y(-self.yaw) * Vec3::new(stick.go.x, 0.0, -stick.go.y).clamp_length_max(1.0) * SPEED;
                let had = self.load.map(|l| l.item);
                let knocked = self.fly(go + Vec3::Y * stick.lift.clamp(-1.0, 1.0) * CLIMB, world, items, solids, wind, dt);
                match had.filter(|_| self.load.is_none()) {
                    Some(i) => Some(Change::Slipped(i)),
                    None => knocked.then_some(Change::Knocked),
                }
            }
        }
    }

    fn home_with_load(&mut self, world: &World, items: &mut [Item], perch: &Perch, wind: Vec3, dt: f32) -> Option<Change> {
        let Some(load) = self.load else {
            return self.go_home(world, items, perch, wind, dt).then_some(Change::Landed);
        };
        let it = &items[load.item];
        let lid = perch.lid + Vec3::Y * (it.half.y + 0.04);
        let off = it.pos - lid;
        // Something it cannot lift stays where it is.
        let heavy = (it.mass + KG) * GRAVITY > THRUST - 1.0;
        let go = if heavy { None } else { self.towards(world, lid + Vec3::Y * (it.half.y + SHORT), dt) };
        match go {
            Some(go) if off.xz().length() > 0.05 || off.y.abs() > 0.06 => {
                self.auto(go + perch.vel, world, items, wind, dt);
                None
            }
            go => {
                self.let_go();
                self.trip = SETTING_OUT;
                Some(if go.is_some() { Change::Set(load.item) } else { Change::Slipped(load.item) })
            }
        }
    }

    /// Try to move at `want`. True if it ran into something hard. A load that
    /// comes out of the claw is let go.
    fn fly(&mut self, want: Vec3, world: &World, items: &mut [Item], solids: &[Solid], wind: Vec3, dt: f32) -> bool {
        self.dazed = (self.dazed - dt).max(0.0);
        let load_kg = self.load.map_or(0.0, |l| items[l.item].mass);
        self.charge = (self.charge - dt / HOVER_S * (1.0 + load_kg * 0.6)).max(0.0);
        // The rotors hold it up, hold up what hangs from it, and what is
        // left over goes into getting anywhere.
        let mut thrust = Vec3::ZERO;
        if self.dazed == 0.0 {
            let gather = ((want - self.vel) * 4.5).clamp_length_max(9.0);
            let ask = (gather + Vec3::Y * GRAVITY) * KG - self.pull;
            let up = ask.y.clamp(0.0, THRUST);
            let side = (THRUST * THRUST - up * up).max(0.0).sqrt().min(up * 0.9);
            let across = ask.xz().clamp_length_max(side);
            thrust = Vec3::new(across.x, up, across.y);
        }
        self.strain = thrust.length() / THRUST;
        self.lean = Vec3::new(thrust.x, 0.0, thrust.z) / (KG + load_kg);
        self.turns += (0.3 + self.strain) * 16.0 * dt;
        let mut force = thrust - Vec3::Y * KG * GRAVITY + wind * KG * 0.32;

        self.pull = Vec3::ZERO;
        let mut lost = false;
        if let Some(load) = &mut self.load {
            load.cord = (load.cord - 0.7 * dt).max(SHORT);
            let it = &mut items[load.item];
            let at = it.pos + it.rot * load.anchor;
            let to = self.pos - at;
            let long = to.length();
            if long > CORD + 0.4 || !long.is_finite() || it.carried {
                lost = true;
            } else {
                let m = KG * it.mass / (KG + it.mass);
                let along = to / long.max(1e-3);
                let sway = self.vel - it.point_vel(at);
                // A cord only pulls, and what is on it soon stops swinging.
                let taut = (long - load.cord) * m * 700.0 + sway.dot(along) * m * 32.0;
                let mut f = if long > load.cord { along * taut.clamp(0.0, THRUST * 1.5) } else { Vec3::ZERO };
                f += (sway - along * sway.dot(along)) * m * 2.2;
                it.shove(at, f);
                let mut turn = Quat::from_rotation_y(-self.yaw) * load.lies * it.rot.inverse();
                if turn.w < 0.0 {
                    turn = -turn;
                }
                let (axis, angle) = turn.to_axis_angle();
                let spin = axis * angle * 160.0 - it.ang * 22.0;
                it.twist((it.rot * (it.inertia() * (it.rot.inverse() * spin))).clamp_length_max(1.2));
                self.pull = -f;
                force -= f;
            }
        }
        self.vel += force / KG * dt;
        self.vel *= 1.0 - 0.12 * dt;
        self.pos += self.vel * dt;

        let hardest = self.bump(world, items, solids, dt);
        let knocked = hardest > HARD && self.dazed == 0.0;
        if knocked {
            self.dazed = DAZED;
        }
        if lost || knocked {
            self.let_go();
        }
        if !self.pos.is_finite() || !self.vel.is_finite() {
            self.dock();
        }
        knocked
    }

    /// Whatever it runs into. Foam floats, so water is only a floor. Gives
    /// back how hard it hit, m/s.
    fn bump(&mut self, world: &World, items: &[Item], solids: &[Solid], dt: f32) -> f32 {
        let (mut pos, mut vel, mut hardest) = (self.pos, self.vel, 0.0f32);
        let mut out = |pos: &mut Vec3, vel: &mut Vec3, n: Vec3, depth: f32| {
            *pos += n * depth;
            let closing = vel.dot(n);
            if closing < 0.0 {
                hardest = hardest.max(-closing);
                *vel -= n * closing * 1.25;
            }
        };
        let floor = world.height(pos.x, pos.z).max(world.water_level(pos.x, pos.z)) + 0.06;
        if pos.y < floor {
            let depth = floor - pos.y;
            out(&mut pos, &mut vel, Vec3::Y, depth);
            vel *= 1.0 - (3.0 * dt).min(1.0);
        }
        for ob in world.solids_near(pos.x, pos.z) {
            let (gap, n) = crate::touch::outside(ob, pos);
            if gap < RADIUS {
                out(&mut pos, &mut vel, n, RADIUS - gap);
            }
        }
        let held = self.load.map(|l| l.item);
        let loose = items.iter().enumerate().filter(|(i, it)| Some(*i) != held && !it.carried && it.pos.distance_squared(pos) < 1.0);
        let boxes: Vec<Solid> = loose.map(|(_, it)| Solid { centre: it.pos, rot: it.rot, half: it.half, rail: None }).collect();
        for solid in solids.iter().filter(|s| s.half != Vec3::ZERO).chain(&boxes) {
            if let Some((n, depth)) = solid.hit(pos, 0.07, pos) {
                out(&mut pos, &mut vel, n, depth);
            }
        }
        (self.pos, self.vel) = (pos, vel);
        hardest
    }
}

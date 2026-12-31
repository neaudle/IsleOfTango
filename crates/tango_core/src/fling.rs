// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Fling (`island/fling.rs` is where it stands). Whatever is on the platform is
//! thrown, a rover as readily as a fish.
//!
//! Chompy works the lever: every stroke winds the springs up by a notch, and it turns to
//! where the driver is looking. Let go, and the springs have it. They always give the
//! same for so many notches, so how far a thing goes is a matter of what it weighs, and from
//! there on it flies, falls and lands by the rules everything else goes by.
//!
//! Nobody asks for anything to be thrown and nothing counts it. Fish that come down by a door are
//! supper, a ball that comes down on the green is a game, and a tin of paint is a mistake.

use crate::cargo::{Solid, WHEELS, rover_contact, rover_points};
use crate::chompy::Task;
use crate::game::Game;
use crate::island::fling::{ARM, CHOCK, DECK, FACES, KERB, LETS_GO, Rig, TURNS};
use crate::rover::{GRAVITY, Rover, STEP};
use crate::world::World;
use glam::{Quat, Vec3};
use std::f32::consts::{PI, TAU};

/// How many notches there are, and seconds to each stroke of the lever.
pub const NOTCHES: u32 = 8;
const PUMPS: f32 = 0.44;
/// What one notch of the springs holds, J.
const HOLDS: f32 = 4900.0;
/// The arms and the platform, as if it were all on the end, kg.
const BARE: f32 = 40.0;
/// How fast it turns on its rail, rad/s.
const SLEWS: f32 = 0.75;
/// Where the buffers stop the arm, radians, and how fast it comes down again, rad/s.
const STOPS: f32 = 1.0;
const SINKS: f32 = 0.55;
/// Chompy has hold of it within this, m, and tries it from this far off with it this near to
/// the middle of the view, m and radians.
const HOLD: f32 = 0.09;
const REACH: f32 = 1.0;
const AHEAD: f32 = 0.7;
/// Something on it may stand this high, m.
const TALL: f32 = 1.6;
/// A thing off the middle comes away turning, rad/s for every metre.
const TIPS: f32 = 1.3;
/// Seconds a load is watched for after it has come to rest, and at most.
const LINGERS: f32 = 1.4;
const WATCHED: f32 = 14.0;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Stage {
    /// On the ground, and to be wound.
    #[default]
    Down,
    /// On its way up with whatever is on it.
    Up,
    /// Nothing on it any more, and coming down again.
    Sinking,
}

#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
enum Load {
    Thing(usize),
    Rover,
    Trailer,
}

/// Something on the platform, and how it is stood there.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
struct Aboard {
    what: Load,
    at: Vec3,
    lies: Quat,
}

/// A load to keep an eye on.
#[derive(Clone, Copy, Debug)]
pub struct Watched {
    pub item: usize,
    /// Seconds since it was let go of, and seconds it has lain still.
    since: f32,
    still: f32,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Fling {
    pub stage: Stage,
    /// How far it is turned from the way it is left, radians, and how fast it is turning.
    pub yaw: f32,
    pub slew: f32,
    pub notches: u32,
    /// How far through a stroke of the lever, 0..1.
    stroke: f32,
    /// How far up from level the arm is, radians, if it is not down, and how fast it is going.
    angle: Option<f32>,
    pub rate: f32,
    /// What the springs had in them when it was let go, J.
    sprung: f32,
    load: Vec<Aboard>,
    /// Which way the driver wants it, clockwise from north, while the lever is being worked.
    aim: Option<f32>,
    /// What has just been thrown, until somebody has something better to look at.
    #[serde(skip)]
    pub watched: Option<Watched>,
    #[serde(skip)]
    pub rig: Option<Rig>,
}

fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

impl Fling {
    pub fn new(world: &World) -> Fling {
        Fling { rig: Rig::of(world), ..Default::default() }
    }

    /// As it stands on a new island. Left out of a save then, so older saves still open.
    pub fn untouched(&self) -> bool {
        self.stage == Stage::Down && self.yaw == 0.0 && self.slew == 0.0 && self.notches == 0 && self.aim.is_none() && self.stroke == 0.0 && self.sprung == 0.0
    }

    pub fn angle(&self) -> f32 {
        self.angle.unwrap_or(Rig::down())
    }

    /// The way it throws, clockwise from north.
    pub fn facing(&self) -> f32 {
        FACES + self.yaw
    }

    /// How far down the lever is, 0..1.
    pub fn pressed(&self) -> f32 {
        if self.notches == NOTCHES { 1.0 } else { 0.5 - 0.5 * (self.stroke * TAU).cos() }
    }

    /// This is on the platform, and on its way up.
    pub(crate) fn lifts(&self, item: usize) -> bool {
        self.load.iter().any(|a| a.what == Load::Thing(item))
    }

    /// Whether this is on the platform, or over it.
    fn over(&self, rig: &Rig, p: Vec3) -> bool {
        let q = Rig::turn(self.yaw).inverse() * (p - rig.floor);
        q.x.abs() < DECK.x && q.z.abs() < DECK.y && (-0.2..TALL).contains(&q.y)
    }

    /// The frame, that nothing goes through, and the arms as long as they are down, with the chock
    /// that stops a rover where Chompy has room to work.
    fn frame(&self, rig: &Rig) -> impl Iterator<Item = Solid> + use<> {
        let turn = Rig::turn(self.yaw);
        let legs = Solid { centre: rig.floor + turn * Rig::axle().with_y(1.1), rot: turn, half: Vec3::new(0.95, 1.15, 0.55), rail: None };
        let tilt = Quat::from_rotation_x(-Rig::down());
        let middle = Rig::axle() + tilt * Vec3::Z * ARM * 0.5;
        let arms = Solid { centre: rig.floor + turn * middle, rot: turn * tilt, half: Vec3::new(0.42, 0.25, ARM * 0.5), rail: None };
        let chock = Solid { centre: rig.floor + turn * CHOCK, rot: turn, half: KERB, rail: None };
        let down = self.stage == Stage::Down;
        [Some(legs), down.then_some(arms), down.then_some(chock)].into_iter().flatten()
    }
}

impl Game {
    /// The rover is stood on the platform.
    pub fn on_the_fling(&self) -> bool {
        let f = &self.fling;
        f.stage == Stage::Down && f.rig.is_some_and(|rig| f.over(&rig, self.rover.pos))
    }

    /// The lever, with nothing on its way up or down.
    pub fn fling_lever(&self) -> Option<Vec3> {
        self.fling_hold().filter(|_| self.fling.stage == Stage::Down)
    }

    /// Where Chompy would take hold of it: the lever, or the bar if the rover is on it.
    fn fling_hold(&self) -> Option<Vec3> {
        let f = &self.fling;
        let rig = f.rig?;
        Some(if self.on_the_fling() { rig.bar(f.yaw, f.pressed()) } else { rig.knob(f.pressed()) })
    }

    /// The same, if it is what the driver is looking at and he can get to it.
    pub fn fling_ahead(&self, eye: Vec3, forward: Vec3) -> Option<Vec3> {
        let at = self.fling_hold()?;
        let shoulder = self.rover.pos + self.rover.rot * self.arm.spec.base;
        let near = at.distance(shoulder) < REACH && self.arm.solve(&self.rover, at).is_some();
        (near && self.rover.vel.length() < 0.8 && (at - eye).angle_between(forward) < AHEAD).then_some(at)
    }

    /// The lever is being worked.
    pub fn winding(&self) -> bool {
        self.fling.aim.is_some()
    }

    /// Chompy to the lever, or still at it, with the driver looking this way. With the platform still
    /// on its way he takes hold and waits for it.
    pub fn work_the_fling(&mut self, bearing: f32) {
        if self.arm.held.is_some() {
            return;
        }
        let Some(at) = self.fling_hold() else { return };
        if !matches!(self.arm.chompy.task, Task::Tug(_)) {
            if self.fling.aim.is_some() {
                // He has lost hold of it.
                return self.ease_the_fling();
            }
            self.arm.chompy.start(Task::Tug(at));
        }
        self.fling.aim = Some(bearing);
    }

    /// Let go of the lever, and of whatever there is on the platform. False if it was not wound at all.
    pub fn let_fly(&mut self) -> bool {
        if self.fling.aim.take().is_none() {
            return false;
        }
        if matches!(self.arm.chompy.task, Task::Tug(_)) {
            self.arm.go_limp();
        }
        (self.fling.slew, self.fling.stroke) = (0.0, 0.0);
        let Some(rig) = self.fling.rig.filter(|_| self.fling.notches > 0) else { return false };
        let load = self.on_the_deck(&rig);
        if load.iter().any(|l| l.what == Load::Rover)
            && let Some(t) = &mut self.trailer
            && t.hitched
        {
            // There is only room for one of them.
            t.let_go();
        }
        let f = &mut self.fling;
        (f.stage, f.rate, f.angle) = (Stage::Up, 0.0, Some(Rig::down()));
        f.sprung = f.notches as f32 * HOLDS;
        (f.notches, f.watched, f.load) = (0, None, load);
        true
    }

    /// Hands off it without letting anything go: the springs run down by themselves.
    pub fn ease_the_fling(&mut self) {
        if self.fling.aim.take().is_some() {
            (self.fling.notches, self.fling.stroke, self.fling.slew) = (0, 0.0, 0.0);
            if matches!(self.arm.chompy.task, Task::Tug(_)) {
                self.arm.go_limp();
            }
        }
    }

    /// Everything stood on the platform.
    fn on_the_deck(&self, rig: &Rig) -> Vec<Aboard> {
        let f = &self.fling;
        let back = Rig::turn(f.yaw).inverse();
        let put = |what, pos: Vec3, rot: Quat| Aboard { what, at: back * (pos - rig.floor), lies: back * rot };
        let things = self.items.iter().enumerate().filter(|(_, it)| !it.carried && f.over(rig, it.pos));
        let mut all: Vec<_> = things.map(|(i, it)| put(Load::Thing(i), it.pos, it.rot)).collect();
        if f.over(rig, self.rover.pos) {
            all.push(put(Load::Rover, self.rover.pos, self.rover.rot));
        } else if let Some(t) = self.trailer.as_ref().filter(|t| f.over(rig, t.body.pos)) {
            all.push(put(Load::Trailer, t.body.pos, t.body.rot));
        }
        all
    }

    fn weighs(&self, what: Load) -> f32 {
        match what {
            Load::Thing(i) => self.items[i].mass,
            Load::Rover => self.rover.spec.mass,
            Load::Trailer => self.trailer.as_ref().map_or(0.0, |t| t.body.spec.mass),
        }
    }

    /// Put something where the platform has it, going as it goes.
    fn sweep(&mut self, a: &Aboard, turn: Quat, middle: Vec3, vel: Vec3, ang: Vec3) {
        let (pos, rot) = (middle + turn * a.at, (turn * a.lies).normalize());
        let machine = |r: &mut Rover| {
            r.stir();
            (r.pos, r.rot, r.vel, r.ang) = (pos, rot, vel, ang);
        };
        match a.what {
            Load::Thing(i) => {
                let it = &mut self.items[i];
                it.stand(pos, rot);
                (it.vel, it.ang) = (vel, ang);
            }
            Load::Rover => machine(&mut self.rover),
            Load::Trailer => {
                if let Some(t) = &mut self.trailer {
                    machine(&mut t.body);
                }
            }
        }
    }

    /// Every step, once everything else has moved.
    pub(crate) fn step_fling(&mut self) {
        let Some(rig) = self.fling.rig else { return };
        self.watch_it_go();
        let near = |r: &Rover| r.pos.distance_squared(rig.floor) < 100.0;
        if near(&self.rover) || self.trailer.as_ref().is_some_and(|t| near(&t.body)) {
            for solid in self.fling.frame(&rig) {
                self.meet_the_frame(&solid);
            }
        }
        match self.fling.stage {
            Stage::Down if self.fling.aim.is_some() => self.wind_the_fling(&rig),
            Stage::Down => {}
            Stage::Up => self.fling_up(&rig),
            Stage::Sinking => self.fling.sink(),
        }
    }

    /// Chompy at the lever.
    fn wind_the_fling(&mut self, rig: &Rig) {
        let Some(at) = self.fling_hold() else { return };
        let Task::Tug(to) = &mut self.arm.chompy.task else { return };
        *to = at;
        let taut = self.arm.at(&self.rover, at, HOLD);
        // Nobody is thrown.
        let clear = !self.people.iter().any(|p| p.outdoors() && self.fling.over(rig, p.pos));
        let f = &mut self.fling;
        if !taut || !clear {
            f.slew = 0.0;
            return;
        }
        if f.notches < NOTCHES {
            f.stroke += STEP / PUMPS;
            if f.stroke >= 1.0 {
                (f.stroke, f.notches) = (0.0, f.notches + 1);
            }
        }
        let want = wrap(f.aim.unwrap_or(FACES) - FACES).clamp(-TURNS, TURNS);
        let pace = ((want - f.yaw) * 4.0).clamp(-SLEWS, SLEWS);
        f.slew += (pace - f.slew) * (8.0 * STEP).min(1.0);
        if f.slew.abs() < 0.002 {
            f.slew = 0.0;
            return;
        }
        // What is on it goes round with it.
        let load = self.on_the_deck(rig);
        let ang = Vec3::NEG_Y * self.fling.slew;
        self.fling.yaw += self.fling.slew * STEP;
        let turn = Rig::turn(self.fling.yaw);
        for a in &load {
            self.sweep(a, turn, rig.floor, ang.cross(turn * a.at), ang);
        }
    }

    /// The springs have it.
    fn fling_up(&mut self, rig: &Rig) {
        let load = std::mem::take(&mut self.fling.load);
        let kg = load.iter().map(|a| self.weighs(a.what)).sum::<f32>();
        let f = &mut self.fling;
        let pull = f.sprung / (LETS_GO - Rig::down()) - kg * GRAVITY * ARM * f.angle().cos();
        f.rate += pull / ((BARE + kg) * ARM * ARM) * STEP;
        let angle = f.angle() + f.rate * STEP;
        f.angle = Some(angle);
        let (turn, off) = (Rig::turn(f.yaw), angle >= LETS_GO);
        let vel = turn * Rig::going(angle) * f.rate;
        let middle = rig.floor + turn * Rig::risen(angle);
        for a in &load {
            // Off the middle it comes away turning.
            let ang = if off { turn * Vec3::new(-a.at.z, 0.0, -a.at.x) * TIPS } else { Vec3::ZERO };
            self.sweep(a, turn, middle, vel, ang);
            if let Load::Thing(i) = a.what {
                // It is the rover's doing, wherever it comes down.
                self.items[i].favour = f32::MAX;
            }
        }
        if !off {
            self.fling.load = load;
            return;
        }
        self.fling.stage = Stage::Sinking;
        // With the driver on it there is enough to look at.
        let mine = load.iter().any(|a| a.what == Load::Rover);
        let things = load.iter().filter_map(|a| if let Load::Thing(i) = a.what { Some(i) } else { None });
        let most = things.max_by(|&a, &b| self.items[a].mass.total_cmp(&self.items[b].mass));
        self.fling.watched = most.filter(|_| !mine).map(|item| Watched { item, since: 0.0, still: 0.0 });
    }

    fn watch_it_go(&mut self) {
        let Some(w) = &mut self.fling.watched else { return };
        let still = self.items.get(w.item).is_none_or(|it| it.carried || it.vel.length() < 0.6);
        w.since += STEP;
        w.still = if still { w.still + STEP } else { 0.0 };
        if w.still > LINGERS || w.since > WATCHED {
            self.fling.watched = None;
        }
    }

    /// Rovers and loose things against the frame.
    fn meet_the_frame(&mut self, frame: &Solid) {
        let round = frame.half.length();
        for r in [Some(&mut self.rover), self.trailer.as_mut().map(|t| &mut t.body)].into_iter().flatten() {
            if r.pos.distance(frame.centre) > round + 1.0 {
                continue;
            }
            for (at, p) in rover_points(r).into_iter().enumerate() {
                let Some((p, n, deep)) = rover_contact(r, at, p, frame) else { continue };
                let hard = if WHEELS.contains(&at) { 6000.0 } else { 9000.0 };
                let push = (hard * deep - 130.0 * r.point_vel(p).dot(n)).clamp(0.0, 2600.0);
                r.stir();
                r.shove(p, n * push);
            }
        }
        for it in self.items.iter_mut().filter(|it| !it.carried && it.pos.distance(frame.centre) < round + 0.8) {
            for p in [0, 1, 2, 3, 4, 5, 6, 7].map(|k| it.corner(k)) {
                if let Some((n, deep)) = frame.hit(p, 0.0, it.pos) {
                    let push = it.mass * (900.0 * deep.min(0.1) - 20.0 * it.point_vel(p).dot(n)).max(0.0);
                    it.shove(p, n * push);
                }
            }
        }
    }

    /// Where the thing that has just been thrown is, how it is going and for how long it has been, for
    /// whoever is watching.
    pub fn in_flight(&self) -> Option<(Vec3, Vec3, f32)> {
        let w = self.fling.watched?;
        let it = self.items.get(w.item)?;
        Some((self.shown(it.pos, it.vel), it.vel, w.since))
    }
}

impl Fling {
    /// On to the buffers, and then down on its own weight.
    fn sink(&mut self) {
        let at = self.angle();
        if self.rate > 0.0 {
            self.rate -= (self.rate * 24.0 + 1.0) * STEP;
        } else {
            let ease = ((at - Rig::down()) / 0.25).clamp(0.15, 1.0);
            self.rate += (-SINKS * ease - self.rate) * 4.0 * STEP;
        }
        let next = at + self.rate * STEP;
        if next > STOPS {
            self.rate = 0.0;
        }
        self.angle = Some(next.min(STOPS));
        if next <= Rig::down() {
            (self.stage, self.angle, self.rate) = (Stage::Down, None, 0.0);
        }
    }
}

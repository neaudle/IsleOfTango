// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The box between the wheels: how it meets the ground, the water and
//! whatever stands about, and how all that is pushing on it moves it.

use super::parts::Slot;
use super::{GRAVITY, Rover, RoverSpec};
use crate::cargo::ItemKind;
use crate::touch::outside;
use crate::world::{Obstacle, World};
use glam::{Mat3, Quat, Vec3};

const HARD: f32 = 30_000.0;
const HARD_D: f32 = 260.0;
const WATER_DENSITY: f32 = 1000.0;
/// Fraction of the body's volume that keeps water out. Enough that it floats
/// with its deck awash, and goes lower for every load on it.
const SEALED: f32 = 0.78;
/// What a float holds up with all of it under, N. How deep that is is reckoned
/// as for the hull, or they would bounce it about like a ball.
const LIFTS: f32 = 315.0;
/// How it drags through the water at each end, N s/m.
const DRAGS: f32 = 9.0;
/// Half as thick as anything bolted on is, and from its middle to where its ends
/// meet things, m.
const BOLTED: f32 = 0.065;
const ENDS: f32 = 0.34;

fn ends(kind: ItemKind) -> f32 {
    if kind == ItemKind::SpringLeg { kind.facts().half.z } else { ENDS }
}

/// How much shorter its underside is than its deck.
const TUCKED: f32 = 0.7;
/// How much of a motion one contact of the body may take away in one step.
/// Several can bear on the same corner at once.
const SETTLES: f32 = 0.4;
/// Slower than this a knock is only a touch, m/s.
const KNOCKS: f32 = 1.2;

/// Everything pushing on the machine in one step. The arms are measured from
/// the chassis origin.
#[derive(Clone, Copy, Default)]
pub(super) struct Forces {
    pub force: Vec3,
    pub torque: Vec3,
}

impl Forces {
    pub fn push(&mut self, r: Vec3, f: Vec3) {
        self.force += f;
        self.torque += r.cross(f);
    }
}

/// What the machine ran into in one step.
#[derive(Clone, Copy, Default)]
pub(super) struct Bump {
    pub knock: f32,
    pub scraping: bool,
}

impl Rover {
    /// How much of the machine a push at `p` has to shift, kg, at the least:
    /// off to one side it turns out of the way instead.
    pub fn heft(&self, p: Vec3) -> f32 {
        1.0 / (1.0 / self.spec.mass + (p - self.centre_of_mass()).length_squared() / self.spec.inertia().min_element())
    }

    /// How much harder than the rover's own the shell of this one is: what
    /// weighs as much as a horse has to be stopped by more than would stop a
    /// wheelbarrow. 1 for anything of the rover's size.
    fn stout(&self) -> f32 {
        1.0 + (self.spec.mass - 200.0).max(0.0) / 26.0
    }

    /// The same as `heft` for a push one way only, along `n`.
    fn heft_along(&self, p: Vec3, n: Vec3) -> f32 {
        let arm = (p - self.centre_of_mass()).cross(n);
        1.0 / (1.0 / self.spec.mass + arm.dot(self.turned_by(arm)))
    }

    /// What a hard surface does to a point of the body sliding over it: the
    /// rub of it, for this grip and load. A step of friction may stop the
    /// slide but never turn it round, or pinned against a post it would shake
    /// itself harder and harder until it flew off.
    fn rub(&self, p: Vec3, vt: Vec3, grip: f32, load: f32, dt: f32) -> Vec3 {
        let speed = vt.length();
        if speed < 1e-5 {
            return Vec3::ZERO;
        }
        -vt * (grip * load / speed.max(0.25)).min(SETTLES * self.heft_along(p, vt / speed) / dt)
    }

    /// Something upright and slimmer than the body, standing in the side of
    /// it: where on the body that is, how deep in, and the way out.
    fn meets_post(&self, ob: &Obstacle) -> Option<(Vec3, f32, Vec3)> {
        let (o, h) = self.spec.hull();
        let stout = ob.half.x.max(ob.half.z);
        // (Stones are for climbing, and the wheels and belly do that.)
        if stout > h.x || ob.half.y < 2.0 * stout {
            return None;
        }
        let back = self.rot.inverse();
        let middle = self.pos + self.rot * o;
        let level = middle.y.clamp(ob.centre.y - ob.half.y, ob.centre.y + ob.half.y);
        let q = back * (Vec3::new(ob.centre.x, level, ob.centre.z) - middle);
        let (side, end) = (h.x + stout - q.x.abs(), h.z + stout - q.z.abs());
        if q.y.abs() > h.y || side <= 0.0 || end <= 0.0 {
            return None;
        }
        let (depth, out) = if side < end { (side, Vec3::X * -q.x.signum()) } else { (end, Vec3::Z * -q.z.signum()) };
        Some((o + q.clamp(-h, h), depth, self.rot * out))
    }

    /// Corners, belly and hubs against the ground, and the corners in water.
    /// Gives back how much of the body is under.
    pub(super) fn meet_ground(&self, world: &World, sum: &mut Forces, bump: &mut Bump, dt: f32) -> f32 {
        let (o, h) = self.spec.hull();
        let mut wet = 0.0;
        for sx in [-1.0, 1.0] {
            for sy in [-1.0, 1.0] {
                for sz in [-1.0, 1.0] {
                    // Its underside is cut away at both ends, to get at a step.
                    let long = if sy < 0.0 { TUCKED } else { 1.0 };
                    let corner = o + Vec3::new(sx, sy, sz * long) * h;
                    self.touch_down(world, corner, None, sum, bump, dt);
                    // Eight corners share the body's buoyancy. The deeper the hull,
                    // the more of it there is to drag.
                    let volume = h.x * h.y * h.z * 8.0;
                    wet += self.bob(world, corner, WATER_DENSITY * GRAVITY * volume * SEALED / 8.0, 122.0 * h.y, sum);
                }
            }
        }
        for (slot, kind) in self.spec.bolts() {
            let (at, turn) = self.spec.place(slot, kind);
            for end in [-1.0, 1.0] {
                let local = at + turn * Vec3::Z * end * ends(kind);
                // It only skims what the wheels sink into.
                let p = self.pos + self.rot * local;
                if world.ground(p.x, p.z).hard > p.y {
                    self.touch_down(world, local, None, sum, bump, dt);
                }
                if kind == ItemKind::Float {
                    for y in [-h.y, h.y] {
                        let keel = local + Vec3::Y * y;
                        let depth = self.bob(world, keel, LIFTS / 4.0, DRAGS * 0.5, sum);
                        if depth > 0. && y < 0. {
                            // Pressure on the planing surface lifts each end independently.
                            // A float across the tail skims sideways, not forward.
                            let r = self.rot * keel;
                            let p = self.pos + r;
                            let flow = self.point_vel(p) - world.current(p.x, p.z);
                            let speed = flow.dot(self.rot * turn * Vec3::Z);
                            let pressure = (speed.abs() - 2.).clamp(0., 8.).powi(2);
                            let damping = 85. * flow.y * (depth * 30.).min(1.) * pressure.min(1.);
                            let skim = (20. * pressure * depth - damping).clamp(0., 180.);
                            sum.push(r, Vec3::Y * skim * self.up().y.max(0.));
                        }
                    }
                }
            }
        }
        // Its belly half way between one pair of wheels and the next, where a
        // brow gets it, and the middle of the lid.
        let mut axles = self.spec.axles().peekable();
        while let (Some(a), Some(b)) = (axles.next(), axles.peek()) {
            self.touch_down(world, Vec3::new(o.x, o.y - h.y, (a + b) * 0.5), None, sum, bump, dt);
        }
        self.touch_down(world, o + Vec3::Y * h.y, None, sum, bump, dt);
        for i in 0..self.wheels.len() {
            self.touch_down(world, self.hub_local(i), Some(i), sum, bump, dt);
        }
        wet / 8.0
    }

    /// A point of it that water holds up, with this much, N, and drags at with
    /// this much, N s/m, once it is all under. Gives back how much of it is.
    fn bob(&self, world: &World, local: Vec3, lift: f32, cling: f32, sum: &mut Forces) -> f32 {
        let r = self.rot * local;
        let p = self.pos + r;
        let Some(level) = world.ground(p.x, p.z).water else { return 0.0 };
        let under = ((level - p.y) / (self.spec.body_half.y * 2.0)).clamp(0.0, 1.0);
        if under > 0.0 {
            let v = self.vel + self.ang.cross(r);
            sum.push(r, Vec3::Y * lift * under - (v - world.current(p.x, p.z)) * cling * under);
        }
        under
    }

    /// One point of it, or the hub of a wheel, against the ground.
    fn touch_down(&self, world: &World, local: Vec3, wheel: Option<usize>, sum: &mut Forces, bump: &mut Bump, dt: f32) {
        let r = self.rot * local;
        let p = self.pos + r;
        let v = self.vel + self.ang.cross(r);
        let ground = world.ground(p.x, p.z);
        // A wheel's hub rides above the ground on its tyre. Only when the
        // rover is over on its side does the wheel itself land.
        let foot = p.y - wheel.map_or(0.0, |i| self.spec.wheels[i].radius() * 0.75);
        let depth = ground.height - foot;
        if depth > 0.0 {
            bump.scraping = true;
            let firm = ground.hard - foot;
            if firm > 0.0 {
                let n = world.normal(p.x, p.z);
                let vn = v.dot(n);
                let load = ((HARD * firm - HARD_D * vn) * self.stout()).clamp(0.0, self.spec.mass * GRAVITY * 20.0);
                if vn < -KNOCKS {
                    bump.knock = bump.knock.max(-vn);
                }
                sum.push(r, n * load + self.rub(p, v - n * vn, ground.surface.grip() * 0.8, load, dt));
            } else {
                // Ploughing through the soft top layer. Wheels following in
                // a track are spared it: one that rolls presses it down.
                let thick = if wheel.is_some_and(|i| self.spec.wheels[i].tyre.is_some()) { 5.0 } else { 70.0 };
                sum.push(r, -v * thick * (depth / ground.surface.sink().max(0.01)).min(1.0));
            }
        }
    }

    /// The body and the wheels against what stands there.
    pub(super) fn meet_things(&self, near: &[&Obstacle], sum: &mut Forces, bump: &mut Bump, dt: f32) {
        let (o, h) = self.spec.hull();
        // The point on the rover, how deep in it is and the way out.
        let mut met: Vec<(Vec3, f32, Vec3)> = Vec::new();
        for ob in near {
            for k in 0..10 {
                let side = |bit: usize| if k & bit == 0 { -1.0 } else { 1.0 };
                let local = o + if k < 8 { Vec3::new(side(1), side(2), side(4)) * h } else { Vec3::Y * h.y * side(1) };
                let (gap, n) = outside(ob, self.pos + self.rot * local);
                if gap < 0.0 {
                    met.push((local, -gap, n));
                }
            }
            for i in 0..self.wheels.len() {
                let local = self.hub_local(i);
                let (gap, n) = self.tread(i).gap(ob, self.pos + self.rot * local);
                // A wheel its spring has lifted over something only just
                // touches it: that is dealt with, and not to be paid twice.
                if gap + 0.004 < 0.0 {
                    met.push((local, -gap - 0.004, n));
                }
            }
            // The ends of floats and pipes stick out past everything else.
            for (slot, kind) in self.spec.bolts() {
                let (at, turn) = self.spec.place(slot, kind);
                let out = if slot == Slot::Tail { Vec3::Z } else { Vec3::X * at.x.signum() };
                for end in [-1.0, 1.0] {
                    let width = if kind == ItemKind::GullWing { kind.facts().half.x } else { BOLTED };
                    let local = at + turn * Vec3::Z * end * ends(kind) + out * width;
                    let (gap, n) = outside(ob, self.pos + self.rot * local);
                    if gap < 0.0 {
                        met.push((local, -gap, n));
                    }
                }
            }
            // A post or a trunk goes in between one corner and the next.
            met.extend(self.meets_post(ob));
        }
        for (local, depth, n) in met {
            let r = self.rot * local;
            let p = self.pos + r;
            let v = self.vel + self.ang.cross(r);
            let vn = v.dot(n);
            let damping = (2.0 * SETTLES * self.heft_along(p, n) / dt).min(900.0 * self.stout());
            let load = (40_000.0 * self.stout() * depth - damping * vn).clamp(0.0, self.spec.mass * GRAVITY * 25.0);
            if vn < -KNOCKS {
                bump.knock = bump.knock.max(-vn);
            }
            sum.push(r, n * load + self.rub(p, v - n * vn, 0.5, load, dt));
            bump.scraping = true;
        }
    }

    /// What all of that and its own weight do to how fast it goes. It turns
    /// about the balance point, and its weight acts through that.
    pub(super) fn hasten(&mut self, sum: Forces, dt: f32) {
        let RoverSpec { mass, balance, .. } = self.spec;
        let inertia = self.spec.inertia();
        let air = -self.vel * self.vel.length() * 0.12;
        let offset = self.rot * balance;
        let torque = sum.torque - offset.cross(sum.force + air);
        self.vel += self.ang.cross(offset) + ((sum.force + air) / mass - Vec3::Y * GRAVITY) * dt;
        self.ang += self.turned_by(torque) * dt;
        // What a spinning thing does to its own spin, taken from the end of
        // the step. Taken from the start it gains on itself, and a long
        // tumble down a mountain ends in numbers nobody can use.
        let m = Mat3::from_quat(self.rot);
        let w = m.transpose() * self.ang;
        let turning = inertia * w;
        let across = |v: Vec3| Mat3::from_cols(Vec3::new(0.0, v.z, -v.y), Vec3::new(-v.z, 0.0, v.x), Vec3::new(v.y, -v.x, 0.0));
        let held = Mat3::from_diagonal(inertia);
        let slope = held + (across(w) * held - across(turning)) * dt;
        self.ang = m * (w - slope.inverse() * (w.cross(turning) * dt));
        self.ang *= 1.0 - 0.15 * dt;
        self.vel -= self.ang.cross(offset);
    }

    /// And where that takes it.
    pub(crate) fn drift(&mut self, dt: f32) {
        let balance = self.spec.balance;
        let offset = self.rot * balance;
        self.vel += self.ang.cross(offset);
        let spin = self.ang.length();
        if spin > 1e-6 {
            self.rot = (Quat::from_axis_angle(self.ang / spin, spin * dt) * self.rot).normalize();
        }
        let moved = self.rot * balance;
        self.pos += self.vel * dt + (offset - moved);
        self.vel -= self.ang.cross(moved);
        self.odometer += self.vel.length() * dt;
    }
}

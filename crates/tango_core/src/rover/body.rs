// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The box between the wheels: how it meets the ground, the water and
//! whatever stands about, and how all that is pushing on it moves it.

use super::{GRAVITY, Rover, RoverSpec};
use crate::touch::outside;
use crate::world::{Obstacle, World};
use glam::{Mat3, Quat, Vec3};

const HARD: f32 = 30_000.0;
const HARD_D: f32 = 260.0;
const WATER_DENSITY: f32 = 1000.0;
/// Fraction of the body's volume that keeps water out.
const SEALED: f32 = 0.22;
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
    pub at: Option<Vec3>,
    pub struck: Option<(Vec3, Vec3, f32)>,
    pub scraping: bool,
}

impl Rover {
    /// How much of the machine a push at `p` has to shift, kg, at the least:
    /// off to one side it turns out of the way instead.
    pub fn heft(&self, p: Vec3) -> f32 {
        1.0 / (1.0 / self.spec.mass + (p - self.centre_of_mass()).length_squared() / self.spec.inertia().min_element())
    }

    /// The same for a push one way only, along `n`.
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
    pub(super) fn meet_ground(&mut self, world: &World, sum: &mut Forces, bump: &mut Bump, dt: f32) -> f32 {
        let (o, h) = self.spec.hull();
        let mut wet = 0.0;
        for sx in [-1.0, 1.0] {
            for sy in [-1.0, 1.0] {
                for sz in [-1.0, 1.0] {
                    wet += self.touch_down(world, o + Vec3::new(sx, sy, sz) * h, None, sum, bump, dt);
                }
            }
        }
        for y in [-h.y, h.y] {
            self.touch_down(world, o + Vec3::Y * y, None, sum, bump, dt);
        }
        for i in 0..self.wheels.len() {
            self.touch_down(world, self.hub_local(i), Some(i), sum, bump, dt);
        }
        wet / 8.0
    }

    /// One point of it, or the hub of a wheel. How much of its share of the
    /// body is under water, if it has one.
    fn touch_down(&mut self, world: &World, local: Vec3, wheel: Option<usize>, sum: &mut Forces, bump: &mut Bump, dt: f32) -> f32 {
        let (o, h) = self.spec.hull();
        let r = self.rot * local;
        let p = self.pos + r;
        let v = self.vel + self.ang.cross(r);
        let ground = world.ground(p.x, p.z);
        // A wheel's hub rides above the ground on its tyre. Only when the
        // rover is over on its side does the wheel itself land.
        let foot = p.y - wheel.map_or(0.0, |_| self.spec.wheel_radius * 0.75);
        let depth = ground.height - foot;
        if depth > 0.0 {
            bump.scraping = true;
            let firm = ground.hard - foot;
            if firm > 0.0 {
                let n = world.normal(p.x, p.z);
                let vn = v.dot(n);
                let load = (HARD * firm - HARD_D * vn).clamp(0.0, self.spec.mass * GRAVITY * 20.0);
                if vn < -KNOCKS {
                    match wheel {
                        Some(i) => {
                            let aside = v.dot(self.rot * Vec3::X);
                            self.wheels[i].take(-vn, aside, 0);
                        }
                        None if -vn > bump.knock => bump.at = Some(local - self.rot.inverse() * n * 0.5),
                        None => {}
                    }
                    bump.knock = bump.knock.max(-vn);
                }
                sum.push(r, n * load + self.rub(p, v - n * vn, ground.surface.grip() * 0.8, load, dt));
            } else {
                // Ploughing through the soft top layer. Wheels following in
                // a track are spared it: one that rolls presses it down.
                let thick = if wheel.is_some() { 14.0 } else { 70.0 };
                sum.push(r, -v * thick * (depth / ground.surface.sink().max(0.01)).min(1.0));
            }
        }
        let corner = wheel.is_none() && (local.z - o.z).abs() > 1e-4;
        let Some(level) = ground.water.filter(|_| corner) else { return 0.0 };
        // Eight corners share the body's buoyancy.
        let under = ((level - p.y) / (h.y * 2.0)).clamp(0.0, 1.0);
        if under > 0.0 {
            // Running water carries it along: it pushes on as much of it as
            // is under and faces that way, and harder by the square of how
            // fast it is going past. A quarter of the frame is open and lets
            // it through.
            let current = Vec3::new(ground.flow.x, 0.0, ground.flow.y);
            let past = current - Vec3::new(v.x, 0.0, v.z);
            let ends = past.normalize_or_zero().dot(self.rot * Vec3::NEG_Z).abs().min(1.0);
            let side = h.y * (h.x * ends + h.z * (1.0 - ends * ends).sqrt()) * 0.75;
            let shove = if current == Vec3::ZERO { Vec3::ZERO } else { past * (0.5 * WATER_DENSITY * 1.05 * side * under * past.length()) };
            let volume = h.x * h.y * h.z * 8.0;
            // The deeper the hull, the more of it there is to drag.
            let cling = 122.0 * h.y * under;
            sum.push(r, Vec3::Y * (WATER_DENSITY * GRAVITY * volume * SEALED / 8.0 * under) - (v - current) * cling + shove);
        }
        under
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
            for (i, w) in self.wheels.iter().enumerate() {
                let local = self.hub_local(i);
                let (gap, n) = self.tread(w.steer).gap(ob, self.pos + self.rot * local);
                // A wheel its spring has lifted over something only just
                // touches it: that is dealt with, and not to be paid twice.
                if gap + 0.004 < 0.0 {
                    met.push((local, -gap - 0.004, n));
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
            let damping = (2.0 * SETTLES * self.heft_along(p, n) / dt).min(900.0);
            let load = (40_000.0 * depth - damping * vn).clamp(0.0, self.spec.mass * GRAVITY * 25.0);
            if vn < -KNOCKS {
                if -vn > bump.knock {
                    // Towards whatever it hit: the mark goes on that face.
                    bump.at = Some(local - self.rot.inverse() * n * 0.5);
                }
                bump.knock = bump.knock.max(-vn);
                if n.y < 0.5 && bump.struck.is_none_or(|s| -vn > s.2) {
                    bump.struck = Some((p, n, -vn));
                }
            }
            sum.push(r, n * load + self.rub(p, v - n * vn, 0.5, load, dt));
            bump.scraping = true;
        }
    }

    /// Water over the bed gets into the drive, and runs out of the drain
    /// holes once the body stands mostly clear. The rest dries: slower in
    /// rain, quicker with air moving through the vent.
    pub(super) fn soak(&mut self, wet: f32, rain: f32, dt: f32) {
        self.draining = false;
        if wet > 0.92 {
            self.flooded = true;
            self.damp = 1.0;
        } else if self.damp > 0.0 && wet < Rover::DRAINS {
            self.draining = self.flooded;
            let pace = if self.flooded { 1.0 / Rover::DRAIN_S } else { (1.0 + 0.25 * self.speed().abs().min(4.0)) / Rover::DRY_S };
            self.damp = (self.damp - dt * pace * (1.0 - 0.5 * rain)).max(0.0);
            if self.damp <= Rover::WAKES {
                self.flooded = false;
            }
        }
    }

    /// Move under all of that and its own weight. It turns about the balance
    /// point, and its weight acts through that.
    pub(super) fn integrate(&mut self, sum: Forces, dt: f32) {
        let RoverSpec { mass, balance, .. } = self.spec;
        let inertia = self.spec.inertia();
        let air = -self.vel * self.vel.length() * 0.12;
        let offset = self.rot * balance;
        let torque = sum.torque - offset.cross(sum.force + air);
        self.vel += self.ang.cross(offset) + ((sum.force + air) / mass - Vec3::Y * GRAVITY) * dt;
        self.ang += self.turned_by(torque) * dt;
        // What a spinning thing does to its own spin, taken from the end of
        // the step. Taken from the start it gains on itself, and a long
        // tumble down a mountain ends in numbers no save can hold.
        let m = Mat3::from_quat(self.rot);
        let w = m.transpose() * self.ang;
        let turning = inertia * w;
        let across = |v: Vec3| Mat3::from_cols(Vec3::new(0.0, v.z, -v.y), Vec3::new(-v.z, 0.0, v.x), Vec3::new(v.y, -v.x, 0.0));
        let held = Mat3::from_diagonal(inertia);
        let slope = held + (across(w) * held - across(turning)) * dt;
        self.ang = m * (w - slope.inverse() * (w.cross(turning) * dt));
        self.ang *= 1.0 - 0.15 * dt;
        let spin = self.ang.length();
        if spin > 1e-6 {
            self.rot = (Quat::from_axis_angle(self.ang / spin, spin * dt) * self.rot).normalize();
        }
        let moved = self.rot * balance;
        self.pos += self.vel * dt + (offset - moved);
        self.vel -= self.ang.cross(moved);
    }
}

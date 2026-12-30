// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Things that are round. A box rests on its corners; a ball touches the
//! world at one place, wherever that is, and goes on from there. Spin comes
//! from the rubbing at that place and is lost to the grass, so a ball runs
//! a long way on tar, not far on turf, and downhill on either if it is
//! steep enough. It bounces off whatever it meets, a rover included.

use super::{Bearing, Item, Solid, rover_solids};
use crate::rover::{GRAVITY, Rover};
use crate::world::{Surface, World};
use glam::Vec3;

/// How stiff a blown-up bladder is, per kg of it. The softer it is the
/// longer it stays on a boot.
const STIFF: f32 = 12_000.0;
/// What a bounce loses, on something hard and in the grass.
const LIVELY: f32 = 32.0;
const DULL: f32 = 62.0;
/// Turf gives under a football and holds it back more than it does a wheel.
/// Under something bigger the same tussocks matter less.
const DRAG: f32 = 1.75;
const FOOTBALL: f32 = 0.11;
/// Wider than this and a ball takes in more ground than one spot, m.
const WIDE: f32 = 0.4;

/// One place a ball is touching something: where, the way out of that
/// something, and how far in it is.
type Touch = (Vec3, Vec3, f32);

impl Solid {
    /// Where a ball meets this box, if it does.
    fn meets(&self, centre: Vec3, radius: f32) -> Option<Touch> {
        if self.half.min_element() <= 0.0 {
            return None;
        }
        let q = self.rot.inverse() * (centre - self.centre);
        let near = q.clamp(-self.half, self.half);
        let off = q - near;
        let far = off.length();
        if far > 1e-5 {
            return (far < radius).then(|| (self.centre + self.rot * near, self.rot * (off / far), radius - far));
        }
        // Its middle is inside: out by the nearest face.
        self.hit(centre, 0.0, centre).map(|(n, depth)| (centre + n * depth, n, depth + radius))
    }
}

/// Where a ball meets a wheel, which is round one way and flat the other.
fn tread(hub: Vec3, axle: Vec3, wheel: f32, half: f32, centre: Vec3, radius: f32) -> Option<Touch> {
    let d = centre - hub;
    let side = d.dot(axle);
    let out = d - axle * side;
    let near = hub + axle * side.clamp(-half, half) + out.clamp_length_max(wheel);
    let off = centre - near;
    let far = off.length();
    let n = if far > 1e-5 { off / far } else { out.normalize_or(Vec3::Y) };
    (far < radius).then_some((near, n, radius - far))
}

/// What a big ball lies on: the bit of ground that comes nearest its middle,
/// wherever under it that is. The slope of one tussock says nothing to it.
fn lies_on(world: &World, c: Vec3, radius: f32) -> (Vec3, f32) {
    let ring = |far: f32, turn: f32| (0..8).map(move |k| glam::Vec2::from_angle((k as f32 + turn) * std::f32::consts::FRAC_PI_4) * far * radius);
    let under = |by: glam::Vec2| c - Vec3::new(c.x + by.x, world.height(c.x + by.x, c.z + by.y), c.z + by.y);
    let near = std::iter::once(glam::Vec2::ZERO).chain(ring(0.3, 0.0)).chain(ring(0.6, 0.5)).chain(ring(0.88, 0.0)).map(under);
    let up = near.min_by(|a, b| a.y.signum().total_cmp(&b.y.signum()).then(a.length_squared().total_cmp(&b.length_squared()))).expect("the ground is somewhere");
    // Sunk past its middle it comes straight up.
    if up.y <= 0.0 { (Vec3::Y, radius - up.y) } else { (up.normalize(), radius - up.length()) }
}

/// Push a ball out of what it is touching and rub it along the surface.
/// `rel` is how fast its skin is moving past, `mass` what has to be moved.
/// Rubbing never does more in a step than stop the slip.
fn bounce(mass: f32, stiff: f32, damp: f32, mu: f32, (_, n, depth): Touch, rel: Vec3, dt: f32) -> Vec3 {
    let vn = rel.dot(n);
    let load = (mass * (stiff * depth - damp * vn)).max(0.0);
    let slip = rel - n * vn;
    n * load - slip * (mu * load / slip.length().max(1e-4)).min(0.35 * mass / dt)
}

/// Everything that pushes on a ball but the other loose things. What it
/// does to a rover is handed to that rover.
pub(super) fn forces(it: &mut Item, radius: f32, world: &World, rovers: &mut [&mut Rover], dt: f32) {
    let (m, c) = (it.mass, it.pos);
    // A big one gives further for the same knock, and comes back slower.
    let give = if radius > WIDE { (FOOTBALL / radius).sqrt() } else { 1.0 };
    let stiff = STIFF * give * give;
    it.force += Vec3::NEG_Y * m * GRAVITY;
    let ground = world.ground(c.x, c.z);
    let (n, depth) = if radius > WIDE {
        lies_on(world, c, radius)
    } else {
        let n = world.normal(c.x, c.z);
        // Down a slope the ground is nearer than straight down.
        (n, radius - (c.y - ground.height) * n.y)
    };
    if depth > 0.0 {
        let soft = !matches!(ground.surface, Surface::Asphalt | Surface::Rock | Surface::Deck);
        let touch = (c - n * (radius - depth), n, depth);
        let f = bounce(m, stiff, if soft { DULL } else { LIVELY } * give, ground.surface.grip(), touch, it.point_vel(touch.0), dt);
        it.shove_quietly(touch.0, f);
        // Rolling is held back by the grass, and stopped by it.
        let spin = it.ang.length();
        if spin > 1e-4 {
            let hold = DRAG * (FOOTBALL / radius).sqrt().min(1.0) * ground.surface.rolling() * f.dot(n) * radius;
            it.torque -= it.ang * (hold / spin).min(0.9 * it.inertia().x / dt);
        }
    }
    if let Some(level) = ground.water {
        let under = ((level - c.y + radius) / (radius * 2.0)).clamp(0.0, 1.0);
        let volume = 4.19 * radius.powi(3);
        it.force += Vec3::Y * (1000.0 * GRAVITY * volume * under).min(4.0 * m * GRAVITY) - it.vel * (m * 3.0 * under);
    }
    let mut wall = Vec3::ZERO;
    for ob in world.solids_near(c.x, c.z) {
        let (gap, n) = crate::touch::outside(ob, c);
        if gap < radius {
            let touch = (c - n * gap.max(0.0), n, (radius - gap).min(2.0 * radius));
            let f = bounce(m, stiff, LIVELY * give, 0.5, touch, it.point_vel(touch.0), dt);
            wall += n * f.dot(n);
            it.shove_quietly(touch.0, f);
        }
    }
    for rover in rovers {
        if c.distance(rover.pos) > rover.spec.reach() + 0.35 + radius {
            continue;
        }
        let solids = rover_solids(rover).into_iter().filter_map(|s| s.meets(c, radius));
        let wheels = (0..rover.wheels.len()).filter_map(|i| {
            let (fit, wheel) = (&rover.spec.wheels[i], &rover.wheels[i]);
            let hub = rover.pos + rover.rot * (fit.attach - Vec3::Y * (rover.spec.strut - wheel.compression));
            let axle = rover.rot * (glam::Quat::from_rotation_y(-wheel.steer) * Vec3::X);
            tread(hub, axle, rover.spec.wheel_radius, rover.spec.tyre_half(), c, radius)
        });
        let mut bearing = Bearing::default();
        let touches: Vec<_> = solids.chain(wheels).collect();
        // Something as heavy as the rover gives way to it no more than it
        // gives way itself, and a wide one leans on it in several places.
        let m = m * rover.spec.mass / (m + rover.spec.mass) / (touches.len().max(1) as f32).sqrt();
        for touch in touches {
            let rel = it.point_vel(touch.0) - rover.point_vel(touch.0);
            let f = bounce(m, stiff, LIVELY * give, 0.6, touch, rel, dt);
            bearing.record(touch.0 - c, -touch.1, f.dot(touch.1));
            it.shove_quietly(touch.0, f);
            rover.shove(touch.0, -f);
        }
        bearing.brace(rover, c, wall, dt);
    }
}

/// A ball against another loose thing: a crate or another ball.
pub(super) fn against(ball: &mut Item, radius: f32, other: &mut Item, dt: f32) {
    let m = ball.mass.min(other.mass);
    let collide = |ball: &mut Item, other: &mut Item, touch: Touch| {
        let rel = ball.point_vel(touch.0) - other.point_vel(touch.0);
        let f = bounce(m, STIFF, LIVELY, 0.5, touch, rel, dt);
        ball.shove(touch.0, f);
        other.shove(touch.0, -f);
    };
    let delta = ball.pos - other.pos;
    let distance = delta.length();
    if let Some(r) = other.kind.round() {
        // A rolling ball has no corners. Neither its orientation nor
        // which ball came first in the list should steer a collision.
        let depth = radius + r - distance;
        if depth > 0.0 {
            let n = delta.normalize_or(Vec3::X);
            let p = other.pos + n * (r - depth * 0.5);
            collide(ball, other, (p, n, depth));
        }
        return;
    }
    if distance > radius + other.half.length() + crate::wagon::BOARD_H {
        return;
    }
    let body = Solid { centre: other.pos, rot: other.rot, half: other.half, rail: None };
    let boards = crate::wagon::boards(other).into_iter().flatten();
    for solid in boards.chain([body]) {
        if let Some(touch) = solid.meets(ball.pos, radius) {
            collide(ball, other, touch);
        }
    }
}

impl Item {
    /// Push on it without that counting as being disturbed: ground under a
    /// ball at rest is no reason to stay awake.
    fn shove_quietly(&mut self, p: Vec3, force: Vec3) {
        self.force += force;
        self.torque += (p - self.pos).cross(force);
    }

    /// A boot, or the end of a nose, sends it off: its new speed, rolling
    /// the way it goes.
    pub fn kick(&mut self, vel: Vec3) {
        self.vel = vel;
        self.ang = Vec3::Y.cross(vel) / self.half.y;
        self.wake();
    }
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Estimate the first contact of a throw. Nothing here steers the real load.
use super::{Item, integrate};
use crate::{chompy::{self, Task, ROCK, OUTWARD, RETURN}, game::Game, rover::{STEP, GRAVITY}, world::World};
use glam::Vec3;

/// During the windup, aim for a release this far into the outward stroke.
const LEAD: f32 = 0.105;

pub struct Throw {
    pub path: Vec<Vec3>,
    pub contact: Option<(Vec3, Vec3)>,
    /// Seconds until the suggested release. Zero means the guide is live.
    pub wait: f32,
}

impl Game {
    pub fn throw_guide(&self) -> Option<Throw> {
        let Task::Swing(_) = self.arm.chompy.task else { return None };
        let mut load = self.items.get(self.arm.held?.item)?.clone();
        let phase = self.arm.chompy.since.rem_euclid(ROCK);
        if phase >= RETURN * ROCK { return None; }
        let wait = (OUTWARD * ROCK + LEAD - phase).max(0.);
        // At full stretch the load has all but stopped. Don't invite
        // the driver to throw when letting go would just drop it.
        if wait == 0. && load.vel.distance(self.rover.point_vel(load.pos)) < 0.8 {
            return None;
        }
        if wait > 0. {
            // Rehearse just the arm and its load, coasting at the current
            // velocity. Don't step the island or copy its other cargo.
            let mut arm = self.arm.clone();
            arm.held.as_mut()?.item = 0;
            let mut rover = self.rover.clone();
            let items = std::slice::from_mut(&mut load);
            for _ in 0..(wait / STEP).round() as usize {
                chompy::step(&mut arm, &self.world, &rover, items, STEP);
                if arm.chompy.since == 0. || !matches!(arm.chompy.task, Task::Swing(_)) { return None; }
                arm.drive(&self.world, &rover, items[0].unwieldy(), STEP);
                items[0].force = Vec3::NEG_Y * items[0].mass * GRAVITY;
                arm.hold(&self.world, &mut rover, items, STEP);
                arm.held?;
                rover.pos += rover.vel * STEP;
                integrate(items, STEP);
            }
        }
        Some(flight(&self.world, load, wait))
    }
}

fn flight(world: &World, mut load: Item, wait: f32) -> Throw {
    let mut path = vec![load.pos];
    // Use the same drag, spin and gravity as loose cargo. Probe a few
    // times per dot, more often on fast passes through thin scenery.
    for frame in 1..=480 {
        load.force = Vec3::NEG_Y * load.mass * GRAVITY;
        integrate(std::slice::from_mut(&mut load), STEP);
        if frame % 4 != 0 && load.vel.length_squared() < 36. { continue; }
        if let Some(contact) = hit(world, &load) {
            return Throw { path, contact: Some(contact), wait };
        }
        if frame % 12 == 0 { path.push(load.pos); }
    }
    Throw { path, contact: None, wait }
}

fn hit(world: &World, load: &Item) -> Option<(Vec3, Vec3)> {
    let p = load.pos;
    let extent = |normal: Vec3| load.round().unwrap_or_else(|| {
        load.half.dot((load.rot.inverse() * normal).abs())
    });
    for ob in world.solids_near(p.x, p.z) {
        let (gap, n) = crate::touch::outside(ob, p);
        if gap <= extent(n) { return Some((p - n * gap, n)); }
    }
    let ground = world.ground(p.x, p.z);
    if let Some(level) = ground.water && p.y - extent(Vec3::Y) <= level {
        return Some((p.with_y(level), Vec3::Y));
    }
    let above = p.y - ground.height;
    if above <= load.half.length() * 1.5 {
        let n = world.normal(p.x, p.z);
        if above * n.y <= extent(n) { return Some((p - n * (above * n.y), n)); }
    }
    None
}

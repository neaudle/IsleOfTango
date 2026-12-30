// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Chompy with a hold on the island itself. The claw goes to one place in the
//! world and stays there, and the arm moves the rover instead: up off its side
//! (`Task::Brace`), or along the ground, one reach after another
//! (`Task::Haul`). Nothing else rights a rover but a neighbour or a tow.
//!
//! The force is the arm's own, so its reach and strength decide what it can
//! do, and all of it goes through the claw. Another way of using a hold is a
//! `Task` with a place to take it and a force in `pull`.

use crate::arm::Arm;
use crate::chompy::Task;
use crate::rover::Rover;
use crate::touch::outside;
use crate::world::{Surface, World};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};

/// The middle of the claw is this far off whatever it presses on or grips, m.
const OFF: f32 = 0.03;
/// It is there when it is this near, m, and has lost it when it is this far off.
const THERE: f32 = 0.05;
const LOST: f32 = 0.16;
/// Longer than this getting there and it was no good, s.
const REACHES: f32 = 0.9;
/// Longer than this pushing from one place and another is better, s.
const STALLS: f32 = 1.0;
/// How long it takes to put its weight on, s.
const LEANS: f32 = 0.1;
/// How fast it turns the rover over, rad/s, and hauls it along, m/s.
const TURNS: f32 = 2.9;
const HAULS: f32 = 1.3;
/// What a clawful of ground takes before it tears out, N.
const TURF: f32 = 150.0;
/// Drawn in to this, it reaches out again, m.
const DRAWN: f32 = 0.33;

/// Where the claw has hold, or is going to take it.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Plant {
    pub at: Vec3,
    /// Something standing there, and not the ground.
    pub solid: bool,
    /// It has got there.
    pub firm: bool,
    /// Seconds since it set out, or since it got there.
    since: f32,
}

impl Rover {
    /// Lying on something that is not its wheels.
    pub fn toppled(&self) -> bool {
        self.scraping && self.off_its_wheels()
    }

    /// The same, or part of the way back up from it.
    pub(crate) fn off_its_wheels(&self) -> bool {
        self.up().y < 0.8 && self.grounded_wheels() <= 2
    }
}

/// The level way the lid faces, which is the side to push up from. On its back
/// either side will do.
fn lid_faces(rover: &Rover) -> Vec2 {
    let (flat, side) = (rover.up().xz(), (rover.rot * Vec3::X).xz().normalize_or(Vec2::X));
    if flat.length() > 0.3 { flat.normalize() } else { side * if flat.dot(side) < 0.0 { -1.0 } else { 1.0 } }
}

/// What stands at a point, if anything does.
fn stands(world: &World, p: Vec3) -> bool {
    world.solids_near(p.x, p.z).any(|ob| outside(ob, p).0 < 0.02)
}

/// Where to push the ground away from: as far out on the lid's side as it can.
fn brace_at(arm: &Arm, world: &World, rover: &Rover) -> Option<Plant> {
    let shoulder = rover.pos + rover.rot * arm.spec.base;
    let h = lid_faces(rover);
    let along = rover.forward().xz().normalize_or(h.perp());
    // How it will lie further on in the roll, going over its far edge. The boom
    // is only so long and cannot pass straight overhead, so the best place is
    // one it can keep to all the way.
    let axis = Vec3::new(h.x, 0.0, h.y).cross(Vec3::Y);
    let edge = rover.pos.xz() - h * rover.spec.body_half.x;
    let edge = Vec3::new(edge.x, world.height(edge.x, edge.y), edge.y);
    let left = rover.up().y.clamp(-1.0, 1.0).acos() - 0.7;
    let later: Vec<Rover> = (1..=5)
        .map(|k| k as f32 * 0.4)
        .filter(|by| *by < left)
        .map(|by| {
            let turn = Quat::from_axis_angle(axis, by);
            Rover { pos: edge + turn * (rover.pos - edge), rot: turn * rover.rot, ..rover.clone() }
        })
        .collect();
    let ways = [0.22, -0.22, 0.35, -0.35, 0.0].into_iter().flat_map(|by| (1..=8).map(move |k| (by, k as f32 * 0.1)));
    ways.filter_map(|(by, far)| {
        let at = shoulder.xz() + h * far + along * by;
        let at = Vec3::new(at.x, world.height(at.x, at.y) + OFF, at.y);
        let good = arm.solve(rover, at).is_some() && !stands(world, at);
        // Far out it has the leverage, but not the strength.
        let worth = (at - rover.pos).xz().dot(h) * most(arm, rover, at, Vec3::Y);
        let kept = later.iter().take_while(|r| arm.solve(r, at).is_some()).count();
        good.then_some((at, worth * (1.0 + 2.0 * kept as f32)))
    })
    .max_by(|a, b| a.1.total_cmp(&b.1))
    .map(|(at, _)| Plant { at, solid: false, firm: false, since: 0.0 })
}

/// Where to get a grip, that way from the shoulder: the first solid thing, or
/// else the ground as far out as it can. There is no biting into paving.
fn haul_at(arm: &Arm, world: &World, rover: &Rover, bearing: f32) -> Option<Plant> {
    let shoulder = rover.pos + rover.rot * arm.spec.base;
    let way = way(bearing);
    let mut last = None;
    for k in 8..=20 {
        let flat = shoulder + way * (k as f32 * 0.05);
        let ground = world.ground(flat.x, flat.z);
        let low = flat.with_y(ground.height + OFF);
        for high in [low + Vec3::Y * 0.12, low] {
            if stands(world, high) {
                // The near face of it.
                let at = high - way * 0.05;
                return arm.solve(rover, at).map(|_| Plant { at, solid: true, firm: false, since: 0.0 });
            }
        }
        let bites = !matches!(ground.surface, Surface::Asphalt | Surface::Deck) && ground.water.is_none();
        if k >= 10 && bites && arm.solve(rover, low).is_some() {
            last = Some(Plant { at: low, solid: false, firm: false, since: 0.0 });
        }
    }
    last
}

/// The most the arm can push or pull along `way` with the claw there, N: all
/// its strength straight along the boom, and what the shoulder can bear across it.
fn most(arm: &Arm, rover: &Rover, at: Vec3, way: Vec3) -> f32 {
    let across = (at - rover.pos - rover.rot * arm.spec.base).cross(way).length();
    arm.spec.strength.min(arm.spec.torque / across.max(0.05))
}

/// Aim the joints to take a hold, or to keep one while the rover moves about it.
/// False when there is none to be had.
pub(crate) fn step(arm: &mut Arm, world: &World, rover: &Rover, dt: f32) -> bool {
    let shoulder = rover.pos + rover.rot * arm.spec.base;
    let hauling = matches!(arm.chompy.task, Task::Haul(_));
    let spent = |p: &Plant| p.firm && if hauling { p.at.distance(shoulder) < DRAWN } else { p.since > STALLS };
    let kept = arm.plant.filter(|p| !spent(p) && arm.solve(rover, p.at).is_some() && !(p.firm && !arm.at(rover, p.at, LOST)));
    let next = kept.or_else(|| match arm.chompy.task {
        Task::Haul(bearing) => haul_at(arm, world, rover, bearing),
        _ => brace_at(arm, world, rover),
    });
    arm.plant = next;
    let Some(mut p) = next else { return false };
    let Some((swing, elev, len)) = arm.solve(rover, p.at) else { return false };
    p.since += dt;
    if !p.firm && arm.at(rover, p.at, THERE) {
        (p.firm, p.since) = (true, 0.0);
    }
    arm.plant = Some(p);
    arm.aim(swing, elev);
    (arm.want_len, arm.want_bow, arm.want_wrist) = (len, [0.0; 2], arm.wrist);
    arm.mouth = if p.firm { 0.02 } else { arm.spec.jaw * 0.6 };
    p.firm || p.since < REACHES
}

/// Put the arm's strength through a hold it has. How much of it that takes, 0..1.
pub(crate) fn pull(arm: &Arm, rover: &mut Rover) -> f32 {
    let Some(p) = arm.plant.filter(|p| p.firm) else { return 0.0 };
    let ease = (p.since / LEANS).min(1.0);
    if let Task::Haul(_) = arm.chompy.task {
        let way = (p.at - rover.pos - rover.rot * arm.spec.base).normalize_or_zero();
        let most = if p.solid { arm.spec.strength } else { arm.spec.strength.min(TURF) };
        let share = ((HAULS - rover.vel.dot(way)) / 0.3).clamp(0.0, 1.0) * ease;
        rover.shove(p.at, way * most * share);
        rover.hauled = true;
        return most * share / arm.spec.strength;
    }
    let h = lid_faces(rover);
    let axis = Vec3::new(h.x, 0.0, h.y).cross(Vec3::Y);
    // Near the top it only has to be let down.
    let want = if rover.up().y < 0.55 { TURNS } else { 0.5 * TURNS };
    let share = ((want - rover.ang.dot(axis)) / 0.6).clamp(0.0, 1.0) * ease;
    let load = most(arm, rover, p.at, Vec3::Y) * share;
    let slides = rover.vel.with_y(0.0) * -60.0;
    rover.shove(p.at, Vec3::Y * load + slides.clamp_length_max(0.6 * load));
    share
}

/// The way a bearing points.
pub(crate) fn way(bearing: f32) -> Vec3 {
    Quat::from_rotation_y(-bearing) * Vec3::NEG_Z
}

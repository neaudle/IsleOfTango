// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Chompy with a hold on the island. The claw goes to one place in the world and
//! stays there, and the arm moves the rover instead: up off its side
//! (`Task::Brace`), or along, a bite at a time (`Task::Haul`). Nothing else
//! rights a rover but a neighbour or a tow.
//!
//! The force is the arm's own, so its reach and strength decide what it can
//! do, and all of it goes through the claw.

use crate::arm::Arm;
use crate::rover::Rover;
use crate::touch::outside;
use crate::world::{Look, Obstacle, Surface, World};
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
/// How fast it turns the rover over, rad/s.
const TURNS: f32 = 2.9;

/// How fast he hauls the rover along, m/s.
const HAULS: f32 = 0.85;
/// The least of a stroke worth taking a bite for, m, and the longest he spends on one, s.
const STROKE: f32 = 0.16;
const TIRES: f32 = 2.5;
/// How near a bite the shoulder is drawn before he takes the next, m.
const NEAR: f32 = 0.14;
/// He lifts his head this far over the ground on the way to the next, m.
const STEPS: f32 = 0.12;
/// A bite that will not bear what is asked of it tears along this fast at the worst, m/s.
const TEARS: f32 = 0.5;

/// Where the claw has hold, or is going to take it.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Plant {
    pub at: Vec3,
    /// It has got there.
    pub firm: bool,
    /// Seconds since it set out, or since it got there.
    since: f32,
    /// What it will bear along the ground before it tears, N, which way the
    /// rover is to go by it (nowhere, if it is only to be righted), and whether
    /// that is away from it.
    #[serde(default)]
    bears: f32,
    #[serde(default)]
    way: Vec3,
    #[serde(default)]
    shoves: bool,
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
    .map(|(at, _)| Plant { at, firm: false, since: 0.0, bears: 0.0, way: Vec3::ZERO, shoves: false })
}

/// The most the arm can push along `way` with the claw there, N: all
/// its strength straight along the boom, and what the shoulder can bear across it.
fn most(arm: &Arm, rover: &Rover, at: Vec3, way: Vec3) -> f32 {
    let across = (at - rover.pos - rover.rot * arm.spec.base).cross(way).length();
    arm.spec.strength.min(arm.spec.torque / across.max(0.05))
}

/// Aim the joints to take a hold, or to keep one while the rover moves about it.
/// False when there is none to be had.
pub(crate) fn step(arm: &mut Arm, world: &World, rover: &Rover, dt: f32) -> bool {
    let spent = |p: &Plant| p.firm && p.since > STALLS;
    let kept = arm.plant.filter(|p| !spent(p) && arm.solve(rover, p.at).is_some() && !(p.firm && !arm.at(rover, p.at, LOST)));
    let next = kept.or_else(|| brace_at(arm, world, rover));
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
    if p.way != Vec3::ZERO {
        return drag(arm, rover, &p, ease);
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

/// What a bite of open ground will bear, N.
fn earth(surface: Surface) -> f32 {
    match surface {
        // Nothing to get his teeth into.
        Surface::Asphalt | Surface::Deck => 0.0,
        Surface::Grass | Surface::Dirt => 150.0,
        Surface::Rock => 110.0,
        Surface::Gravel => 95.0,
        Surface::Mud | Surface::Snow => 75.0,
        Surface::Sand | Surface::Water => 60.0,
    }
}

/// And a bite of something standing on it, at `p` on its outside.
fn thing(arm: &Arm, ob: &Obstacle, p: Vec3, shoves: bool) -> f32 {
    let (all, n) = (arm.spec.strength, outside(ob, p).1);
    // His jaws go round a post, a trunk or a rail, and hook over an edge.
    let round = ob.half.x.min(ob.half.z) * 2.0 < arm.spec.jaw;
    let edge = ob.centre.y + ob.half.y - p.y < 0.12 && n.y < 0.5;
    match ob.look {
        _ if round || edge || (shoves && n.y < 0.5) => all,
        Look::Rock => 120.0,
        // Off the flat of a wall or a floor they only slide.
        _ => 0.0,
    }
}

/// The first thing he would meet reaching out this way: where, and what a bite of it bears.
fn first(arm: &Arm, world: &World, rover: &Rover, near: &[&Obstacle], (swing, elev): (f32, f32), shoves: bool) -> Option<(Vec3, f32)> {
    let out = Quat::from_rotation_y(-swing) * Vec3::new(0.0, elev.sin(), -elev.cos());
    let from = arm.spec.base - Vec3::Y * arm.spec.drop;
    let (c, h) = rover.spec.hull();
    let mut len = arm.spec.min_len;
    while len < arm.spec.max_len - 0.02 {
        let q = from + out * len;
        let own = (q - c).abs().cmplt(h + 0.03).all() || (0..rover.wheels.len()).any(|i| rover.hub_local(i).distance(q) < rover.spec.wheels[i].radius() + 0.05);
        if own {
            return None;
        }
        let p = rover.pos + rover.rot * q;
        if let Some(ob) = near.iter().find(|ob| outside(ob, p).0 < OFF) {
            return Some((p, thing(arm, ob, p, shoves)));
        }
        let ground = world.height(p.x, p.z);
        if p.y - ground < OFF {
            let at = p.with_y(ground + OFF);
            return arm.solve(rover, at).map(|_| (at, earth(world.ground(p.x, p.z).surface)));
        }
        len += 0.05;
    }
    None
}

/// Where the shoulder is.
fn shoulder(arm: &Arm, rover: &Rover) -> Vec3 {
    rover.pos + rover.rot * arm.spec.base
}

/// Which way the arm drives the rover from a bite: level with it, and up or down to
/// where it would stand beside it.
fn heave(arm: &Arm, rover: &Rover, p: &Plant) -> Vec3 {
    if p.shoves {
        let up = rover.up();
        return (p.way - up * p.way.dot(up)).normalize_or(p.way);
    }
    let stands = rover.spec.ride_height() + arm.spec.base.y;
    (p.at + rover.up() * stands - shoulder(arm, rover)).normalize_or(p.way)
}

/// How much further a bite can take the rover, m.
fn left(arm: &Arm, rover: &Rover, p: &Plant) -> f32 {
    let along = (p.at - shoulder(arm, rover)).dot(p.way);
    if p.shoves { arm.spec.max_len * 0.93 + along } else { along - NEAR }
}

/// The best bite there is for going `way`.
fn bite(arm: &Arm, world: &World, rover: &Rover, way: Vec3) -> Option<Plant> {
    let near: Vec<&Obstacle> = world.solids_near(rover.pos.x, rover.pos.z).filter(|ob| outside(ob, rover.pos).0 < 1.6).collect();
    let local = rover.rot.inverse() * way;
    let ahead = local.x.atan2(-local.z);
    let mut best: Option<(f32, Plant)> = None;
    for shoves in [false, true] {
        let straight = ahead + if shoves { std::f32::consts::PI } else { 0.0 };
        for aside in [0.0, 0.2, -0.2, 0.45, -0.45, 0.75, -0.75f32] {
            for k in 0..9 {
                let elev = -1.1 + k as f32 * 0.17;
                let Some((at, bears)) = first(arm, world, rover, &near, (straight + aside, elev), shoves) else { continue };
                let p = Plant { at, firm: false, since: 0.0, bears, way, shoves };
                let goes = left(arm, rover, &p);
                if bears == 0.0 || goes < STROKE {
                    continue;
                }
                let worth = goes * bears.min(most(arm, rover, at, heave(arm, rover, &p))) * (1.0 - 0.4 * aside.abs());
                if best.as_ref().is_none_or(|b| worth > b.0) {
                    best = Some((worth, p));
                }
            }
        }
    }
    best.map(|b| b.1)
}

/// How hauling the rover along is going.
#[derive(PartialEq, Clone, Copy, Debug)]
pub(crate) enum Haul {
    Going,
    /// The rover is as far along as that bite would take it.
    Made,
    /// There is nothing here to sink his teeth into.
    Nothing,
}

/// Aim the joints to haul the rover along `way`, which is level.
pub(crate) fn haul(arm: &mut Arm, world: &World, rover: &Rover, way: Vec3, dt: f32) -> Haul {
    if let Some(p) = arm.plant {
        let slipped = p.firm && !arm.at(rover, p.at, LOST);
        let late = p.since > if p.firm { TIRES } else { REACHES };
        if slipped || late || left(arm, rover, &p) <= 0.0 || arm.solve(rover, p.at).is_none() {
            arm.plant = None;
            return Haul::Made;
        }
    } else {
        arm.plant = bite(arm, world, rover, way);
    }
    let Some(mut p) = arm.plant else { return Haul::Nothing };
    p.since += dt;
    if p.firm {
        // More than it will bear, and it tears towards him.
        let heave = heave(arm, rover, &p);
        let over = (most(arm, rover, p.at, heave) * arm.strain / p.bears - 1.0).clamp(0.0, 1.0);
        if over > 0.0 {
            let along = p.at - heave.with_y(0.0) * (TEARS * over * dt);
            // Along the ground, whatever that does.
            p.at = along + Vec3::Y * (world.height(along.x, along.z) - world.height(p.at.x, p.at.z));
        }
    } else if arm.at(rover, p.at, THERE + (rover.vel.length() * 0.06).min(0.08)) {
        // Going by, he snaps at it.
        (p.firm, p.since) = (true, 0.0);
    }
    arm.plant = Some(p);
    // Head up over the ground, and down on to it.
    let off = (arm.grip(rover) - p.at).xz().length();
    let over = if p.firm { 0.0 } else { STEPS * ((off - 0.06) / 0.15).clamp(0.0, 1.0) };
    let Some((swing, elev, len)) = arm.solve(rover, p.at + Vec3::Y * over).or_else(|| arm.solve(rover, p.at)) else { return Haul::Going };
    arm.aim(swing, elev);
    (arm.want_len, arm.want_bow, arm.want_wrist) = (len, [0.0; 2], arm.wrist);
    arm.mouth = if p.firm { 0.02 } else { arm.spec.jaw * 0.7 };
    Haul::Going
}

/// Haul on a bite. How much of his strength that would take, 0..1.
fn drag(arm: &Arm, rover: &mut Rover, p: &Plant, ease: f32) -> f32 {
    let way = heave(arm, rover, p);
    let share = ((HAULS - rover.point_vel(shoulder(arm, rover)).dot(way)) / 0.35).clamp(0.0, 1.0) * ease;
    let load = (most(arm, rover, p.at, way) * share).min(p.bears);
    rover.shove(p.at, way * load);
    // With nobody on the pedal the wheels go round by themselves.
    rover.hauled |= rover.throttle.abs() < 0.02;
    share
}

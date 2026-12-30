// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Chompy: the arm minding itself. The driver says which thing, or where to
//! put it, and the head darts out, takes hold and draws back in one go.
//!
//! It works the same joints as a driver does by hand (`arm.rs`), only faster,
//! so weight, reach, balance and what the claw can hold are the arm's own. One
//! segment of the boom can bend, enough to get round a post. While Chompy
//! is minding it the whole boom is solid to the island, not just the claw.
//!
//! Nothing here is saved. A game opened with a load in the claw carries on
//! holding it.

use crate::arm::{APEX, Arm, ELEV_MAX, FLEX};
use crate::cargo::{self, Item, ItemKind, RAIL_H, Solid};
use crate::rover::Rover;
use crate::world::World;
use glam::{Quat, Vec3, Vec3Swizzles};
use std::f32::consts::{PI, TAU};

/// How far off things in the way are looked for, m.
const WARY: f32 = 1.5;
/// It gives up on what it cannot get to after this long, s.
const PATIENCE: f32 = 1.6;
/// One rock of a load being swung, there and back, s.
pub const ROCK: f32 = 1.15;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Task {
    /// Folded, looking about.
    #[default]
    Rest,
    /// Going out after this one.
    Fetch(usize),
    /// Drawing in with it.
    Draw,
    /// Holding it over the rack.
    Carry,
    /// Going to set it down, its grip on this point in the world.
    Lay(Vec3),
    /// Rocking it towards a bearing (clockwise from north), to be let go of.
    Swing(f32),
    /// Reaching for what it cannot have, and snapping at the air.
    Miss(Vec3),
    /// Holding the washer's wand, pointed at this in the world (`game/washer.rs`).
    Wield(Vec3),
    /// Going down to take something out of the tool bin (`game/bin.rs`).
    Reach(Vec3),
    /// Bringing that straight up, clear of the bin's sides.
    Lift(Vec3),
    /// Going to put what it has in the bin.
    Stow(Vec3),
    /// Hammering at this point, which faces that way (`game/hammer.rs`).
    Strike(Vec3, Vec3),
}

/// How a tool is held for a blow: where the beak goes, which way it faces
/// (clockwise from the rover's nose), and how far the handle is cocked forward
/// from hanging straight down, drawn back and as the head lands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stance {
    /// From what is being hit to the beak.
    pub grip: Vec3,
    pub yaw: f32,
    pub back: f32,
    pub lands: f32,
}

/// Where a tool is held, from its middle: near the end of the handle.
pub const HANDLE: Vec3 = Vec3::new(0.0, 0.13, 0.0);
/// From there down to the middle of the head, and from that to its face, m.
const SHAFT: f32 = 0.265;
const FACE: f32 = 0.05;
/// One blow and the drawing back for the next, s.
const BEAT: f32 = 0.52;
/// What share of that is drawing back.
const DRAWN: f32 = 0.6;
/// The head has landed if it is this close, m.
const LANDS: f32 = 0.085;

#[derive(Clone, Debug, Default)]
pub struct Chompy {
    /// It has the arm. Off, the arm waits for a hand as it always did.
    pub on: bool,
    pub task: Task,
    /// How long it has been at this, s.
    pub since: f32,
    /// Something worth looking at, in the world.
    pub notice: Option<Vec3>,
    /// The last thing asked of it could not be done.
    pub balked: bool,
    /// The driver has turned the load by hand: leave it as they have it.
    pub turned: bool,
    /// How it is standing to its hammering, and at what.
    stance: Option<(Vec3, Stance)>,
    /// How long it has been at this blow, s, once it is in place for it, and
    /// whether the head has landed.
    beat: Option<f32>,
    landed: bool,
}

impl Chompy {
    pub fn start(&mut self, task: Task) {
        (self.task, self.since, self.balked) = (task, 0.0, false);
        (self.stance, self.beat, self.landed) = (None, None, false);
    }

    /// On its way somewhere with a load.
    pub fn moving(&self) -> bool {
        matches!(self.task, Task::Draw | Task::Lay(_) | Task::Swing(_) | Task::Lift(_) | Task::Stow(_))
    }
}

/// What a step came to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Does {
    Nothing,
    Close,
    Open,
    /// Take hold of what is wanted out of the bin.
    Take,
    /// What came out of the bin is clear of it.
    Clear,
    /// Let go into the bin.
    Drop,
    /// The hammer has landed.
    Blow,
}

/// Why it cannot fetch something.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Balk {
    Far,
    Blocked,
    Wide,
    Heavy,
}

fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// Turn of the claw against the boom that best closes on this, once the boom
/// stands at `swing`. The narrow way across comes first, then the least
/// turning. None if no way round fits the jaws.
pub fn wrist_for(arm: &Arm, rover: &Rover, item: &Item, swing: f32) -> Option<f32> {
    let cost = |wrist: f32| {
        let across = item.rot.inverse() * (rover.rot * Quat::from_rotation_y(-swing - wrist) * Vec3::X);
        let width = item.width(across);
        (width <= arm.spec.jaw).then(|| width * 4.0 + wrap(wrist - arm.wrist).abs() * 0.1)
    };
    (0..48)
        .map(|k| k as f32 * PI / 24.0 - PI)
        .filter_map(|w| cost(w).map(|c| (w, c)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(w, _)| w)
}

/// Where on a thing the claw would close: the middle, or as near to it as the
/// boom draws in beside its own pedestal.
pub fn grip_on(arm: &Arm, rover: &Rover, item: &Item) -> Vec3 {
    let spec = &arm.spec;
    let pivot = rover.pos + rover.rot * (spec.base - Vec3::Y * spec.drop);
    let d = item.pos - pivot;
    if d.length() < spec.min_len {
        let edge = pivot + d.normalize_or_zero() * (spec.min_len + 0.004);
        let local = item.rot.inverse() * (edge - item.pos);
        let grip = item.pos + item.rot * local.clamp(-item.half, item.half);
        if arm.solve(rover, grip).is_some() {
            return grip;
        }
    }
    item.pos
}

/// Turn of the claw that has its load square with the rover once the boom
/// stands at `swing`: a long one lengthways, anything else the nearest way.
fn square(arm: &Arm, items: &[Item], swing: f32) -> Option<f32> {
    let held = arm.held.filter(|_| !arm.chompy.turned)?;
    let half = items.get(held.item)?.half;
    let rel = Quat::from_array(held.rel);
    // The two of its axes that lie flattest, the longer one first.
    let mut flat = [Vec3::X * half.x, Vec3::Y * half.y, Vec3::Z * half.z];
    flat.sort_by(|a, b| (rel * a.normalize()).y.abs().total_cmp(&(rel * b.normalize()).y.abs()));
    let (long, short) = if flat[0].length() >= flat[1].length() { (flat[0], flat[1]) } else { (flat[1], flat[0]) };
    let along = Quat::from_rotation_y(-swing - arm.wrist) * (rel * long);
    let step = if long.length() > short.length() * 1.3 { PI } else { PI * 0.5 };
    let off = (along.x.atan2(-along.z) + step * 0.5).rem_euclid(step) - step * 0.5;
    Some(arm.wrist - off)
}

/// Everything a boom reaching out could run into.
fn in_the_way(world: &World, rover: &Rover, items: &[Item], but: Option<usize>) -> Vec<Solid> {
    let near = |p: Vec3, r: f32| p.xz().distance(rover.pos.xz()) < WARY + r;
    let fixed = world
        .solids_near(rover.pos.x, rover.pos.z)
        .filter(|o| near(o.centre, o.half.xz().length()))
        .map(|o| Solid { centre: o.centre, rot: Quat::from_rotation_y(o.yaw), half: o.half, rail: None });
    let loose = items
        .iter()
        .enumerate()
        .filter(|(i, it)| Some(*i) != but && !it.carried && near(it.pos, 0.0) && it.half.max_element() > 0.08)
        // The boom goes over what is on the lid.
        .filter(|(_, it)| !rover.spec.over_lid(rover.rot.inverse() * (it.pos - rover.pos)))
        .map(|(_, it)| Solid { centre: it.pos, rot: it.rot, half: it.half, rail: None });
    fixed.chain(loose).collect()
}

/// The least bend that gets the boom to a pose with nothing in its way.
fn bend(arm: &Arm, rover: &Rover, pose: (f32, f32, f32)) -> Option<[f32; 2]> {
    // Round the side it is coming from, rather than sweeping across.
    let side = if wrap(pose.0 - arm.swing) > 0.0 { -1.0 } else { 1.0 };
    let (half, full) = (FLEX * 0.55 * side, FLEX * side);
    let ways = [[0.0, 0.0], [0.0, FLEX * 0.55], [half, 0.0], [full, 0.0], [0.0, FLEX], [-half, 0.0], [-full, 0.0]];
    ways.into_iter().find(|bow| !arm.boom_meets(rover, pose, *bow))
}

/// How much higher than a pose to point the boom so that it runs out to that
/// length with neither it nor the claw meeting anything.
fn climb(arm: &Arm, rover: &Rover, (swing, elev, len): (f32, f32, f32)) -> f32 {
    let clear = |rise: f32| {
        let steps = ((len - arm.len).abs() / 0.04).ceil().max(1.0);
        let room = if arm.held.is_some() { 0.08 } else { 0.03 };
        (0..=steps as usize).all(|k| {
            let out = arm.len + (len - arm.len) * k as f32 / steps;
            let pose = (swing, elev + rise, out);
            // The claw hangs under the end of the boom.
            let grip = rover.pos + rover.rot * (arm.along(pose, [0.0; 2], 1.0) - Vec3::Y * arm.spec.drop);
            !arm.boom_meets(rover, pose, [0.0; 2]) && !arm.wary.iter().any(|s| s.hit(grip, room, grip + Vec3::Y).is_some())
        })
    };
    (0..8).map(|k| k as f32 * 0.12).take_while(|r| elev + r <= ELEV_MAX).find(|r| clear(*r)).unwrap_or(0.0)
}

/// What would stop it getting its grip to a point in the world, if anything.
/// `but` is the thing it is going there for, or with.
pub fn cannot_reach(arm: &Arm, world: &World, rover: &Rover, items: &[Item], but: Option<usize>, target: Vec3) -> Option<Balk> {
    let Some(pose) = arm.solve(rover, target) else { return Some(Balk::Far) };
    let mut arm = arm.clone();
    arm.wary = in_the_way(world, rover, items, but);
    bend(&arm, rover, pose).is_none().then_some(Balk::Blocked)
}

/// What would stop it fetching this, if anything.
pub fn would_balk(arm: &Arm, world: &World, rover: &Rover, items: &[Item], i: usize) -> Option<Balk> {
    let it = &items[i];
    let at = grip_on(arm, rover, it);
    let Some((swing, _, _)) = arm.solve(rover, at) else { return Some(Balk::Far) };
    if wrist_for(arm, rover, it, swing).is_none() {
        return Some(Balk::Wide);
    }
    let out = (at - (rover.pos + rover.rot * arm.spec.base)).xz().length().max(0.05);
    if it.mass * 9.81 * 1.1 > (arm.spec.torque / out).min(arm.spec.strength) {
        return Some(Balk::Heavy);
    }
    cannot_reach(arm, world, rover, items, Some(i), at)
}

/// Head for a point: up over what is on the lid, round, then out and down on
/// to it. True once the grip is there, None if it is out of reach.
fn head_for(arm: &mut Arm, rover: &Rover, target: Vec3, wrist: Option<f32>, clear: f32, pounce: f32) -> Option<bool> {
    let mut goal = arm.solve(rover, target)?;
    let mut hover = arm.solve(rover, target + Vec3::Y * pounce).unwrap_or(goal);
    let mut bow = bend(arm, rover, goal).unwrap_or_default();
    if arm.held.is_some() && arm.bow[0].abs() > 0.02 {
        // Still hooked round something: straighten out beside it first.
        (arm.want_swing, arm.want_elev) = (arm.swing + arm.bow[0].signum() * 0.3, arm.elev);
        (arm.want_len, arm.want_bow) = (Some(arm.len), [0.0; 2]);
        return Some(false);
    }
    // Once above it there is only down.
    let off = arm.grip(rover) - target;
    let above = bow[0] == 0.0 && off.xz().length() < 0.16 && off.y > -0.02;
    if bow != [0.0; 2] && !above && hover.2 - arm.len > 0.04 {
        // Out past it on the one side, and only then in behind.
        for pose in [&mut goal, &mut hover] {
            pose.0 += bow[0].signum() * if bow[0] == 0.0 { 0.0 } else { 0.3 };
            pose.1 += if bow[1] > 0.0 { 0.25 } else { 0.0 };
        }
        bow = [0.0; 2];
    }
    let turn = wrap(goal.0 - arm.swing);
    if !above && turn.abs() < 0.3 && hover.2 - arm.len > 0.04 {
        // Something with an edge close by is gone over, not into.
        let rise = climb(arm, rover, hover);
        hover.1 = (hover.1 + rise).min(ELEV_MAX);
        if rise > 0.0 && arm.elev < hover.1 - 0.06 {
            hover.2 = arm.spec.min_len;
        }
    }
    let twist = wrist.map_or(0.0, |w| wrap(w - arm.wrist));
    let over = turn.abs() < 0.06 && (above || (hover.2 - arm.len).abs() < 0.05) && twist.abs() < 0.12;
    let (_, elev, len) = if over || arm.at(rover, target, pounce * 0.9) { goal } else { hover };
    // Round over the rack with the boom drawn in, rails and load cleared.
    let far = turn.abs() > 0.3;
    let len = if far { len.min(0.42) } else { len };
    let lift = (clear / arm.len.max(0.1)).min(0.95).asin();
    let mut lift = lift.max(elev);
    let mut len = len;
    let mut low = arm.elev < lift - 0.25;
    if far && arm.held.is_some() && arm.len - len > 0.04 {
        // Off whatever it stood on before it is drawn in.
        let rise = climb(arm, rover, (arm.swing, lift, len));
        lift = (lift + rise).min(ELEV_MAX);
        if rise > 0.0 && arm.elev < lift - 0.06 {
            (low, len) = (true, arm.len);
        }
    }
    arm.aim(goal.0, if far { lift } else { elev });
    if far && low {
        // Up first, or it drags the load through the rails.
        arm.want_swing = arm.swing;
    }
    arm.want_len = Some(len);
    arm.want_wrist = wrist.map(|_| arm.wrist + twist);
    arm.want_bow = if far { [0.0; 2] } else { bow };
    Some(arm.at(rover, target, 0.03) && twist.abs() < 0.15)
}

/// How it would hold a hammer to hit this point, on something that faces
/// `out`. `None` if it cannot get there. A wall is knocked at with the handle
/// hanging, anything else from above.
pub fn stance(arm: &Arm, world: &World, rover: &Rover, items: &[Item], at: Vec3, out: Vec3) -> Option<Stance> {
    let held = arm.held.map(|h| h.item);
    let back = rover.rot.inverse();
    let bearing = |v: Vec3| {
        let d = back * v;
        d.x.atan2(-d.z)
    };
    // Clear of its own hull, with room for the beak under the grip.
    let clear = |p: Vec3| {
        let (o, h) = (rover.spec.body_offset, rover.spec.body_half);
        let d = back * (p - rover.pos) - o;
        d.x.abs() > h.x + 0.05 || d.z.abs() > h.z + 0.05 || d.y > h.y + 0.06
    };
    let fits = |s: &Stance| clear(at + s.grip) && cannot_reach(arm, world, rover, items, held, at + s.grip).is_none();
    if out.y.abs() < 0.6 {
        let out = out.with_y(0.0).normalize_or(Vec3::Z);
        let hung = Stance { grip: Vec3::Y * SHAFT + out * FACE, yaw: bearing(-out), back: -1.25, lands: 0.0 };
        if fits(&hung) {
            return Some(hung);
        }
    }
    // Straight on past the end of the boom if it will go, else more and more
    // to one side of it.
    let shoulder = rover.pos + rover.rot * arm.spec.base;
    let ahead = bearing(at - shoulder);
    [0.0, 0.5, -0.5, 1.0, -1.0, 1.5, -1.5, 2.1, -2.1].into_iter().find_map(|turn| {
        let yaw = ahead + turn;
        let way = rover.rot * Vec3::new(yaw.sin(), 0.0, -yaw.cos());
        let over = Stance { grip: rover.up() * FACE - way * SHAFT, yaw, back: 2.5, lands: PI * 0.5 };
        fits(&over).then_some(over)
    })
}

/// One step of whatever it is doing. The joints move after this.
pub fn step(arm: &mut Arm, world: &World, rover: &Rover, items: &[Item], dt: f32) -> Does {
    if !arm.chompy.on || arm.foot.is_none() || arm.bite.is_some() || rover.tipped() || rover.flooded {
        if arm.quick {
            arm.hand_over();
        }
        return Does::Nothing;
    }
    arm.quick = true;
    arm.chompy.since += dt;
    // The load may be gone, or have come from somewhere else.
    let task = match (arm.chompy.task, arm.held) {
        (Task::Draw | Task::Carry | Task::Lay(_) | Task::Swing(_) | Task::Lift(_) | Task::Stow(_) | Task::Strike(..), None) => Task::Rest,
        (Task::Rest | Task::Fetch(_) | Task::Miss(_) | Task::Wield(_) | Task::Reach(_), Some(_)) => Task::Draw,
        (task, _) => task,
    };
    if task != arm.chompy.task {
        arm.chompy.start(task);
    }
    let since = arm.chompy.since;
    let held = arm.held.map(|h| h.item);
    arm.wary = match task {
        Task::Rest | Task::Carry | Task::Wield(_) | Task::Lift(_) => Vec::new(),
        Task::Fetch(i) => in_the_way(world, rover, items, Some(i)),
        _ => in_the_way(world, rover, items, held),
    };
    let load = held.and_then(|i| items.get(i));
    let tool = load.filter(|it| it.kind == ItemKind::Hammer);
    let half = match task {
        // Over whatever stands in the bin, or with a handle hanging down.
        Task::Reach(_) | Task::Lift(_) => 0.3,
        Task::Stow(_) | Task::Strike(..) if tool.is_some() => 0.3,
        // Carried level.
        _ if tool.is_some() => 0.06,
        _ => load.map_or(0.0, |it| it.half.y),
    };
    // How far a tool is cocked forward, and how fast it is brought there.
    let mut cock = (PI * 0.5, 7.0);
    let level = |arm: &Arm, swing: f32| if tool.is_some() { Some(arm.wrist - wrap(arm.wrist)) } else { square(arm, items, swing) };
    // Over the rails, and whatever else is on the rack.
    let lid = rover.spec.body_offset.y + rover.spec.body_half.y;
    let stacked = items
        .iter()
        .enumerate()
        .filter(|(i, it)| held.is_some() && Some(*i) != held && !it.carried && it.pos.distance_squared(rover.pos) < 2.0)
        .map(|(_, it)| (rover.rot.inverse() * (it.pos - rover.pos), it.half.y))
        .filter(|(p, _)| rover.spec.over_lid(*p))
        .fold(RAIL_H, |top, (p, h)| top.max(p.y + h - lid))
        .min(0.4);
    let clear = half + stacked + 0.05;
    let shoulder = rover.pos + rover.rot * arm.spec.base;
    // Mouth ajar at rest and wide for the job.
    arm.mouth = 0.035;
    let mut eyes = None;
    let mut grasping = held.is_some();
    let mut does = Does::Nothing;
    match task {
        Task::Rest => {
            eyes = arm.chompy.notice;
            // It leans a little towards what it has seen, and keeps still on
            // the move, when a boom swinging at passers-by would upset things.
            let ahead = arm.foot.unwrap_or_default().turn.angle();
            let still = rover.vel.length_squared() < 0.36;
            let lean = eyes.filter(|_| still).map_or(0.0, |at| {
                let d = rover.rot.inverse() * (at - shoulder);
                wrap(d.x.atan2(-d.z) - ahead).clamp(-0.9, 0.9)
            });
            arm.aim(ahead + lean, 0.62);
            arm.want_len = Some(arm.spec.min_len + 0.05);
            arm.want_wrist = Some(arm.wrist - wrap(arm.wrist));
            arm.want_bow = [0.0; 2];
        }
        Task::Fetch(i) => {
            let Some(it) = items.get(i).filter(|it| !it.carried) else {
                arm.chompy.start(Task::Rest);
                return Does::Nothing;
            };
            // Something rolling, or passed on the move, is met on the way.
            let at = grip_on(arm, rover, it) + (it.vel - rover.vel).clamp_length_max(2.0) * 0.03;
            eyes = Some(it.pos);
            grasping = arm.at(rover, at, 0.3);
            arm.mouth = arm.spec.jaw;
            arm.chompy.turned = false;
            let wrist = arm.solve(rover, at).and_then(|(swing, ..)| wrist_for(arm, rover, it, swing));
            match wrist.and_then(|w| head_for(arm, rover, at, Some(w), clear, it.half.y + 0.05)) {
                Some(true) => does = Does::Close,
                Some(false) if since < PATIENCE => {}
                _ => {
                    arm.chompy.start(Task::Miss(it.pos));
                    arm.chompy.balked = true;
                }
            }
        }
        Task::Draw | Task::Carry => {
            let over = cargo::rack_centre(rover) + rover.up() * (half + stacked + 0.08);
            let wrist = arm.solve(rover, over).and_then(|(swing, ..)| level(arm, swing));
            let there = head_for(arm, rover, over, wrist, clear, 0.02).unwrap_or_else(|| {
                // Bolted down close to the middle, it holds the load up instead.
                (arm.want_elev, arm.want_len) = (1.0, Some(arm.spec.min_len));
                true
            });
            if task == Task::Draw && there {
                arm.chompy.start(Task::Carry);
            } else if task == Task::Draw && since > PATIENCE {
                // More than it can lift.
                arm.chompy.balked = true;
                does = Does::Open;
            }
        }
        Task::Lay(at) => match arm.solve(rover, at).and_then(|(swing, ..)| {
            let wrist = level(arm, swing);
            head_for(arm, rover, at, wrist, clear, 0.08)
        }) {
            Some(true) => does = Does::Open,
            Some(false) if since < PATIENCE => {}
            _ => {
                arm.chompy.start(Task::Draw);
                arm.chompy.balked = true;
            }
        },
        Task::Swing(bearing) => {
            // Drawn in close, then flung up and out. Let go on the way out
            // and it flies; at the end of the reach it only drops.
            let swing = bearing - rover.heading();
            let t = since.rem_euclid(ROCK) / ROCK;
            if wrap(swing - arm.swing).abs() > 0.12 && t > 0.4 {
                arm.chompy.since = 0.0;
            }
            let (elev, len) = if (0.45..0.78).contains(&t) { (0.85, 0.95) } else { ((clear / 0.34).min(0.6).asin(), 0.34) };
            arm.aim(swing, elev);
            (arm.want_len, arm.want_bow) = (Some(len), [0.0; 2]);
        }
        Task::Miss(at) => {
            // Out to the end of its reach, two snaps, and home.
            eyes = Some(at);
            let d = rover.rot.inverse() * (at - shoulder);
            let elev = d.y.atan2(d.xz().length()).clamp(-0.25, 1.0);
            let out = since < 0.62;
            arm.aim(d.x.atan2(-d.z), if out { elev } else { 0.6 });
            let len = if out { d.length().clamp(arm.spec.min_len, arm.spec.max_len) } else { arm.spec.min_len };
            (arm.want_len, arm.want_bow) = (Some(len), [0.0; 2]);
            let snap = (since - 0.34) / 0.16;
            arm.mouth = if snap > 0.0 && snap.fract() < 0.5 { 0.0 } else { 0.16 };
            if since > 0.8 {
                arm.chompy.task = Task::Rest;
            }
        }
        Task::Wield(at) => {
            // Up over the load, so the hose hangs clear, and round to face it.
            let d = rover.rot.inverse() * (at - shoulder);
            if d.xz().length() > 0.25 {
                arm.aim(d.x.atan2(-d.z), 0.8);
            } else {
                arm.want_elev = 0.8;
            }
            (arm.want_len, arm.want_bow) = (Some(0.42), [0.0; 2]);
            arm.want_wrist = Some(arm.wrist - wrap(arm.wrist));
            // The beak is what points the wand, so it looks from there.
            let beak = rover.pos + rover.rot * arm.along((arm.swing, arm.elev, arm.len), arm.bow, 1.0);
            eyes = Some(at + shoulder - beak);
            arm.mouth = 0.03;
        }
        Task::Reach(at) => {
            eyes = Some(at);
            grasping = arm.at(rover, at, 0.3);
            arm.mouth = 0.14;
            arm.chompy.turned = false;
            match head_for(arm, rover, at, None, clear, 0.05) {
                Some(true) => does = Does::Take,
                Some(false) if since < PATIENCE => {}
                _ => {
                    arm.chompy.start(Task::Rest);
                    arm.chompy.balked = true;
                }
            }
        }
        Task::Lift(at) => match head_for(arm, rover, at, None, 0.0, 0.02) {
            Some(false) if since < PATIENCE => {}
            Some(true) => does = Does::Clear,
            // Back in with it.
            _ => does = Does::Open,
        },
        Task::Stow(at) => {
            let turn = arm.solve(rover, at).map_or(PI, |(swing, ..)| wrap(swing - arm.swing).abs());
            if turn < 0.5 {
                // Head down into its place.
                cock.0 = 0.0;
            }
            let wrist = level(arm, arm.swing);
            match head_for(arm, rover, at, wrist, clear, 0.04) {
                Some(true) if tool.is_none() || arm.cocked().abs() < 0.15 => does = Does::Drop,
                Some(_) if since < PATIENCE * 1.5 => {}
                _ => {
                    arm.chompy.start(Task::Draw);
                    arm.chompy.balked = true;
                }
            }
        }
        Task::Strike(at, out) => {
            eyes = Some(at);
            if arm.chompy.stance.is_none_or(|(was, _)| was.distance(at) > 0.03) {
                let found = stance(arm, world, rover, items, at, out);
                (arm.chompy.stance, arm.chompy.beat, arm.chompy.landed, arm.chompy.since) = (found.map(|s| (at, s)), None, false, 0.0);
            }
            let there = arm.chompy.stance.and_then(|(at, s)| {
                let (swing, ..) = arm.solve(rover, at + s.grip)?;
                let wrist = arm.wrist + wrap(s.yaw - swing - arm.wrist);
                Some((s, head_for(arm, rover, at + s.grip, Some(wrist), clear, 0.03)?))
            });
            match there.zip(tool) {
                Some(((s, there), tool)) if there || arm.chompy.beat.is_some() || arm.chompy.since < PATIENCE => {
                    if there {
                        arm.chompy.beat.get_or_insert(0.0);
                    }
                    cock = (s.back, 9.0);
                    if let Some(t) = arm.chompy.beat {
                        let drawing = t < BEAT * DRAWN;
                        if !drawing {
                            cock = (s.lands, 17.0);
                            let head = tool.pos - tool.rot * Vec3::Y * (SHAFT - HANDLE.y);
                            if !arm.chompy.landed && head.distance(at) < LANDS {
                                arm.chompy.landed = true;
                                does = Does::Blow;
                            }
                        }
                        let over = t + dt >= BEAT;
                        arm.chompy.beat = Some(if over { 0.0 } else { t + dt });
                        arm.chompy.landed &= !over;
                    }
                }
                _ => {
                    arm.chompy.start(Task::Draw);
                    arm.chompy.balked = true;
                }
            }
        }
    }
    if tool.is_some() && !matches!(task, Task::Lift(_)) {
        arm.hold_tool(cock.0, cock.1, dt);
    }
    // Head up to look at it, and hanging again to take hold.
    let look = eyes.map_or(rover.rot.inverse() * rover.forward(), |at| rover.rot.inverse() * (at - shoulder));
    let ease = |rate: f32| 1.0 - (-rate * dt).exp();
    arm.regard = arm.regard.lerp(look.normalize_or(Vec3::NEG_Z), ease(14.0)).normalize_or(Vec3::NEG_Z);
    arm.gaze += (if grasping { 0.0 } else { 1.0 } - arm.gaze) * ease(22.0);
    does
}

/// How much of the bend shows this share of the way along the boom: none in
/// the housing, most at the flexing segment, none at the claw.
pub fn bowed(t: f32) -> f32 {
    const ROOT: f32 = 0.25;
    if t <= ROOT {
        0.0
    } else if t < APEX {
        (t - ROOT) / (APEX - ROOT)
    } else {
        ((1.0 - t) / (1.0 - APEX)).max(0.0)
    }
}

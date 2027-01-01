// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Chompy: the arm minding itself. The driver says which thing, or where to
//! put it, and the head darts out, takes hold and draws back in one go.
//!
//! It only aims the joints of the arm (`arm.rs`),
//! so weight, reach, balance and what the claw can hold are the arm's own. One
//! segment of the boom can bend, enough to get round a post. The whole
//! boom is solid to the island, not just the claw.

use crate::arm::{APEX, Arm, ELEV_MAX, FLEX};
use crate::cargo::{self, Item, RAIL_H, Solid};
use crate::hold;
use crate::rover::Rover;
use crate::rover::parts::Slot;
use crate::world::World;
use glam::{Quat, Vec3, Vec3Swizzles};
use std::f32::consts::{PI, TAU};

/// How far off things in the way are looked for, m.
const WARY: f32 = 1.5;
/// It gives up on what it cannot get to after this long, s.
const PATIENCE: f32 = 1.6;
/// One rock of a load being swung, there and back, s.
pub const ROCK: f32 = 1.15;
pub const OUTWARD: f32 = 0.45;
pub const RETURN: f32 = 0.78;
/// How long it takes over putting a part on, s.
const FITS: f32 = 0.62;
/// How long he may be about getting a whole frame over the bed, s.
const HEAVES: f32 = 4.0;

/// Which way he leans to see to something there, and how far out: round to its side, and for
/// what goes over the tail whichever way he already faces.
fn towards(arm: &Arm, rover: &Rover, slot: Slot) -> (f32, f32) {
    let at = match slot {
        Slot::Wheel(_) | Slot::Twin(_) => rover.spec.place(slot, cargo::ItemKind::RoadWheel).0,
        Slot::HighLeft | Slot::HighRight => rover.spec.place(slot, cargo::ItemKind::PulseJet).0,
        Slot::Motor => rover.spec.place(slot, cargo::ItemKind::StockMotor).0,
        Slot::Bed => rover.spec.place(slot, cargo::ItemKind::Flatbed).0,
        Slot::WingLeft => return (-0.9, 0.52),
        Slot::WingRight => return (0.9, 0.52),
        Slot::Left => return (-0.9, 0.32),
        Slot::Right => return (0.9, 0.32),
        Slot::Tail => return (arm.swing, 0.32),
        _ => return (0.0, 0.32),
    };
    let to = at - arm.spec.base;
    // Dead astern he goes round whichever way is shorter.
    let swing = if to.x.abs() < 0.01 { PI.copysign(arm.swing) } else { to.x.atan2(-to.z) };
    (swing, to.xz().length().clamp(arm.spec.min_len, 0.62))
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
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
    /// Pushing the ground away until the rover is back on its wheels (`hold.rs`).
    Brace,
    /// Hauling the rover along this level way, a bite of the island at a time
    /// (`hold.rs`), and whether there is to be another after this one.
    Haul(Vec3, bool),
    /// Putting it on the rover there: up, a waggle, and down hard.
    Fit(Slot),
    /// Taking this off it again: down, a waggle, and up.
    Strip(usize),
    /// Working a lever that is here just now (`fling.rs`).
    Tug(Vec3),
    /// Reaching for what it cannot have, and snapping at the air.
    Miss(Vec3),
    /// Reach for a ripe cluster, then carry it back over the basket.
    Pluck { at: Vec3, thicket: usize, basket: usize },
    Pour { basket: usize, kg: f32 },
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Chompy {
    pub task: Task,
    /// How long it has been at this, s.
    pub since: f32,
    /// Something worth looking at, in the world.
    pub notice: Option<Vec3>,
    #[serde(skip)]
    pub spotted_coin: bool,
    /// The last thing asked of it could not be done.
    pub balked: bool,
    /// What it is holding could go on the rover, here and now.
    pub eager: bool,
    /// What it is holding has just come off the rover, and is to be set down.
    pub took_off: bool,
    /// Which way the bed it is setting its load down on lies, clockwise from
    /// the rover: its own, or that of a trailer.
    pub bed: f32,
    /// How far what it has hold of must still come up to clear the sides of a
    /// trailer it lay on, or the bed it was linked on behind, m.
    pub rise: f32,
    /// Head down until something is wanted of it: the driver is letting the
    /// time go by.
    #[serde(skip)]
    pub nap: bool,
    /// The wheels are only digging, and he could do something about it: which
    /// way, in the world.
    #[serde(skip)]
    pub itches: Option<Vec3>,
    /// Driver's adjustment to the outward stroke, radians above the usual arc.
    #[serde(skip)]
    pub loft: f32,
    /// Seconds into a yawn (see `people/yawn.rs`).
    #[serde(default)]
    pub yawn: Option<f32>,
    /// How long it has held out against one it saw or, below nothing, how
    /// long until it could catch another, s.
    #[serde(default)]
    pub(crate) sleepy: f32,
}

impl Chompy {
    pub fn start(&mut self, task: Task) {
        self.loft = 0.0;
        (self.task, self.since, self.balked) = (task, 0.0, false);
    }

    /// On its way somewhere with a load.
    pub fn moving(&self) -> bool {
        matches!(self.task, Task::Draw | Task::Lay(_) | Task::Swing(_))
    }
}

/// What a step came to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Does {
    Nothing,
    Close,
    Open,
    Plucked,
    Poured,
    Fit(Slot),
    Strip(usize),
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
/// boom draws in beside its own pedestal or runs out.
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
    } else if d.length() > spec.max_len {
        // By the nearer end of it, no farther along than it has to.
        let long = item.rot * (item.half * Vec3::from(item.half.cmpge(Vec3::splat(item.half.max_element()))));
        let near = -long * long.dot(d).signum();
        let along = (1..=9).map(|k| item.pos + near * k as f32 * 0.1);
        if let Some(grip) = along.into_iter().find(|p| p.distance(pivot) < spec.max_len - 0.015 && arm.solve(rover, *p).is_some()) {
            return grip;
        }
    }
    if item.kind == cargo::ItemKind::Lamb {
        // By the scruff.
        let scruff = item.pos + item.rot * Vec3::new(0.0, 0.1, -0.07);
        if arm.solve(rover, scruff).is_some() {
            return scruff;
        }
    }
    if item.kind == cargo::ItemKind::Cookpot {
        // Over the lip of it, and not through the side.
        let lip = item.pos + item.rot * Vec3::Y * 0.08;
        if arm.solve(rover, lip).is_some() {
            return lip;
        }
    }
    item.pos
}

/// Turn of the claw that has its load square with the bed once the boom
/// stands at `swing`: a long one lengthways, a board across the side rails and
/// clear of the crane, anything else the nearest way.
fn square(arm: &Arm, items: &[Item], swing: f32) -> Option<f32> {
    let held = arm.held?;
    let item = items.get(held.item)?;
    // A long one is kept that way all the way round, and not turned as the boom turns: half way
    // it would lie along the rover, with its tail end into the trailer.
    let swing = if item.spans_rack() { arm.swing } else { swing };
    Some(arm.wrist - askew(item, Quat::from_array(held.rel), arm.chompy.bed - swing - arm.wrist))
}

/// How far a load in the claw is from lying square, with the claw turned this
/// far next to what it is for, and `rel` how it lies in the claw.
pub fn askew(item: &Item, rel: Quat, turn: f32) -> f32 {
    let half = item.half;
    // The two of its axes that lie flattest, the longer one first.
    let mut flat = [Vec3::X * half.x, Vec3::Y * half.y, Vec3::Z * half.z];
    flat.sort_by(|a, b| (rel * a.normalize()).y.abs().total_cmp(&(rel * b.normalize()).y.abs()));
    let (long, short) = if flat[0].length() >= flat[1].length() { (flat[0], flat[1]) } else { (flat[1], flat[0]) };
    let along = Quat::from_rotation_y(turn) * (rel * long);
    let step = if long.length() > short.length() * 1.3 { PI } else { PI * 0.5 };
    let across = if item.spans_rack() { PI * 0.5 } else { 0.0 };
    (along.x.atan2(-along.z) - across + step * 0.5).rem_euclid(step) - step * 0.5
}

/// The middle of the second frame, there or not, in the world.
fn behind(rover: &Rover) -> Vec3 {
    rover.pos + rover.rot * rover.spec.place(Slot::Frame, cargo::ItemKind::LadderFrame).0
}

/// How far a frame just off the back must still come up to pass over the bed, m.
pub(crate) fn hangs_behind(rover: &Rover, item: &Item) -> f32 {
    let (at, spec) = (rover.rot.inverse() * (item.pos - rover.pos), &rover.spec);
    if item.kind != cargo::ItemKind::LadderFrame || at.z < spec.tail() || at.x.abs() > spec.body_half.x + item.half.x {
        return 0.0;
    }
    (spec.body_offset.y + spec.body_half.y + RAIL_H + item.half.y - at.y).max(0.0)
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
        (arm.want_len, arm.want_bow) = (arm.len, [0.0; 2]);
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
    if arm.held.is_some() && !above && hover.2 - arm.len > 0.05 {
        // Held up until it is out there, not let down on the way.
        let up = (rover.rot.inverse() * (target - rover.pos) - arm.spec.base).y + pounce;
        hover.1 = hover.1.max((clear.max(up) / arm.len.max(0.1)).min(0.95).asin()).min(ELEV_MAX);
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
    arm.want_len = len;
    arm.want_wrist = arm.wrist + twist;
    arm.want_bow = if far { [0.0; 2] } else { bow };
    Some(arm.at(rover, target, 0.03) && twist.abs() < 0.15)
}

/// A board lying end on has its near end under the bumper. It is run out until that is clear, and
/// taken up as it lies. Only up there is it turned across, over the bumper and the rails, and only
/// then brought round.
fn clear_the_nose(arm: &mut Arm, rover: &Rover, it: &Item, wrist: Option<f32>) {
    let up = arm.elev > arm.want_elev - 0.1;
    if !up {
        let boom = rover.rot * Quat::from_rotation_y(-arm.swing) * Vec3::Z;
        let need = ((it.rot.inverse() * boom).abs().dot(it.half) + 0.13).min(arm.spec.max_len);
        if need > arm.want_len {
            arm.want_len = need;
            if arm.len < need - 0.04 {
                arm.want_elev = arm.elev;
            }
        }
        (arm.want_swing, arm.want_wrist) = (arm.swing, arm.wrist);
    } else if wrist.is_some_and(|w| wrap(w - arm.wrist).abs() > 0.4) {
        arm.want_swing = arm.swing;
    }
}

/// One step of whatever it is doing. The joints move after this.
pub fn step(arm: &mut Arm, world: &World, rover: &Rover, items: &[Item], dt: f32) -> Does {
    if arm.chompy.task == Task::Brace {
        arm.chompy.since += dt;
        arm.gaze = 0.0;
        if !rover.off_its_wheels() || arm.held.is_some() || !hold::step(arm, world, rover, dt) {
            arm.go_limp();
        }
        return Does::Nothing;
    }
    if let Task::Haul(way, again) = arm.chompy.task {
        // Out of his depth as well, as long as there is a bottom to get hold of.
        arm.chompy.since += dt;
        arm.gaze -= arm.gaze * (1.0 - (-22.0 * dt).exp());
        arm.wary.clear();
        let over = rover.tipped() || arm.held.is_some();
        let how = if over { hold::Haul::Made } else { hold::haul(arm, world, rover, way, dt) };
        if how == hold::Haul::Nothing {
            arm.chompy.start(Task::Miss(rover.pos + way * 2.0));
            arm.chompy.balked = true;
        } else if how == hold::Haul::Made && (!again || over) {
            arm.go_limp();
        }
        return Does::Nothing;
    }
    if rover.tipped() || rover.swimming() {
        arm.go_limp();
        return Does::Nothing;
    }
    arm.chompy.since += dt;
    // The load may be gone, or have come from somewhere else.
    let task = match (arm.chompy.task, arm.held) {
        (Task::Draw | Task::Carry | Task::Lay(_) | Task::Swing(_) | Task::Fit(_), None) => Task::Rest,
        (Task::Rest | Task::Pluck { .. } | Task::Pour { .. } | Task::Fetch(_) | Task::Miss(_) | Task::Tug(_) | Task::Strip(_), Some(_)) => Task::Draw,
        (task, _) => task,
    };
    if task != arm.chompy.task {
        arm.chompy.start(task);
    }
    arm.plant = None;
    let since = arm.chompy.since;
    let held = arm.held.map(|h| h.item);
    arm.wary = match task {
        Task::Rest | Task::Carry => Vec::new(),
        Task::Fetch(i) => in_the_way(world, rover, items, Some(i)),
        _ => in_the_way(world, rover, items, held),
    };
    let load = held.and_then(|i| items.get(i));
    // A pot hangs from its lip, and the rest of it is further down.
    let slung = match (load, arm.held) {
        (Some(it), Some(held)) if it.kind == cargo::ItemKind::Cookpot => held.anchor[1].max(0.0),
        _ => 0.0,
    };
    let half = load.map_or(0.0, |it| it.half.y) + slung;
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
    // It swings a board round with some care, and a heavy one slowly.
    let patience = load.filter(|it| it.spans_rack()).map_or(PATIENCE, |it| PATIENCE * (it.mass / 1.1).clamp(2.0, 4.0));
    // A board off a slope is brought level with the rack, or the low end of it
    // would sweep off whatever is there already.
    if let Some(held) = &mut arm.held
        && load.is_some_and(Item::spans_rack)
    {
        let rel = Quat::from_array(held.rel);
        let up = rel * Vec3::Y;
        let level = Quat::from_rotation_arc(up, Vec3::Y * up.y.signum());
        held.rel = (Quat::IDENTITY.slerp(level, 1.0 - (-10.0 * dt).exp()) * rel).normalize().to_array();
    }
    let shoulder = rover.pos + rover.rot * arm.spec.base;
    // Mouth ajar at rest and wide for the job.
    arm.mouth = 0.035;
    let mut eyes = None;
    let mut grasping = held.is_some();
    let mut does = Does::Nothing;
    // Swinging a whole frame about rocks the rover, and on a slope it shuffles.
    let still = rover.vel.length() < 0.25;
    match task {
        Task::Rest if arm.chompy.nap => {
            grasping = true;
            arm.mouth = 0.0;
            arm.aim(0.0, 0.16);
            arm.want_len = arm.spec.min_len;
            arm.want_wrist = arm.wrist - wrap(arm.wrist);
            arm.want_bow = [0.0; 2];
        }
        Task::Rest => {
            // Down at the ground in the way, or at whatever there is to see.
            let itches = arm.chompy.itches;
            eyes = itches.map(|way| rover.pos + way * 0.9 - Vec3::Y * 0.2).or(arm.chompy.notice);
            // It leans a little towards what it has seen, and keeps still on
            // the move, when a boom swinging at passers-by would upset things.
            let still = rover.vel.length_squared() < 0.36;
            let most = if still { 0.9 } else { 0.0 };
            let lean = eyes.map_or(0.0, |at| {
                let d = rover.rot.inverse() * (at - shoulder);
                wrap(d.x.atan2(-d.z)).clamp(-most, most)
            });
            arm.aim(lean, 0.62);
            arm.want_len = arm.spec.min_len + 0.05;
            arm.want_wrist = arm.wrist - wrap(arm.wrist);
            arm.want_bow = [0.0; 2];
            if still && arm.chompy.spotted_coin && itches.is_none() {
                arm.want_len += 0.09;
                arm.want_elev += 0.16;
                arm.mouth = arm.spec.jaw * 0.38;
            }
            if itches.is_some() {
                // Two quick bobs and a wait, as with a part he wants to put on.
                let beat = since.rem_euclid(1.4);
                if beat < 0.5 {
                    arm.want_elev -= 0.3 * (beat * TAU * 2.0).sin().max(0.0);
                }
                arm.mouth = arm.spec.jaw * 0.5;
            }
            if let Some(t) = arm.chompy.yawn {
                // Up on its neck with everything open, a shiver, and it all drops shut.
                let rise = |a: f32, b: f32| ((t - a) / (b - a)).clamp(0.0, 1.0);
                let shut = rise(1.75, 1.85);
                let (up, down) = (rise(0.1, 0.9) * (1.0 - shut), shut * (1.0 - rise(2.3, 2.9)));
                arm.aim(lean, 0.62 + 0.4 * up - 0.3 * down);
                arm.want_len += 0.1 * up;
                if (1.0..1.7).contains(&t) {
                    arm.want_wrist += 0.05 * (t * 45.0).sin();
                }
                let smack = (2.1..2.6).contains(&t) && ((t - 2.1) * 4.0).fract() < 0.5;
                arm.mouth = if smack { 0.07 } else { 0.035 * (1.0 - down) + (arm.spec.jaw - 0.035) * up };
            }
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
            let wrist = arm.solve(rover, over).and_then(|(swing, ..)| square(arm, items, swing));
            let boxed = task == Task::Draw && arm.chompy.rise > 0.0;
            let there = if boxed {
                // Straight up, or it would be dragged through the side. A frame off the back
                // comes away from the tail as well.
                let out = arm.len * arm.elev.cos() + if load.is_some_and(|it| it.kind == cargo::ItemKind::LadderFrame) { 0.03 } else { 0.0 };
                // No faster than a heavy one will follow.
                let lead = if load.is_some_and(|it| it.mass > 3.0) { 0.25 * (1.0 - arm.strain) } else { 0.25 };
                arm.aim(arm.swing, (arm.elev + lead).min(ELEV_MAX));
                (arm.want_len, arm.want_wrist) = ((out / arm.want_elev.cos()).min(arm.spec.max_len), arm.wrist);
                false
            } else {
                head_for(arm, rover, over, wrist, clear, 0.02).unwrap_or_else(|| {
                    // Bolted down close to the middle, it holds the load up instead.
                    (arm.want_elev, arm.want_len) = (1.0, arm.spec.min_len);
                    true
                })
            };
            if task == Task::Draw
                && !boxed
                && let Some(it) = load.filter(|it| it.spans_rack())
                && let Some((swing, ..)) = arm.solve(rover, over)
                && wrap(swing - arm.swing).abs() > 0.6
            {
                clear_the_nose(arm, rover, it, wrist);
            }
            let shut = load.is_some_and(crate::canopy::furled) && since < 4.0;
            if task == Task::Carry && (arm.chompy.eager || shut) {
                // Two quick bobs and a wait: this goes on, and it goes on here. Or up it goes.
                let beat = since.rem_euclid(1.5);
                if beat < 0.5 {
                    arm.want_elev += 0.28 * (beat * TAU * 2.0).sin().max(0.0);
                }
            }
            if task == Task::Draw && there {
                arm.chompy.start(Task::Carry);
            } else if task == Task::Draw && since > patience {
                // More than it can lift.
                arm.chompy.balked = true;
                does = Does::Open;
            }
        }
        Task::Lay(at) => match arm.solve(rover, at + Vec3::Y * slung).and_then(|(swing, ..)| {
            let wrist = square(arm, items, swing);
            // What it sets down off the rover may have sides to be lifted over.
            let own = rover.spec.over_lid(rover.rot.inverse() * (at - rover.pos));
            head_for(arm, rover, at + Vec3::Y * slung, wrist, clear, if own { 0.08 } else { 0.2 })
        }) {
            Some(true) => does = Does::Open,
            Some(false) if since < patience => {}
            _ => {
                arm.chompy.start(Task::Draw);
                arm.chompy.balked = true;
            }
        },
        // Seen to above.
        Task::Brace | Task::Haul(..) => {}
        // A frame is too much to push down on. He goes right over the bed with it, sets
        // it down behind where it is to go, and fetches it back from there.
        Task::Fit(Slot::Frame) => {
            let at = behind(rover) + rover.up() * 0.05;
            let wrist = arm.solve(rover, at).and_then(|(swing, ..)| square(arm, items, swing));
            match head_for(arm, rover, at, wrist, clear, 0.2) {
                Some(true) if still => does = Does::Fit(Slot::Frame),
                Some(_) if since < HEAVES => {}
                _ => {
                    arm.chompy.start(Task::Draw);
                    arm.chompy.balked = true;
                }
            }
        }
        Task::Strip(i) if items.get(i).is_some_and(|it| it.fitted == Some(Slot::Frame)) => {
            // By the top of it: the rest is still the rover.
            let at = behind(rover) + rover.up() * 0.2;
            grasping = arm.at(rover, at, 0.3);
            arm.mouth = arm.spec.jaw;
            match head_for(arm, rover, at, None, clear, 0.2) {
                Some(true) if still => does = Does::Strip(i),
                Some(_) if since < HEAVES => {}
                _ => {
                    arm.chompy.start(Task::Miss(at));
                    arm.chompy.balked = true;
                }
            }
        }
        Task::Fit(slot) => {
            let down = since > FITS * 0.7;
            let (swing, out) = towards(arm, rover, slot);
            arm.aim(swing, if down { 0.05 } else { 1.0 });
            (arm.want_len, arm.want_bow) = (if down { out } else { 0.42 }, [0.0; 2]);
            arm.want_wrist = arm.wrist - wrap(arm.wrist) + if down { 0.0 } else { 0.35 * (since * 26.0).sin() };
            if since > FITS {
                does = Does::Fit(slot);
            }
        }
        Task::Strip(i) => {
            let Some(slot) = items.get(i).and_then(|it| it.fitted) else {
                arm.chompy.start(Task::Rest);
                return Does::Nothing;
            };
            let (swing, out) = towards(arm, rover, slot);
            // Over the rails and down to it, a waggle, and up with it far enough to clear them.
            let (loose, takes) = if matches!(slot, Slot::Wheel(_) | Slot::Twin(_) | Slot::Bed) { (FITS * 1.1, FITS * 1.4) } else { (FITS, FITS) };
            let up = since > loose || wrap(swing - arm.swing).abs() > 0.3;
            arm.aim(swing, if up { 0.45 } else { 0.05 });
            (arm.want_len, arm.want_bow) = (out, [0.0; 2]);
            arm.want_wrist = arm.wrist - wrap(arm.wrist) + if since > FITS * 0.5 { 0.35 * (since * 26.0).sin() } else { 0.0 };
            arm.mouth = arm.spec.jaw;
            if since > takes {
                does = Does::Strip(i);
            }
        }
        Task::Swing(bearing) => {
            // Drawn in close, then flung up and out. Let go on the way out
            // and it flies; at the end of the reach it only drops.
            let swing = bearing - rover.heading();
            let t = since.rem_euclid(ROCK) / ROCK;
            if wrap(swing - arm.swing).abs() > 0.12 && t > 0.4 {
                arm.chompy.since = 0.0;
            }
            // Show the angle on the backswing too, keeping the load clear
            // of the rack. The joints alone impart the launch velocity.
            let tucked = (clear / 0.34).min(0.6).asin();
            let loft = arm.chompy.loft;
            let (elev, len) = if (OUTWARD..RETURN).contains(&t) {
                ((0.85 + loft).max(0.2), 0.95)
            } else {
                (tucked + loft.max(0.0), 0.34)
            };
            arm.aim(swing, elev);
            (arm.want_len, arm.want_bow) = (len, [0.0; 2]);
        }
        Task::Pluck { at, .. } => {
            eyes = Some(at);
            grasping = true;
            arm.mouth = 0.16;
            if head_for(arm, rover, at, None, clear, 0.03).is_none() || since > patience {
                arm.chompy.start(Task::Miss(at));
            } else if arm.at(rover, at, 0.055) {
                does = Does::Plucked;
            }
        }
        Task::Pour { basket, .. } => {
            grasping = true;
            arm.mouth = 0.075;
            let there = items.get(basket).filter(|it| !it.carried).and_then(|it| {
                let at = it.pos + Vec3::Y * (it.half.y + 0.13);
                eyes = Some(at);
                head_for(arm, rover, at, None, 0.25, 0.06)?;
                Some(arm.at(rover, at, 0.075))
            });
            if there != Some(false) || since > patience {
                arm.mouth = 0.2;
                does = Does::Poured;
            }
        }
        Task::Tug(at) => {
            eyes = Some(at);
            let there = arm.at(rover, at, 0.12);
            grasping = arm.at(rover, at, 0.3);
            arm.mouth = if there { 0.03 } else { arm.spec.jaw * 0.6 };
            if head_for(arm, rover, at, None, clear, 0.04).is_none() || !there && since > PATIENCE {
                arm.chompy.start(Task::Miss(at));
                arm.chompy.balked = true;
            } else if there {
                arm.chompy.since = 0.0;
            }
        }
        Task::Miss(at) => {
            // Out to the end of its reach, two snaps, and home.
            eyes = Some(at);
            let d = rover.rot.inverse() * (at - shoulder);
            let elev = d.y.atan2(d.xz().length()).clamp(-0.25, 1.0);
            let out = since < 0.62;
            arm.aim(d.x.atan2(-d.z), if out { elev } else { 0.6 });
            let len = if out { d.length().clamp(arm.spec.min_len, arm.spec.max_len) } else { arm.spec.min_len };
            (arm.want_len, arm.want_bow) = (len, [0.0; 2]);
            let snap = (since - 0.34) / 0.16;
            arm.mouth = if snap > 0.0 && snap.fract() < 0.5 { 0.0 } else { 0.16 };
            if since > 0.8 {
                arm.chompy.task = Task::Rest;
            }
        }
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

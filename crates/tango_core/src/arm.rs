// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's arm: a small crane on the nose of the lid. It swings, lifts
//! and telescopes, and ends in
//! a claw that hangs straight down.
//!
//! The arm is part of the machine. Whatever the claw carries hangs from the
//! rover at the claw, so a heavy thing held far out to one side leans the
//! chassis and can tip it. The claw pressed on the ground pushes the rover
//! the other way. The arm is only so strong: ask too much and the load
//! lags, sags and finally slips out of the claw.
//!
//! Its joints are Chompy's to aim (`chompy.rs`). Nobody works them by hand.

use crate::cargo::{Item, Solid, rover_solids};
use crate::chompy::Chompy;
use crate::hold::{self, Plant};
use crate::rover::Rover;
use crate::world::World;
use glam::{Quat, Vec3};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Socket {
    Left,
    #[default]
    Centre,
    Right,
}

impl Socket {
    pub const ALL: [Self; 3] = [Self::Left, Self::Centre, Self::Right];

    // Omit centred sockets so older checkpoints still reproduce byte for byte.
    pub(crate) fn centred(&self) -> bool { *self == Self::Centre }

    pub fn x(self) -> f32 {
        match self { Self::Left => -0.14, Self::Centre => 0., Self::Right => 0.14 }
    }
}

/// Where on the lid it stands, in the rover's own frame.
pub fn foot(rover: &Rover) -> Vec3 {
    let spec = &rover.spec;
    spec.body_offset + Vec3::new(rover.socket.x(), spec.body_half.y, 0.06 - spec.body_half.z)
}

#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct ArmSpec {
    /// The shoulder, relative to the rover's centre of mass.
    pub base: Vec3,
    pub min_len: f32,
    pub max_len: f32,
    /// How far the claw's grip hangs below the end of the boom.
    pub drop: f32,
    /// The most the arm can push, pull or carry close in, N.
    pub strength: f32,
    /// The most the shoulder can hold up, N m: the farther out the claw,
    /// the less it can carry.
    pub torque: f32,
    /// Widest thing the claw can close on, m.
    pub jaw: f32,
}

impl ArmSpec {
    pub fn stock(rover: &Rover) -> ArmSpec {
        ArmSpec {
            base: foot(rover) + Vec3::Y * 0.09,
            min_len: 0.19,
            max_len: 1.0,
            drop: 0.10,
            strength: 175.0,
            torque: 60.0,
            jaw: 0.30,
        }
    }
}

#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Held {
    pub item: usize,
    /// Where the claw has hold of it, in the item's own frame.
    pub anchor: [f32; 3],
    /// The item's facing relative to the claw when it was taken.
    pub rel: [f32; 4],
}

// The most the joints do unloaded, in radians, metres and seconds. They start
// braking a little before the theoretical stopping distance to allow for
// discrete steps.
const SWING_SPEED: f32 = 9.0;
const LIFT_SPEED: f32 = 6.5;
const JOINT_ACCEL: f32 = 95.0;
const BOOM_SPEED: f32 = 4.0;
const BOOM_ACCEL: f32 = 55.0;
const WRIST_SPEED: f32 = 14.0;
const JAW_SPEED: f32 = 3.0;
const BRAKE_MARGIN: f32 = 0.92;
/// Extra elbow travel to clear an obstacle, m.
pub const FLEX: f32 = 0.14;
/// Half the thickness of the boom, m.
const BOOM: f32 = 0.02;

#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Arm {
    pub spec: ArmSpec,
    /// Clockwise from straight ahead, radians.
    pub swing: f32,
    /// Clockwise rotation of the jaws relative to the boom.
    pub wrist: f32,
    /// Boom angle above level, radians.
    pub elev: f32,
    pub len: f32,
    pub want_swing: f32,
    pub want_elev: f32,
    pub closed: bool,
    pub held: Option<Held>,
    /// Gap between the claw's fingers, m, for drawing.
    pub gap: f32,
    /// How much of its strength the arm is using, 0..1.
    pub strain: f32,
    /// Width of the thing in the claw, m.
    grasp: f32,
    /// How fast the swing and lift joints are turning, rad/s.
    rates: [f32; 2],
    last_grip: Vec3,
    pub chompy: Chompy,
    /// Its hold on the island, while it has one or is going for one (`hold.rs`).
    /// Left out of a save when there is none, so older saves still open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plant: Option<Plant>,
    pub want_len: f32,
    pub want_wrist: f32,
    len_rate: f32,
    /// Extra sideways and upward elbow travel, m.
    pub bow: [f32; 2],
    pub want_bow: [f32; 2],
    /// What the boom must not go through.
    pub wary: Vec<Solid>,
    /// How far open the jaws are with nothing in them, m.
    pub mouth: f32,
    /// 1 with the head up and looking along `regard` (in the rover's frame),
    /// 0 with it hanging to take hold. Only for drawing.
    pub gaze: f32,
    pub regard: Vec3,
}

pub const ELEV_MIN: f32 = -1.25;
pub const ELEV_MAX: f32 = 1.35;
/// Stowed: held up over the nose, clear of the rack.
const STOW: (f32, f32) = (0.0, 0.55);

/// Beyond this separation the load has slipped out of the jaws, in metres.
const SLIP: f32 = 0.14;

/// Only the pose and purchase survive a change of island. In particular, never
/// resume a throw, a fitting or a reach for an old item number.
#[derive(serde::Deserialize)]
pub(crate) struct Grip {
    pub held: Option<Held>,
    swing: f32,
    wrist: f32,
    elev: f32,
    len: f32,
    grasp: f32,
    #[serde(default)]
    bow: [f32; 2],
    #[serde(default)]
    chompy: Intent,
}

#[derive(Default, serde::Deserialize)]
struct Intent {
    #[serde(default, rename = "task", deserialize_with = "carrying")]
    carrying: bool,
    #[serde(default)]
    took_off: bool,
}

// An obsolete command should not cost the load. A steady hold stays
// ready for the next click, which would otherwise interrupt Draw.
fn carrying<'de, D: serde::Deserializer<'de>>(input: D) -> Result<bool, D::Error> {
    use serde::Deserialize;
    let task = <&ron::value::RawValue>::deserialize(input)?;
    Ok(matches!(task.into_rust(), Ok(crate::chompy::Task::Carry)))
}

impl Arm {
    pub(crate) fn loaded(rover: &Rover, pose: Grip, held: Held, item: &Item) -> Option<Self> {
        let mut arm = Self::stock(rover);
        if item.carried || item.fitted.is_some() || !(arm.spec.min_len..=arm.spec.max_len).contains(&pose.len)
            || !(ELEV_MIN..=ELEV_MAX).contains(&pose.elev) || !pose.wrist.is_finite()
            || !(0.0..=arm.spec.jaw).contains(&pose.grasp) || !Quat::from_array(held.rel).is_normalized()
            || !pose.bow.iter().all(|b| b.abs() <= FLEX)
        {
            return None;
        }
        (arm.swing, arm.wrist, arm.elev, arm.len, arm.bow) = (pose.swing, pose.wrist, pose.elev, pose.len, pose.bow);
        let anchor = item.pos + item.rot * Vec3::from(held.anchor);
        let gap = arm.grip(rover).distance(anchor);
        if !gap.is_finite() || gap > SLIP {
            return None;
        }
        // Both bodies were parked. A velocity measured from the stowed pose
        // would give them a kick on the first step.
        arm.last_grip = arm.grip_local();
        arm.go_limp();
        arm.closed = true;
        arm.held = Some(held);
        arm.grasp = pose.grasp;
        arm.gap = pose.grasp;
        arm.chompy.took_off = pose.chompy.took_off;
        use crate::chompy::Task;
        arm.chompy.start(if pose.chompy.carrying { Task::Carry } else { Task::Draw });
        Some(arm)
    }

    /// At work: something in the claw, or the boom on the move.
    pub fn busy(&self) -> bool {
        self.held.is_some() || self.rates.iter().any(|r| r.abs() > 0.05)
    }

    pub fn stock(rover: &Rover) -> Arm {
        let spec = ArmSpec::stock(rover);
        let mut arm = Arm {
            swing: STOW.0,
            wrist: 0.0,
            elev: STOW.1,
            len: spec.min_len,
            want_swing: STOW.0,
            want_elev: STOW.1,
            closed: false,
            held: None,
            gap: spec.jaw,
            strain: 0.0,
            grasp: 0.0,
            rates: [0.0; 2],
            last_grip: Vec3::ZERO,
            chompy: Chompy::default(),
            plant: None,
            want_len: spec.min_len,
            want_wrist: 0.0,
            len_rate: 0.0,
            bow: [0.0; 2],
            want_bow: [0.0; 2],
            wary: Vec::new(),
            mouth: spec.jaw,
            gaze: 0.0,
            regard: Vec3::NEG_Z,
            spec,
        };
        arm.last_grip = arm.grip_local();
        arm
    }

    /// Stop where it is, with whatever it has in the claw.
    pub fn go_limp(&mut self) {
        (self.want_swing, self.want_elev, self.want_len, self.want_wrist) = (self.swing, self.elev, self.len, self.wrist);
        (self.want_bow, self.gaze) = (self.bow, 0.0);
        self.wary.clear();
        self.plant = None;
        self.chompy.start(Default::default());
    }

    /// Equal telescoping links meet halfway to the wrist in the pitched
    /// shoulder frame. Keep a little bend even at full reach.
    pub fn elbow(&self, len: f32, bow: [f32; 2]) -> Vec3 {
        let reach = len / self.spec.max_len;
        let fold = 0.03 + 0.17 * (1.0 - reach * reach);
        Vec3::new(bow[0], fold + bow[1], -0.5 * len)
    }

    /// Centreline of the two links in the rover's frame.
    pub fn along(&self, (swing, elev, len): (f32, f32, f32), bow: [f32; 2], t: f32) -> Vec3 {
        let elbow = self.elbow(len, bow);
        let point = if t <= 0.5 { elbow * (2.0 * t) } else { elbow.lerp(Vec3::NEG_Z * len, 2.0 * t - 1.0) };
        self.spec.base + Quat::from_rotation_y(-swing) * (Quat::from_rotation_x(elev) * point)
    }

    /// Would the boom, held like this, be in something it is wary of?
    pub fn boom_meets(&self, rover: &Rover, pose: (f32, f32, f32), bow: [f32; 2]) -> bool {
        !self.wary.is_empty() && (1..=10).any(|k| {
            let p = rover.pos + rover.rot * self.along(pose, bow, k as f32 * 0.1);
            self.wary.iter().any(|s| s.hit(p, if k == 5 { 0.033 } else { BOOM }, p + Vec3::Y).is_some())
        })
    }

    fn local(&self, swing: f32, elev: f32, len: f32) -> Vec3 {
        self.spec.base + Quat::from_rotation_y(-swing) * Vec3::new(0.0, elev.sin() * len, -elev.cos() * len) - Vec3::Y * self.spec.drop
    }
    /// The point between the claw's fingers, in the rover's frame.
    pub fn grip_local(&self) -> Vec3 {
        self.local(self.swing, self.elev, self.len)
    }
    pub fn grip(&self, rover: &Rover) -> Vec3 {
        rover.pos + rover.rot * self.grip_local()
    }
    /// The claw's own facing in the world: it turns with the boom.
    pub fn claw_rot(&self, rover: &Rover) -> Quat {
        rover.rot * Quat::from_rotation_y(-self.swing - self.wrist)
    }

    /// Joint settings that would put the claw's grip on a point in the
    /// world: swing, elevation, boom length. `None` if it is out of reach.
    pub fn solve(&self, rover: &Rover, target: Vec3) -> Option<(f32, f32, f32)> {
        let d = rover.rot.inverse() * (target - rover.pos) - self.spec.base + Vec3::Y * self.spec.drop;
        let flat = d.x.hypot(d.z);
        let (elev, len) = (d.y.atan2(flat), d.length());
        let ok = (self.spec.min_len..=self.spec.max_len).contains(&len) && (ELEV_MIN..=ELEV_MAX).contains(&elev);
        ok.then(|| (d.x.atan2(-d.z), elev, len))
    }

    /// Aim for joint settings, taking the short way round.
    pub fn aim(&mut self, swing: f32, elev: f32) {
        let turn = (swing - self.want_swing + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        self.want_swing += turn;
        self.want_elev = elev.clamp(ELEV_MIN, ELEV_MAX);
    }

    /// Is the claw's grip within `slack` of a point in the world?
    pub fn at(&self, rover: &Rover, target: Vec3, slack: f32) -> bool {
        self.grip(rover).distance(target) < slack
    }

    /// Prefer an unobstructed sweep when there are several things to pick.
    /// A clear final pose alone can leave the jaws caught against a stem.
    pub fn clear_sweep(&self, world: &World, rover: &Rover, target: Vec3) -> bool {
        let Some((swing, elev, len)) = self.solve(rover, target) else { return false };
        let turn = (swing - self.swing + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let solids = rover_solids(rover);
        (1..=8).all(|k| {
            let t = k as f32 / 8.0;
            let at = self.local(self.swing + turn * t, self.elev + (elev - self.elev) * t, self.len + (len - self.len) * t);
            self.jam(world, rover, &solids, at) <= 0.03
        })
    }

    /// How far a claw at `g` (rover frame) is jammed into something solid.
    fn jam(&self, world: &World, rover: &Rover, solids: &[Solid], g: Vec3) -> f32 {
        let p = rover.pos + rover.rot * g;
        let tip = p - rover.up() * 0.03;
        let mut worst = world.ground(tip.x, tip.z).height - tip.y;
        // Its own body, unless it is carrying something to set down there.
        for s in solids.iter().filter(|s| s.rail.is_none()) {
            if let Some((_, depth)) = s.hit(p, 0.02, p + rover.up()) {
                worst = worst.max(depth + 0.03);
            }
        }
        for ob in world.solids_near(p.x, p.z) {
            let s = Solid { centre: ob.centre, rot: Quat::from_rotation_y(ob.yaw), half: ob.half, rail: None };
            if let Some((_, depth)) = s.hit(p, 0.02, p + Vec3::Y) {
                worst = worst.max(depth + 0.03);
            }
        }
        worst
    }

    /// Turn the joints towards where Chompy is aiming. A joint that
    /// would drive the claw into something solid stalls instead.
    pub fn drive(&mut self, world: &World, rover: &Rover, load_kg: f32, dt: f32) {
        // Beside a rover on its back the claw starts out in the ground.
        let limit = if self.plant.is_some() { 0.3 } else { 0.03 };
        // Folded and looking about, no joint moves and there is nothing to find out.
        let start = self.grip_local();
        let room = std::cell::OnceCell::new();
        // A loaded arm is a slow arm.
        let strain = self.strain.clamp(0.0, 1.0);
        let ease = (1.0 - 0.75 * strain * strain) / (1.0 + load_kg / 9.0);
        let twist = WRIST_SPEED * ease * dt;
        self.wrist += (self.want_wrist - self.wrist).clamp(-twist, twist);
        self.wrist %= std::f32::consts::TAU;
        // Each joint gathers speed and slows into its mark.
        let servo = |from: f32, rate: &mut f32, to: f32, top: f32, accel: f32| {
            let gap = to - from;
            let accel = accel * ease;
            let braking_speed = (2.0 * accel * gap.abs()).sqrt() * BRAKE_MARGIN;
            let want = gap.signum() * (top * ease).min(braking_speed).min(gap.abs() / dt);
            *rate += (want - *rate).clamp(-accel * dt, accel * dt);
            from + *rate * dt
        };
        // Already in something, as when the rover was driven against it, the
        // boom may move any way that gets it out.
        let caught = self.boom_meets(rover, (self.swing, self.elev, self.len), self.bow);
        let free = |arm: &Arm, swing: f32, elev: f32, len: f32| {
            if (swing, elev, len) == (arm.swing, arm.elev, arm.len) {
                return true;
            }
            let (solids, now) = room.get_or_init(|| {
                let solids = rover_solids(rover);
                let now = arm.jam(world, rover, &solids, start).max(limit);
                (solids, now)
            });
            arm.jam(world, rover, solids, arm.local(swing, elev, len)) <= *now && (caught || !arm.boom_meets(rover, (swing, elev, len), arm.bow))
        };
        // The elbow shifts as it goes, never into anything.
        for k in 0..2 {
            let mut bow = self.bow;
            bow[k] += (self.want_bow[k] - bow[k]).clamp(-1.4 * dt, 1.4 * dt);
            if bow != self.bow && (caught || !self.boom_meets(rover, (self.swing, self.elev, self.len), bow)) {
                self.bow = bow;
            }
        }
        let swing = servo(self.swing, &mut self.rates[0], self.want_swing, SWING_SPEED, JOINT_ACCEL);
        if free(self, swing, self.elev, self.len) {
            self.swing = swing;
        } else {
            self.want_swing = self.swing;
            self.rates[0] = 0.0;
        }
        let elev = servo(self.elev, &mut self.rates[1], self.want_elev, LIFT_SPEED, JOINT_ACCEL);
        if free(self, self.swing, elev, self.len) {
            self.elev = elev;
        } else {
            self.want_elev = self.elev;
            self.rates[1] = 0.0;
        }
        let len = servo(self.len, &mut self.len_rate, self.want_len, BOOM_SPEED, BOOM_ACCEL);
        let len = len.clamp(self.spec.min_len, self.spec.max_len);
        if free(self, self.swing, self.elev, len) {
            self.len = len;
        } else {
            self.len_rate = 0.0;
        }
        let want = if self.held.is_some() {
            self.grasp
        } else if self.closed {
            0.012
        } else {
            self.mouth
        };
        self.gap += (want - self.gap).clamp(-JAW_SPEED * dt, JAW_SPEED * dt);
    }

    /// Width across the fingers, if the jaws can span this load.
    pub fn grasp_width(&self, item: &Item, rover: &Rover) -> Option<f32> {
        let across = item.rot.inverse() * (self.claw_rot(rover) * Vec3::X);
        let width = item.width(across);
        (width <= self.spec.jaw + 0.02).then_some(width.min(self.spec.jaw))
    }

    /// Take hold of this, as it stands, wherever on it the claw is.
    pub fn take(&mut self, item: &Item, i: usize, rover: &Rover) {
        let anchor = (item.rot.inverse() * (self.grip(rover) - item.pos)).clamp(-item.half, item.half);
        self.closed = true;
        self.grasp = self.grasp_width(item, rover).unwrap_or(self.spec.jaw);
        self.held = Some(Held { item: i, anchor: anchor.to_array(), rel: (self.claw_rot(rover).inverse() * item.rot).to_array() });
        (self.rates, self.len_rate) = ([0.0; 2], 0.0);
    }

    /// Close the claw. It takes hold of the first loose thing it is around.
    pub fn close(&mut self, items: &mut [Item], rover: &Rover) -> Option<usize> {
        self.closed = true;
        if self.held.is_some() {
            return None;
        }
        // The joints pause as the fingers close.
        (self.rates, self.len_rate) = ([0.0; 2], 0.0);
        (self.want_swing, self.want_elev) = (self.swing, self.elev);
        let g = self.grip(rover);
        let claw = self.claw_rot(rover);
        for (i, it) in items.iter_mut().enumerate().filter(|(_, it)| !it.carried) {
            let q = it.rot.inverse() * (g - it.pos);
            let slack = Vec3::splat(0.035);
            if q.abs().cmpgt(it.half + slack).any() {
                continue;
            }
            let Some(width) = self.grasp_width(it, rover) else {
                continue;
            };
            let anchor = q.clamp(-it.half, it.half);
            it.wake();
            it.acquired |= it.kind.comes_off();
            self.grasp = width;
            self.held = Some(Held { item: i, anchor: anchor.to_array(), rel: (claw.inverse() * it.rot).to_array() });
            return Some(i);
        }
        None
    }

    /// Open the claw, letting go of whatever it has.
    pub fn open(&mut self) -> Option<usize> {
        self.closed = false;
        self.chompy.took_off = false;
        self.held.take().map(|h| h.item)
    }

    /// Carry what the claw holds, and lean on what the claw touches. Returns
    /// what has been pulled out of it.
    pub fn hold(&mut self, world: &World, rover: &mut Rover, items: &mut [Item], dt: f32) -> Option<usize> {
        let g_local = self.grip_local();
        let g = rover.pos + rover.rot * g_local;
        // The claw moves with the chassis and with its own joints.
        let v = rover.point_vel(g) + rover.rot * ((g_local - self.last_grip) / dt);
        self.last_grip = g_local;
        self.strain = hold::pull(self, rover);
        if self.plant.is_some() {
            return None;
        }
        let out = g_local - self.spec.base;
        let strength = (self.spec.torque / out.x.hypot(out.z).max(0.05)).min(self.spec.strength);
        let mut slipped = None;
        // The claw on the ground: the rover levers itself against it.
        let tip = g - rover.up() * 0.03;
        let ground = world.ground(tip.x, tip.z);
        let depth = ground.height - tip.y;
        if depth > 0.0 && self.held.is_none() {
            let n = world.normal(tip.x, tip.z);
            let vn = v.dot(n);
            let load = (9000.0 * depth - 120.0 * vn).clamp(0.0, strength);
            let vt = v - n * vn;
            let f = n * load - vt * (0.8 * load / vt.length().max(0.1));
            rover.shove(tip, f);
            self.strain = load / strength;
        }
        if let Some(held) = self.held {
            let Some(it) = items.get_mut(held.item) else {
                self.held = None;
                return None;
            };
            let a = it.pos + it.rot * Vec3::from(held.anchor);
            let gap = g - a;
            if gap.length() > SLIP || !gap.is_finite() {
                // Pulled out of the claw.
                self.held = None;
                slipped = Some(held.item);
            } else {
                let m = it.mass;
                let mut f = gap * (m * 1800.0) + (v - it.point_vel(a)) * (m * 60.0);
                let pull = f.length();
                if pull > strength {
                    f *= strength / pull;
                }
                self.strain = (pull / strength).min(1.0);
                it.shove(a, f);
                rover.shove(g, -f);
                // Keep it facing the way it was taken.
                let want = self.claw_rot(rover) * Quat::from_array(held.rel);
                let mut err = want * it.rot.inverse();
                if err.w < 0.0 {
                    err = -err;
                }
                let (axis, angle) = err.to_axis_angle();
                // A long load rolls around its shaft much more easily than it
                // swings end over end. Apply damping in its principal axes.
                let accel = axis * angle * 1400.0 + (rover.ang - it.ang) * 70.0;
                let torque = it.rot * (it.inertia() * (it.rot.inverse() * accel));
                let t = torque.clamp_length_max(self.spec.strength * 0.06);
                it.twist(t);
                rover.twist -= t;
            }
        }
        slipped
    }
}

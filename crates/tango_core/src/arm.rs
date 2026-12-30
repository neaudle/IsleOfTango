// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's arm: a small crane bolted anywhere on the lid, or left at
//! home (`kit.rs`). It swings, lifts and telescopes, and ends in
//! a claw that hangs straight down.
//!
//! The arm is part of the machine. Whatever the claw carries hangs from the
//! rover at the claw, so a heavy thing held far out to one side leans the
//! chassis and can tip it. The claw pressed on the ground pushes the rover
//! the other way. The arm is only so strong: ask too much and the load
//! lags, sags and finally slips out of the claw.
//!
//! Closed on nothing loose, the claw bites whatever it is touching: turf,
//! mud, a crack in the rock, a fence rail. From then on the arm works
//! against the island instead of a parcel, and running the boom in hauls
//! the rover towards its claw. Soft ground only holds so much before the
//! fingers rake through it; a post does not give at all.
//!
//! With `quick` set the joints are aimed by `chompy.rs` instead of a hand.

use crate::cargo::{Item, Solid, rover_solids};
use crate::chompy::{Chompy, bowed};
use crate::kit::{CRANE_HOME, Mount};
use crate::rover::{Controls, Rover};
use crate::world::{Look, Obstacle, Surface, World};
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug)]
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
            base: Self::shoulder(rover, CRANE_HOME),
            min_len: 0.19,
            max_len: 1.0,
            drop: 0.10,
            strength: 150.0,
            torque: 48.0,
            jaw: 0.30,
        }
    }

    fn shoulder(rover: &Rover, foot: Mount) -> Vec3 {
        foot.at(&rover.spec) + Vec3::Y * 0.09
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Held {
    pub item: usize,
    /// Where the claw has hold of it, in the item's own frame.
    pub anchor: [f32; 3],
    /// The item's facing relative to the claw when it was taken.
    pub rel: [f32; 4],
}

/// A hold on the island itself.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bite {
    /// Where the fingers are set, in the world.
    pub at: [f32; 3],
    /// The most this ground holds before the fingers rake through it, N.
    /// `None` for something that does not give: rock, a post, a rail.
    pub hold: Option<f32>,
}

/// What a closed claw can hang on to in each kind of ground, N. Paving and
/// steel plate give the fingers nothing to close on.
pub fn purchase(surface: Surface) -> Option<Option<f32>> {
    match surface {
        Surface::Asphalt | Surface::Deck => None,
        Surface::Rock => Some(None),
        Surface::Grass => Some(Some(130.0)),
        Surface::Dirt => Some(Some(110.0)),
        Surface::Gravel => Some(Some(75.0)),
        Surface::Mud => Some(Some(65.0)),
        Surface::Snow => Some(Some(55.0)),
        Surface::Sand => Some(Some(45.0)),
        // A bed under water is packed hard and stony: a drowned rover's
        // one way out is to claw along it.
        Surface::Water => Some(Some(120.0)),
    }
}

// Unloaded joint limits in radians and seconds. Start braking a little
// before the theoretical stopping distance to allow for discrete steps.
const SWING_SPEED: f32 = 2.4;
const LIFT_SPEED: f32 = 1.6;
const JOINT_ACCEL: f32 = 16.0;
const BRAKE_MARGIN: f32 = 0.92;
// The same when Chompy has them, with the boom's own in m/s.
const SNAP_SWING: f32 = 9.0;
const SNAP_LIFT: f32 = 6.5;
const SNAP_ACCEL: f32 = 95.0;
const SNAP_BOOM: f32 = 4.0;
const SNAP_BOOM_ACCEL: f32 = 55.0;
/// The most the flexing segment bends the boom aside, m, and what share of
/// the way along it that is.
pub const FLEX: f32 = 0.14;
pub const APEX: f32 = 0.6;
/// Half the thickness of the boom, m.
const BOOM: f32 = 0.02;

/// Spring and damper between the claw and what it has bitten, N/m, N s/m.
const BITE_K: f32 = 4000.0;
const BITE_D: f32 = 260.0;
/// The joints stop working against a bite once the claw is this far off it.
const BITE_STRETCH: f32 = 0.05;
/// Dragged this far off a hold that will not give, the fingers come away.
const BITE_TEAR: f32 = 0.14;

#[derive(Clone, Debug)]
pub struct Arm {
    pub spec: ArmSpec,
    /// Where on the lid it stands. `None`: it is off, and does nothing.
    pub foot: Option<Mount>,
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
    /// What the closed claw has hold of when it is not a loose thing.
    pub bite: Option<Bite>,
    /// Gap between the claw's fingers, m, for drawing.
    pub gap: f32,
    /// How much of its strength the arm is using, 0..1.
    pub strain: f32,
    /// The claw is pressed against the ground.
    pub pressing: bool,
    /// Width of the thing in the claw, m.
    grasp: f32,
    /// How fast the swing and lift joints are turning, rad/s.
    rates: [f32; 2],
    last_grip: Vec3,
    pub chompy: Chompy,
    /// Chompy has the joints, and aims the boom and wrist as well.
    pub quick: bool,
    pub want_len: Option<f32>,
    pub want_wrist: Option<f32>,
    len_rate: f32,
    /// How far the flexing segment holds the boom to the right of straight,
    /// and over it, m.
    pub bow: [f32; 2],
    pub want_bow: [f32; 2],
    /// What the boom must not go through while it is quick.
    pub wary: Vec<Solid>,
    /// How far open the jaws are with nothing in them, while it is quick, m.
    pub mouth: f32,
    /// 1 with the head up and looking along `regard` (in the rover's frame),
    /// 0 with it hanging to take hold. Only for drawing.
    pub gaze: f32,
    pub regard: Vec3,
}

#[derive(Serialize, Deserialize)]
pub struct ArmSave {
    #[serde(default)]
    pub wrist: f32,
    pub swing: f32,
    pub elev: f32,
    pub len: f32,
    pub closed: bool,
    pub held: Option<Held>,
    #[serde(default)]
    pub bite: Option<Bite>,
}

/// What the claw just did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ClawEvent {
    Took(usize),
    Slipped(usize),
    /// The rover was dragged off something the claw had hold of.
    Tore,
}

pub const ELEV_MIN: f32 = -1.25;
pub const ELEV_MAX: f32 = 1.35;
/// Stowed: held up over the nose, clear of the rack.
const STOW: (f32, f32) = (0.0, 0.55);

impl Arm {
    /// At work: something in the claw, or the boom on the move.
    pub fn busy(&self) -> bool {
        self.held.is_some() || self.bite.is_some() || self.rates.iter().any(|r| r.abs() > 0.05)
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
            bite: None,
            gap: spec.jaw,
            strain: 0.0,
            pressing: false,
            grasp: 0.0,
            rates: [0.0; 2],
            last_grip: Vec3::ZERO,
            foot: Some(CRANE_HOME),
            chompy: Chompy::default(),
            quick: false,
            want_len: None,
            want_wrist: None,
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

    /// Keep it standing where the kit has it.
    pub fn stand(&mut self, rover: &Rover, foot: Option<Mount>) {
        let base = foot.map(|foot| ArmSpec::shoulder(rover, foot));
        if self.foot == foot && base.is_none_or(|base| base == self.spec.base) {
            return;
        }
        self.foot = foot;
        match base {
            Some(base) => self.spec.base = base,
            None => {
                self.open();
            }
        }
        self.last_grip = self.grip_local();
    }

    /// Back to waiting for a hand.
    pub fn hand_over(&mut self) {
        (self.quick, self.want_len, self.want_wrist, self.len_rate) = (false, None, None, 0.0);
        (self.want_bow, self.gaze, self.mouth) = ([0.0; 2], 0.0, self.spec.jaw);
        (self.want_swing, self.want_elev) = (self.swing, self.elev);
        self.wary.clear();
        self.chompy.start(Default::default());
    }

    /// The middle of the boom this share of the way out, in the rover's frame,
    /// for a swing, elevation and length and a bend in it.
    pub fn along(&self, (swing, elev, len): (f32, f32, f32), bow: [f32; 2], t: f32) -> Vec3 {
        let (sin, cos) = elev.sin_cos();
        let aside = Vec3::new(bow[0], bow[1] * cos, bow[1] * sin) * bowed(t);
        self.spec.base + Quat::from_rotation_y(-swing) * (Vec3::new(0.0, sin, -cos) * (len * t) + aside)
    }

    /// Would the boom, held like this, be in something it is wary of?
    pub fn boom_meets(&self, rover: &Rover, pose: (f32, f32, f32), bow: [f32; 2]) -> bool {
        !self.wary.is_empty() && (3..=10).any(|k| {
            let p = rover.pos + rover.rot * self.along(pose, bow, k as f32 * 0.1);
            self.wary.iter().any(|s| s.hit(p, BOOM, p + Vec3::Y).is_some())
        })
    }

    /// Fold it up towards the side it faces.
    pub fn stow(&mut self) {
        self.open();
        self.swing = STOW.0 + self.foot.unwrap_or_default().turn.angle();
        (self.elev, self.len, self.wrist) = (STOW.1, self.spec.min_len, 0.0);
        (self.want_swing, self.want_elev, self.rates, self.len_rate) = (self.swing, self.elev, [0.0; 2], 0.0);
        self.bow = [0.0; 2];
        self.last_grip = self.grip_local();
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

    /// Move the aim by a little: swing clockwise, lift up.
    pub fn nudge(&mut self, swing: f32, lift: f32) {
        // Allow just enough lead to reach full joint speed before braking.
        // On reversal, discard queued travel on that axis. The motor still
        // has to brake the moving load before it can follow the correction.
        let steer = |at: f32, target: f32, delta: f32, speed: f32| {
            if delta == 0.0 {
                return target;
            }
            let pending = target - at;
            let keep = if pending * delta < 0.0 { 0.0 } else { pending };
            let lead = (speed / BRAKE_MARGIN).powi(2) / (2.0 * JOINT_ACCEL);
            at + (keep + delta).clamp(-lead, lead)
        };
        self.want_swing = steer(self.swing, self.want_swing, swing, SWING_SPEED);
        self.want_elev = steer(self.elev, self.want_elev, lift, LIFT_SPEED).clamp(ELEV_MIN, ELEV_MAX);
    }

    /// Joint settings that would put the claw's grip on a point in the
    /// world: swing, elevation, boom length. `None` if it is out of reach.
    pub fn solve(&self, rover: &Rover, target: Vec3) -> Option<(f32, f32, f32)> {
        self.foot?;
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

    /// Work towards putting the claw's grip on a point in the world, the
    /// way a careful operator would: lift clear, swing round, then lower.
    /// Returns the boom control to hold meanwhile, or `None` if the point
    /// is out of reach from here.
    pub fn steer_to(&mut self, rover: &Rover, target: Vec3) -> Option<f32> {
        let (swing, elev, len) = self.solve(rover, target)?;
        let turn = (swing - self.swing + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let lined_up = turn.abs() < 0.06;
        // Carry things just clear of the rack's rails, no higher: a load
        // held high and far out is what puts a rover on its nose.
        let carry = elev.max((0.18 / self.len).min(1.0).asin());
        self.aim(swing, if lined_up && (len - self.len).abs() < 0.03 { elev } else { carry });
        if !lined_up && (self.elev - carry).abs() > 0.1 {
            // Lift before swinging.
            self.want_swing = self.swing;
        }
        // Draw the boom in on the way round; run it out only once lined up.
        let boom = ((len - self.len) * 25.0).clamp(-1.0, 1.0);
        Some(if lined_up { boom } else { boom.min(0.0) })
    }

    /// Is the claw's grip within `slack` of a point in the world?
    pub fn at(&self, rover: &Rover, target: Vec3, slack: f32) -> bool {
        self.grip(rover).distance(target) < slack
    }

    /// How far a claw at `g` (rover frame) is jammed into something solid.
    fn jam(&self, world: &World, rover: &Rover, solids: &[Solid], g: Vec3) -> f32 {
        let p = rover.pos + rover.rot * g;
        let tip = p - rover.up() * 0.03;
        let mut worst = world.ground(tip.x, tip.z).height - tip.y;
        // Its own body, unless it is carrying something to set down there.
        for s in solids.iter().take(2) {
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

    /// Turn the joints towards where the driver is aiming. A joint that
    /// would drive the claw into something solid stalls instead.
    pub fn drive(&mut self, world: &World, rover: &Rover, input: &Controls, load_kg: f32, dt: f32) {
        if self.foot.is_none() {
            return;
        }
        let solids = rover_solids(rover);
        let limit = 0.03;
        let now = self.jam(world, rover, &solids, self.grip_local()).max(limit);
        // A loaded arm is a slow arm.
        let strain = self.strain.clamp(0.0, 1.0);
        let ease = if self.quick {
            (1.0 - 0.75 * strain * strain) / (1.0 + load_kg / 9.0)
        } else {
            (1.0 - 0.9 * strain * strain).min(1.0 / (1.0 + load_kg / 4.0))
        };
        // A full turn takes three seconds unloaded. Keep small taps precise.
        self.wrist += match self.want_wrist {
            Some(want) if input.wrist == 0.0 => (want - self.wrist).clamp(-14.0 * ease * dt, 14.0 * ease * dt),
            _ => input.wrist.clamp(-1.0, 1.0) * (std::f32::consts::TAU / 3.0) * ease * dt,
        };
        self.wrist %= std::f32::consts::TAU;
        let (top_swing, top_lift, joint_accel) = if self.quick { (SNAP_SWING, SNAP_LIFT, SNAP_ACCEL) } else { (SWING_SPEED, LIFT_SPEED, JOINT_ACCEL) };
        // Each joint gathers speed and slows into its mark.
        let servo = |from: f32, rate: &mut f32, to: f32, top: f32, accel: f32| {
            let gap = to - from;
            let accel = accel * ease;
            let braking_speed = (2.0 * accel * gap.abs()).sqrt() * BRAKE_MARGIN;
            let want = gap.signum() * (top * ease).min(braking_speed).min(gap.abs() / dt);
            *rate += (want - *rate).clamp(-accel * dt, accel * dt);
            from + *rate * dt
        };
        // With a bite on the island the claw can only go where its hold
        // lets it: a joint works until the arm is taut, then waits for the
        // rover to come along.
        let bite = self.bite.map(|b| Vec3::from(b.at));
        let off = |g: Vec3| bite.map_or(0.0, |a| (rover.pos + rover.rot * (g - Vec3::Y * 0.03)).distance(a));
        let taut = off(self.grip_local()).max(BITE_STRETCH);
        // Already in something, as when the rover was driven against it, the
        // boom may move any way that gets it out.
        let caught = self.boom_meets(rover, (self.swing, self.elev, self.len), self.bow);
        let free = |arm: &Arm, swing: f32, elev: f32, len: f32| {
            let g = arm.local(swing, elev, len);
            if bite.is_some() {
                return off(g) <= taut;
            }
            arm.jam(world, rover, &solids, g) <= now && (caught || !arm.boom_meets(rover, (swing, elev, len), arm.bow))
        };
        // The flexing segment gives as it goes, never into anything.
        for k in 0..2 {
            let mut bow = self.bow;
            bow[k] += (self.want_bow[k] - bow[k]).clamp(-1.4 * dt, 1.4 * dt);
            if bow != self.bow && (caught || !self.boom_meets(rover, (self.swing, self.elev, self.len), bow)) {
                self.bow = bow;
            }
        }
        let swing = servo(self.swing, &mut self.rates[0], self.want_swing, top_swing, joint_accel);
        if free(self, swing, self.elev, self.len) {
            self.swing = swing;
        } else {
            self.want_swing = self.swing;
            self.rates[0] = 0.0;
        }
        let elev = servo(self.elev, &mut self.rates[1], self.want_elev, top_lift, joint_accel);
        if free(self, self.swing, elev, self.len) {
            self.elev = elev;
        } else {
            self.want_elev = self.elev;
            self.rates[1] = 0.0;
        }
        let len = match self.want_len {
            Some(want) => servo(self.len, &mut self.len_rate, want, SNAP_BOOM, SNAP_BOOM_ACCEL),
            None => self.len + input.reach.clamp(-1.0, 1.0) * 0.42 * ease * dt,
        };
        let len = len.clamp(self.spec.min_len, self.spec.max_len);
        if free(self, self.swing, self.elev, len) {
            self.len = len;
        } else {
            self.len_rate = 0.0;
        }
        let want = if self.held.is_some() {
            self.grasp
        } else if self.bite.is_some() {
            0.05
        } else if self.closed {
            0.012
        } else if self.quick {
            self.mouth
        } else {
            self.spec.jaw
        };
        let snap = if self.quick { 3.0 } else { 0.9 };
        self.gap += (want - self.gap).clamp(-snap * dt, snap * dt);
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

    /// Work the hold on a tool along to the end of its handle, and turn it so
    /// that it stands this far forward of hanging straight down, radians.
    pub fn hold_tool(&mut self, cock: f32, speed: f32, dt: f32) {
        let Some(held) = &mut self.held else { return };
        let to = crate::chompy::HANDLE;
        let at = Vec3::from(held.anchor);
        held.anchor = (at + (to - at).clamp_length_max(0.7 * dt)).to_array();
        let (is, want) = (Quat::from_array(held.rel), Quat::from_rotation_x(cock));
        let off = is.angle_between(want);
        held.rel = is.slerp(want, (speed * dt / off.max(1e-4)).min(1.0)).normalize().to_array();
        self.grasp = 0.03;
    }

    /// How far forward the tool in the claw stands now.
    pub fn cocked(&self) -> f32 {
        self.held.map_or(0.0, |h| {
            let down = Quat::from_array(h.rel) * Vec3::NEG_Y;
            (-down.z).atan2(-down.y)
        })
    }

    /// Close the claw. It takes hold of the first loose thing it is around.
    pub fn close(&mut self, items: &mut [Item], rover: &Rover) -> Option<usize> {
        self.foot?;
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
            self.grasp = width;
            self.held = Some(Held { item: i, anchor: anchor.to_array(), rel: (claw.inverse() * it.rot).to_array() });
            return Some(i);
        }
        None
    }

    /// Set the closed, empty claw into whatever it is touching: the ground
    /// under its fingers, or something standing that is narrow enough to
    /// close on. Returns whether it found a hold.
    pub fn bite(&mut self, world: &World, rover: &Rover) -> bool {
        if self.held.is_some() || self.bite.is_some() {
            return false;
        }
        self.bite = self.contact(world, rover);
        self.bite.is_some()
    }

    pub fn can_hook(&self, ob: &Obstacle) -> bool {
        ob.look == Look::Rock || 2.0 * ob.half.x.min(ob.half.z) <= self.spec.jaw
    }

    /// Where empty fingers would catch at their current position.
    pub fn contact(&self, world: &World, rover: &Rover) -> Option<Bite> {
        self.foot?;
        let g = self.grip(rover);
        for ob in world.obstacles_near(g.x, g.z) {
            if self.can_hook(ob) && ob.to_local(g).abs().cmple(ob.half + 0.06).all() {
                return Some(Bite { at: g.to_array(), hold: None });
            }
        }
        let tip = g - rover.up() * 0.03;
        let ground = world.ground(tip.x, tip.z);
        if tip.y - ground.height < 0.04
            && let Some(hold) = purchase(ground.surface)
        {
            return Some(Bite { at: Vec3::new(tip.x, tip.y.min(ground.height), tip.z).to_array(), hold });
        }
        None
    }

    /// Open the claw, letting go of whatever it has.
    pub fn open(&mut self) -> Option<usize> {
        self.closed = false;
        self.bite = None;
        self.held.take().map(|h| h.item)
    }

    /// Carry what the claw holds, and lean on what the claw touches.
    pub fn hold(&mut self, world: &World, rover: &mut Rover, items: &mut [Item], dt: f32) -> Option<ClawEvent> {
        if self.foot.is_none() {
            (self.strain, self.pressing) = (0.0, false);
            return None;
        }
        let g_local = self.grip_local();
        let g = rover.pos + rover.rot * g_local;
        // The claw moves with the chassis and with its own joints.
        let v = rover.point_vel(g) + rover.rot * ((g_local - self.last_grip) / dt);
        self.last_grip = g_local;
        self.strain = 0.0;
        self.pressing = false;
        let out = g_local - self.spec.base;
        let strength = (self.spec.torque / out.x.hypot(out.z).max(0.05)).min(self.spec.strength);
        let mut event = None;
        // The claw on the ground: the rover levers itself against it.
        let tip = g - rover.up() * 0.03;
        let ground = world.ground(tip.x, tip.z);
        let depth = ground.height - tip.y;
        if let Some(bite) = &mut self.bite {
            // The arm between the rover and a fixed point. Along the boom it
            // has the whole strength of the ram; across it, only what the
            // shoulder can turn.
            let a = Vec3::from(bite.at);
            let gap = a - tip;
            let boom = (rover.rot * out).normalize_or_zero();
            let f = gap * BITE_K - v * BITE_D;
            let along = (boom * f.dot(boom)).clamp_length_max(self.spec.strength);
            let across = (f - boom * f.dot(boom)).clamp_length_max(strength);
            let mut f = along + across;
            self.strain = (along.length() / self.spec.strength).max(across.length() / strength);
            match bite.hold {
                Some(hold) if f.length() > hold => {
                    // The ground gives: the fingers rake through it and
                    // keep what resistance it has.
                    f *= hold / f.length();
                    let mut at = tip + gap.normalize_or_zero() * (hold / BITE_K);
                    // They plough along it. Hauling straight up does not
                    // bring the turf with it: the arm is taut and waits.
                    at.y = at.y.min(world.ground(at.x, at.z).height);
                    bite.at = at.to_array();
                    self.strain = 1.0;
                }
                _ if gap.length() > BITE_TEAR || !gap.is_finite() => {
                    self.bite = None;
                    return Some(ClawEvent::Tore);
                }
                _ => {}
            }
            rover.shove(tip, f);
            self.pressing = true;
        } else if depth > 0.0 && self.held.is_none() {
            let n = world.normal(tip.x, tip.z);
            let vn = v.dot(n);
            let load = (9000.0 * depth - 120.0 * vn).clamp(0.0, strength);
            let vt = v - n * vn;
            let f = n * load - vt * (0.8 * load / vt.length().max(0.1));
            rover.shove(tip, f);
            self.strain = load / strength;
            self.pressing = load > 5.0;
        }
        if let Some(held) = self.held {
            let Some(it) = items.get_mut(held.item) else {
                self.held = None;
                return None;
            };
            let a = it.pos + it.rot * Vec3::from(held.anchor);
            let gap = g - a;
            if gap.length() > 0.14 || !gap.is_finite() {
                // Pulled out of the claw.
                self.held = None;
                event = Some(ClawEvent::Slipped(held.item));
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
        event
    }

    pub fn save(&self) -> ArmSave {
        ArmSave { wrist: self.wrist, swing: self.swing, elev: self.elev, len: self.len, closed: self.closed, held: self.held, bite: self.bite }
    }
    pub fn restore(&mut self, s: &ArmSave, items: &[Item]) {
        if !(s.wrist.is_finite() && s.swing.is_finite() && s.elev.is_finite() && s.len.is_finite()) {
            return;
        }
        self.swing = s.swing;
        self.wrist = s.wrist;
        self.elev = s.elev.clamp(ELEV_MIN, ELEV_MAX);
        self.len = s.len.clamp(self.spec.min_len, self.spec.max_len);
        self.want_swing = self.swing;
        self.want_elev = self.elev;
        self.closed = s.closed;
        self.held = s.held.filter(|h| h.item < items.len());
        self.bite = s.bite.filter(|b| s.closed && self.held.is_none() && Vec3::from(b.at).is_finite());
        self.gap = if let Some(h) = self.held {
            let across = Quat::from_array(h.rel).inverse() * Vec3::X;
            self.grasp = items[h.item].width(across).min(self.spec.jaw);
            self.grasp
        } else if s.closed {
            0.012
        } else {
            self.spec.jaw
        };
        self.last_grip = self.grip_local();
    }
}

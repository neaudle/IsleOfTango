// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's arm: a small crane on the nose of the lid. It swings, lifts
//! and telescopes, and ends in a claw that hangs straight down.
//!
//! The arm is part of the machine. Whatever the claw carries hangs from the
//! rover at the claw, so a heavy thing held far out to one side leans the
//! chassis and can tip it. The claw pressed on the ground pushes the rover
//! the other way. The arm is only so strong: ask too much and the load
//! lags, sags and finally slips out of the claw.

use crate::cargo::{Item, Solid, rover_solids};
use crate::rover::{Controls, Rover};
use crate::world::World;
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
        let (h, o) = (rover.spec.body_half, rover.spec.body_offset);
        ArmSpec {
            base: Vec3::new(o.x, o.y + h.y + 0.09, -h.z + 0.06),
            min_len: 0.19,
            max_len: 0.80,
            drop: 0.10,
            strength: 150.0,
            torque: 48.0,
            jaw: 0.30,
        }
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

#[derive(Clone, Debug)]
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
    /// The claw is pressed against the ground.
    pub pressing: bool,
    /// Width of the thing in the claw, m.
    grasp: f32,
    /// How fast the swing and lift joints are turning, rad/s.
    rates: [f32; 2],
    last_grip: Vec3,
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
}

/// What the claw just did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ClawEvent {
    Took(usize),
    Slipped(usize),
}

pub const ELEV_MIN: f32 = -1.25;
pub const ELEV_MAX: f32 = 1.35;
/// Stowed: held up over the nose, clear of the rack.
const STOW: (f32, f32) = (0.0, 0.55);

impl Arm {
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
            pressing: false,
            grasp: 0.0,
            rates: [0.0; 2],
            last_grip: Vec3::ZERO,
            spec,
        };
        arm.last_grip = arm.grip_local();
        arm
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
        self.want_swing += swing;
        self.want_elev = (self.want_elev + lift).clamp(ELEV_MIN, ELEV_MAX);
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
        for ob in world.obstacles_near(p.x, p.z) {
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
        if rover.flooded {
            return;
        }
        let solids = rover_solids(rover);
        let limit = 0.03;
        let now = self.jam(world, rover, &solids, self.grip_local()).max(limit);
        // A loaded arm is a slow arm.
        let strain = self.strain.clamp(0.0, 1.0);
        let ease = (1.0 - 0.9 * strain * strain).min(1.0 / (1.0 + load_kg / 4.0));
        // A full turn takes three seconds unloaded. Keep small taps precise.
        self.wrist += input.wrist.clamp(-1.0, 1.0) * (std::f32::consts::TAU / 3.0) * ease * dt;
        self.wrist %= std::f32::consts::TAU;
        // Each joint gathers speed and slows into its mark.
        let servo = |from: f32, rate: &mut f32, to: f32, top: f32| {
            let gap = to - from;
            let accel = 16.0 * ease;
            let want = gap.signum() * (top * ease).min((2.0 * accel * gap.abs()).sqrt() * 0.7);
            *rate += (want - *rate).clamp(-accel * dt, accel * dt);
            from + *rate * dt
        };
        let swing = servo(self.swing, &mut self.rates[0], self.want_swing, 2.4);
        if self.jam(world, rover, &solids, self.local(swing, self.elev, self.len)) <= now {
            self.swing = swing;
        } else {
            self.want_swing = self.swing;
            self.rates[0] = 0.0;
        }
        let elev = servo(self.elev, &mut self.rates[1], self.want_elev, 1.6);
        if self.jam(world, rover, &solids, self.local(self.swing, elev, self.len)) <= now {
            self.elev = elev;
        } else {
            self.want_elev = self.elev;
            self.rates[1] = 0.0;
        }
        let len = (self.len + input.reach.clamp(-1.0, 1.0) * 0.42 * ease * dt).clamp(self.spec.min_len, self.spec.max_len);
        if self.jam(world, rover, &solids, self.local(self.swing, self.elev, len)) <= now {
            self.len = len;
        }
        let want = if self.held.is_some() {
            self.grasp
        } else if self.closed {
            0.012
        } else {
            self.spec.jaw
        };
        self.gap += (want - self.gap).clamp(-0.9 * dt, 0.9 * dt);
    }

    /// Width across the fingers, if the jaws can span this load.
    pub fn grasp_width(&self, item: &Item, rover: &Rover) -> Option<f32> {
        let across = item.rot.inverse() * (self.claw_rot(rover) * Vec3::X);
        let width = 2.0 * (across.abs() * item.half).element_sum();
        (width <= self.spec.jaw + 0.02).then_some(width.min(self.spec.jaw))
    }

    /// Close the claw. It takes hold of the first loose thing it is around.
    pub fn close(&mut self, items: &mut [Item], rover: &Rover) -> Option<usize> {
        self.closed = true;
        if self.held.is_some() || rover.flooded {
            return None;
        }
        // The joints pause as the fingers close.
        self.rates = [0.0; 2];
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

    /// Open the claw, letting go of whatever it has.
    pub fn open(&mut self) -> Option<usize> {
        self.closed = false;
        self.held.take().map(|h| h.item)
    }

    /// Carry what the claw holds, and lean on what the claw touches.
    pub fn hold(&mut self, world: &World, rover: &mut Rover, items: &mut [Item], dt: f32) -> Option<ClawEvent> {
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
        if rover.flooded {
            return self.open().map(ClawEvent::Slipped);
        }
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
        ArmSave { wrist: self.wrist, swing: self.swing, elev: self.elev, len: self.len, closed: self.closed, held: self.held }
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
        self.gap = if let Some(h) = self.held {
            let across = Quat::from_array(h.rel).inverse() * Vec3::X;
            self.grasp = (2.0 * (across.abs() * items[h.item].half).element_sum()).min(self.spec.jaw);
            self.grasp
        } else if s.closed {
            0.012
        } else {
            self.spec.jaw
        };
        self.last_grip = self.grip_local();
    }
}

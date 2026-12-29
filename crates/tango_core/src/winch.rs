// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A small drum winch with a grapnel on a cord, somebody's rescue gear.
//!
//! It goes on either bumper, where the cord runs straight out over its
//! roller, or anywhere on the lid (`kit.rs`), where the cord runs over the
//! side it faces and down to an eye at hub height. It throws its hook out
//! that way on a spring. The hook is a real thing on a real line: it flies, lands
//! and lies where it fell until the line drags it. Dragged, it catches on
//! whatever stands in its way, a rock, a post, a fence, and that holds
//! anything the cooler can pull. In open ground it digs in, and how well
//! depends on the ground: turf holds about a cooler's weight, loose gravel
//! half of that, sand and bog very little, bare rock and tar nothing at
//! all. A steady pull beds it deeper, until it holds half as much again. The
//! drum eases off before it pulls a dug hook loose, but a rover sliding back
//! can still tear it out. Then the hook has to be dragged a way before it
//! bites again.
//!
//! The drum has a lever with three places. In winds the line on, and with
//! the hook set that hauls the rover towards it, up a bank its wheels
//! cannot climb or out of a bog. Out pays line off, so the rover can back
//! down a slope hanging on it: the drum keeps pace with it. Once the rover
//! stands still the line goes slack, and at a metre of that a set hook falls
//! free. Wound right up to a set hook the drum stops and holds, in case the
//! rover is hanging on it; in again takes the hook home.
//!
//! With nothing to pull the drum spins, so slack and an empty hook come in
//! at a brisk walk. With a load on the line it crawls.

use crate::loom::Wire;
use crate::rover::{GRAVITY, Rover};
use crate::world::{Surface, World};
use glam::{Vec2, Vec3, Vec3Swizzles};

/// How much cord is on the drum, m.
pub const LINE: f32 = 14.0;
/// How fast the drum winds in and pays out with a load on the line, m/s.
pub const REEL: f32 = 0.4;
pub const PAY: f32 = 0.6;
/// And how fast it does either with none, m/s.
pub const SPIN: f32 = 1.7;
/// How much pull it takes to bring it from the one down to the other, N: more
/// than an empty hook dragging over the ground.
const LIGHT: f32 = 45.0;
/// The most the motor can pull before it stalls, N: a little more than
/// the cooler weighs.
pub const PULL: f32 = 340.0;
/// How hard the spring throws the hook, m/s, and how steeply, rad.
pub const THROW: f32 = 11.0;
pub const LOFT: f32 = 0.62;
/// The farthest either side of straight out the thrower can be swung, rad.
pub const SWING: f32 = 1.2;
/// What a hook caught round something solid holds, N.
pub const FAST: f32 = 1500.0;
/// Closer to the drum than this, the hook is home, m.
const HOME: f32 = 0.3;
/// How far a hook is dragged over the ground before its flukes dig in,
/// and how much farther after it has torn out once, m.
const DIG: f32 = 0.3;
const REDIG: f32 = 0.9;
/// How long the line can ask for more than the hook holds before it goes, s.
const GIVE: f32 = 0.35;
/// How many times its first hold a dug hook has once a steady pull has bedded
/// it, and how long that takes, s.
const BEDDED: f32 = 1.5;
const BEDDING: f32 = 6.0;
/// Slack on a line being paid out that lets a set hook fall free, m.
const SLACK: f32 = 1.0;
/// The most slack a rover on the move is given, m, and how slowly it has to
/// be going to count as standing, m/s.
const EASY: f32 = 0.35;
const STILL: f32 = 0.06;
/// The cord's stretch: N for each metre it is stretched per metre of its
/// length, so a long line is springier than a short one. And what damps
/// it, N s/m.
const STIFF: f32 = 9000.0;
const DAMP: f32 = 420.0;
/// With less cord out than this the hook is at the roller, m.
const SHORT: f32 = 0.45;
/// What the motor draws turning free, W, and what share of its work
/// reaches the line.
const IDLE_W: f32 = 8.0;
const EFFICIENCY: f32 = 0.55;
/// What it draws stalled, all of it going to heat, W.
const STALL_W: f32 = 90.0;

/// Where the cord leaves the rover, in its own frame: over the roller of a
/// winch on a bumper. From one on the lid it goes down and out through an eye
/// at hub height, in the middle of the side it faces. Hauled on from up on
/// the lid, a cooler goes over its own wheels.
pub fn fairlead(spec: &crate::rover::RoverSpec) -> Vec3 {
    if let Some(end) = spec.layout.winch.on_bumper() {
        let (at, half) = crate::kit::Fitting::Winch.room(spec);
        return at + Vec3::new(0.0, 0.022 - half.y, end.sign() * half.z);
    }
    let out = spec.layout.winch.turn.out();
    let (middle, half) = spec.hull();
    // On a flank the eye is between the wheels.
    let along = if out.x == 0.0 { middle.z } else { 0.0 };
    Vec3::new(0.0, spec.wheels[0].attach.y - 0.02, along) + out * (half.dot(out.abs()) + 0.04)
}

/// How freely the drum turns against this pull: 1 with nothing on the line.
fn free(pulled: f32) -> f32 {
    (1.0 - pulled / LIGHT).clamp(0.0, 1.0)
}

/// What flukes dug into this ground hold, N, after `wet` (0..1) of rain.
pub fn hold(surface: Surface, wet: f32) -> f32 {
    let soft = 1.0 - 0.25 * wet.clamp(0.0, 1.0);
    match surface {
        Surface::Grass => 240.0 * soft,
        Surface::Dirt => 190.0 * soft,
        Surface::Gravel => 110.0,
        Surface::Sand => 80.0,
        Surface::Snow => 70.0,
        Surface::Mud => 60.0,
        Surface::Asphalt | Surface::Rock | Surface::Water | Surface::Deck => 0.0,
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Hook {
    /// On the drum.
    Stowed,
    Flying { pos: Vec3, vel: Vec3 },
    /// On the ground, holding nothing. `dragged` is how far the line has
    /// pulled it since it landed or tore out.
    Lying { pos: Vec3, dragged: f32 },
    /// Holding: dug in, or `fast` round something solid.
    Set { pos: Vec3, hold: f32, fast: bool },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum Lever {
    In,
    #[default]
    Hold,
    Out,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Change {
    /// The hook took hold: round something solid, or in the ground.
    Bit { fast: bool },
    /// It was asked for more than it holds.
    Tore,
    /// Slack let it fall out.
    Freed,
    /// Wound up short to a set hook, the drum stopped and is holding.
    Short,
    /// It is back on the drum.
    Home,
    /// The battery has nothing for the drum.
    Spent,
}

#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Winch {
    pub hook: Hook,
    /// Cord off the drum, m.
    pub out: f32,
    pub lever: Lever,
    /// What the line is pulling with, N.
    pub tension: f32,
    /// How fast the drum is turning, m/s of line: in is negative.
    pub turning: f32,
    /// What the motor is drawing, W.
    pub draw_w: f32,
    strain: f32,
    // Once dropped free, the hook trails home without digging in again.
    released: bool,
    /// The line has been wound up short to a set hook and is holding there.
    wound: bool,
}

impl Default for Winch {
    fn default() -> Self {
        Winch { hook: Hook::Stowed, out: 0.0, lever: Lever::Hold, tension: 0.0, turning: 0.0, draw_w: 0.0, strain: 0.0, released: false, wound: false }
    }
}

/// Is the hook up against something standing on the ground?
fn snagged(world: &World, p: Vec3) -> bool {
    const REACH: f32 = 0.06;
    world.obstacles_near(p.x, p.z).any(|o| {
        let l = o.to_local(p);
        l.x.abs() < o.half.x + REACH && l.z.abs() < o.half.z + REACH && l.y < o.half.y + REACH && l.y > -o.half.y - 0.5
    })
}

/// A cord drawn across a rock or rail lifts the flukes clear of the
/// soil until they reach it. Sample closer than the hook's diameter.
fn lifted(world: &World, hook: Vec3, fairlead: Vec3) -> bool {
    let steps = (hook.distance(fairlead) / 0.1).ceil() as usize;
    (1..steps).any(|i| snagged(world, hook.lerp(fairlead, i as f32 / steps as f32)))
}

impl Winch {
    pub fn stowed(&self) -> bool {
        self.hook == Hook::Stowed
    }

    /// Where the hook is, if it is off the drum.
    pub fn hook_at(&self) -> Option<Vec3> {
        match self.hook {
            Hook::Stowed => None,
            Hook::Flying { pos, .. } | Hook::Lying { pos, .. } | Hook::Set { pos, .. } => Some(pos),
        }
    }

    /// Is the hook holding, and if so is it round something solid?
    pub fn set(&self) -> Option<bool> {
        match self.hook {
            Hook::Set { fast, .. } => Some(fast),
            _ => None,
        }
    }

    /// It has been dropped free and is only trailing home.
    pub fn let_go(&self) -> bool {
        self.released
    }

    /// The hook has caught fast on something that is not part of the ground.
    pub fn catch(&mut self, pos: Vec3) {
        self.hook = Hook::Set { pos, hold: FAST, fast: true };
        self.strain = 0.0;
    }

    /// Put everything back on the drum at once.
    pub fn stow(&mut self) {
        *self = Winch::default();
    }

    /// Throw the hook from `from` towards `aim` (level, any length), on top
    /// of however the rover is moving.
    pub fn cast(&mut self, from: Vec3, aim: Vec2, carried: Vec3) -> bool {
        let aim = aim.normalize_or_zero();
        if !self.stowed() || aim == Vec2::ZERO {
            return false;
        }
        let (up, along) = LOFT.sin_cos();
        let vel = carried + Vec3::new(aim.x * along, up, aim.y * along) * THROW;
        *self = Winch { hook: Hook::Flying { pos: from, vel }, ..Winch::default() };
        self.out = 0.15;
        true
    }

    /// Move the lever; the same way again puts it back to hold. There is
    /// nothing to wind with the hook on the drum. Moved while the hook is
    /// in the air, it takes up as soon as the hook is down.
    pub fn pull_lever(&mut self, to: Lever) {
        if !self.stowed() {
            self.lever = if self.lever == to { Lever::Hold } else { to };
        }
    }

    /// One step: `fairlead` is where the line leaves the drum, in the world.
    pub fn step(&mut self, rover: &mut Rover, world: &World, fairlead: Vec3, wet: f32, dt: f32) -> Option<Change> {
        let pulled = self.tension;
        (self.tension, self.turning, self.draw_w) = (0.0, 0.0, 0.0);
        let mut change = None;
        match self.hook {
            Hook::Stowed => {
                self.lever = Lever::Hold;
                return None;
            }
            Hook::Flying { mut pos, mut vel } => {
                vel.y -= GRAVITY * dt;
                vel *= 1.0 - 0.12 * dt;
                pos += vel * dt;
                // The end of the cord snubs it.
                let reach = pos - fairlead;
                if reach.length() > LINE {
                    let dir = reach.normalize();
                    pos = fairlead + dir * LINE;
                    vel -= dir * vel.dot(dir).max(0.0);
                }
                self.out = ((pos - fairlead).length() + 0.15).min(LINE);
                let ground = world.height(pos.x, pos.z);
                self.hook = if pos.y > ground + 0.02 && snagged(world, pos) {
                    change = Some(Change::Bit { fast: true });
                    Hook::Set { pos, hold: FAST, fast: true }
                } else if pos.y <= ground {
                    Hook::Lying { pos: Vec3::new(pos.x, ground, pos.z), dragged: 0.0 }
                } else {
                    Hook::Flying { pos, vel }
                };
                return change;
            }
            _ => {}
        }
        match self.lever {
            Lever::In if !rover.powered(Wire::Winch) => {
                self.lever = Lever::Hold;
                change = Some(Change::Spent);
            }
            Lever::In => {
                // The harder the line pulls back, the slower the motor
                // turns, down to a stall; and the more it draws.
                let load = (pulled / PULL).clamp(0.0, 1.0);
                // Ease off as a buried hook nears its holding force. Leave
                // some give for wheel movement and take up again as soon
                // as the driver helps. The brake still holds against rollback.
                let feed = match self.hook {
                    Hook::Set { hold, fast: false, .. } => ((0.8 - pulled / hold) / 0.4).max(0.0),
                    _ => 1.0,
                };
                // On sagging batteries it weakens like the wheels. With the
                // converter's breaker out it stops and holds until that is in.
                let vigour = rover.vigour(Wire::Winch);
                let speed = (REEL * (1.0 - load).min(feed) + (SPIN - REEL) * free(pulled)) * vigour;
                self.out = (self.out - speed * dt).max(0.0);
                self.turning = -speed;
                if vigour > 0.0 {
                    self.draw_w = IDLE_W + pulled * speed / EFFICIENCY + STALL_W * load * load;
                }
            }
            Lever::Out => {
                // It keeps pace with a rover backing away from a set hook,
                // and does not drop the hook on it.
                let slack = match self.hook {
                    Hook::Set { pos, .. } => self.out - pos.distance(fairlead),
                    _ => 0.0,
                };
                let ahead = slack > EASY && rover.vel.length() > STILL;
                let speed = if ahead { 0.0 } else { PAY + (SPIN - PAY) * free(pulled) };
                self.out += speed * dt;
                self.turning = speed;
                if self.out >= LINE {
                    self.out = LINE;
                    self.lever = Lever::Hold;
                }
            }
            Lever::Hold => {}
        }
        match self.hook {
            Hook::Lying { mut pos, mut dragged } => {
                let reach = pos - fairlead;
                let over = reach.length() - self.out;
                if over > 0.0 {
                    // The line drags it over the ground towards the drum.
                    let step = over.min(reach.xz().length());
                    let to = pos.xz() - reach.xz().normalize_or_zero() * step;
                    pos = Vec3::new(to.x, world.height(to.x, to.y), to.y);
                    dragged += step;
                    self.tension = 12.0;
                    let grip = hold(world.ground(pos.x, pos.z).surface, wet);
                    if !self.released && snagged(world, pos + Vec3::Y * 0.05) {
                        self.hook = Hook::Set { pos, hold: FAST, fast: true };
                        return Some(Change::Bit { fast: true });
                    } else if !self.released && dragged >= DIG && grip > 0.0 && (pos - fairlead).length() > HOME * 3.0 && !lifted(world, pos, fairlead) {
                        self.hook = Hook::Set { pos, hold: grip, fast: false };
                        return Some(Change::Bit { fast: false });
                    }
                }
                self.hook = Hook::Lying { pos, dragged };
                if self.out <= HOME && (pos - fairlead).xz().length() < HOME {
                    self.stow();
                    return Some(Change::Home);
                }
            }
            Hook::Set { pos, hold, fast } => {
                let reach = pos - fairlead;
                let length = reach.length();
                if self.out > SHORT + 0.02 {
                    self.wound = false;
                }
                if self.lever == Lever::In && self.out <= SHORT {
                    // Wound right up to its hook, the drum stops and holds:
                    // the rover may be hanging on it. Asked again, it
                    // takes the hook out and home, whatever follows.
                    if self.wound {
                        self.stow();
                        return Some(Change::Home);
                    }
                    self.out = SHORT;
                    self.lever = Lever::Hold;
                    self.wound = true;
                    return Some(Change::Short);
                }
                if (self.lever == Lever::Out || self.turning > 0.0) && self.out - length > SLACK {
                    self.released = true;
                    self.strain = 0.0;
                    self.hook = Hook::Lying { pos, dragged: 0.0 };
                    self.lever = Lever::Hold;
                    return Some(Change::Freed);
                }
                let stretch = length - self.out;
                if stretch > 0.0 {
                    let dir = reach / length;
                    let parting = -rover.point_vel(fairlead).dot(dir);
                    let asked = (STIFF / self.out.max(1.5) * stretch + DAMP * parting).max(0.0);
                    self.tension = asked.min(hold * 1.15);
                    rover.shove(fairlead, dir * self.tension);
                    self.strain = if asked > hold { self.strain + dt } else { 0.0 };
                    if !fast && asked > hold * 0.4 && self.strain == 0.0 {
                        let fresh = self::hold(world.ground(pos.x, pos.z).surface, wet);
                        let bedded = (hold + fresh * (BEDDED - 1.0) / BEDDING * dt).min(fresh * BEDDED);
                        self.hook = Hook::Set { pos, hold: hold.max(bedded), fast };
                    }
                    if self.strain > GIVE {
                        self.strain = 0.0;
                        self.tension = 0.0;
                        self.hook = Hook::Lying { pos, dragged: if fast { 0.0 } else { DIG - REDIG } };
                        return Some(Change::Tore);
                    }
                } else {
                    self.strain = 0.0;
                }
            }
            _ => {}
        }
        change
    }
}

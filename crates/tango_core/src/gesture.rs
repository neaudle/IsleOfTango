// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a rover says with its body. It has no voice, but anybody watching
//! can see what the machine itself does:
//!
//! - lurched forward and back on the spot, it nods;
//! - with its front wheels swung side to side while it stands, it says hello;
//! - with its headlamps blinked, it hails whoever is out in front, from a
//!   good deal further off than the rest can be seen.
//!
//! Somebody hailed from close by also sees the state it is in: running
//! flat, or carrying what a neighbour is missing (`people/answers.rs`).
//!
//! None of this is a button. `Body` watches the chassis, the steering and
//! the lamps as the physics left them, so a nod is a nod however it was
//! made, and a rover stuck against a wall or on its side cannot make one.

use crate::rover::{Controls, Rover};
use glam::Vec3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Gesture {
    /// Lurched forward and back where it stands.
    Nod,
    /// Front wheels swung left and right at a standstill.
    Wiggle,
    /// Headlamps blinked.
    Flash,
}

/// How much the speed along the nose has to change for one lurch, m/s.
const LURCH: f32 = 0.3;
/// The longest a lurch or a swing of the wheels may take, s.
const LURCH_GAP: f32 = 1.0;
const SWING_GAP: f32 = 0.8;
/// A nod stays on the spot and is made slowly: further than this from
/// where it began, m, or faster than this, m/s, and it is only driving.
const NOD_ROOM: f32 = 1.2;
const NOD_SPEED: f32 = 1.6;
/// How far the wheels have to come back for one swing, of full lock.
const SWING: f32 = 0.35;
/// Slower than this, m/s, swinging the wheels is a wiggle and not steering.
const STANDING: f32 = 0.7;
/// Two flicks of the lamp switch this close together are a flash, s.
const FLASH_GAP: f32 = 1.2;
/// How many beats make a gesture: there, back and there again.
const BEATS: u8 = 3;
/// How long a gesture stays there to be noticed, s.
const LINGER: f32 = 1.5;

/// How near somebody has to be to make out a nod or a wiggle, m.
pub const BODY_RANGE: f32 = 12.0;
/// How far ahead blinked headlamps carry, m.
pub const LAMP_RANGE: f32 = 45.0;

impl Gesture {
    /// Whether somebody standing at `at` could have seen the rover make it.
    /// A body is seen from any side; lamps only from out in front.
    pub fn seen(self, rover: &Rover, at: Vec3) -> bool {
        let to = at - rover.pos;
        let far = to.length();
        match self {
            Gesture::Nod | Gesture::Wiggle => far < BODY_RANGE && to.y.abs() < 4.0,
            Gesture::Flash => far < LAMP_RANGE && to.y.abs() < 12.0 && rover.forward().dot(to) > 0.6 * far,
        }
    }

    /// What a driver's hands do to make it, `t` seconds in: short jabs one
    /// way and the other. `None` once they are done. The lamps have their
    /// own switch.
    pub fn hands(self, t: f32) -> Option<Controls> {
        let beat = (t / 0.28) as i32;
        let side = if beat % 2 == 0 { 1.0 } else { -1.0 };
        match self {
            _ if beat >= 4 => None,
            Gesture::Nod => Some(Controls { throttle: side, ..Default::default() }),
            Gesture::Wiggle => Some(Controls { steer: side, ..Default::default() }),
            Gesture::Flash => None,
        }
    }
}

/// Counts something swinging one way and then the other, in time: each
/// time it comes back by a full swing from the furthest it had gone.
#[derive(Clone, Copy, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
struct Zigzag {
    /// Which way it last swung, and the furthest it has gone that way.
    side: i8,
    extreme: f32,
    count: u8,
    age: f32,
}

impl Zigzag {
    /// Feed it where the thing is now. Says when a fresh beat lands.
    fn feed(&mut self, v: f32, swing: f32, gap: f32, dt: f32) -> bool {
        self.age += dt;
        if self.age > gap {
            self.side = 0;
            self.count = 0;
        }
        match self.side {
            1 => self.extreme = self.extreme.max(v),
            -1 => self.extreme = self.extreme.min(v),
            _ => {}
        }
        let side = if v - self.extreme > swing { 1 } else if self.extreme - v > swing { -1 } else { return false };
        self.side = side;
        self.extreme = v;
        self.count += 1;
        self.age = 0.0;
        true
    }

    fn rest(&mut self, v: f32) {
        *self = Zigzag { extreme: v, ..Default::default() };
    }
}

/// Watches one rover for the things it can say without a voice.
#[derive(Clone, Copy, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Body {
    lurch: Zigzag,
    swing: Zigzag,
    /// Where the lurching began.
    origin: Vec3,
    lit: bool,
    /// Where the lamp switch stood.
    asked: bool,
    /// Seconds since the lamps last changed.
    flicked: Option<f32>,
    /// The last gesture made and how long ago.
    made: Option<(Gesture, f32)>,
    /// Counts gestures, so each is answered once.
    pub serial: u32,
}

impl Body {
    /// A gesture made a moment ago, still there to be noticed.
    pub fn showing(&self) -> Option<(Gesture, u32)> {
        self.made.filter(|(_, age)| *age < LINGER).map(|(g, _)| (g, self.serial))
    }

    /// The last gesture and how many seconds ago it was made.
    pub fn last(&self) -> Option<(Gesture, f32)> {
        self.made
    }

    /// Start watching afresh, as after the rover has been picked up and
    /// set down somewhere, with the lamps as they stand.
    pub fn settle(&mut self, lit: bool) {
        *self = Body { lit, serial: self.serial, ..Default::default() };
    }

    /// Look at the rover after a physics step. `lit` is whether its
    /// headlamps are really burning, `asked` whether they are switched on.
    /// Returns a gesture the moment it is complete.
    pub fn step(&mut self, rover: &Rover, lit: bool, asked: bool, dt: f32) -> Option<Gesture> {
        if let Some((_, age)) = &mut self.made {
            *age += dt;
        }
        let standing = rover.grounded_wheels() >= 3 && !rover.tipped();
        let speed = rover.speed();
        let mut made = None;

        if !standing || speed.abs() > NOD_SPEED {
            self.lurch.rest(speed);
        } else if self.lurch.feed(speed, LURCH, LURCH_GAP, dt) {
            if self.lurch.count == 1 {
                self.origin = rover.pos;
            } else if rover.pos.distance(self.origin) > NOD_ROOM {
                // Going somewhere: this beat is the first of whatever comes next.
                self.lurch.count = 1;
                self.origin = rover.pos;
            } else if self.lurch.count >= BEATS {
                made = Some(Gesture::Nod);
            }
        }

        if !standing || speed.abs() > STANDING {
            self.swing.rest(rover.steer);
        } else if self.swing.feed(rover.steer, SWING, SWING_GAP, dt) && self.swing.count >= BEATS {
            made = Some(Gesture::Wiggle);
        }

        if let Some(age) = &mut self.flicked {
            *age += dt;
        }
        let switched = asked != self.asked;
        self.asked = asked;
        if lit != self.lit {
            self.lit = lit;
            if !switched {
                // They went out or came back by themselves, as when the
                // battery runs flat: nothing was said.
                self.flicked = None;
            } else if self.flicked.take().is_some_and(|age| age < FLASH_GAP) {
                made = Some(Gesture::Flash);
            } else {
                self.flicked = Some(0.0);
            }
        }

        if let Some(g) = made {
            self.lurch.rest(speed);
            self.swing.rest(rover.steer);
            self.made = Some((g, 0.0));
            self.serial = self.serial.wrapping_add(1);
        }
        made
    }
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What stands between the battery and the wheels: the motor's controller and
//! the gearbox. The rover leaves the depot with a small controller in the
//! drive's own case and one fixed gear. Either can be changed for something
//! else that bolts on (`Fitting::Controller`, `Fitting::Gearbox`).
//!
//! A gear trades the main motor's speed for pull. The motor makes most power
//! at half its top speed and its heat goes with the square of the current, so
//! the right gear climbs better and cooler, and the wrong one is a hot motor
//! going nowhere or a screaming one going no faster. The trailing axle has a
//! motor of its own and no gears: it freewheels when the rest outrun it.
//!
//! The controller decides how much the motor may ask for in boost, how fast
//! it turns, how hot that makes the drive and how long it takes to get there.
//!
//! For another of either, add it to the enum, give it a kind of thing in
//! `cargo/kinds/`, and its tag here and in `kit::tag_fitting`.

use serde::{Deserialize, Serialize};

/// The gears of either box, low to high, against the fixed one.
pub const RATIOS: [f32; 3] = [2.65, 1.17, 0.52];

/// Keep second as the reference, spreading first and third equally in
/// opposite directions. The hubs already supply the final drive adjustment.
pub fn ratios(range: i8) -> [f32; 3] {
    let spread = 1.14f32.powi(range as i32);
    [RATIOS[0] * spread, RATIOS[1], RATIOS[2] / spread]
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Gearbox {
    #[default]
    Fixed,
    Manual,
    Auto,
}

impl Gearbox {
    pub fn of(tag: Option<&str>) -> Gearbox {
        match tag {
            Some("kit-manual") => Gearbox::Manual,
            Some("kit-auto") => Gearbox::Auto,
            _ => Gearbox::Fixed,
        }
    }

    /// How much of the motor's work comes out of the other end.
    pub fn keeps(self) -> f32 {
        match self {
            Gearbox::Fixed => 1.0,
            Gearbox::Manual => 0.97,
            Gearbox::Auto => 0.90,
        }
    }

    /// How long nothing drives the wheels while it changes, s.
    fn change(self) -> f32 {
        if self == Gearbox::Manual { 0.16 } else { 0.32 }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Controller {
    /// The little one in the drive's case.
    #[default]
    Own,
    /// A slab of fins off something that hauled all day.
    Field,
    /// Off a racing model: tiny, quick and easily cooked.
    Race,
}

/// How a controller behaves.
#[derive(Clone, Copy, Debug)]
pub struct Manner {
    /// The most torque it gives in boost, against drive.
    pub boost: f32,
    /// How fast it will spin the motor.
    pub revs: f32,
    /// The heat it and the motor make for the same work.
    pub losses: f32,
    /// How much heat it takes to warm it, J per degree.
    pub bulk: f32,
    /// How quickly it follows the pedal, full travels a second.
    pub follows: f32,
}

impl Controller {
    pub fn of(tag: Option<&str>) -> Controller {
        match tag {
            Some("kit-field") => Controller::Field,
            Some("kit-race") => Controller::Race,
            _ => Controller::Own,
        }
    }

    pub fn manner(self) -> Manner {
        match self {
            Controller::Own => Manner { boost: 1.55, revs: 1.0, losses: 1.0, bulk: 28.0, follows: 7.0 },
            Controller::Field => Manner { boost: 1.35, revs: 1.0, losses: 0.6, bulk: 56.0, follows: 2.6 },
            Controller::Race => Manner { boost: 2.0, revs: 1.18, losses: 1.2, bulk: 14.0, follows: 14.0 },
        }
    }
}

/// Where the gearbox stands.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Gears {
    /// Which of `RATIOS` is in, or going in.
    pub gear: usize,
    /// How long until it is, s.
    change: f32,
    /// How long since the lever last moved, s.
    settled: f32,
    /// How fast the motor turns, against the most it can.
    pub revs: f32,
    /// The driver's hands are full, with the crane: a manual box looks after itself.
    #[serde(skip)]
    pub hands_full: bool,
}

impl Gears {
    pub fn changing(&self) -> bool {
        self.change > 0.0
    }

    /// Whether a box changes by itself just now.
    pub fn minds_itself(&self, gearbox: Gearbox) -> bool {
        gearbox == Gearbox::Auto || (gearbox == Gearbox::Manual && self.hands_full)
    }

    fn put(&mut self, gearbox: Gearbox, gear: usize) {
        (self.gear, self.change, self.settled) = (gear, gearbox.change(), 0.0);
    }

    /// The driver's own hand on the lever. False if that did nothing.
    pub fn shift(&mut self, gearbox: Gearbox, up: bool) -> bool {
        let to = if up { (self.gear + 1).min(RATIOS.len() - 1) } else { self.gear.saturating_sub(1) };
        if gearbox != Gearbox::Manual || self.hands_full || to == self.gear {
            return false;
        }
        self.put(gearbox, to);
        true
    }

    /// One step. `shaft` is how fast the wheels turn, against the most the
    /// motor could turn them on the fixed gear, and `ground` the same for the
    /// ground going by. Gives the ratio.
    pub(crate) fn step(&mut self, gearbox: Gearbox, ratios: [f32; 3], shaft: f32, ground: f32, throttle: f32, crawl: bool, dt: f32) -> f32 {
        if gearbox == Gearbox::Fixed {
            *self = Gears { hands_full: self.hands_full, revs: shaft.abs(), ..Gears::default() };
            return 1.0;
        }
        self.gear = self.gear.min(RATIOS.len() - 1);
        self.change = (self.change - dt).max(0.0);
        self.settled = (self.settled + dt).min(60.0);
        let revs = |g: usize| shaft.abs() * ratios[g];
        // Spinning wheels are not speed: a box that thought so would change
        // up on a slippery hill and lose its pull.
        let going = |g: usize| shaft.abs().min(ground.abs() * 1.15) * ratios[g];
        if self.minds_itself(gearbox) && self.settled > 0.9 {
            let (g, push) = (self.gear, throttle.abs());
            if crawl {
                if g > 0 {
                    self.put(gearbox, 0);
                }
            } else {
                // At equal wheel pull, shaft speed = pedal / (low + high)
                // for a linear motor curve. Leave room either side so a
                // wide step cannot immediately trigger the reverse shift.
                let crossing = |other: usize| push.max(0.35) * ratios[g] / (ratios[g] + ratios[other]);
                if g + 1 < ratios.len() && push > 0.02 && going(g) > crossing(g + 1) * 1.04 {
                    self.put(gearbox, g + 1);
                } else if g > 0 && going(g) < crossing(g - 1) * 0.80 {
                    self.put(gearbox, g - 1);
                }
            }
        }
        self.revs = revs(self.gear);
        ratios[self.gear]
    }
}

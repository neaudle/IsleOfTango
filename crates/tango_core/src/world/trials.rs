// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The try-out yard behind the depot: earth and timber put up to find out
//! what a rover will do before a hill asks. It is ground like the rest.
//! Wheels, feet and loose things all stand on it, and nothing on it has
//! rules of its own.
//!
//! Three of the climbs are banked as steep as three of the island's roads
//! are at their worst, measured off the roads as they were laid, and are
//! dressed with what those roads are made of. Whatever holds on one of them
//! will hold on the road, in the same weather; a run at it gets a rover up
//! the bank, but not up the hill.
//!
//! Logs and beams are narrower than a wheel. What a wheel feels of one is
//! the path its hub takes over it, so that is the shape given here
//! ([`WHEEL`]); `trials_view.rs` in the game draws the timber itself.

use super::{Road, Surface, World};
use crate::noise::smoothstep;
use glam::{Vec2, Vec3Swizzles};

/// How high the hill stands, m.
pub const HILL: f32 = 1.2;
/// How long its flat top is, m.
pub const TOP: f32 = 1.8;
/// How far right of the middle the way up the back is: it comes out between
/// two of the others, where the hitching post on top is in nobody's road.
const BACK: f32 = 0.875;
/// How steeply banked earth falls away at an edge nobody drives.
const BANKED: f32 = 1.3;
/// The wheel these were built for, m.
const WHEEL: f32 = 0.11;
/// Half the thickness of a log, m.
pub const LOG: f32 = 0.08;
/// How far each log stands out of the ground, m, and how far apart they lie.
/// The cooler's belly clears the first four as it leaves the depot.
pub const LOGS: [f32; 6] = [0.03, 0.045, 0.06, 0.075, 0.095, 0.115];
pub const LOG_GAP: f32 = 0.95;
/// How far along the logs the first one lies, in gaps.
const LOG_FIRST: f32 = 0.6;
/// The height of the beams, how far each is from the middle and half its width, m.
pub const BEAM: f32 = 0.2;
pub const BEAM_OUT: f32 = 0.25;
pub const BEAM_HALF: f32 = 0.11;
/// How long the ramp is at either end of them.
pub const BEAM_RAMP: f32 = 0.9;
/// How tall the staggered humps are, and how far apart on one side.
const HUMP: f32 = 0.14;
const HUMPS: f32 = 0.88;
/// The steepest the leaning bank gets, rise over run.
const LEAN: f32 = 0.5;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shape {
    /// Logs across the way, each prouder than the last.
    Logs,
    /// Humps left and right by turns, a wheelbase apart.
    Humps,
    /// Two beams on trestles, with nothing between them.
    Beams,
    /// A bank to drive along the side of.
    Lean,
    /// A way up the hill, rise over run.
    Climb(f32),
}

/// One thing to try.
#[derive(Clone, Copy, Debug)]
pub struct Trial {
    /// What a save knows it by. Never use a retired one again.
    pub tag: &'static str,
    /// What is painted on its post.
    pub name: &'static str,
    pub shape: Shape,
    /// The middle of the end it is meant to be started from.
    pub foot: Vec2,
    /// Unit vector from there along it.
    pub way: Vec2,
    pub long: f32,
    /// Half its width, m.
    pub half: f32,
    pub surface: Surface,
    /// The road it is as steep as.
    pub road: Option<&'static str>,
}

/// How far along the logs one of them lies, m.
pub fn log_at(k: usize) -> f32 {
    (k as f32 + LOG_FIRST) * LOG_GAP
}

/// How far the middle of the beams has wandered to one side by here: they
/// were laid by eye.
pub fn beams_at(y: f32, long: f32) -> f32 {
    0.16 * smoothstep(BEAM_RAMP, long - BEAM_RAMP, y)
}

impl Trial {
    /// A point in its own frame: x to the right of somebody setting out, y along it.
    pub fn local(&self, p: Vec2) -> Vec2 {
        let d = p - self.foot;
        Vec2::new(self.way.perp_dot(d), d.dot(self.way))
    }

    pub fn at(&self, local: Vec2) -> Vec2 {
        self.foot + self.way.perp() * local.x + self.way * local.y
    }

    pub fn climb(&self) -> bool {
        matches!(self.shape, Shape::Climb(_))
    }

    /// Where the hitching post stands at the top of the way up the back, in
    /// its own frame: a hook dragged home over the hill fetches up on it.
    pub fn hitch(&self) -> Option<Vec2> {
        (self.climb() && self.road.is_none()).then(|| Vec2::new(0.0, self.long + TOP - 0.25))
    }

    /// How far it stands above the yard at a point in its own frame.
    pub fn rise(&self, p: Vec2) -> f32 {
        let (x, y) = (p.x, p.y);
        let h = match self.shape {
            Shape::Logs => {
                if x.abs() > self.half {
                    return 0.0;
                }
                let log = |k: usize| {
                    let along = y - log_at(k);
                    let reach = LOG + WHEEL;
                    // As high as the hub has to go, less the wheel under it.
                    LOGS[k] - LOG + (reach * reach - along * along).max(0.0).sqrt() - WHEEL
                };
                // Rounded off where the ends stick out.
                (0..LOGS.len()).map(log).fold(0.0, f32::max) * smoothstep(self.half, self.half - 0.12, x.abs())
            }
            Shape::Humps => {
                let turn = std::f32::consts::PI * y / HUMPS;
                let (left, right) = (turn.sin().powi(2), turn.cos().powi(2));
                let side = smoothstep(-0.12, 0.12, x);
                let ends = smoothstep(0.0, 0.5, y) * smoothstep(self.long, self.long - 0.5, y);
                HUMP * (left + (right - left) * side) * ends * smoothstep(self.half, self.half - 0.25, x.abs())
            }
            Shape::Beams => {
                let up = (y.min(self.long - y) * BEAM / BEAM_RAMP).min(BEAM);
                let edge = if (BEAM_RAMP..=self.long - BEAM_RAMP).contains(&y) {
                    let off = (x - beams_at(y, self.long)).abs() - BEAM_OUT;
                    smoothstep(BEAM_HALF + 0.1, BEAM_HALF, off.abs())
                } else {
                    smoothstep(self.half + 0.1, self.half, x.abs())
                };
                up * edge
            }
            Shape::Lean => {
                let grade = LEAN * smoothstep(0.0, self.long * 0.6, y) * smoothstep(self.long, self.long * 0.8, y);
                (grade * (x + self.half)).min(grade * 2.0 * self.half - BANKED * (x - self.half))
            }
            Shape::Climb(grade) => {
                let up = grade * y;
                let down = HILL - BANKED * (y - self.long - TOP);
                up.min(HILL).min(down).min(HILL - BANKED * (x.abs() - self.half))
            }
        };
        h.max(0.0)
    }
}

/// How the yard is laid out on the ground.
#[derive(Clone, Copy, Debug)]
pub struct Yard {
    /// The middle of its south end, by the depot.
    pub from: Vec2,
    /// Unit vector up the middle of it, away from the depot.
    pub way: Vec2,
}

impl Yard {
    /// A point in the yard: x to the right of somebody driving in, y in from the depot end.
    pub fn at(&self, x: f32, y: f32) -> Vec2 {
        self.from + self.way.perp() * x + self.way * y
    }
}

/// The furthest anything in it is from the middle of the yard, m.
pub const REACH: f32 = 14.0;

/// What has been put up on the ground at a point.
#[derive(Clone, Copy, Debug)]
pub struct Raised {
    pub rise: f32,
    /// How it slopes: rise over run going east and going south.
    pub slope: Vec2,
    pub surface: Surface,
}

/// Everything in the yard, and where it is.
#[derive(Clone, Debug, Default)]
pub struct Trials {
    pub all: Vec<Trial>,
    pub middle: Vec2,
}

/// How steep a road is at its worst, rise over run.
pub fn worst(road: &Road) -> f32 {
    road.pts.windows(2).map(|w| (w[1].y - w[0].y).abs() / w[0].xz().distance(w[1].xz()).max(0.1)).fold(0.0, f32::max)
}

impl Trials {
    pub(super) fn lay(yard: Yard, roads: &[Road]) -> Trials {
        let mut all = Vec::new();
        let (left, right) = (-5.1, 5.0);
        let laid = [
            ("logs", "LOGS", Shape::Logs, left, 2.0, LOG_GAP * (LOGS.len() as f32 + 0.2), 0.7, Surface::Deck),
            ("humps", "TWIST", Shape::Humps, left, 10.6, HUMPS * 6.0, 0.62, Surface::Dirt),
            ("lean", "LEAN", Shape::Lean, right, 2.0, 6.4, 0.7, Surface::Dirt),
            ("beams", "BEAMS", Shape::Beams, right, 10.8, 5.6, 0.45, Surface::Deck),
        ];
        for (tag, name, shape, x, y, long, half, surface) in laid {
            all.push(Trial { tag, name, shape, foot: yard.at(x, y), way: yard.way, long, half, surface, road: None });
        }
        // The hill, its three ways up side by side and all coming out on top together.
        let crest = 13.6;
        for (tag, name, road, x) in [("goat", "GOAT TRACK", "Goat Track", -1.75), ("table", "TABLE TRACK", "Table Track", 0.0), ("saddle", "SADDLE ROAD", "Saddle Road", 1.75)] {
            if let Some(real) = roads.iter().find(|r| r.name == road) {
                let grade = worst(real).clamp(0.12, 0.6);
                let long = HILL / grade;
                all.push(Trial { tag, name, shape: Shape::Climb(grade), foot: yard.at(x, crest - long), way: yard.way, long, half: 0.6, surface: real.kind, road: Some(road) });
            }
        }
        // And up the back, steeper than any road there is.
        let grade = 0.8;
        let long = HILL / grade;
        all.push(Trial { tag: "back", name: "NO ROAD", shape: Shape::Climb(grade), foot: yard.at(BACK, crest + TOP + long), way: -yard.way, long, half: 0.75, surface: Surface::Dirt, road: None });
        Trials { all, middle: yard.at(0.0, 9.5) }
    }

    /// Whether a point is anywhere in the yard.
    pub fn near(&self, p: Vec2) -> bool {
        !self.all.is_empty() && p.distance_squared(self.middle) < REACH * REACH
    }

    fn tallest(&self, p: Vec2) -> Option<(f32, &Trial)> {
        self.all.iter().map(|t| (t.rise(t.local(p)), t)).max_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// What has been put up at a point, if anything.
    pub fn raised(&self, p: Vec2) -> Option<Raised> {
        if !self.near(p) {
            return None;
        }
        let (rise, trial) = self.tallest(p).filter(|(h, _)| *h > 0.002)?;
        const E: f32 = 0.008;
        let h = |p: Vec2| self.tallest(p).map_or(0.0, |(h, _)| h);
        let across = |d: Vec2| (h(p + d) - h(p - d)) / (2.0 * E);
        Some(Raised { rise, slope: Vec2::new(across(Vec2::X * E), across(Vec2::Y * E)), surface: trial.surface })
    }
}

impl World {
    /// What has been put up on the ground at a point, if anything.
    pub fn raised(&self, x: f32, z: f32) -> Option<Raised> {
        self.trials.raised(Vec2::new(x, z))
    }
}

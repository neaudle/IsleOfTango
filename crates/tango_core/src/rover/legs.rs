// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A spring leg: a stout spring over a rod, with a rubber foot. Hold and a ratchet
//! squashes it. Let go and the foot comes down and shoves the ground away.
//!
//! It shoves where it is bolted on (`parts`), the way the rover stands, for as long
//! as the foot has something to stand on. A pair along the flanks goes straight up, and
//! on over whatever is in front if it was rolling. One by itself throws its own corner
//! up, and how far round the rest goes after it is nobody's rule. In the air, or
//! afloat, a foot finds nothing and nothing comes of it.

use super::parts::{BOLTS, Slot};
use super::{Controls, Rover};
use crate::cargo::ItemKind;
use crate::touch::outside;
use crate::world::{Look, World};
use glam::Vec3;

/// From the middle of one to the sole of its foot, drawn up, and how much further that goes, m.
const SOLE: f32 = 0.2;
pub const STROKE: f32 = 0.34;
/// What one shoves with when it has just let go from tight, N. It has less left the
/// further out it is.
const SHOVES: f32 = 1750.0;
const SPENT: f32 = 0.5;
/// How fast a foot goes with nothing under it, and the fastest it shoves anything, m/s.
const SHOOTS: f32 = 9.0;
/// How fast it is drawn back up, m/s.
const DRAWS: f32 = 1.1;
/// Seconds from slack to tight.
const WINDS: f32 = 0.65;
/// What even a touch of the button has in it, next to all there is.
const LEAST: f32 = 0.16;
/// On the way down, hold the foot out this long for a landing, seconds.
const CATCH: f32 = 0.31;
/// Resistance of a planted leg under compression, N/m.
const STIFFNESS: f32 = 9100.0;
/// No foot takes longer than this over it, s.
const LONGEST: f32 = 0.3;
/// Half as wide as a sole is, m. Flat on the ground with all that on it, it will not be tipped by
/// much less than it bears times this, which is what keeps a hard-driven pair level: the springs of
/// the wheels let go at the same time, and not all alike. And how soon it has stopped it, 1/s.
const BROAD: f32 = 0.06;
const STEADIES: f32 = 45.0;
/// Further than this below the top of something, a foot is beside it and not on it, m.
const STEPS: f32 = 0.12;
/// Leaning over more than this it only skids.
const STANDS: f32 = 0.3;

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Leg {
    /// How tight the spring is, 0..1.
    pub tight: f32,
    /// How far out the foot is, m.
    pub out: f32,
    /// What it let go with, 0..1, until it has done with it, and for how long it has been at it, s.
    shove: f32,
    since: f32,
    #[serde(default)]
    landing: Landing,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
enum Landing {
    #[default]
    Off,
    Reaching,
    Planted,
}

impl Leg {
    pub fn kicking(&self) -> bool {
        self.shove > 0.0
    }
}

pub(super) fn slack(legs: &[Leg; 3]) -> bool {
    *legs == [Leg::default(); 3]
}

impl Rover {
    pub fn leg(&self, slot: Slot) -> Leg {
        BOLTS.iter().position(|&s| s == slot).map_or(Leg::default(), |i| self.legs[i])
    }

    /// How tight the tightest of them is, 0..1.
    pub fn coiled(&self) -> f32 {
        self.legs.iter().map(|l| l.tight).fold(0.0, f32::max)
    }

    /// One of them is letting go.
    pub fn kicks(&self) -> bool {
        self.legs.iter().any(Leg::kicking)
    }

    /// Any of them is doing anything.
    pub(super) fn springs(&self) -> bool {
        !slack(&self.legs)
    }

    fn descending(&self) -> bool {
        self.vel.y < -0.5 && self.grounded_wheels() == 0
    }

    /// Advice only. Project the feet along a short ballistic arc. Steering,
    /// roll and thrust after release can still put them somewhere else.
    pub fn bounce_in_reach(&self, world: &World) -> bool {
        if !self.descending() || self.up().y <= STANDS {
            return false;
        }
        BOLTS.into_iter().any(|slot| {
            if self.leg(slot).tight == 0.0 {
                return false;
            }
            let sole = self.sole(slot, STROKE);
            (1..=8).any(|i| {
                let t = CATCH * i as f32 / 8.0;
                let at = sole + self.vel * t - Vec3::Y * (0.5 * super::GRAVITY * t * t);
                Self::depth(world, at) >= 0.0
            })
        })
    }

    /// Where a foot is that is this far out.
    fn sole(&self, slot: Slot, out: f32) -> Vec3 {
        let (at, _) = self.spec.place(slot, ItemKind::SpringLeg);
        self.pos + self.rot * (at - Vec3::Y * (SOLE + out))
    }

    fn depth(world: &World, sole: Vec3) -> f32 {
        let mut deep = world.ground(sole.x, sole.z).hard - sole.y;
        for ob in world.solids_near(sole.x, sole.z) {
            if ob.look == Look::Rock {
                let (gap, n) = outside(ob, sole);
                if n.y > 0.7 {
                    deep = deep.max(-gap);
                }
                continue;
            }
            // As wide as it is, it does not go down the crack between two boards.
            let q = ob.to_local(sole);
            let into = ob.half.y - q.y;
            if into < STEPS && q.x.abs() < ob.half.x + BROAD && q.z.abs() < ob.half.z + BROAD {
                deep = deep.max(into);
            }
        }
        deep
    }

    pub(super) fn spring(&mut self, world: &World, input: &Controls, dt: f32) {
        for (i, slot) in BOLTS.into_iter().enumerate() {
            if self.spec.bolted[i] != Some(ItemKind::SpringLeg) {
                self.legs[i] = Leg::default();
                continue;
            }
            let mut leg = self.legs[i];
            if leg.kicking() {
                leg.since += dt;
                leg.out = (leg.out + SHOOTS * dt).min(STROKE);
                let sole = self.sole(slot, leg.out);
                let deep = Self::depth(world, sole);
                if deep > 0.0 && self.up().y > STANDS {
                    // It can come no further out than there is room for.
                    leg.out = (leg.out - deep / self.up().y).max(0.0);
                    let rate = self.point_vel(sole).dot(self.up());
                    if leg.landing == Landing::Reaching {
                        leg.landing = Landing::Planted;
                        leg.since = 0.0;
                    }
                    let drive = leg.shove * SHOVES * (1.0 - SPENT * leg.out / STROKE) * (1.0 - rate / SHOOTS).clamp(0.0, 1.0);
                    // A falling chassis squashes the spring before the ratchet
                    // adds its work on the way back out. Lose some to damping.
                    let push = if leg.landing == Landing::Planted {
                        let elastic = STIFFNESS * (STROKE - leg.out);
                        if rate < 0.0 { elastic } else { elastic * 0.72 + drive }
                    } else {
                        drive
                    };
                    self.shove(sole, self.up() * push);
                    let steadies = self.ang * self.spec.inertia().min_element() * STEADIES;
                    self.twist -= steadies.clamp_length_max(push * BROAD);
                }
                let spent = match leg.landing {
                    Landing::Reaching => leg.since >= CATCH,
                    _ => leg.out >= STROKE || leg.since > LONGEST,
                };
                if spent {
                    leg.landing = Landing::Off;
                    (leg.shove, leg.since) = (0.0, 0.0);
                }
            } else if leg.out > 0.0 {
                leg.out = (leg.out - DRAWS * dt).max(0.0);
            } else if input.legs {
                leg.tight = (leg.tight + dt / WINDS).min(1.0);
            } else if leg.tight > 0.0 {
                if self.descending() {
                    leg.landing = Landing::Reaching;
                }
                leg.shove = LEAST + (1.0 - LEAST) * leg.tight;
                leg.tight = 0.0;
            }
            self.legs[i] = leg;
        }
    }
}

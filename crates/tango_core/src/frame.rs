// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The size of the rover's own frame. In a workshop the rails can be cut
//! and welded up shorter, longer, narrower or wider than the depot made
//! them, a notch at a time (`game/weld.rs`), for what the work comes to.
//!
//! Nothing here says what a size is good for. The hull, the lid, where the
//! wheels stand, the weight and how it is spread all follow from it
//! (`RoverSpec::framed`), and the physics takes it from there: a long one
//! carries more, wants a wide road to turn in and hangs its belly on a
//! crest; a wide one is hard to tip and does not fit between things.

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// Which way the frame is being cut.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cut {
    Length,
    Width,
}

impl Cut {
    pub const ALL: [Cut; 2] = [Cut::Length, Cut::Width];

    /// The fewest and most notches from how the depot made it.
    pub const LEAST: i8 = -1;
    pub const MOST: i8 = 5;

    /// What one notch adds to the whole length or width, m.
    pub fn notch(self) -> f32 {
        match self {
            Cut::Length => 0.08,
            Cut::Width => 0.04,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Cut::Length => "FRAME LENGTH",
            Cut::Width => "FRAME WIDTH",
        }
    }

    pub fn ends(self) -> (&'static str, &'static str) {
        match self {
            Cut::Length => ("SHORT", "LONG"),
            Cut::Width => ("SLIM", "WIDE"),
        }
    }

    pub fn does(self) -> &'static str {
        match self {
            Cut::Length => "Cut the rails and weld them up again. A long one has more lid, turns wide and hangs its belly on a crest.",
            Cut::Width => "New crossmembers. A wide one has more lid and is hard to tip, but it is heavy and has to fit between things.",
        }
    }
}

/// The hull as the depot made it: half its width, height and length, m.
pub const STOCK: Vec3 = Vec3::new(0.20, 0.11, 0.32);
/// What that weighs with nothing bolted to it, kg.
pub const HULL_KG: f32 = 7.0;

/// How many notches longer and wider than that this one is.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Frame {
    pub long: i8,
    pub wide: i8,
}

impl Frame {
    pub const STOCK: Frame = Frame { long: 0, wide: 0 };

    pub fn get(self, cut: Cut) -> i8 {
        match cut {
            Cut::Length => self.long,
            Cut::Width => self.wide,
        }
    }

    /// The same some notches on, as far as the cut goes.
    pub fn by(mut self, cut: Cut, notches: i8) -> Frame {
        let slot = match cut {
            Cut::Length => &mut self.long,
            Cut::Width => &mut self.wide,
        };
        *slot = slot.saturating_add(notches).clamp(Cut::LEAST, Cut::MOST);
        self
    }

    /// Kept inside what can be welded, for a save somebody has edited.
    pub fn sound(self) -> Frame {
        self.by(Cut::Length, 0).by(Cut::Width, 0)
    }

    /// How much further out from the middle than stock its side and its end
    /// are, m.
    pub fn out(self) -> Vec2 {
        Vec2::new(self.wide as f32 * Cut::Width.notch(), self.long as f32 * Cut::Length.notch()) * 0.5
    }

    /// Its whole length or width, m.
    pub fn size(self, cut: Cut) -> f32 {
        let stock = match cut {
            Cut::Length => STOCK.z,
            Cut::Width => STOCK.x,
        };
        stock * 2.0 + self.get(cut) as f32 * cut.notch()
    }

    /// The steel let into it, or cut out, kg.
    pub fn steel(self) -> f32 {
        let grown = self.out();
        let (long, wide) = (1.0 + grown.y / STOCK.z, 1.0 + grown.x / STOCK.x);
        // Rails go by the length, hull and crossmembers by the floor.
        4.5 * (long - 1.0) + 4.5 * (long * wide - 1.0)
    }

    /// What the stores book asks for making this one into that: setting it up
    /// square, then so much a notch. Letting steel in is more work than
    /// cutting it out, and a width means every crossmember.
    pub fn work(self, to: Frame) -> u32 {
        if self == to {
            return 0;
        }
        let part = |cut: Cut, cutting: u32, letting_in: u32| {
            let by = to.get(cut) - self.get(cut);
            by.unsigned_abs() as u32 * if by > 0 { letting_in } else { cutting }
        };
        2 + part(Cut::Length, 1, 2) + part(Cut::Width, 2, 3)
    }

    /// How it differs from the depot's, as a neighbour would put it.
    pub fn line(self) -> Option<String> {
        let say = |cut: Cut, more: &str, less: &str| {
            let by = self.get(cut);
            let cm = by.unsigned_abs() as f32 * cut.notch() * 100.0;
            (by != 0).then(|| format!("{} {cm:.0} cm", if by > 0 { more } else { less }))
        };
        let said: Vec<String> = [say(Cut::Length, "stretched", "shortened"), say(Cut::Width, "widened", "narrowed")].into_iter().flatten().collect();
        (!said.is_empty()).then(|| format!("a frame {}", said.join(" and ")))
    }
}

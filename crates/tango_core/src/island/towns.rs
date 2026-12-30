// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The settlements. Whatever a settlement has one of, its streets, job
//! board, evening fire and way of building, is asked of its [`Town`]. Which
//! island something is on is another question, and the ferry's.
//!
//! For another one, add it here, lay its streets in `island::roads`, stand
//! its work in `island::furnish` and give its houses people in `households/`.

use super::{FOLD_ALONG, RAMSFOLD, START, VILLAGE, stavewick::yard};
use crate::world::{Road, World};
use glam::Vec2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Town {
    /// The harbour village on the bay.
    Saltgrass,
    /// The wool hamlet over the water.
    Ramsfold,
    /// The sawyers' village up the side of the valley above the Long Sound.
    Stavewick,
}

/// The middle of Stavewick's timber yard.
pub const STAVEWICK: Vec2 = Vec2::new(1701.0, 1933.0);
/// The two streets of it: along the foot of the slope, and back above it.
pub const LOW_STREET: &str = "Stave Row";
pub const HIGH_STREET: &str = "High Row";

impl Town {
    pub const ALL: [Town; 3] = [Town::Saltgrass, Town::Ramsfold, Town::Stavewick];

    /// Whose neighbourhood a spot is in. Everywhere is in somebody's.
    pub fn at(p: Vec2) -> Town {
        if p.x > 4500.0 {
            Town::Ramsfold
        } else if p.distance(STAVEWICK) < 420.0 {
            Town::Stavewick
        } else {
            Town::Saltgrass
        }
    }

    /// As its job board is numbered.
    pub fn numbered(n: u8) -> Town {
        Town::ALL[n as usize % Town::ALL.len()]
    }

    pub fn name(self) -> &'static str {
        match self {
            Town::Saltgrass => "Saltgrass",
            Town::Ramsfold => "Ramsfold",
            Town::Stavewick => "Stavewick",
        }
    }

    /// The streets people live on, the middle of the settlement and how far
    /// from it the houses go.
    pub(super) fn streets(self) -> (&'static [&'static str], Vec2, f32) {
        match self {
            Town::Saltgrass => (&["Bay Road"], VILLAGE, 175.0),
            Town::Ramsfold => (&["Fold Road"], RAMSFOLD, 96.0),
            Town::Stavewick => (&[LOW_STREET, HIGH_STREET], STAVEWICK, 120.0),
        }
    }

    /// Where the job board stands, and which way it looks.
    pub fn board(self) -> (Vec2, Vec2) {
        match self {
            Town::Saltgrass => {
                // Back from the yard, for whoever sets off straight across it.
                let at = Vec2::new(2605.8, 2378.87);
                (at, (START - at).normalize())
            }
            Town::Ramsfold => (Vec2::new(5417.4, 2413.6), FOLD_ALONG),
            Town::Stavewick => {
                let at = yard(7.2, -6.3);
                (at, (yard(-2.0, -2.5) - at).normalize())
            }
        }
    }

    /// How many cards go side by side on it.
    pub fn columns(self) -> usize {
        match self {
            Town::Saltgrass => 6,
            Town::Ramsfold | Town::Stavewick => 2,
        }
    }

    /// Whereabouts the evening fire is.
    pub(super) fn hearth(self) -> Vec2 {
        match self {
            Town::Saltgrass => Vec2::new(2612.0, 2372.0),
            Town::Ramsfold => Vec2::new(5432.0, 2432.0),
            Town::Stavewick => yard(-10.0, 11.0),
        }
    }

    /// Whether this island has it: a proving ground may have none of them.
    pub fn on(self, world: &World) -> bool {
        self.roads(world).next().is_some()
    }

    pub(super) fn roads(self, world: &World) -> impl Iterator<Item = &Road> {
        let names = self.streets().0;
        world.roads.iter().filter(move |r| names.contains(&r.name))
    }
}

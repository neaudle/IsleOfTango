// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The neighbours. Every file in `households/` is one house and whoever
//! lives in it, and is found by the build; there is no list to add it to.
//!
//! A file's `household` gives its people through [`Home::person`]: a name
//! nobody else has ever had, how they look and where they live. Nobody here is
//! given an hour to be anywhere. Everybody is at home until something out there
//! draws them (`Resident::drawn`): a ball on the green, fish that are
//! biting, berries on the hill.
//!
//! What a file says of somebody has to be so in the game. No trade, habit or
//! history goes in here that nobody could come across by playing.

use super::build;
use crate::people::{Build, Cut, Extra, Features, Hair, Kind, Marking, Resident};
use crate::world::{Look, Obstacle, World};
use glam::{Vec2, Vec3, Vec3Swizzles};

macro_rules! households {
    ($($name:ident $file:literal,)*) => {
        $(
            #[path = $file]
            mod $name;
        )*

        /// Everybody with a house file, house by house.
        pub(super) fn everybody(world: &World) -> Vec<Resident> {
            let mut all = Vec::new();
            // Bare ground, for trying a machine out on, has nobody on it.
            if !world.obstacles.iter().any(|o| o.look == Look::House) {
                return all;
            }
            $(all.extend($name::household(world));)*
            all
        }
    };
}

include!(concat!(env!("OUT_DIR"), "/households.rs"));

struct Home {
    door: Vec2,
}

impl Home {
    /// The house whose front step is nearest a spot.
    fn at(world: &World, x: f32, z: f32) -> Home {
        let step = |o: &Obstacle| o.centre.xz() + o.dir_to_world(Vec3::Z).xz() * (o.half.z + 0.9);
        let near = Vec2::new(x, z);
        let doors = world.obstacles.iter().filter(|o| o.look == Look::House).map(step);
        Home { door: doors.min_by(|a, b| a.distance(near).total_cmp(&b.distance(near))).expect("an island with a house on it") }
    }

    /// The house that is called this, wherever its village has it stand
    /// (`saltgrass::lots`).
    fn named(world: &World, name: &str) -> Home {
        Home { door: super::door_of(world, name) }
    }

    fn person(&self, name: &'static str, build: Build) -> Resident {
        Resident::new(name, build, self.door)
    }
}

/// A figure in the crowd, and what makes the face theirs.
fn face(iris: u32, marking: Marking, mark: u32, hair: Hair, rest: f32, wry: f32, fang: bool) -> Features {
    Features { iris, marking, mark, hair, rest, wry, fang }
}

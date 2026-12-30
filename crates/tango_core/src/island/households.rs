// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The neighbours. Every file in `households/` is one house and whoever
//! lives in it, and is found by the build; there is no list to add it to.
//! `cargo run -p tango_core --example houses` prints the houses that stand
//! empty and what is in each yard.
//!
//! A file's `household` gives its people through [`Home::person`]: a name
//! nobody else has ever had, how they look and where they live. Nobody here is
//! given an hour to be anywhere. Everybody is at home until something out there
//! draws them (`Resident::drawn`): a ball on the green, a cabbage on the stall,
//! a good fire.

use super::build;
use crate::people::{Act, Build, Cut, Extra, Features, Hair, Kind, Marking, PERCH, Resident, Spot, heading_to};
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

/// A place at the village fire. 0 to 3 are on the benches, 0 and 1 side
/// by side and 2 and 3 likewise; 4 to 6 are on their feet at the open side.
pub(crate) fn fire(barrel: &Obstacle, place: usize) -> Spot {
    let near = super::HEARTH - PERCH;
    let (local, act) = match place {
        0 => (Vec2::new(-0.52, -near), Act::Sit),
        1 => (Vec2::new(0.52, -near), Act::Sit),
        2 => (Vec2::new(-near, 0.52), Act::Sit),
        3 => (Vec2::new(-near, -0.52), Act::Sit),
        4 => (Vec2::new(1.2, -0.05), Act::Warm),
        5 => (Vec2::new(0.05, 1.25), Act::Warm),
        _ => (Vec2::new(1.0, 1.0), Act::Warm),
    };
    let turn = |v: Vec2| barrel.dir_to_world(Vec3::new(v.x, 0.0, v.y)).xz();
    // Square to the bench when sat on it, and to the fire otherwise.
    let face = match place {
        0 | 1 => turn(Vec2::Y),
        2 | 3 => turn(Vec2::X),
        _ => turn(-local),
    };
    Spot { at: barrel.centre.xz() + turn(local), face: heading_to(face), act }
}

/// A figure in the crowd, and what makes the face theirs.
fn face(iris: u32, marking: Marking, mark: u32, hair: Hair, rest: f32, wry: f32, fang: bool) -> Features {
    Features { iris, marking, mark, hair, rest, wry, fang }
}

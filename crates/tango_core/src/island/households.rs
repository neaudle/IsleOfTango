// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The neighbours. Every file in `households/` is one house and whoever
//! lives in it, and is found by the build; there is no list to add it to.
//! `cargo run -p tango_core --example houses` prints the houses that stand
//! empty and what is in each yard.
//!
//! A file's `household` gives its people through [`Home::person`]: a name
//! nobody else has ever had, how they look, and a day made of [`Spot`]s:
//! where, facing what, and an [`Act`]. Only give somebody an act that is what
//! it looks like: company, a rest, a game, a cabbage. Work belongs to whatever
//! it changes (see `works`), never to an hour of the day.
//! [`Home::call`] is in front of somebody's step, facing whoever is on it.
//!
//! Give two people the same place at the same hour and they will talk
//! without being told to (see `people::company`).

use super::{build, clear_of_things};
use crate::people::{Act, Build, Cut, Extra, Features, Hair, Kind, Marking, PERCH, Plan, Resident, Spot, heading_to};
use crate::world::plots::{LANDING, Plot};
use crate::world::{Look, Obstacle, World};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::FRAC_PI_2;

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

/// A stretch of somebody's day: when it starts, how many island minutes
/// they give each job in turn, and the jobs. No jobs means home.
type Stretch = (f32, f32, Vec<Spot>);

fn hm(h: f32, m: f32) -> f32 {
    h * 60.0 + m
}

/// Indoors from this time.
fn indoors(at: f32) -> Stretch {
    (at, 0.0, Vec::new())
}

/// At the Slack Tide from this time, in whichever place is free. At home,
/// on an island without one.
fn inn(world: &World, at: f32) -> Stretch {
    (at, 600.0, super::inn_step(world).into_iter().collect())
}

struct Home<'a> {
    world: &'a World,
    house: Obstacle,
    door: Vec2,
}

impl<'a> Home<'a> {
    /// The house whose front step is nearest a spot.
    fn at(world: &'a World, x: f32, z: f32) -> Home<'a> {
        let step = |o: &Obstacle| o.centre.xz() + o.dir_to_world(Vec3::Z).xz() * (o.half.z + 0.9);
        let near = Vec2::new(x, z);
        let house = *world
            .obstacles
            .iter()
            .filter(|o| o.look == Look::House)
            .min_by(|a, b| step(a).distance(near).total_cmp(&step(b).distance(near)))
            .expect("an island with a house on it");
        Home { world, house, door: step(&house) }
    }

    /// The house that is called this, wherever its village has it stand
    /// (`saltgrass::lots`).
    fn named(world: &'a World, name: &str) -> Home<'a> {
        let at = world.plot_named(name).unwrap_or_else(|| panic!("no house is called {name}")).centre;
        let house = *world.obstacles.iter().find(|o| o.look == Look::House && o.centre.xz().distance(at) < 0.1).expect("a house on its own ground");
        Home { world, house, door: super::door_of(world, name) }
    }

    fn porch(&self) -> Option<&Plot> {
        self.world.plot_of(&self.house).filter(|p| p.railed())
    }

    /// Out in front, to one side of the door (-1 or 1), watching the street.
    fn step(&self, side: f32, act: Act) -> Spot {
        let out = self.house.dir_to_world(Vec3::Z).xz();
        let along = self.house.dir_to_world(Vec3::X).xz();
        // Up on a porch they keep off its rail.
        let (aside, ahead) = if self.porch().is_some() { (0.9, 0.15) } else { (0.95, 0.5) };
        Spot { at: self.door + along * side * aside + out * ahead, face: heading_to(out - along * side * 0.5), act }
    }

    /// Come to see somebody: out in front of their step, to one side or the
    /// other, facing it.
    fn call(&self, side: f32, act: Act) -> Spot {
        let out = self.house.dir_to_world(Vec3::Z).xz();
        let along = self.house.dir_to_world(Vec3::X).xz();
        // Clear of the foot of the steps, where there are any.
        let ahead = self.porch().map_or(2.1, |p| LANDING + p.run - 0.4);
        Spot { at: self.door + along * side * 0.7 + out * ahead, face: heading_to(-out - along * side * 0.3), act }
    }

    /// At the block beside the woodpile with an axe, if this yard has one.
    fn splitting(&self) -> Vec<Spot> {
        let from = self.house.centre.xz();
        let far = |o: &Obstacle| o.centre.xz().distance(from);
        let pile = self.world.obstacles.iter().filter(|o| o.look == Look::Woodpile && far(o) < 8.5).min_by(|a, b| far(a).total_cmp(&far(b)));
        pile.and_then(|pile| crate::fires::chopping(self.world, &self.house, pile)).into_iter().collect()
    }

    fn person(&self, name: &'static str, build: Build, day: Vec<Stretch>) -> Resident {
        let day = day
            .into_iter()
            .map(|(from, dwell, spots)| (from, if spots.is_empty() { Plan::Home } else { Plan::Round { spots, dwell } }))
            .collect();
        Resident::new(name, build, self.door, day)
    }
}

/// One of a knot of up to five children round a spot, all facing in: down on
/// their hunkers over whatever is in the grass, or up and talking about it.
fn knot(x: f32, z: f32, place: usize, act: Act) -> Spot {
    let a = place as f32 * std::f32::consts::TAU / 5.0;
    let out = Vec2::new(a.cos(), a.sin());
    Spot { at: Vec2::new(x, z) + out * 0.85, face: heading_to(-out), act }
}

/// Where the children of Saltgrass get to when the football is over, along the
/// grass by the Quay.
fn about(place: usize) -> Vec<Spot> {
    let green = super::saltgrass::GREEN;
    vec![
        knot(green.x - 22.0, green.y, place, Act::Play),
        knot(green.x - 38.0, green.y - 4.0, place, Act::Stand),
        knot(green.x - 52.0, green.y - 6.0, place, Act::Play),
    ]
}

/// Out on a green for a game of football, `place` being 0 to 5.
fn football(world: &World, place: usize) -> Spot {
    // An island with nowhere to play still has a yard to stand in.
    super::kick_off(world, place).unwrap_or_else(|| yard(place as f32 * 0.5 - 1.5))
}

/// Up to the vegetable stall for a cabbage, from this time. They go home with
/// it by themselves, so this wants no stretch after it (see `people::shopping`).
fn stall(world: &World, name: &str, at: f32) -> Stretch {
    let place = crate::people::shopping::SHOPPERS.iter().find(|s| s.0 == name);
    (at, 600.0, place.and_then(|s| super::stall_front(world, s.2)).into_iter().collect())
}

/// A place at the village fire. 0 to 3 are on the benches, 0 and 1 side
/// by side and 2 and 3 likewise; 4 to 6 are on their feet at the open side.
fn fire(world: &World, place: usize) -> Spot {
    let barrel = world.obstacles.iter().find(|o| o.look == Look::Brazier).copied();
    // An island with nowhere to put one still has a yard to stand in.
    let Some(barrel) = barrel else { return yard(place as f32 * 0.5 - 1.5) };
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

/// On the verge of the Saltgrass jetty, abreast of `z`, on its east side (1)
/// or its west (-1), so that wheels have the road to themselves.
fn on_jetty(z: f32, side: f32, act: Act) -> Spot {
    Spot { at: Vec2::new(2640.0 + (z - 2500.0) * 4.0 / 70.0 + 3.0 * side, z), face: heading_to(Vec2::Y * (2546.0 - z)), act }
}

/// Passing the time in the corner of the depot yard, `side` metres
/// along from the middle of it.
fn yard(side: f32) -> Spot {
    // Back from the yard, for whoever sets off straight across it.
    let (at, out) = (super::CORNER, (super::START - super::CORNER).normalize());
    let along = (1.0 + side.abs()).copysign(side);
    Spot { at: at + out * 1.25 + Vec2::new(-out.y, out.x) * along, face: heading_to(out), act: Act::Watch }
}

/// A spot along the jetty or its road, looking out over the bay.
fn jetty(x: f32, z: f32) -> Spot {
    Spot { at: Vec2::new(x, z), face: if z < 2500.0 { FRAC_PI_2 } else { -FRAC_PI_2 - 0.4 }, act: Act::Watch }
}

/// A figure in the crowd, and what makes the face theirs.
fn face(iris: u32, marking: Marking, mark: u32, hair: Hair, rest: f32, wry: f32, fang: bool) -> Features {
    Features { iris, marking, mark, hair, rest, wry, fang }
}

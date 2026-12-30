// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The neighbours. Every file in `households/` is one house and whoever
//! lives in it, and is found by the build; there is no list to add it to.
//! `cargo run -p tango_core --example houses` prints the houses that stand
//! empty and what is in each yard.
//!
//! A file's `household` gives its people through [`Home::person`]: a name
//! nobody else has ever had, how they look, and a day made of [`Job`]s.
//! Most jobs come from the house itself: [`Home::chore`] finds the washing
//! line, woodpile or upturned boat that really stands in that yard and
//! somewhere clear beside it to work from. The rest are places where people
//! run into each other: the fire, a neighbour's step, the jetty, a slip
//! ([`slip`]). One on the other island is reached by the ferry: start that
//! stretch an hour or two before the boat (see `people::passage`).
//! [`Home::hand`] is the far side of a thing somebody else is working at,
//! and [`Home::call`] is in front of somebody's step, facing whoever is on it.
//!
//! Give two people the same place at the same hour and they will talk
//! without being told to (see `people::company`).

use super::{at_shelter, EAST_SLIP, JETTY, LAMP_ROOMS, SOUND, Town, build, clear_of_things, on_slip};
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

/// Somewhere to be, and what a neighbour would say they are doing there.
type Job = (Spot, &'static str);

/// A stretch of somebody's day: when it starts, how many island minutes
/// they give each job in turn, and the jobs. No jobs means home.
type Stretch = (f32, f32, Vec<Job>);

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
    (at, 600.0, super::inn_step(world).map(|spot| (spot, "having an evening at the Slack Tide")).into_iter().collect())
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
    fn step(&self, side: f32, line: &'static str) -> Job {
        let out = self.house.dir_to_world(Vec3::Z).xz();
        let along = self.house.dir_to_world(Vec3::X).xz();
        // Up on a porch they keep off its rail.
        let (aside, ahead) = if self.porch().is_some() { (0.9, 0.15) } else { (0.95, 0.5) };
        (Spot { at: self.door + along * side * aside + out * ahead, face: heading_to(out - along * side * 0.5), act: Act::Stand }, line)
    }

    /// Come to see somebody: out in front of their step, to one side or the
    /// other, facing it.
    fn call(&self, side: f32, line: &'static str) -> Job {
        let out = self.house.dir_to_world(Vec3::Z).xz();
        let along = self.house.dir_to_world(Vec3::X).xz();
        // Clear of the foot of the steps, where there are any.
        let ahead = self.porch().map_or(2.1, |p| LANDING + p.run - 0.4);
        (Spot { at: self.door + along * side * 0.7 + out * ahead, face: heading_to(-out - along * side * 0.3), act: Act::Stand }, line)
    }

    /// Beside one of the things in this yard, facing it, if it has one.
    fn chore(&self, look: Look) -> Option<Job> {
        self.places(look).into_iter().next()
    }

    /// Across it from whoever is doing that, if there is room.
    fn hand(&self, look: Look) -> Option<Job> {
        let all = self.places(look);
        let (first, _) = all.first()?;
        all.iter().find(|(s, _)| dir_of(s).dot(dir_of(first)) < -0.9).copied()
    }

    /// Everywhere there is to stand and work at one of the things in this
    /// yard, the best first.
    fn places(&self, look: Look) -> Vec<Job> {
        let (act, line) = match look {
            Look::Line => (Act::Hang, "hanging the washing out"),
            Look::DryRack => (Act::Hang, "turning the split fish on the rack"),
            Look::Woodpile => (Act::Sort, "restacking the firewood"),
            Look::Pots => (Act::Sort, "going over the crab pots"),
            Look::Dinghy => (Act::Sand, "scraping down the dinghy"),
            Look::Tank => (Act::Tinker, "seeing to the oil tank"),
            Look::Barrel => (Act::Stand, "looking into the rain barrel"),
            _ => return Vec::new(),
        };
        let from = self.house.centre.xz();
        let Some(thing) = self.world.obstacles.iter().filter(|o| o.look == look && o.centre.xz().distance(from) < 8.5).min_by(|a, b| a.centre.xz().distance(from).total_cmp(&b.centre.xz().distance(from)))
        else {
            return Vec::new();
        };
        // Whichever side of it there is room to stand, the long sides first,
        // and out in the open sooner than squeezed in against the house.
        let mut sides = [(Vec3::X, thing.half.x), (Vec3::NEG_X, thing.half.x), (Vec3::Z, thing.half.z), (Vec3::NEG_Z, thing.half.z)];
        sides.sort_by(|a, b| a.1.total_cmp(&b.1));
        let stood = |(way, half): (Vec3, f32), open: bool| {
            let way = thing.dir_to_world(way).xz();
            let at = thing.centre.xz() + way * (half + 0.55);
            let dry = self.world.dry(at.x, at.y);
            let room = clear_of_things(self.world, at, 0.42) && (!open || clear_of_things(self.world, at + way * 0.5, 0.85));
            (dry && room).then_some((Spot { at, face: heading_to(-way), act }, line))
        };
        let mut all: Vec<Job> = Vec::new();
        for job in [true, false].into_iter().flat_map(|open| sides.into_iter().filter_map(move |side| Some((side, open)))).filter_map(|(side, open)| stood(side, open)) {
            if all.iter().all(|(s, _)| s.at != job.0.at) {
                all.push(job);
            }
        }
        all
    }

    /// Whichever of these there are, to go round in turn. A yard with none
    /// of them still has a front step.
    fn chores(&self, looks: &[Look]) -> Vec<Job> {
        let mut all: Vec<Job> = looks.iter().filter_map(|&l| self.chore(l)).collect();
        if all.is_empty() {
            all.push(self.step(1.0, "taking the air on the step"));
        }
        all
    }

    fn person(&self, name: &'static str, role: &'static str, build: Build, day: Vec<Stretch>) -> Resident {
        let lines = day.iter().flat_map(|(_, _, jobs)| jobs).map(|(spot, line)| (spot.at, *line)).collect();
        let day = day
            .into_iter()
            .map(|(from, dwell, jobs)| {
                let spots: Vec<Spot> = jobs.into_iter().map(|(spot, _)| spot).collect();
                (from, if spots.is_empty() { Plan::Home } else { Plan::Round { spots, dwell } })
            })
            .collect();
        let mut p = Resident::new(name, role, build, self.door, day);
        p.lines = lines;
        p.outings = match Town::at(self.door) {
            Town::Ramsfold => &[LAMP_ROOMS, EAST_SLIP, "Ramsfold"],
            Town::Saltgrass => &["Lantern Point", JETTY, "Mirror Tarn"],
            Town::Stavewick => &[SOUND],
        };
        p
    }
}

fn dir_of(s: &Spot) -> Vec2 {
    Vec2::new(s.face.sin(), -s.face.cos())
}

/// One of a knot of up to five people round a spot, all facing in.
fn knot(x: f32, z: f32, place: usize, line: &'static str) -> Job {
    let a = place as f32 * std::f32::consts::TAU / 5.0;
    let out = Vec2::new(a.cos(), a.sin());
    (Spot { at: Vec2::new(x, z) + out * 0.85, face: heading_to(-out), act: Act::Stand }, line)
}

/// Where the children of Saltgrass get to when the football is over, along the
/// grass by the Quay.
fn about(place: usize) -> Vec<Job> {
    let green = super::saltgrass::GREEN;
    vec![
        knot(green.x - 22.0, green.y, place, "finding out who can stand on one leg"),
        knot(green.x - 38.0, green.y - 4.0, place, "looking at something in the grass"),
        knot(green.x - 52.0, green.y - 6.0, place, "deciding what the game is"),
    ]
}

/// Out on a green for a game of football, `place` being 0 to 5.
fn football(world: &World, town: Town, place: usize) -> Job {
    // An island with nowhere to play still has a yard to stand in.
    super::kick_off(world, town, place).map_or_else(|| yard(town, place as f32 * 0.5 - 1.5), |spot| (spot, "out on the green for a game"))
}

/// Up to the vegetable stall for a cabbage, from this time. They go home with
/// it by themselves, so this wants no stretch after it (see `people::shopping`).
fn stall(world: &World, name: &str, at: f32) -> Stretch {
    let place = crate::people::shopping::SHOPPERS.iter().find(|s| s.0 == name);
    (at, 600.0, place.and_then(|s| super::stall_front(world, s.2, s.3)).map(|spot| (spot, "choosing a cabbage")).into_iter().collect())
}

/// Everywhere there is to be at a settlement's fire, on their feet first.
/// Nowhere, if it has none.
pub(crate) fn by_fire(world: &World, town: Town) -> Vec<Spot> {
    let has_one = world.obstacles.iter().any(|o| o.look == Look::Brazier && Town::at(o.centre.xz()) == town);
    if has_one { [4, 5, 6, 0, 1, 2, 3].map(|n| fire(world, town, n).0).to_vec() } else { Vec::new() }
}

/// A place at a settlement's fire. 0 to 3 are on the benches, 0 and 1 side
/// by side and 2 and 3 likewise; 4 to 6 are on their feet at the open side.
fn fire(world: &World, town: Town, place: usize) -> Job {
    let barrel = world.obstacles.iter().find(|o| o.look == Look::Brazier && Town::at(o.centre.xz()) == town).copied();
    // An island with nowhere to put one still has a yard to stand in.
    let Some(barrel) = barrel else { return yard(town, place as f32 * 0.5 - 1.5) };
    let near = super::HEARTH - PERCH;
    let (local, act, line) = match place {
        0 => (Vec2::new(-0.52, -near), Act::Sit, "sat by the fire"),
        1 => (Vec2::new(0.52, -near), Act::Sit, "sat by the fire"),
        2 => (Vec2::new(-near, 0.52), Act::Sit, "sat by the fire"),
        3 => (Vec2::new(-near, -0.52), Act::Sit, "sat by the fire"),
        4 => (Vec2::new(1.2, -0.05), Act::Warm, "warming their hands at the fire"),
        5 => (Vec2::new(0.05, 1.25), Act::Warm, "warming their hands at the fire"),
        _ => (Vec2::new(1.0, 1.0), Act::Warm, "warming their hands at the fire"),
    };
    let turn = |v: Vec2| barrel.dir_to_world(Vec3::new(v.x, 0.0, v.y)).xz();
    // Square to the bench when sat on it, and to the fire otherwise.
    let face = match place {
        0 | 1 => turn(Vec2::Y),
        2 | 3 => turn(Vec2::X),
        _ => turn(-local),
    };
    (Spot { at: barrel.centre.xz() + turn(local), face: heading_to(face), act }, line)
}

/// Up at Kettle Spring from this time, while there is a warm bath to be had.
/// Until there is, they stay with the stretch before.
fn bath(world: &World, at: f32, place: usize) -> Stretch {
    (at, 600.0, super::bathing(world, place).map(|spot| (spot, "up at Kettle Spring for a bath")).into_iter().collect())
}

/// At one of the slips: 0 and 1 are two people face to face on its verge,
/// near enough to the ramp to come over, have a word and catch the same
/// boat back. 2 is beside the shelter, on its landward side.
fn slip(east: bool, place: usize, line: &'static str) -> Job {
    let (at, to) = match place {
        0 => (on_slip(east, 15.5, 3.4), on_slip(east, 14.0, 3.4)),
        1 => (on_slip(east, 14.0, 3.4), on_slip(east, 15.5, 3.4)),
        _ => {
            let inland = if east { 1.0 } else { -1.0 };
            (at_shelter(east, Vec2::new(3.6 * inland, 1.2)), at_shelter(east, Vec2::new(0.0, 1.4)))
        }
    };
    (Spot { at, face: heading_to(to - at), act: Act::Stand }, line)
}

/// Off the gravel of the Saltgrass jetty, abreast of `z`, on its east side
/// (1) or its west (-1), so that wheels have the road to themselves: out at
/// the brink with a line over it, or on the verge sorting something out in
/// company, facing whoever else is along there.
fn on_jetty(world: &World, z: f32, side: f32, act: Act, line: &'static str) -> Job {
    let out = |far: f32| Vec2::new(2640.0 + (z - 2500.0) * 4.0 / 70.0 + far * side, z);
    let height = |far: f32| world.height(out(far).x, z);
    let (far, to) = if act == Act::Fish {
        // As far as the grass goes before it falls away.
        let level = |far: &f32| height(*far) - height(far + 1.0) < 1.0 && world.dry(out(far + 1.0).x, z);
        ((12..60).map(|k| k as f32 * 0.25).take_while(level).last().unwrap_or(3.0), Vec2::X * side)
    } else {
        (3.0, Vec2::Y * (2546.0 - z))
    };
    (Spot { at: out(far), face: heading_to(to), act }, line)
}

/// Down beside the charging post nearest a spot, seeing to it.
fn charger(world: &World, look: Look, x: f32, z: f32) -> Option<Job> {
    let far = |o: &Obstacle| o.centre.xz().distance(Vec2::new(x, z));
    let post = world.obstacles.iter().filter(|o| o.look == look).min_by(|a, b| far(a).total_cmp(&far(b)))?.centre.xz();
    let ways = [Vec2::NEG_Y, Vec2::X, Vec2::NEG_X, Vec2::Y];
    let at = ways.into_iter().map(|way| post + way * 0.8).find(|&at| world.dry(at.x, at.y) && clear_of_things(world, at, 0.42))?;
    Some((Spot { at, face: heading_to(post - at), act: Act::Tinker }, "seeing to the charging post"))
}

/// Passing the time in the corner of a settlement's yard, `side` metres
/// along from the middle of it.
fn yard(town: Town, side: f32) -> Job {
    let (at, out) = town.corner();
    let along = (1.0 + side.abs()).copysign(side);
    (Spot { at: at + out * 1.25 + Vec2::new(-out.y, out.x) * along, face: heading_to(out), act: Act::Stand }, "passing the time in the yard")
}

/// A spot along the jetty or its road, looking out over the bay.
fn jetty(x: f32, z: f32) -> Spot {
    Spot { at: Vec2::new(x, z), face: if z < 2500.0 { FRAC_PI_2 } else { -FRAC_PI_2 - 0.4 }, act: Act::Stand }
}

/// A figure in the crowd, and what makes the face theirs.
fn face(iris: u32, marking: Marking, mark: u32, hair: Hair, rest: f32, wry: f32, fang: bool) -> Features {
    Features { iris, marking, mark, hair, rest, wry, fang }
}

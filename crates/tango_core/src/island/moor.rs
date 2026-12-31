// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Hagg End, on the other island (`sound`): six houses on the level ground over
//! the landing. Next to nothing taller than heather grows out there and no
//! driftwood comes in, so they are built of field stone under a thick roof of
//! turf (`homes::Roof::Turf`), and what they burn is cut out of the moss
//! west of the houses (`peat.rs`).
//!
//! Everybody here goes on the end of the list of people, after all of Tango:
//! older saves are opened by adding whoever is new (`game::save`).

use super::saltgrass::{Lot, Side};
use super::sound::{LAGOON_ROAD, RISE_ROAD, SHORE};
use super::{build, door_of};
use crate::people::kickabout::Pitch;
use crate::people::{Build, Cut, Extra, Features, Hair, Kind, Marking, Resident};
use crate::world::{Look, RoadPlan, Surface, World};
use glam::{Vec2, Vec3};

/// The mown grass between the houses.
pub(super) const GREEN: Vec2 = Vec2::new(2925.0, 3666.0);
/// The ground round the houses is drained: centre, radius. Not as far as the moss.
pub(super) const KEPT: (Vec2, f32) = (Vec2::new(2925.0, 3650.0), 36.0);

/// Where the peat is cut: the middle of the face, the way along it, and the way
/// out from it over the ground that has been cut already.
pub const BANK: (Vec2, Vec2, Vec2) = (Vec2::new(2827.0, 3674.0), Vec2::Y, Vec2::X);
/// Half its size: thick, high and long.
pub const FACE: Vec3 = Vec3::new(0.9, 0.36, 5.4);

/// Whether these two are on the same island, so that anybody could walk it.
pub fn same_shore(a: Vec2, b: Vec2) -> bool {
    (a.y > SHORE) == (b.y > SHORE)
}

const LANE: &str = "Hagg Lane";

/// Up off the Lagoon Road, between the houses and past the green to the Rise Road.
pub(super) fn lane() -> RoadPlan {
    RoadPlan {
        name: LANE,
        kind: Surface::Dirt,
        half_width: 1.4,
        max_grade: 0.2,
        through: vec![(2839.8, 3641.9),(2854.0, 3648.0), (2874.0, 3651.0), (2900.0, 3652.0), (2926.0, 3651.0), (2952.0, 3646.0), (2968.0, 3642.0), (2985.0, 3642.2)],
    }
}

pub(super) fn lots() -> Vec<Lot> {
    let lot = |street, side, along, name| Lot { name, street, side, along };
    vec![
        lot(LANE, Side::Above, 2939.0, "Slip House"),
        lot(LANE, Side::Above, 2913.0, "Lintel House"),
        lot(LAGOON_ROAD, Side::Below, 2885.0, "Creel House"),
        lot(LAGOON_ROAD, Side::Below, 2865.0, "Moss House"),
        lot(RISE_ROAD, Side::West, 3660.0, "Windward"),
        lot(RISE_ROAD, Side::West, 3684.0, "Rise House"),
    ]
}

/// Every one of them has a stack of peat by the wall.
pub(super) fn keeps(house: &str) -> &'static [Look] {
    if lots().iter().any(|l| l.name == house) { &[Look::Woodpile] } else { &[] }
}

pub(super) fn pitch() -> Pitch {
    Pitch { ball: "hagg-end-ball", centre: GREEN, along: Vec2::X }
}

/// What stands out on the moss: look, where, half its size, turn, tint.
pub(super) fn things(world: &World) -> Vec<(Look, Vec2, Vec3, f32, u8)> {
    if world.places.is_empty() { Vec::new() } else { vec![(Look::PeatBank, BANK.0, FACE, 0.0, 0)] }
}

/// The floor of the cutting, bare from one end to the other, and the way there from Haldis's.
pub(crate) fn trodden(world: &World) -> Vec<Vec<Vec2>> {
    let Some(home) = world.plot_named("Moss House") else { return Vec::new() };
    let (at, along, out) = BANK;
    let mut ways: Vec<Vec<Vec2>> = [(0.2, -5.4, 5.3), (0.8, -5.0, 5.4), (1.4, -5.3, 4.4), (1.95, -3.6, 3.9), (2.4, -1.2, 2.3)]
        .map(|(off, a, b)| {
            let from = at + out * (FACE.x + off);
            vec![from + along * a, from + along * b]
        })
        .into();
    let way = crate::people::footway(world, home.gate(), at + out * (FACE.x + 1.6) - along * 4.6).unwrap_or_default();
    let mut way: Vec<Vec2> = std::iter::once(home.gate()).chain(way).collect();
    way.dedup_by(|a, b| a.distance(*b) < 0.05);
    ways.push(way);
    ways
}

fn face(iris: u32, marking: Marking, mark: u32, hair: Hair, rest: f32, wry: f32, fang: bool) -> Features {
    Features { iris, marking, mark, hair, rest, wry, fang }
}

/// Whoever lives here. New people go at the end.
pub(super) fn people(world: &World) -> Vec<Resident> {
    let at = |house: &str, name: &'static str, build: Build| Resident::new(name, build, door_of(world, house));
    if world.plot_named("Moss House").is_none() {
        return Vec::new();
    }
    vec![
        // Haldis has cut peat for fifty years and has views on how anybody else does it.
        at(
            "Moss House",
            "Haldis",
            build(Kind::Bear, 2.02, 1.34, 0.05, 0.55, [0x4a3b33, 0xb9a48a, 0x2b211c, 0x8f8a80, 0x8c4a2c, 0x3b352f], Extra::Scarf(0xd8c79a))
                .with_face(face(0xb07a3a, Marking::Mask, 0x352a25, Hair::Shag, -0.1, 0.7, false))
                .wearing(Cut::Vest, 0xd8c79a),
        ),
        // Calder and Wenna, and Nessa, who has the ball.
        at(
            "Creel House",
            "Calder",
            build(Kind::Canine, 2.16, 1.02, 0.6, 0.3, [0x9b8f86, 0xe9e2d6, 0x4a4440, 0x5c534e, 0x7d6a9a, 0x43403c], Extra::Beanie(0xe0a83a))
                .with_face(face(0x6fa0b8, Marking::Mask, 0x5c534e, Hair::Bare, 0.3, 0.1, false))
                .wearing(Cut::Jumper, 0xe9e2d6),
        ),
        at(
            "Creel House",
            "Wenna",
            build(Kind::Hare, 1.76, 0.96, 0.05, 0.2, [0xc9b8a0, 0xf4ece0, 0x8a7763, 0x6f4a35, 0x4f7a52, 0x4a4038], Extra::Apron(0xe4d8c0))
                .with_face(face(0x7a5a2c, Marking::Spots, 0x9a8468, Hair::Long, 0.45, 0.0, false))
                .wearing(Cut::Smock, 0xe0a83a),
        ),
        at(
            "Creel House",
            "Nessa",
            build(Kind::Hare, 1.22, 0.9, 0.06, 0.0, [0xb3a394, 0xf4ece0, 0x6d6058, 0x7a5542, 0xc8553a, 0x3f5470], Extra::None)
                .with_face(face(0x6fa0b8, Marking::Mask, 0x75675d, Hair::Shag, 0.6, 0.3, false))
                .wearing(Cut::Baggy, 0xf0ead8),
        )
        .young(),
        // Tormod built most of these walls. It takes a big dragon.
        at(
            "Lintel House",
            "Tormod",
            build(Kind::Dragon, 2.5, 1.3, 0.92, 0.45, [0x6b5f4a, 0xd6c49a, 0x38301f, 0x2f2a22, 0x35506b, 0x4b443a], Extra::Cap(0x7a3b2b))
                .with_face(face(0xd8a030, Marking::Stripes, 0x40382a, Hair::Crest, 0.15, 0.2, true))
                .wearing(Cut::Overalls, 0xc8b88c),
        ),
        // Faro likes to be able to hear the water, and Kit to be in it.
        at(
            "Slip House",
            "Faro",
            build(Kind::Fish, 2.08, 1.04, 0.86, 0.35, [0x3d6a78, 0xd9e2d0, 0x24434e, 0xc86a3c, 0xd9b03c, 0x35424a], Extra::None)
                .with_face(face(0xe0b850, Marking::Stripes, 0x2a4c58, Hair::Crest, 0.4, 0.3, false))
                .wearing(Cut::Coat, 0x2c3a42),
        ),
        at(
            "Slip House",
            "Kit",
            build(Kind::Fish, 1.34, 0.92, 0.84, 0.05, [0x5f97a0, 0xe6ecd8, 0x33606a, 0xe08850, 0x9a4f7a, 0x39464e], Extra::Scarf(0xf0d060))
                .with_face(face(0xe0b850, Marking::Spots, 0x3d6a78, Hair::Crest, 0.55, 0.5, true))
                .wearing(Cut::Jumper, 0xf0ead8),
        )
        .young(),
        // Ingrith went up the hill for the quiet and comes down again every day for the news.
        at(
            "Rise House",
            "Ingrith",
            build(Kind::Canine, 1.9, 1.1, 0.66, 0.4, [0xc07a48, 0xf2e4cc, 0x4a2f22, 0xe8dcc8, 0x5a6b48, 0x4a4650], Extra::Scarf(0x9a4f7a))
                .with_face(face(0x5f9a5a, Marking::Blaze, 0xf2e4cc, Hair::Sweep, 0.35, 0.4, false))
                .wearing(Cut::Coat, 0xd8c79a),
        ),
        // Stellan has the last house before the hill, and first sight of any weather.
        at(
            "Windward",
            "Stellan",
            build(Kind::Bear, 2.24, 1.2, 0.05, 0.3, [0xd8cdb8, 0xf4eee0, 0x6a5f50, 0xd8cdb8, 0x6d2f38, 0x384450], Extra::Beanie(0x2f5a78))
                .with_face(face(0x4a6f8a, Marking::Plain, 0xb8ab92, Hair::Bare, 0.2, 0.1, false))
                .wearing(Cut::Jumper, 0xe9e2d6),
        ),
    ]
}

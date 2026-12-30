// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Lamp: a small island off the western headland, with the lighthouse on
//! it that shows the way into the bay. The headland road runs out at the
//! Strand, a bar of black sand that the sea covers and uncovers twice a day
//! (`tide`). There is no other way over, so whoever goes has to think about
//! coming back.
//!
//! The land, the roads, the tower and the keeper's house are planned here.
//! Corin, who lives in it, is in `households/keepers_house.rs`.

use super::dome;
use super::saltgrass::{Lot, Side};
use crate::people::{Act, PERCH, SEAT, Spot, heading_to};
use crate::world::{Bump, Look, Place, PlaceKind, RoadPlan, Surface, World};
use glam::{Vec2, Vec3};
use std::f32::consts::FRAC_PI_4;

pub const LAMP: &str = "The Lamp";
pub const STRAND_END: &str = "Strand End";
/// The bar of sand between the headland and the island.
pub const STRAND: &str = "The Strand";
const LAMP_ROAD: &str = "Lamp Road";
pub(super) const KEEPERS: &str = "Keeper's House";
/// The ground round the house is mown: centre, radius.
pub(super) const KEPT: (Vec2, f32) = (Vec2::new(2152.0, 3262.0), 42.0);

/// Where the tower stands, and half its width at the foot.
const TOWER: Vec2 = Vec2::new(2176.0, 3298.0);
pub const STOUT: f32 = 2.1;
/// How high the gallery is above the ground at its foot, m.
pub const GALLERY: f32 = 13.0;
/// Where its door is, from the middle of it: down towards the road.
const DOOR: Vec2 = Vec2::new(-0.41, -0.91);
/// The bench beside it, and what that looks at: Saltgrass, over the bay.
const BENCH: Vec2 = Vec2::new(2185.0, 3284.0);
const VIEW: Vec2 = Vec2::new(2600.0, 2440.0);

pub(super) fn bumps() -> Vec<Bump> {
    vec![
        dome(2150.0, 3290.0, 215.0, 62.0),
        // The shoal the Strand lies along.
        dome(2090.0, 3120.0, 190.0, 13.0),
    ]
}

pub(super) fn roads() -> Vec<RoadPlan> {
    vec![
        RoadPlan {
            name: "Headland Road",
            kind: Surface::Gravel,
            half_width: 1.9,
            max_grade: 0.13,
            through: vec![(2140.0, 2800.0), (2118.0, 2838.0), (2084.0, 2872.0), (2064.0, 2912.0), (2062.0, 2955.0), (2048.0, 3004.0), (2058.0, 3048.0), (2068.0, 3077.0)],
        },
        RoadPlan {
            name: STRAND,
            kind: Surface::Sand,
            half_width: 2.6,
            max_grade: 0.12,
            // Straight on from the end of the road, so that whoever keeps going is on it.
            through: vec![(2068.0, 3077.0), (2077.5, 3104.0), (2088.0, 3133.0), (2103.0, 3172.0)],
        },
        RoadPlan {
            name: LAMP_ROAD,
            kind: Surface::Gravel,
            half_width: 1.8,
            max_grade: 0.14,
            through: vec![(2103.0, 3172.0), (2118.0, 3192.0), (2130.0, 3212.0), (2134.0, 3236.0), (2144.0, 3256.0), (2157.0, 3271.0), (2167.0, 3280.0), (2171.0, 3286.0)],
        },
    ]
}

pub(super) fn places() -> Vec<Place> {
    let place = |name, kind, x: f32, z: f32, note| Place { name, kind, pos: Vec2::new(x, z), radius: 10.0, note, charger: false };
    vec![
        place(
            STRAND_END,
            PlaceKind::Shore,
            2063.0,
            3062.0,
            "The road stops at the sea. When the tide is down, a bar of black sand comes up between here and the Lamp and stays a few hours. The posts show where it is. They also show where it was.",
        ),
        place(LAMP, PlaceKind::Lookout, 2167.0, 3280.0, "The light at the mouth of the bay, and the house of whoever keeps it. All of Saltgrass is across the water. Twice a day this is an island."),
    ]
}

pub(super) fn lots() -> Vec<Lot> {
    vec![Lot { name: KEEPERS, street: LAMP_ROAD, side: Side::West, along: 3238.0 }]
}

/// From the bench towards what it looks at.
fn view() -> Vec2 {
    (VIEW - BENCH).normalize()
}

/// The tower and what else stands out there: look, where, half its size, turn, tint.
pub(super) fn things(world: &World) -> Vec<(Look, Vec2, Vec3, f32, u8)> {
    let Some(strand) = world.roads.iter().find(|r| r.name == STRAND) else {
        return Vec::new();
    };
    // Round, near enough: one square across the corners of another. The
    // first of them is the one that is drawn.
    let half = Vec3::new(STOUT * 0.89, GALLERY * 0.5, STOUT * 0.89);
    let turn = DOOR.x.atan2(DOOR.y);
    let mut all = vec![
        (Look::Lighthouse, TOWER, half, turn, 0),
        (Look::Lighthouse, TOWER, half, turn + FRAC_PI_4, 1),
        (Look::Bench, BENCH, Vec3::new(1.05, 0.5 * SEAT, 0.21), view().x.atan2(view().y), 1),
    ];
    // Posts down the Strand in pairs, one sort to each side, tall enough to
    // show at high water. Drive between them.
    for i in (3..strand.pts.len() - 2).step_by(6) {
        let (a, b) = (strand.pts[i], strand.pts[i + 1]);
        let along = Vec2::new(b.x - a.x, b.z - a.z).normalize_or_zero();
        for (tint, side) in [(0, 1.0), (1, -1.0)] {
            let at = Vec2::new(a.x, a.z) + along.perp() * side * (strand.half_width + 0.8);
            all.push((Look::Withy, at, Vec3::new(0.06, 1.35, 0.06), along.x.atan2(along.y), tint));
        }
    }
    all
}

/// In front of the tower door, seeing to it.
pub(super) fn at_the_door() -> Spot {
    Spot { at: TOWER + DOOR.normalize() * (STOUT + 1.5), face: heading_to(-DOOR), act: Act::Tinker }
}

/// On the bench, with the whole bay in front.
pub(super) fn on_the_bench() -> Spot {
    Spot { at: BENCH + view() * PERCH, face: heading_to(view()), act: Act::Sit }
}

/// On the grass by it, doing something about the view.
pub(super) fn by_the_bench(act: Act) -> Spot {
    Spot { at: BENCH + view() * 1.6 + view().perp() * 2.6, face: heading_to(view()), act }
}

/// Where a hat has been put down and forgotten: at the end of the bench.
pub(super) fn beside_the_bench() -> Vec2 {
    BENCH - view().perp() * 1.75
}

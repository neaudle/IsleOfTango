// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Stair: the high country of the east island, a pile of old lava flows
//! tipped up towards the north-east. From Ramsfold it is one long green ramp
//! after another. From the far side it is a flight of steps with the sea at
//! the bottom.

use super::{LAMP_ROOMS, RAMSFOLD, SLIP_EAST};
use crate::people::SEAT;
use crate::world::{Flows, Look, Place, PlaceKind, RoadPlan, Surface};
use glam::{Vec2, Vec3};

pub const FAR_EDGE: &str = "Far Edge";
pub const SOUTH_HEAD: &str = "South Head";
pub const LOCHANS: &str = "The Lochans";
/// The yard at the Lamp Rooms, levelled: it is too wide to stand in a step.
pub(super) const TOP: Vec2 = Vec2::new(6366.0, 1665.0);
/// Straight down the steps, a drop at the end of every tread.
pub const STAIR: &str = "The Stair";

/// Where the hay stands: along from the walk at Ramsfold, and down the Stair.
pub const HAY: [(&str, f32, f32); 4] = [("hay-ramsfold", 5454.0, 2362.0), ("hay-first-step", 6493.0, 1702.4), ("hay-second-step", 6627.0, 1730.5), ("hay-third-tread", 6731.0, 1772.0)];

pub(super) fn roads() -> Vec<RoadPlan> {
    let dirt = |name, half_width, max_grade, through| RoadPlan { name, kind: Surface::Dirt, half_width, max_grade, through };
    vec![
        // This comes first, so that the made road meets it where it comes
        // down and does not stand on a bank across the bottom of it.
        dirt(
            STAIR,
            1.7,
            0.42,
            vec![
                (6372.0, 1676.0),
                (6420.0, 1694.0),
                (6490.0, 1702.0),
                (6570.0, 1716.0),
                (6650.0, 1738.0),
                (6720.0, 1766.0),
                (6790.0, 1808.0),
                (6850.0, 1862.0),
                (6890.0, 1935.0),
                (6890.0, 2020.0),
                (6891.0, 2031.0),
            ],
        ),
        // On from the foot of the Table along one long tread, past the top
        // lochan, down to the east shore and out to the head.
        RoadPlan {
            name: "Tread Road",
            kind: Surface::Gravel,
            half_width: 1.9,
            max_grade: 0.14,
            through: vec![
                (6080.0, 1985.0),
                (6128.0, 2030.0),
                (6200.0, 2085.0),
                (6300.0, 2110.0),
                (6400.0, 2112.0),
                (6500.0, 2100.0),
                (6580.0, 2092.0),
                (6660.0, 2092.0),
                (6740.0, 2066.0),
                (6820.0, 2020.0),
                (6890.0, 2020.0),
                (6935.0, 2080.0),
                (6950.0, 2180.0),
                (6955.0, 2300.0),
                (6935.0, 2420.0),
                (6905.0, 2530.0),
                (6880.0, 2630.0),
                (6905.0, 2720.0),
                (6965.0, 2790.0),
                (7010.0, 2870.0),
                (7015.0, 2960.0),
                (6985.0, 3040.0),
                (6945.0, 3110.0),
                (6905.0, 3180.0),
            ],
        },
        // Home from there the low way, behind the lagoon.
        dirt(
            "Lagoon Track",
            1.4,
            0.2,
            vec![
                (6880.0, 2630.0),
                (6810.0, 2660.0),
                (6720.0, 2625.0),
                (6610.0, 2590.0),
                (6500.0, 2545.0),
                (6400.0, 2505.0),
                (6300.0, 2492.0),
                (6240.0, 2530.0),
                (6196.0, 2549.0),
                // Where the banks are low enough to go down to the water.
                (6155.0, 2555.0),
                (6132.0, 2556.0),
                (6108.0, 2543.0),
                (6098.0, 2513.0),
                (6073.0, 2461.0),
            ],
        ),
        // Room to turn round where the land stops, with no ruts to hang on.
        RoadPlan { name: "Edge Yard", kind: Surface::Gravel, half_width: 3.6, max_grade: 0.08, through: vec![(6621.0, 1050.0), (6625.0, 1042.0), (6629.0, 1034.0)] },
        // From the grow rooms over the top and out to where the land stops.
        dirt(
            "Edge Track",
            1.5,
            0.2,
            vec![
                (6373.0, 1658.0),
                (6374.0, 1634.0),
                (6406.0, 1580.0),
                (6418.0, 1510.0),
                (6440.0, 1440.0),
                (6484.0, 1370.0),
                (6530.0, 1300.0),
                (6595.0, 1240.0),
                (6620.0, 1160.0),
                (6614.0, 1070.0),
                (6627.0, 1038.0),
            ],
        ),
    ]
}

pub(super) fn places() -> Vec<Place> {
    let place = |name, kind, pos, radius, note, charger| Place { name, kind, pos, radius, note, charger };
    vec![
        place(
            FAR_EDGE,
            PlaceKind::Lookout,
            Vec2::new(6626.0, 1040.0),
            14.0,
            "The top of the pile, and the end of it. The flows were tipped up this way long ago and the sea has been taking the high side ever since. Nothing north of here but weather.",
            false,
        ),
        place(
            LOCHANS,
            PlaceKind::Water,
            Vec2::new(6650.0, 2094.0),
            15.0,
            "Rain runs down the ramps and stops where the next step begins, so there is a lake on the ledge with its back to a cliff, and two more below it.",
            false,
        ),
        place(
            "Low Wath",
            PlaceKind::Water,
            Vec2::new(6155.0, 2555.0),
            9.0,
            "Fold Water again, wider and in less of a hurry, on its last flat stretch before the lagoon. The Lagoon Track goes straight through. After rain, look at the staff first.",
            false,
        ),
        place(
            SOUTH_HEAD,
            PlaceKind::Lookout,
            Vec2::new(6905.0, 3180.0),
            15.0,
            "The last high ground before the ocean, with the whole of the Long Bar laid out on the far side of the lagoon. The hut was a lookout's. What he looked out for is anybody's guess; the post outside charges rovers now.",
            true,
        ),
    ]
}

pub(super) fn signs() -> [(f32, f32, &'static [&'static str]); 4] {
    [
        (6090.0, 1998.0, &[LOCHANS, SOUTH_HEAD]),
        (6882.0, 2026.0, &[STAIR, LOCHANS, SOUTH_HEAD, LAMP_ROOMS]),
        (6888.0, 2622.0, &[SOUTH_HEAD, "Ramsfold", LOCHANS]),
        (6380.0, 1682.0, &[FAR_EDGE, SOUTH_HEAD, "Ramsfold"]),
    ]
}

/// What stands up there: look, spot, half size, turn, tint.
pub(super) fn things() -> Vec<(Look, Vec2, Vec3, f32, u8)> {
    let bench = |at: Vec2, view: Vec2| (Look::Bench, at, Vec3::new(1.05, 0.5 * SEAT, 0.21), (view - at).x.atan2((view - at).y), 1);
    let cairn = |x, z, turn| (Look::Cairn, Vec2::new(x, z), Vec3::new(0.5, 0.6, 0.5), turn, 0);
    vec![
        bench(Vec2::new(6634.0, 1047.0), Vec2::new(6800.0, 960.0)),
        cairn(6616.0, 1030.0, 0.4),
        bench(Vec2::new(6646.0, 2079.0), Vec2::new(6640.0, 1980.0)),
        // The head of every drop on the Stair, seen from the one before.
        cairn(6424.0, 1688.0, 0.1),
        cairn(6574.0, 1710.0, 0.9),
        cairn(6724.0, 1760.0, 0.5),
        (Look::Hut, Vec2::new(6892.0, 3190.0), Vec3::new(2.3, 1.25, 1.9), 1.0, 1),
        (Look::Charger, Vec2::new(6896.5, 3184.5), Vec3::new(0.22, 0.6, 0.22), 1.0, 0),
        bench(Vec2::new(6890.0, 3170.0), Vec2::new(6300.0, 3238.0)),
    ]
}

pub(super) fn flows() -> Flows {
    Flows {
        centre: Vec2::new(6300.0, 2150.0),
        reach: 1150.0,
        foot: 1500.0,
        thick: 30.0,
        dip: Vec2::new(0.030, -0.052),
        // Clear of the hamlet, the landing and the ford on the Fold Road,
        // which could not climb out of the water with a step beside it.
        clear: vec![(RAMSFOLD, 230.0), (SLIP_EAST, 250.0), (Vec2::new(6030.0, 2022.0), 90.0)],
    }
}

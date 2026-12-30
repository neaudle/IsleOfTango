// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Kettle, the old volcano over Saltgrass. Its crater is open to the
//! south-east and holds a lake, and in the opening sits the Lid, where the
//! whole village can see it and nobody can say who put it there.
//!
//! The Kettle Road climbs from the Saddle Road to the Handle, a shoulder
//! that any rover can reach. From there the Crag Track goes on to the crater,
//! for those that can climb it, and the Spout goes straight down home.

use super::{Place, PlaceKind};
use crate::people::SEAT;
use crate::world::{Crater, Lake, Look, RoadPlan, Surface};
use glam::{Vec2, Vec3};

/// The middle of the lake.
pub(super) const MIDDLE: Vec2 = Vec2::new(2250.0, 1450.0);
pub const KETTLE: &str = "The Kettle";
pub const HANDLE: &str = "The Handle";
pub const CRAG_TRACK: &str = "Crag Track";
/// Where the Lid sits, in the opening.
pub const LID: Vec2 = Vec2::new(2385.3, 1673.5);

pub(super) fn crater() -> Crater {
    Crater { centre: MIDDLE, floor: 122.0, crest: 205.0, foot: 430.0, level: 396.0, crags: 74.0, gap: Vec2::new(0.36, 0.93), wide: 0.62 }
}

pub(super) fn lake() -> Lake {
    Lake { centre: MIDDLE, radius: 84.0, level: 16.0 }
}

pub(super) fn roads() -> Vec<RoadPlan> {
    vec![
        // Off the Saddle Road gently, so there is room to stop at the bottom.
        // The climb takes its first few metres from this.
        RoadPlan { name: "Kettle Turn", kind: Surface::Gravel, half_width: 1.8, max_grade: 0.12, through: vec![(2857.0, 1726.0), (2847.0, 1722.5), (2838.0, 1719.5)] },
        // Up the side of the mountain in long easy legs.
        RoadPlan {
            name: "Kettle Road",
            kind: Surface::Gravel,
            half_width: 1.8,
            max_grade: 0.225,
            through: vec![(2857.0, 1726.0), (2820.0, 1716.0), (2770.0, 1722.0), (2715.0, 1712.0), (2660.0, 1716.0), (2612.0, 1742.0), (2570.0, 1782.0), (2525.0, 1812.0), (2478.0, 1822.0), (2444.0, 1837.5)],
        },
        // Nearly level round the shoulder to where the crags begin, with room
        // to turn on the way.
        RoadPlan { name: "Handle Track", kind: Surface::Gravel, half_width: 1.7, max_grade: 0.03, through: vec![(2444.0, 1837.5), (2422.0, 1853.0), (2410.0, 1862.0), (2388.0, 1868.0), (2366.0, 1864.0)] },
        RoadPlan { name: "Handle Yard", kind: Surface::Gravel, half_width: 5.0, max_grade: 0.03, through: vec![(2416.0, 1858.0), (2413.0, 1860.5), (2409.0, 1862.5)] },
        RoadPlan { name: "Crag Foot", kind: Surface::Dirt, half_width: 1.5, max_grade: 0.17, through: vec![(2366.0, 1864.0), (2359.0, 1860.0), (2352.0, 1855.0)] },
        // Four hairpins up the crags and in by the opening to the lake.
        RoadPlan {
            name: CRAG_TRACK,
            kind: Surface::Dirt,
            half_width: 1.5,
            max_grade: 0.32,
            through: vec![
                (2366.0, 1864.0),
                (2352.0, 1855.0),
                (2340.0, 1845.0),
                (2324.0, 1829.0),
                (2294.0, 1806.0),
                (2270.0, 1784.0),
                (2280.0, 1772.0),
                (2310.0, 1764.0),
                (2340.0, 1758.0),
                (2368.0, 1752.0),
                (2378.0, 1742.0),
                (2370.0, 1732.0),
                (2350.0, 1730.0),
                (2326.0, 1728.0),
                (2296.0, 1728.0),
                (2274.0, 1720.0),
                (2272.0, 1706.0),
                (2288.0, 1696.0),
                (2310.0, 1682.0),
                (2320.0, 1662.0),
                (2318.0, 1640.0),
                (2308.0, 1610.0),
                (2296.0, 1580.0),
                (2284.0, 1554.0),
            ],
        },
        // The one level bit of the lip, where the Lid sits, and the way out to it.
        RoadPlan { name: "Lid Yard", kind: Surface::Dirt, half_width: 3.4, max_grade: 0.0, through: vec![(2377.5, 1666.0), (2380.5, 1669.5), (2383.0, 1672.5)] },
        RoadPlan { name: "Lid Track", kind: Surface::Dirt, half_width: 1.6, max_grade: 0.2, through: vec![(2316.0, 1632.0), (2334.0, 1645.0), (2356.0, 1656.0), (2377.0, 1666.0)] },
        // Straight down the ridge from the Handle to Kettle Spring.
        RoadPlan {
            name: "The Spout",
            kind: Surface::Dirt,
            half_width: 1.4,
            max_grade: 0.46,
            through: vec![(2412.0, 1862.0), (2422.0, 1900.0), (2414.0, 1945.0), (2426.0, 1990.0), (2418.0, 2040.0), (2424.0, 2090.0), (2428.0, 2140.0), (2436.0, 2185.0), (2428.0, 2230.0), (2434.0, 2275.0), (2430.0, 2315.0), (2424.0, 2355.0)],
        },
    ]
}

pub(super) fn places() -> Vec<Place> {
    let place = |name, kind, pos, radius, note| Place { name, kind, pos, radius, note, charger: false };
    vec![
        place(
            HANDLE,
            PlaceKind::Lookout,
            Vec2::new(2416.0, 1858.0),
            11.0,
            "The shoulder of the Kettle, where the gravel ends. The Crag Track goes on up to the crater, steep and loose: it wants all four wheels pulling. The Spout goes down, straight down, and comes out by Kettle Spring with your heart still up here.",
        ),
        place(
            KETTLE,
            PlaceKind::Summit,
            Vec2::new(2284.0, 1554.0),
            20.0,
            "The inside of the old volcano. The crags keep the wind off, and the lake is the colour of old glass. From out by the Lid you can see every roof in Saltgrass.",
        ),
    ]
}

/// What stands up there: a seat over the village, one by the water, and the
/// cairns that show the way in when the cloud is down.
pub(super) fn things() -> Vec<(Look, Vec2, Vec3, f32)> {
    let bench = |at: Vec2, view: Vec2| (Look::Bench, at, Vec3::new(1.05, 0.5 * SEAT, 0.21), (view - at).x.atan2((view - at).y));
    let cairn = |x, z, turn| (Look::Cairn, Vec2::new(x, z), Vec3::new(0.5, 0.6, 0.5), turn);
    vec![
        bench(Vec2::new(2405.0, 1868.0), Vec2::new(2600.0, 2400.0)),
        bench(Vec2::new(2272.0, 1546.0), MIDDLE),
        cairn(2404.0, 1857.0, 0.3),
        cairn(2322.0, 1629.0, 0.9),
        cairn(2310.0, 1636.0, 0.2),
    ]
}

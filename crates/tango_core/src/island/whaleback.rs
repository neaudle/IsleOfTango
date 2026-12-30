// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! East of Farside the strand hooks north around a little anchorage.
//! The gravel runs out at the beach. The back of the cape is open turf.

use crate::world::{Hillside, Place, RoadPlan, Surface};
use glam::Vec2;

pub(super) const COVE: &str = "Whale Cove";
const LANDING: Vec2 = Vec2::new(3168.0, 855.0);
const CREST: Vec2 = Vec2::new(3240.0, 630.0);

pub(super) fn hills() -> Vec<Hillside> {
    let bank = |centre, reach, foot, bow, ragged, up| Hillside {
        centre, reach, foot, bow, ragged, up,
    };
    vec![
        // The beach below the track and the rolling ground behind it.
        bank(Vec2::new(3096.0, 944.0), 94.0, 137.0, 9.0, 8.0, vec![
            (1024.0, 21.0), (970.0, 9.0), (944.0, 5.0), (924.0, 3.4),
            (906.0, 0.0), (864.0, -5.0),
        ]),
        // A low neck with a shallow beach on the inside of the hook.
        bank(Vec2::new(3216.0, 887.0), 61.0, 114.0, -9.0, 15.0, vec![
            (984.0, 9.0), (950.0, 6.0), (907.0, 8.0), (874.0, 3.5),
            (851.0, 3.0), (822.0, 6.0), (785.0, 13.0),
        ]),
        // Follow the long eastern shoulder to go round the steep step
        // above the cove. The short, straight line is a much harder pull.
        bank(Vec2::new(3264.0, 739.0), 91.0, 158.0, 27.0, 24.0, vec![
            (877.0, 3.0), (825.0, 6.0), (792.0, 11.0), (765.0, 16.0),
            (737.0, 31.0), (708.0, 36.0), (664.0, 48.0), (612.0, 57.0),
            (575.0, 53.0),
        ]),
        bank(Vec2::new(3336.0, 734.0), 67.0, 103.0, 6.0, 12.0, vec![
            (836.0, 5.0), (793.0, 10.0), (756.0, 18.0), (710.0, 29.0),
            (674.0, 40.0), (642.0, 44.0),
        ]),
        bank(CREST, 43.0, 99.0, 8.0, 19.0, vec![
            (705.0, 35.0), (660.0, 49.0), (638.0, 54.0), (615.0, 55.0),
            (590.0, 52.0), (551.0, 27.0),
        ]),
        // A detached fin off the nose.
        bank(Vec2::new(3192.0, 524.0), 9.0, 48.0, 2.0, 12.0, vec![
            (556.0, 4.0), (528.0, 25.0), (501.0, 16.0),
        ]),
    ]
}

pub(super) fn roads() -> [RoadPlan; 2] {
    // Room to turn a trailer above the wet sand, facing back across the bay.
    let yard = RoadPlan {
        name: "Cove Yard",
        kind: Surface::Gravel,
        half_width: 4.2,
        max_grade: 0.04,
        through: vec![(3166.0, 864.0), (LANDING.x, LANDING.y), (3172.0, 848.0)],
    };
    let road = RoadPlan {
        name: "Cove Road",
        kind: Surface::Gravel,
        half_width: 1.6,
        max_grade: 0.12,
        through: vec![
            (2958.0, 908.0), (2976.0, 905.0), (3004.0, 918.0),
            (3036.0, 922.0), (3086.0, 934.0), (3128.0, 929.0),
            (3164.0, 931.0), (3196.0, 911.0), (3204.0, 888.0),
            (3192.0, 866.0), (LANDING.x, LANDING.y),
        ],
    };
    [yard, road]
}

pub(super) fn places() -> [Place; 2] {
    [
        Place { name: COVE, pos: LANDING, radius: 20.0 },
        Place { name: super::WHALEBACK, pos: CREST, radius: 24.0 },
    ]
}

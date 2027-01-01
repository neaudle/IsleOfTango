// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A lake caught behind a lip of turf on the north face of the volcano.
//! The long way climbs in folds from the east. Between the two crags
//! the turf runs straight down to the Back Road.

use crate::world::{Cleft, Flow, Hillside, Lake, Layout, Place, RoadPlan, Surface};
use glam::Vec2;

pub(super) const LAKE: &str = "Bridle Lake";

// Keep a worn run through the scattered stones between the crags.
pub(super) fn threads(at: Vec2) -> bool {
    (710.0..890.0).contains(&at.y) && (at.x - 2395.0).abs() < 3.5
}

pub(super) fn connect(layout: &mut Layout) {
    // The water fills the back of a fracture. Leave a dry apron at
    // its eastern end, under the rock wall.
    layout.clefts.push(Cleft {
        line: vec![(2352.0, 928.0, 112.0), (2386.0, 925.0, 111.0), (2440.0, 909.0, 114.0)],
        half: 26.0, side: 8.0,
    });
    layout.lakes.push(Lake {
        centre: Vec2::new(2395.0, 946.0), r: 32.0, level: 109.0, deep: 7.0,
    });

    let crag = |line| Flow { line, side: 30.0, ragged: 12.0, heaps: 3.0, bare: 0.88 };
    layout.flows.extend([
        crag(vec![(2296.0, 915.0, 20.0, 232.0), (2302.0, 865.0, 11.0, 206.0),
            (2326.0, 807.0, 6.0, 122.0)]),
        crag(vec![(2300.0, 878.0, 6.0, 255.0), (2292.0, 858.0, 4.0, 225.0)]),
        crag(vec![(2480.0, 846.0, 14.0, 178.0), (2472.0, 810.0, 7.0, 169.0),
            (2450.0, 766.0, 4.0, 105.0)]),
    ]);

    // The lower fan flattens before the road. Above it a second pitch
    // rolls over into a shelf wide enough to turn round on at the water.
    let bank = |centre, reach, foot, bow, up| Hillside {
        centre, reach, foot, bow, ragged: 4.0, up,
    };
    layout.hills.extend([
        // A low shoulder separates the first traverse from the Back Road.
        bank(Vec2::new(2640.0, 770.0), 54.0, 87.0, -4.0, vec![
            (862.0, 101.0), (810.0, 81.0), (774.0, 52.0),
            (755.0, 48.0), (720.0, 41.0), (680.0, 12.0),
        ]),
        bank(Vec2::new(2395.0, 754.0), 56.0, 78.0, 4.0, vec![
            (840.0, 99.0), (798.0, 85.0), (743.0, 62.0),
            (722.0, 55.0), (710.0, 53.0), (670.0, 31.0),
        ]),
        bank(Vec2::new(2395.0, 842.0), 54.0, 66.0, 5.0, vec![
            (912.0, 110.0), (881.0, 110.0), (861.0, 108.0),
            (805.0, 88.0), (776.0, 76.0),
        ]),
        // Saddle behind the eastern crag. The track crosses the lip
        // here before dipping out of sight of the coast.
        bank(Vec2::new(2477.0, 896.0), 52.0, 80.0, 2.0, vec![
            (980.0, 189.0), (938.0, 138.0), (911.0, 114.0),
            (888.0, 119.0), (861.0, 144.0), (810.0, 159.0),
        ]),
    ]);

    let shore = (2395.0, 890.0);
    layout.roads.push(RoadPlan {
        name: "Bridle Track", kind: Surface::Dirt, half_width: 1.45, max_grade: 0.21,
        through: vec![
            (2724.0, 728.0), (2700.0, 755.0), (2644.0, 766.0),
            (2578.0, 772.0), (2542.0, 789.0), (2544.0, 814.0),
            (2580.0, 830.0), (2646.0, 844.0), (2686.0, 878.0),
            (2680.0, 910.0), (2654.0, 927.0), (2596.0, 920.0),
            (2532.0, 896.0), (2492.0, 888.0), (2452.0, 900.0),
            (2424.0, 888.0), shore,
        ],
    });
    layout.places.push(Place { name: LAKE, pos: shore.into(), radius: 18.0 });
}

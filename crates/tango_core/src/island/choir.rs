// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Choir. Ice stripped the sides off a row of basalt plugs above
//! Wrack Sands. A strip of turf runs right up to the gap from the beach.

use crate::world::{Flow, Layout, Place, RoadPlan, Surface};
use glam::Vec2;

pub(super) const CHOIR: &str = "The Choir";
pub(super) const SEAT: (Vec2, Vec2) = (Vec2::new(3056.0, 2555.0), Vec2::new(2640.0, 2500.0));

pub(super) fn threads(p: Vec2) -> bool {
    (2920.0..3064.0).contains(&p.x) && (p.y - 2544.0).abs() < 5.0
}

pub(super) fn connect(layout: &mut Layout) {
    let turf = |line| Flow { line, side: 34.0, ragged: 9.0, heaps: 0.48, bare: 0.06 };
    let plug = |line| Flow { line, side: 21.0, ragged: 8.0, heaps: 3.4, bare: 0.98 };
    layout.flows.extend([
        // The long back, from the Shoulder to the broken edge above the bay.
        turf(vec![
            (2976.0, 2392.0, 15.0, 32.0), (3024.0, 2424.0, 20.0, 41.0),
            (3080.0, 2416.0, 22.0, 49.0), (3136.0, 2440.0, 18.0, 55.0),
            (3144.0, 2488.0, 17.0, 59.0), (3112.0, 2520.0, 18.0, 58.0),
            (3088.0, 2536.0, 15.0, 59.0),
        ]),
        // The beach climb steepens twice, with a shoulder to catch your breath.
        turf(vec![
            (2928.0, 2544.0, 9.0, 2.0), (2952.0, 2544.0, 10.0, 10.0),
            (2992.0, 2544.0, 12.0, 30.5), (3008.0, 2544.0, 12.0, 34.0),
            (3056.0, 2544.0, 15.0, 58.0), (3080.0, 2544.0, 18.0, 59.0),
        ]),
        // Down the other side to the moraine.
        turf(vec![
            (3072.0, 2568.0, 14.0, 58.0), (3072.0, 2584.0, 16.0, 56.0),
            (3120.0, 2608.0, 18.0, 52.0), (3176.0, 2592.0, 15.0, 44.0),
            (3200.0, 2624.0, 14.0, 38.0), (3176.0, 2664.0, 17.0, 32.0),
            (3136.0, 2704.0, 16.0, 25.0), (3160.0, 2752.0, 13.0, 19.0),
        ]),
        // Broken tails of the same beds, stepping down towards the ponds.
        turf(vec![(3160.0, 2448.0, 13.0, 49.0), (3192.0, 2424.0, 9.0, 41.0)]),
        plug(vec![(3176.0, 2496.0, 7.0, 55.0), (3192.0, 2480.0, 4.0, 46.0)]),
        plug(vec![(3152.0, 2528.0, 9.0, 49.0), (3168.0, 2520.0, 6.0, 39.0)]),
        turf(vec![(3104.0, 2576.0, 14.0, 46.0), (3152.0, 2552.0, 9.0, 34.0)]),
        // The high row, seen in profile from the village.
        plug(vec![(2984.0, 2488.0, 6.0, 48.0), (3000.0, 2504.0, 9.0, 68.0)]),
        plug(vec![(3024.0, 2472.0, 9.0, 74.0), (3032.0, 2496.0, 6.0, 97.0)]),
        plug(vec![(3056.0, 2464.0, 11.0, 82.0), (3064.0, 2496.0, 9.0, 89.0),
                   (3072.0, 2504.0, 5.0, 110.0)]),
        plug(vec![(3096.0, 2464.0, 8.0, 72.0), (3104.0, 2480.0, 4.0, 78.0)]),
        plug(vec![(3024.0, 2584.0, 6.0, 71.0), (3040.0, 2608.0, 8.0, 59.0)]),
        plug(vec![(3112.0, 2656.0, 5.0, 49.0), (3088.0, 2640.0, 10.0, 64.0)]),
    ]);
    layout.roads.push(RoadPlan {
        name: "Choir Road", kind: Surface::Gravel, half_width: 1.7, max_grade: 0.17,
        through: vec![
            (2942.0, 2384.0), (2976.0, 2392.0), (3024.0, 2424.0), (3080.0, 2416.0),
            (3136.0, 2440.0), (3144.0, 2488.0), (3112.0, 2520.0), (3064.0, 2544.0),
            (3072.0, 2584.0), (3120.0, 2608.0), (3176.0, 2592.0), (3200.0, 2624.0),
            (3176.0, 2664.0), (3136.0, 2704.0), (3160.0, 2752.0),
        ],
    });
    layout.places.push(Place { name: CHOIR, pos: Vec2::new(3064.0, 2544.0), radius: 18.0 });
}

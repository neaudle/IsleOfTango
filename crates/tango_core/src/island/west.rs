// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A long way round to the Spill. The gravel follows the water to the
//! Hook. The dirt track climbs to a saddle behind the brow. From the
//! gravel, the diagonal up the western flank is a climb for bush tyres.

use super::dome;
use crate::world::{Flow, Layout, Place, RoadPlan, Surface};
use glam::Vec2;

pub(super) const HOOK: &str = "The Hook";
pub(super) const BROW: &str = "West Brow";
const SADDLE: (f32, f32) = (1576.0, 2677.0);
const FORK: (f32, f32) = (1412.0, 2826.0);
const POINT: (f32, f32) = (1455.0, 2940.0);

/// Where the pulsejets lie: by the road at the point.
pub(super) const JETS_AT: Vec2 = Vec2::new(1462.4, 2936.2);

/// Laid last so both ends meet their existing roads at grade.
pub(super) fn connect(layout: &mut Layout) {
    layout.bumps.extend([
        // The paired hills above the west beach and the hooked spit below.
        dome(1570.0, 2760.0, 126.0, 38.0),
        dome(1460.0, 2730.0, 94.0, 24.0),
        dome(1380.0, 2850.0, 170.0, 16.0),
        dome(1440.0, 2950.0, 115.0, 18.0),
    ]);
    layout.roads.push(RoadPlan {
        name: "Hook Road",
        kind: Surface::Gravel,
        half_width: 1.8,
        max_grade: 0.14,
        through: vec![
            (2048.0, 3004.0),
            (2011.0, 3009.0),
            (1970.0, 2994.0),
            (1934.0, 2957.0),
            (1882.0, 2926.0),
            (1856.0, 2883.0),
            (1840.0, 2836.0),
            (1814.0, 2806.0),
            (1770.0, 2791.0),
            (1722.0, 2802.0),
            (1670.0, 2806.0),
            (1616.0, 2820.0),
            (1574.0, 2831.0),
            (1539.0, 2833.0),
            (1482.0, 2812.0),
            (1441.0, 2809.0),
            FORK,
            (1409.0, 2857.0),
            (1432.0, 2899.0),
            POINT,
        ],
    });
    layout.roads.push(RoadPlan {
        name: "Brow Track",
        kind: Surface::Dirt,
        half_width: 1.3,
        max_grade: 0.23,
        through: vec![
            FORK,
            (1378.0, 2808.0),
            (1357.0, 2765.0),
            (1367.0, 2721.0),
            (1408.0, 2692.0),
            (1438.0, 2657.0),
            (1474.0, 2647.0),
            (1522.0, 2663.0),
            SADDLE,
            (1624.0, 2660.0),
            (1679.0, 2666.0),
            (1721.0, 2653.0),
            (1768.0, 2651.0),
            (1811.0, 2633.0),
            (1852.0, 2643.0),
            (1896.0, 2667.0),
            (1955.0, 2658.0),
            (2010.0, 2628.0),
            (2059.0, 2619.0),
            (2102.0, 2630.0),
        ],
    });
    layout.places.push(Place { name: BROW, pos: SADDLE.into(), radius: 14.0 });
    layout.places.push(Place { name: HOOK, pos: POINT.into(), radius: 14.0 });
}

pub(super) const WICK: &str = "The Wick";
pub(super) const SEAT: (Vec2, Vec2) = (Vec2::new(2010.0, 2866.0), Vec2::new(2176.0, 3298.0));

// The thinner arm of the ridge runs straight down to Hook Road.
const SPUR: [(f32, f32, f32, f32); 5] = [
    (1882.0, 2926.0, 9.0, 7.0),
    (1918.0, 2914.0, 8.0, 23.0),
    (1948.0, 2892.0, 9.0, 41.0),
    (1984.0, 2886.0, 10.0, 58.0),
    (2004.0, 2860.0, 11.0, 63.0),
];

pub(super) fn wick(layout: &mut Layout) {
    // The track keeps to the turf along the spine, passing between the crags
    // before it comes out above the Strand.
    let spine = [
        (1896.0, 2667.0, 14.0, 19.0),
        (1912.0, 2702.0, 10.0, 27.0),
        (1948.0, 2726.0, 13.0, 34.0),
        (1988.0, 2736.0, 15.0, 39.0),
        (2008.0, 2764.0, 10.0, 45.0),
        (1994.0, 2796.0, 8.0, 51.0),
        (1982.0, 2826.0, 9.0, 57.0),
        (2004.0, 2860.0, 12.0, 63.0),
    ];
    layout.flows.extend([
        Flow { line: spine.into(), side: 45.0, ragged: 11.0, heaps: 1.5, bare: 0.0 },
        Flow { line: SPUR.into(), side: 32.0, ragged: 6.0, heaps: 0.6, bare: 0.0 },
        Flow {
            line: vec![(1932.0, 2788.0, 5.0, 47.0), (1948.0, 2804.0, 7.0, 72.0), (1950.0, 2826.0, 3.0, 58.0)],
            side: 28.0, ragged: 8.0, heaps: 6.0, bare: 0.85,
        },
        Flow {
            line: vec![(2028.0, 2812.0, 3.0, 54.0), (2016.0, 2826.0, 5.0, 66.0)],
            side: 24.0, ragged: 6.0, heaps: 4.0, bare: 0.7,
        },
    ]);
    layout.roads.push(RoadPlan {
        name: "Wick Track",
        kind: Surface::Dirt,
        half_width: 1.4,
        max_grade: 0.21,
        through: spine.iter().map(|&(x, z, _, _)| (x, z)).collect(),
    });
    layout.places.push(Place { name: WICK, pos: Vec2::new(2004.0, 2860.0), radius: 14.0 });
}

// Keep a worn strip through the rocks and willows down to the gravel.
pub(super) fn on_spur(p: Vec2) -> bool {
    (2856.0..2930.0).contains(&p.y) && SPUR.windows(2).any(|w| {
        let a = Vec2::new(w[0].0, w[0].1);
        let leg = Vec2::new(w[1].0, w[1].1) - a;
        let t = ((p - a).dot(leg) / leg.length_squared()).clamp(0.0, 1.0);
        p.distance_squared(a + leg * t) < 3.5 * 3.5
    })
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A long way round to the Spill. The gravel follows the water to the
//! Hook. The dirt track climbs to a saddle behind the brow. From the
//! gravel, the diagonal up the western flank is a climb for bush tyres.

use super::dome;
use crate::world::{Layout, Place, RoadPlan, Surface};
use glam::Vec2;

pub(super) const HOOK: &str = "The Hook";
pub(super) const BROW: &str = "West Brow";
const SADDLE: (f32, f32) = (1576.0, 2677.0);
const FORK: (f32, f32) = (1412.0, 2826.0);
const POINT: (f32, f32) = (1455.0, 2940.0);

/// Where the pulsejets lie: by the road at the point.
pub(super) const JETS_AT: Vec2 = Vec2::new(1459.5, 2937.0);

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

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Bite. A long tongue of lava has almost closed off a piece of
//! the west coast. Sand drifting across the last gap does the rest
//! at low water. The road stays outside the broken spine of the flow.

use crate::world::{Flow, Layout, Place, RoadPlan, Surface};
use glam::Vec2;

pub(super) const BITE: &str = "The Bite";
pub(super) const BAR: &str = "Herring Bar";
const POINT: (f32, f32) = (992.0, 2488.0);
const BEACH: (f32, f32) = (1176.0, 2480.0);
pub(super) const SEAT: (Vec2, Vec2) = (Vec2::new(985.0, 2477.0), Vec2::new(1164.0, 2286.0));

// Keep the worn line between the fins free of loose boulders.
pub(super) fn threads(p: Vec2) -> bool {
    let crest = 2632.0 + (p.x - 1120.0) * if p.x < 1120.0 { 0.125 } else { 0.3 };
    (1056.0..1200.0).contains(&p.x) && (p.y - crest).abs() < 4.0
}

pub(super) fn connect(layout: &mut Layout) {
    let bank = |line| Flow { line, side: 29.0, ragged: 9.0, heaps: 0.65, bare: 0.16 };
    let fin = |line| Flow { line, side: 19.0, ragged: 7.0, heaps: 2.7, bare: 0.95 };
    layout.flows.extend([
        bank(vec![
            (1296.0, 2688.0, 22.0, 8.0), (1248.0, 2672.0, 23.0, 13.0),
            (1200.0, 2656.0, 24.0, 18.0), (1168.0, 2696.0, 25.0, 23.0),
            (1152.0, 2744.0, 22.0, 30.0), (1112.0, 2768.0, 27.0, 36.0),
            (1064.0, 2760.0, 22.0, 40.0), (1032.0, 2720.0, 19.0, 36.0),
            (1032.0, 2672.0, 18.0, 29.0), (1056.0, 2624.0, 22.0, 21.0),
            (1032.0, 2584.0, 21.0, 15.0), (984.0, 2560.0, 19.0, 11.0),
            (968.0, 2520.0, 21.0, 6.0), (992.0, 2488.0, 18.0, 3.0),
        ]),
        // A saddle between two rows of tilted slabs. Come up the grassy
        // tongue on the east and drop down the shorter, steeper west face.
        bank(vec![
            (1200.0, 2656.0, 13.0, 18.0), (1160.0, 2644.0, 14.0, 33.0),
            (1120.0, 2632.0, 16.0, 47.0), (1104.0, 2630.0, 13.0, 43.0),
            (1056.0, 2624.0, 12.0, 21.0),
        ]),
        bank(vec![(1112.0, 2688.0, 24.0, 43.0), (1096.0, 2720.0, 29.0, 42.0)]),
        fin(vec![(1144.0, 2704.0, 7.0, 49.0), (1120.0, 2680.0, 10.0, 74.0),
                 (1104.0, 2664.0, 6.0, 83.0)]),
        fin(vec![(1080.0, 2720.0, 10.0, 64.0), (1072.0, 2688.0, 6.0, 71.0)]),
        fin(vec![(1128.0, 2592.0, 9.0, 62.0), (1112.0, 2576.0, 6.0, 79.0),
                 (1096.0, 2552.0, 4.0, 31.0)]),
        fin(vec![(1096.0, 2592.0, 7.0, 48.0), (1080.0, 2560.0, 4.0, 22.0)]),
        // The outer ribs break up into skerries past the point.
        fin(vec![(960.0, 2592.0, 7.0, 34.0), (944.0, 2560.0, 5.0, 48.0)]),
        fin(vec![(920.0, 2512.0, 5.0, 24.0), (912.0, 2496.0, 3.0, 18.0)]),
        fin(vec![(936.0, 2456.0, 3.0, 15.0), (928.0, 2448.0, 2.0, 8.0)]),
        Flow {
            line: vec![(992.0, 2488.0, 12.0, 2.8), (1032.0, 2472.0, 8.0, -0.8),
                       (1080.0, 2472.0, 11.0, -0.9), (1128.0, 2484.0, 7.0, -0.9),
                       (1176.0, 2480.0, 17.0, 2.0)],
            side: 16.0, ragged: 5.0, heaps: 0.16, bare: 0.0,
        },
    ]);
    layout.roads.extend([
        RoadPlan {
            name: "Bite Road", kind: Surface::Gravel, half_width: 1.8, max_grade: 0.15,
            through: vec![
                (1338.0, 2680.0), (1296.0, 2688.0), (1248.0, 2672.0), (1200.0, 2656.0),
                (1168.0, 2696.0), (1152.0, 2744.0), (1112.0, 2768.0), (1064.0, 2760.0),
                (1032.0, 2720.0), (1032.0, 2672.0), (1056.0, 2624.0), (1032.0, 2584.0),
                (984.0, 2560.0), (968.0, 2520.0), POINT,
            ],
        },
        RoadPlan {
            name: "Herring Lane", kind: Surface::Dirt, half_width: 1.5, max_grade: 0.23,
            through: vec![(1264.0, 2440.0), (1224.0, 2424.0), (1192.0, 2440.0), BEACH],
        },
        RoadPlan {
            name: BAR, kind: Surface::Sand, half_width: 2.5, max_grade: 0.12,
            through: vec![POINT, (1032.0, 2472.0), (1080.0, 2472.0), (1128.0, 2484.0), BEACH],
        },
    ]);
    layout.places.extend([
        Place { name: BITE, pos: POINT.into(), radius: 20.0 },
        Place { name: BAR, pos: Vec2::new(1080.0, 2472.0), radius: 14.0 },
    ]);
}

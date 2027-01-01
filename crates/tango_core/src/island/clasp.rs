// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The end of the ridge between the Far Road and the Sleeve. The gravel
//! curls round the tarn. The saddle above it drops straight to the last bend.

use crate::world::{Flow, Lake, Layout, Place, RoadPlan, Surface};
use glam::Vec2;

pub(super) const POOL: &str = "Clasp Pool";
const WATER: Vec2 = Vec2::new(3032.0, 1104.0);
pub(super) const SEAT: (Vec2, Vec2) = (Vec2::new(3029.0, 1068.0), WATER);

pub(super) fn threads(p: Vec2) -> bool {
    (2992.0..3184.0).contains(&p.x) && (p.y - 1192.0).abs() < 5.0
}

pub(super) fn connect(layout: &mut Layout) {
    layout.lakes.push(Lake { centre: WATER, r: 26.0, level: 30.0, deep: 7.0 });
    let stone = |line, side| Flow { line, side, ragged: 8.0, heaps: 3.0, bare: 0.94 };
    layout.flows.extend([
        // A low moraine holds the water above the strand and carries the road.
        Flow {
            line: vec![(3008.0, 1064.0, 7.0, 33.0), (3032.0, 1064.0, 7.0, 32.0), (3064.0, 1056.0, 8.0, 31.0)],
            side: 16.0, ragged: 3.0, heaps: 0.35, bare: 0.0,
        },
        // A split wall rising out of the far bank. The low end hides
        // the sea until the track turns past the last slab.
        stone(vec![
            (3032.0, 1144.0, 6.0, 64.0), (3064.0, 1144.0, 13.0, 119.0),
            (3080.0, 1120.0, 8.0, 101.0), (3088.0, 1096.0, 4.0, 59.0),
        ], 26.0),
        stone(vec![(3080.0, 1152.0, 7.0, 141.0), (3096.0, 1152.0, 5.0, 108.0)], 23.0),
        stone(vec![(3120.0, 1152.0, 6.0, 74.0), (3128.0, 1160.0, 5.0, 66.0)], 20.0),
        stone(vec![
            (3056.0, 1224.0, 7.0, 91.0), (3088.0, 1248.0, 13.0, 116.0),
            (3104.0, 1280.0, 6.0, 88.0),
        ], 27.0),
        // A turf apron under the notch, with a short rest at the crest.
        Flow {
            line: vec![
                (3008.0, 1192.0, 12.0, 55.0), (3048.0, 1192.0, 15.0, 70.0),
                (3072.0, 1192.0, 14.0, 70.0), (3104.0, 1192.0, 12.0, 59.0),
                (3160.0, 1192.0, 16.0, 34.0), (3184.0, 1192.0, 18.0, 26.0),
            ],
            side: 24.0, ragged: 4.0, heaps: 0.55, bare: 0.08,
        },
    ]);
    layout.roads.push(RoadPlan {
        name: "Clasp Road",
        kind: Surface::Gravel,
        half_width: 1.85,
        max_grade: 0.16,
        through: vec![
            (2970.0, 1180.0), (2987.0, 1192.0), (3000.0, 1186.0),
            (3002.0, 1160.0), (2996.0, 1128.0), (2994.0, 1092.0),
            (3006.0, 1070.0), (3032.0, 1062.0), (3064.0, 1060.0),
            (3096.0, 1068.0), (3120.0, 1096.0), (3164.0, 1136.0),
            (3184.0, 1168.0), (3184.0, 1192.0), (3196.0, 1218.0), (3224.0, 1228.0),
        ],
    });
    layout.places.push(Place { name: POOL, pos: Vec2::new(3032.0, 1062.0), radius: 16.0 });
}

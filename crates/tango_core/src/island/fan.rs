// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Fan. Above the lagoon a bed of hard rock has broken into fingers,
//! each carrying a little more of the tilted moor out over the beach.

use crate::world::{Flow, Layout, Place, RoadPlan, Surface};
use glam::Vec2;

pub(super) const FAN: &str = "The Fan";
pub(super) const SEAT: (Vec2, Vec2) = (Vec2::new(2392.0, 3914.0), Vec2::new(2430.0, 3596.0));

pub(super) fn threads(p: Vec2) -> bool {
    (3848.0..3916.0).contains(&p.y) && (p.x - 2384.0).abs() < 5.0
}

pub(super) fn connect(layout: &mut Layout) {
    let turf = |line| Flow { line, side: 27.0, ragged: 6.0, heaps: 0.45, bare: 0.08 };
    let rib = |line| Flow { line, side: 17.0, ragged: 6.0, heaps: 2.2, bare: 0.84 };
    layout.flows.extend([
        // Follow the dip up from the east, then swing out to the lip.
        turf(vec![
            (2480., 3832., 13., 20.), (2504., 3880., 12., 29.),
            (2480., 3936., 16., 38.), (2432., 3944., 15., 45.),
            (2392., 3936., 10., 52.), (2352., 3936., 12., 52.),
            (2328., 3976., 13., 53.), (2376., 4024., 17., 54.),
            (2448., 4064., 14., 58.),
        ]),
        // The short way up the middle. A worn strip of turf between two teeth.
        turf(vec![
            (2384., 3856., 7., 23.), (2384., 3872., 8., 30.),
            (2384., 3896., 10., 43.), (2384., 3912., 13., 50.), (2384., 3928., 14., 52.),
        ]),
        rib(vec![(2296., 3912., 5., 33.), (2320., 3944., 6., 48.)]),
        rib(vec![(2320., 3896., 5., 44.), (2344., 3920., 6., 52.)]),
        rib(vec![(2352., 3880., 4., 42.), (2360., 3896., 6., 57.)]),
        rib(vec![(2416., 3880., 4., 48.), (2416., 3896., 6., 63.)]),
        rib(vec![(2456., 3872., 4., 35.), (2440., 3904., 8., 46.)]),
        // Behind the lip, the exposed ends of the next bed stand well
        // above the road. The western bend looks down the Slap glen.
        rib(vec![(2368., 3968., 6., 66.), (2384., 3984., 9., 81.), (2408., 4000., 5., 68.)]),
        rib(vec![(2424., 3976., 6., 60.), (2456., 3984., 5., 51.)]),
        turf(vec![(2312., 4016., 9., 41.), (2320., 4072., 13., 50.)]),
    ]);
    layout.roads.push(RoadPlan {
        name: "Fan Road", kind: Surface::Gravel, half_width: 1.8, max_grade: 0.16,
        through: vec![
            (2480., 3830.), (2504., 3880.), (2480., 3936.), (2432., 3944.),
            (2392., 3936.), (2352., 3936.), (2328., 3976.), (2376., 4024.), (2446., 4060.),
        ],
    });
    layout.places.push(Place { name: FAN, pos: Vec2::new(2392., 3936.), radius: 15.0 });
}

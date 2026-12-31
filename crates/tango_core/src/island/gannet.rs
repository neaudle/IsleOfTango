// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! From the stacks at Gannet End to the high lip above Ocean Side.
//! A track follows the outside of the moor. On the inside a tongue of
//! turf breaks the steps down into the Slap, just wide enough to traverse.

use crate::world::{Flow, Hillside, Layout, Place, RoadPlan, Surface};
use glam::Vec2;

pub(super) const ROOST: &str = "High Roost";

pub(super) fn connect(layout: &mut Layout) {
    // A pair of broken ribs runs out into the sea. The low one can be
    // followed out from the bend in the track to look back at the stacks.
    let rib = |line, side, ragged, bare| Flow { line, side, ragged, heaps: 1.4, bare };
    layout.flows.extend([
        rib(vec![
            (1728.0, 4428.0, 24.0, 60.0),
            (1676.0, 4454.0, 21.0, 63.0),
            (1624.0, 4486.0, 13.0, 51.0),
            (1586.0, 4490.0, 7.0, 47.0),
        ], 34.0, 12.0, 0.22),
        rib(vec![(1554.0, 4506.0, 6.0, 37.0), (1528.0, 4510.0, 4.0, 21.0)], 12.0, 6.0, 0.85),
        rib(vec![(1800.0, 4512.0, 18.0, 69.0), (1740.0, 4552.0, 16.0, 83.0)], 43.0, 13.0, 0.42),
        rib(vec![(1744.0, 4548.0, 7.0, 92.0), (1726.0, 4568.0, 6.0, 106.0)], 18.0, 7.0, 0.95),
    ]);

    // The head of the slide rolls over quite steeply. The flatter foot
    // fans out to the east, leaving room to turn before the valley floor.
    layout.hills.push(Hillside {
        centre: Vec2::new(2166.0, 4518.0),
        reach: 59.0,
        foot: 101.0,
        bow: -12.0,
        ragged: 8.0,
        up: vec![
            (4620.0, 116.0), (4584.0, 109.0), (4562.0, 103.0),
            (4524.0, 83.0), (4476.0, 67.0), (4430.0, 58.0),
        ],
    });

    let lip = (2086.0, 4694.0);
    layout.roads.push(RoadPlan {
        name: "Gannet Track",
        kind: Surface::Dirt,
        half_width: 1.4,
        max_grade: 0.19,
        through: vec![
            (1642.0, 4220.0), (1644.0, 4254.0), (1686.0, 4308.0),
            (1702.0, 4350.0), (1692.0, 4406.0), (1718.0, 4436.0),
            (1792.0, 4478.0), (1842.0, 4542.0), (1900.0, 4562.0),
            (1964.0, 4618.0), (1990.0, 4670.0), (2028.0, 4696.0), lip,
        ],
    });
    layout.places.push(Place { name: ROOST, pos: lip.into(), radius: 18.0 });
}

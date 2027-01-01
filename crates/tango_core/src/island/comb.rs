// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A remnant of the upper flows above the Slap. Approach along the dip
//! of the beds from the sea, or scramble up the broken eastern rib.

use crate::world::{Flow, Layout, Place, RoadPlan, Surface};
use glam::Vec2;

pub(super) const COMB: &str = "The Comb";
pub(super) const SEAT: (Vec2, Vec2) = (Vec2::new(2398.0, 4372.0), super::START);

pub(super) fn connect(layout: &mut Layout) {
    let bed = |line, side, ragged, heaps, bare| Flow { line, side, ragged, heaps, bare };
    layout.flows.extend([
        // A wide lower shelf cut back to a narrow ledge over the glen.
        bed(vec![
            (2456.0, 4640.0, 24.0, 141.0), (2408.0, 4528.0, 42.0, 147.0),
            (2384.0, 4432.0, 36.0, 149.0), (2376.0, 4352.0, 20.0, 139.0),
        ], 46.0, 16.0, 2.0, 0.07),
        // The spine narrows in the middle, then opens out into a green
        // above the shelf. Leave a lip of it beyond the end of the track.
        bed(vec![
            (2464.0, 4656.0, 25.0, 145.0), (2416.0, 4584.0, 26.0, 158.0),
            (2400.0, 4512.0, 13.0, 171.0), (2408.0, 4424.0, 29.0, 187.0),
            (2400.0, 4384.0, 19.0, 190.0),
        ], 30.0, 9.0, 1.1, 0.12),
        // Remnants of the shelf step down toward the wall. Leave a
        // sheltered hollow between these ribs, open to the road.
        bed(vec![
            (2440.0, 4384.0, 18.0, 166.0), (2472.0, 4360.0, 11.0, 141.0),
            (2504.0, 4312.0, 7.0, 96.0),
        ], 34.0, 12.0, 2.1, 0.24),
        bed(vec![(2424.0, 4424.0, 15.0, 154.0), (2488.0, 4408.0, 9.0, 116.0)], 25.0, 8.0, 1.6, 0.13),
        // The broken end, with a notch looking back over the sound.
        bed(vec![(2368.0, 4424.0, 8.0, 181.0), (2360.0, 4384.0, 11.0, 217.0), (2352.0, 4360.0, 6.0, 195.0)], 21.0, 6.0, 3.0, 0.93),
        bed(vec![(2376.0, 4360.0, 6.0, 201.0), (2376.0, 4344.0, 4.0, 174.0)], 16.0, 5.0, 2.0, 0.86),
        bed(vec![(2424.0, 4400.0, 7.0, 195.0), (2440.0, 4368.0, 9.0, 230.0), (2448.0, 4344.0, 4.0, 207.0)], 24.0, 8.0, 3.0, 0.94),
        // From the inside bend of Rise Road, across the shelf to the green.
        bed(vec![
            (2524.0, 4510.0, 15.0, 131.0), (2472.0, 4488.0, 13.0, 156.0),
            (2448.0, 4476.0, 12.0, 168.0), (2424.0, 4464.0, 14.0, 180.0),
        ], 25.0, 5.0, 0.35, 0.48),
    ]);
    layout.roads.push(RoadPlan {
        name: "Comb Track",
        kind: Surface::Dirt,
        half_width: 1.35,
        max_grade: 0.2,
        through: vec![
            (2600.0, 4570.0), (2576.0, 4608.0), (2536.0, 4640.0), (2496.0, 4664.0),
            (2464.0, 4656.0), (2432.0, 4616.0), (2416.0, 4584.0), (2400.0, 4512.0),
            (2408.0, 4456.0), (2408.0, 4424.0),
        ],
    });
    layout.places.push(Place { name: COMB, pos: Vec2::new(2408.0, 4416.0), radius: 22. });
}

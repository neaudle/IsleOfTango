// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! South lip of the Hush. The trail runs out along a tilted bed of basalt
//! and down to the beach. At low water a second, broken rib offshore
//! gives away the curve of a bar across the mouth of the lagoon.

use crate::world::{Flow, Layout, Place, RoadPlan, Surface};
use glam::Vec2;

pub(super) const CHIMES: &str = "The Chimes";
const TURN: Vec2 = Vec2::new(3896.0, 2208.0);
pub(super) const SEAT: (Vec2, Vec2) = (Vec2::new(3904.0, 2204.0), Vec2::new(3842.0, 1806.0));

pub(super) fn threads(p: Vec2) -> bool {
    (2200.0..2316.0).contains(&p.y) && (p.x - 3880.0).abs() < 4.5
}

pub(super) fn connect(layout: &mut Layout) {
    let rock = |line, side| Flow { line, side, ragged: 7.0, heaps: 2.6, bare: 0.94 };
    let beach = |line| Flow { line, side: 14.0, ragged: 6.0, heaps: 0.22, bare: 0.0 };
    layout.flows.extend([
        // A grassy shelf on the inside of the headland, folding round
        // a sheltered patch at its foot.
        Flow {
            line: vec![
                (3752.0, 2152.0, 14.0, 35.0), (3800.0, 2184.0, 16.0, 32.0),
                (3848.0, 2192.0, 13.0, 36.0), (3896.0, 2208.0, 22.0, 38.0),
                (3944.0, 2232.0, 14.0, 30.0), (3960.0, 2264.0, 12.0, 23.0),
                (3936.0, 2296.0, 12.0, 15.0), (3896.0, 2304.0, 12.0, 7.0),
                (3864.0, 2320.0, 13.0, 3.0),
            ],
            side: 29.0, ragged: 8.0, heaps: 0.7, bare: 0.12,
        },
        rock(vec![(3816.0, 2224.0, 9.0, 54.0), (3856.0, 2232.0, 7.0, 74.0),
                  (3856.0, 2256.0, 5.0, 41.0)], 14.0),
        rock(vec![(3904.0, 2240.0, 5.0, 55.0), (3920.0, 2256.0, 6.0, 32.0)], 13.0),
        // The softer seam between the two crags has worn down to a steep ramp.
        Flow {
            line: vec![(3880.0, 2208.0, 10.0, 38.0), (3880.0, 2232.0, 9.0, 42.0),
                       (3880.0, 2264.0, 8.0, 26.0), (3880.0, 2280.0, 9.0, 22.0),
                       (3880.0, 2312.0, 13.0, 5.0)],
            side: 14.0, ragged: 3.0, heaps: 0.35, bare: 0.08,
        },
        beach(vec![(3864.0, 2320.0, 21.0, 3.0), (3808.0, 2336.0, 11.0, 2.0),
                   (3760.0, 2376.0, 21.0, 2.8), (3704.0, 2376.0, 17.0, 4.0)]),
        // Sand held in the lee of each stack. The saddles between them
        // flood first, leaving dry ground to wait on.
        beach(vec![
            (3864.0, 2320.0, 13.0, 2.8), (3896.0, 2344.0, 12.0, -0.9),
            (3936.0, 2352.0, 10.0, -1.05), (3968.0, 2376.0, 17.0, 2.3),
            (3960.0, 2408.0, 15.0, 1.6), (3928.0, 2440.0, 10.0, -1.1),
            (3896.0, 2456.0, 11.0, -0.85), (3856.0, 2456.0, 19.0, 2.5),
            (3824.0, 2440.0, 12.0, 1.3), (3792.0, 2424.0, 10.0, -1.1),
            (3776.0, 2400.0, 12.0, -0.8), (3760.0, 2376.0, 14.0, 2.8),
        ]),
        rock(vec![(3992.0, 2360.0, 6.0, 28.0), (4000.0, 2392.0, 9.0, 63.0),
                  (3992.0, 2416.0, 5.0, 42.0)], 16.0),
        rock(vec![(3984.0, 2440.0, 4.0, 27.0), (3968.0, 2456.0, 6.0, 17.0)], 12.0),
        rock(vec![(3880.0, 2480.0, 6.0, 24.0), (3848.0, 2488.0, 9.0, 46.0),
                  (3824.0, 2472.0, 4.0, 11.0)], 16.0),
        rock(vec![(3856.0, 2424.0, 6.0, 14.0), (3832.0, 2416.0, 4.0, 6.0)], 12.0),
    ]);
    layout.roads.push(RoadPlan {
        name: "Chimes Track",
        kind: Surface::Dirt,
        half_width: 1.6,
        max_grade: 0.22,
        through: vec![
            (3728.0, 2135.0), (3752.0, 2152.0), (3800.0, 2184.0),
            (3848.0, 2192.0), TURN.into(), (3944.0, 2232.0),
            (3960.0, 2256.0), (3956.0, 2276.0), (3936.0, 2296.0),
            (3896.0, 2304.0), (3864.0, 2320.0), (3808.0, 2336.0),
            (3760.0, 2376.0), (3704.0, 2376.0), (3656.0, 2364.0),
            (3602.0, 2342.0),
        ],
    });
    layout.places.push(Place { name: CHIMES, pos: TURN, radius: 18.0 });
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Bellows Pass crosses the divide above Crook glen. Two fins of basalt
//! frame the way up to the high pasture and the cliff road beyond it.

use crate::world::{Flow, Layout, Place, RoadPlan, Surface};
use glam::Vec2;

pub(super) const PASS: &str = "Bellows Pass";
const SADDLE: Vec2 = Vec2::new(2752.0, 4352.0);
pub(super) const SEAT: (Vec2, Vec2) = (Vec2::new(2762.0, 4492.0), SADDLE);

pub(super) fn threads(p: Vec2) -> bool {
    (4352.0..4668.0).contains(&p.y) && (p.x - SADDLE.x).abs() < 6.0
}

pub(super) fn connect(layout: &mut Layout) {
    let pasture = |line| Flow { line, side: 34.0, ragged: 6.0, heaps: 0.65, bare: 0.09 };
    let rock = |line, side| Flow { line, side, ragged: 7.0, heaps: 3.5, bare: 0.95 };
    layout.flows.extend([
        // A winding lip above the glen. The east end runs out into
        // a long descending traverse above the floor of the valley.
        pasture(vec![
            (2600.0, 4400.0, 21.0, 115.0), (2664.0, 4400.0, 26.0, 125.0),
            (2712.0, 4368.0, 19.0, 131.0), (2752.0, 4352.0, 27.0, 134.0),
            (2816.0, 4352.0, 20.0, 126.0), (2856.0, 4320.0, 16.0, 117.0),
            (2848.0, 4264.0, 16.0, 103.0), (2880.0, 4224.0, 15.0, 91.0),
            (2904.0, 4232.0, 13.0, 86.0), (2928.0, 4248.0, 11.0, 79.0),
        ]),
        // The broken lower edge of the bed hides the drop on approach.
        rock(vec![(2664.0, 4344.0, 7.0, 143.0), (2680.0, 4312.0, 11.0, 162.0),
                  (2704.0, 4280.0, 6.0, 114.0)], 25.0),
        rock(vec![(2800.0, 4304.0, 10.0, 151.0), (2792.0, 4264.0, 5.0, 124.0)], 21.0),
        // A steep pitch, a brief respite, then a last pull onto the grass.
        pasture(vec![
            (2752.0, 4352.0, 17.0, 134.0), (2752.0, 4408.0, 14.0, 162.0),
            (2752.0, 4432.0, 14.0, 165.0), (2752.0, 4480.0, 19.0, 188.0),
            (2752.0, 4520.0, 38.0, 189.0), (2752.0, 4584.0, 24.0, 170.0),
            (2752.0, 4664.0, 18.0, 160.0), (2752.0, 4680.0, 16.0, 159.0),
        ]),
        rock(vec![(2680.0, 4464.0, 9.0, 165.0), (2704.0, 4432.0, 13.0, 234.0),
                  (2712.0, 4408.0, 5.0, 209.0)], 25.0),
        rock(vec![(2680.0, 4504.0, 6.0, 155.0), (2704.0, 4464.0, 9.0, 198.0)], 22.0),
        rock(vec![(2792.0, 4408.0, 6.0, 180.0), (2800.0, 4440.0, 10.0, 256.0),
                  (2824.0, 4504.0, 12.0, 185.0), (2824.0, 4536.0, 6.0, 159.0)], 25.0),
        rock(vec![(2840.0, 4392.0, 8.0, 168.0), (2832.0, 4432.0, 7.0, 207.0)], 19.0),
    ]);
    layout.roads.push(RoadPlan {
        name: "Bellows Track",
        kind: Surface::Dirt,
        half_width: 1.45,
        max_grade: 0.22,
        through: vec![
            (2570.0, 4390.0), (2616.0, 4408.0), (2664.0, 4400.0),
            (2712.0, 4368.0), SADDLE.into(), (2816.0, 4352.0),
            (2852.0, 4324.0), (2856.0, 4304.0), (2848.0, 4264.0),
            (2856.0, 4236.0), (2876.0, 4224.0), (2904.0, 4232.0), (2944.0, 4254.0),
        ],
    });
    layout.places.push(Place { name: PASS, pos: SADDLE, radius: 18.0 });
}

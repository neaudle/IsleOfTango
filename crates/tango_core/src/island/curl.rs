// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A tilted bed curling back over the last Looking Glass. The track
//! goes round the back of it. A sliver of the old top still reaches
//! down to the pond, just wide enough to climb straight up.

use crate::world::{Flow, Layout, Place, RoadPlan, Surface};
use glam::Vec2;

pub(super) const CURL: &str = "The Curl";
const LIP: Vec2 = Vec2::new(2112.0, 4120.0);
pub(super) const SEAT: (Vec2, Vec2) = (Vec2::new(2069.0, 3993.0), Vec2::new(2070.0, 3720.0));

pub(super) fn connect(layout: &mut Layout) {
    let turf = |line| Flow { line, side: 29.0, ragged: 7.0, heaps: 0.8, bare: 0.08 };
    let crag = |line| Flow { line, side: 17.0, ragged: 6.0, heaps: 2.6, bare: 0.91 };
    layout.flows.extend([
        // Two long ramps on the dip of the beds. One faces the Thread,
        // the other runs down to the floor of the Slap glen.
        turf(vec![
            (2000.0, 4056.0, 10.0, 21.0), (2016.0, 4104.0, 13.0, 30.0),
            (2024.0, 4152.0, 14.0, 39.0), (2056.0, 4192.0, 16.0, 48.0),
            (2096.0, 4192.0, 19.0, 55.0), (2120.0, 4160.0, 21.0, 62.0),
            (2112.0, 4120.0, 23.0, 67.0),
        ]),
        turf(vec![
            (2112.0, 4120.0, 22.0, 67.0), (2152.0, 4112.0, 15.0, 61.0),
            (2184.0, 4080.0, 13.0, 52.0), (2176.0, 4032.0, 16.0, 42.0),
            (2152.0, 3992.0, 14.0, 33.0), (2160.0, 3960.0, 13.0, 26.0),
            (2192.0, 3952.0, 12.0, 20.0), (2224.0, 3984.0, 9.0, 12.0),
        ]),
        // The prow over the lagoon is higher than the track. A narrow
        // neck opens out into a patch of grass above the broken face.
        turf(vec![
            (2120.0, 4112.0, 13.0, 66.0), (2112.0, 4072.0, 9.0, 78.0),
            (2088.0, 4032.0, 7.0, 87.0), (2080.0, 4000.0, 17.0, 89.0),
        ]),
        crag(vec![(2088.0, 4016.0, 7.0, 88.0), (2096.0, 3984.0, 9.0, 106.0), (2088.0, 3960.0, 4.0, 68.0)]),
        crag(vec![(2064.0, 3984.0, 5.0, 77.0), (2056.0, 3960.0, 6.0, 84.0), (2048.0, 3944.0, 3.0, 42.0)]),
        crag(vec![(2136.0, 4072.0, 6.0, 70.0), (2128.0, 4040.0, 7.0, 92.0), (2120.0, 4016.0, 4.0, 55.0)]),
        // A low bank of scree keeps the pond clear of the cliff foot.
        Flow {
            line: vec![(2040.0, 4008.0, 5.0, 22.0), (2044.0, 4024.0, 5.0, 22.5), (2040.0, 4040.0, 4.0, 22.0)],
            side: 10.0, ragged: 2.0, heaps: 0.4, bare: 0.34,
        },
        // Cross the grass behind the pond and take the ridge in two pulls.
        Flow {
            line: vec![
                (2016.0, 4064.0, 9.0, 23.0), (2032.0, 4084.0, 11.0, 30.0), (2048.0, 4104.0, 12.0, 45.0),
                (2064.0, 4128.0, 11.0, 55.0), (2080.0, 4144.0, 11.0, 65.0),
                (2118.0, 4144.0, 12.0, 65.0),
            ],
            side: 17.0, ragged: 3.0, heaps: 0.45, bare: 0.46,
        },
    ]);
    layout.roads.push(RoadPlan {
        name: "Curl Track",
        kind: Surface::Dirt,
        half_width: 1.4,
        max_grade: 0.21,
        through: vec![
            (2000.0, 3896.0), (2016.0, 3936.0), (2010.0, 3968.0),
            (1988.0, 4008.0), (1992.0, 4040.0), (2016.0, 4104.0),
            (2024.0, 4152.0), (2056.0, 4192.0), (2096.0, 4192.0),
            (2120.0, 4160.0), LIP.into(), (2152.0, 4112.0),
            (2184.0, 4080.0), (2176.0, 4032.0), (2152.0, 3992.0),
            (2160.0, 3960.0), (2192.0, 3952.0), (2222.0, 3980.0),
        ],
    });
    layout.places.push(Place { name: CURL, pos: LIP, radius: 22.0 });
}

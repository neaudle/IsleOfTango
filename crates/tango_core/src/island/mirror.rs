// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A pond dammed behind the last tongue of lava above Bay Road.
//! The track doubles back across the face, then skirts the water to the Spill.

use crate::world::{Flow, Lake, Layout, Place, RoadPlan, Surface};
use glam::Vec2;

pub(super) const MIRROR: &str = "Pocket Mirror";
const POND: Vec2 = Vec2::new(2312., 2280.);
pub(super) const SEAT: (Vec2, Vec2) = (Vec2::new(2332., 2315.), POND);

pub(super) fn threads(p: Vec2) -> bool {
    (2344.0..2440.0).contains(&p.y) && (p.x - 2312.).abs() < 5.
}

pub(super) fn connect(layout: &mut Layout) {
    layout.lakes.push(Lake { centre: POND, r: 28., level: 60., deep: 5. });
    layout.places.push(Place { name: MIRROR, pos: Vec2::new(2340., 2320.), radius: 15. });
    layout.roads.push(RoadPlan {
        name: "Mirror Track", kind: Surface::Gravel, half_width: 1.8, max_grade: 0.17,
        through: vec![
            (2440., 2440.), (2418., 2436.), (2392., 2429.), (2352., 2435.),
            (2312., 2432.), (2272., 2426.), (2240., 2416.), (2224., 2392.),
            (2232., 2372.), (2264., 2356.), (2312., 2344.), (2344., 2324.),
            (2356., 2304.), (2356., 2272.), (2344., 2248.), (2320., 2236.),
            (2296., 2238.), (2272., 2252.), (2236., 2264.), (2219., 2256.), (2215., 2237.),
        ],
    });

    let turf = |line| Flow { line, side: 19., ragged: 4., heaps: 0.38, bare: 0.1 };
    let basalt = |line| Flow { line, side: 16., ragged: 6., heaps: 2.3, bare: 0.94 };
    layout.flows.extend([
        // The lower bench carries the bend above the softer ground by the river.
        turf(vec![(2400., 2432., 10., 15.), (2352., 2432., 12., 19.),
            (2312., 2432., 13., 25.), (2272., 2424., 12., 32.),
            (2240., 2416., 11., 39.), (2224., 2392., 11., 44.), (2232., 2372., 11., 45.),
            (2264., 2356., 12., 52.), (2280., 2352., 12., 55.)]),
        // The old shore, broad enough to turn off and park.
        turf(vec![(2280., 2352., 10., 52.), (2312., 2344., 10., 60.),
            (2336., 2328., 14., 65.), (2352., 2304., 10., 66.)]),
        // Between two ribs, a straight run across both legs of the hairpin.
        turf(vec![(2312., 2432., 10., 25.), (2312., 2416., 10., 30.),
            (2312., 2360., 10., 56.), (2312., 2344., 10., 60.)]),
        basalt(vec![(2280., 2392., 4., 44.), (2280., 2376., 5., 62.)]),
        basalt(vec![(2344., 2392., 5., 53.), (2344., 2376., 5., 69.)]),
        basalt(vec![(2376., 2392., 4., 42.), (2376., 2360., 7., 73.)]),
        // The split headwall stands above the water on the village side.
        basalt(vec![(2400., 2344., 7., 75.), (2392., 2312., 10., 105.), (2384., 2288., 5., 88.)]),
        basalt(vec![(2416., 2296., 6., 94.), (2400., 2264., 8., 121.), (2376., 2232., 5., 108.)]),
        basalt(vec![(2352., 2224., 6., 123.), (2328., 2192., 8., 141.), (2320., 2160., 5., 136.)]),
    ]);
}

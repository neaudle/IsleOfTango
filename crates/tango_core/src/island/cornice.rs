// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A ledge spirals up inside the Kettle. Above it the rim runs back
//! down to the notch, or north over two snow saddles to the Lid.

use crate::world::{Flow, Layout, Place, RoadPlan, Surface};
use glam::Vec2;

pub(super) const CORNICE: &str = "The Cornice";
pub(super) const SEAT: (Vec2, Vec2) = (Vec2::new(2400., 1478.), super::KETTLE);

pub(super) fn connect(layout: &mut Layout) {
    // The old lake shore widens into a half-moon terrace opposite
    // the notch. The last pitch carries on between two broken teeth.
    let ledge = vec![
        (2278., 1612., 8., 331.), (2313., 1598., 10., 336.),
        (2335., 1579., 11., 344.), (2359., 1557., 8., 354.),
        (2380., 1534., 10., 365.), (2395., 1505., 13., 376.),
        (2409., 1476., 19., 379.), (2414., 1444., 12., 389.),
        (2426., 1410., 10., 401.), (2438., 1382., 9., 413.),
        (2455., 1356., 12., 425.),
    ];
    layout.roads.push(RoadPlan {
        name: "Cornice Track", kind: Surface::Dirt, half_width: 1.18, max_grade: 0.33,
        through: ledge.iter().map(|&(x, z, _, _)| (x, z)).collect(),
    });
    let tooth = |line| Flow { line, side: 22., ragged: 7., heaps: 4., bare: 0.94 };
    layout.flows.extend([
        Flow { line: ledge, side: 24., ragged: 5., heaps: 0.65, bare: 0.38 },
        // A fan of scree bridges the hollow below the last drop.
        Flow {
            line: vec![(2312., 1672., 10., 333.), (2336., 1672., 14., 341.),
                (2360., 1664., 12., 350.), (2384., 1656., 8., 354.)],
            side: 19., ragged: 4., heaps: 0.6, bare: 0.42,
        },
        tooth(vec![(2360., 1520., 4., 368.), (2352., 1512., 6., 381.)]),
        tooth(vec![(2392., 1384., 6., 398.), (2384., 1352., 8., 446.), (2400., 1344., 4., 442.)]),
        Flow { side: 15., ..tooth(vec![(2448., 1440., 4., 416.), (2448., 1424., 6., 459.), (2448., 1408., 4., 433.)]) },
        tooth(vec![(2496., 1576., 6., 375.), (2496., 1552., 9., 434.), (2496., 1528., 4., 409.)]),
        tooth(vec![(2456., 1640., 4., 384.), (2448., 1656., 7., 406.), (2440., 1680., 5., 348.)]),
    ]);
    layout.places.push(Place { name: CORNICE, pos: Vec2::new(2409., 1476.), radius: 15. });
}

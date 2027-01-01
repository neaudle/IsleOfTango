// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The western stair up the Kettle. The lower folds turn around a
//! grassy slide. The upper ones cling to the rock above it.

use crate::world::{Flow, Layout, Place, RoadPlan, Surface, Vale};
use glam::Vec2;

pub(super) const FOLD: &str = "Concertina Bend";
const FOOT: Vec2 = Vec2::new(1512., 1600.);
const LIP: Vec2 = Vec2::new(1744., 1768.);
pub(super) const SEAT: (Vec2, Vec2) = (Vec2::new(1729., 1773.), Vec2::new(992., 2048.));

pub(super) fn chute(p: Vec2) -> bool {
    let d = LIP - FOOT;
    let t = ((p - FOOT).dot(d) / d.length_squared()).clamp(0., 1.);
    p.distance_squared(FOOT + t * d) < 25.
}

pub(super) fn connect(layout: &mut Layout) {
    // A hanging valley between the Clinker and the Bight. The old
    // slide fills its floor and spreads into a meadow at the bottom.
    layout.vales.push(Vale { line: vec![
        (1480., 1576., 29., 13.), (1512., 1600., 40., 18.),
        (1628., 1684., 88., 22.), (1744., 1768., 155., 16.),
    ] });
    // The outer wall has been cut back in two long scallops.
    layout.vales.push(Vale { line: vec![
        (1616., 1512., 113., 10.), (1640., 1584., 124., 12.),
        (1680., 1664., 140., 10.), (1712., 1712., 145., 10.),
    ] });
    layout.vales.push(Vale { line: vec![
        (1696., 1552., 224., 12.), (1712., 1456., 246., 14.),
        (1728., 1416., 256., 11.), (1760., 1432., 264., 9.),
        (1768., 1512., 279., 11.), (1792., 1592., 294., 12.),
        (1824., 1680., 308., 12.),
    ] });
    let grass = |line| Flow { line, side: 38., ragged: 9., heaps: 0.3, bare: 0.05 };
    let tooth = |line| Flow { line, side: 26., ragged: 9., heaps: 4., bare: 0.93 };
    layout.flows.extend([
        grass(vec![(1512., 1600., 21., 48.), (1535., 1617., 19., 57.),
            (1628., 1684., 14., 106.), (1721., 1751., 16., 153.), (1744., 1768., 22., 161.)]),
        // The lower spur, then the long southern nose above the Bight.
        grass(vec![(1512., 1600., 18., 48.), (1536., 1528., 17., 65.),
            (1552., 1440., 22., 84.), (1576., 1400., 25., 93.),
            (1608., 1432., 18., 101.), (1616., 1512., 24., 119.)]),
        // The thin edge of this spur runs alongside the slide. Keep
        // it narrow where they meet or it leaves a step across the turf.
        Flow { side: 9., ragged: 3., ..grass(vec![
            (1640., 1584., 10., 133.), (1680., 1664., 10., 149.),
            (1726., 1712., 7., 153.), (1744., 1768., 3., 160.),
            (1768., 1792., 10., 169.), (1792., 1768., 10., 177.),
        ]) },
        grass(vec![(1792., 1768., 14., 177.), (1760., 1696., 13., 193.),
            (1712., 1624., 14., 212.), (1696., 1552., 15., 229.),
            (1712., 1456., 18., 251.)]),
        grass(vec![(1768., 1512., 16., 282.), (1792., 1592., 15., 299.),
            (1824., 1680., 12., 316.), (1872., 1752., 15., 336.)]),
        // Shoulders where the high track turns back on itself.
        grass(vec![(1712., 1456., 18., 251.), (1728., 1416., 25., 260.),
            (1760., 1432., 20., 268.), (1768., 1512., 18., 282.)]),
        grass(vec![(1872., 1752., 20., 336.), (1920., 1792., 25., 346.),
            (1968., 1776., 21., 352.), (2008., 1728., 15., 367.)]),
        // Split ribs frame the first view back down the slide.
        tooth(vec![(1592., 1704., 7., 118.), (1616., 1736., 11., 149.), (1656., 1776., 6., 111.)]),
        tooth(vec![(1664., 1560., 6., 148.), (1672., 1584., 8., 184.), (1688., 1616., 5., 151.)]),
        tooth(vec![(1792., 1392., 8., 321.), (1824., 1368., 14., 383.), (1856., 1328., 6., 364.)]),
        tooth(vec![(1840., 1600., 7., 343.), (1864., 1640., 10., 393.), (1880., 1664., 6., 356.)]),
    ]);
    layout.roads.push(RoadPlan {
        name: "Concertina Track", kind: Surface::Dirt, half_width: 1.48, max_grade: 0.29,
        through: vec![
            (1500., 1675.), (1512., 1640.), FOOT.into(), (1536., 1528.),
            (1552., 1440.), (1560., 1412.), (1576., 1400.), (1596., 1408.),
            (1608., 1432.), (1616., 1512.), (1640., 1584.), (1680., 1664.),
            (1726., 1712.), LIP.into(), (1768., 1792.), (1786., 1787.),
            (1792., 1768.), (1760., 1696.), (1712., 1624.), (1696., 1552.),
            (1712., 1456.), (1728., 1416.), (1748., 1414.), (1760., 1432.),
            (1768., 1512.), (1792., 1592.), (1824., 1680.), (1872., 1752.),
            (1920., 1792.), (1968., 1776.), (2008., 1728.), (2024., 1680.), (2053., 1640.),
        ],
    });
    layout.places.push(Place { name: FOLD, pos: LIP, radius: 16. });
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The sand of the Pales has tied a broken headland to the east shore.
//! The west channel still fills twice a day, leaving a little dry refuge.

use crate::world::dunes::Dunes;
use crate::world::{Flow, Lake, Layout, Place, RoadPlan, Surface};
use glam::Vec2;

pub(super) const CREST: &str = "Cockle Crest";
pub(super) const FORD: &str = "Cockle Run";
const TOP: (f32, f32) = (2144., 3544.);
const TOE: (f32, f32) = (2040., 3664.);
const BEACH: (f32, f32) = (2032., 3808.);
pub(super) const SEAT: (Vec2, Vec2) = (Vec2::new(2152., 3537.), super::START);

pub(super) fn threads(p: Vec2) -> bool {
    (3544.0..3640.0).contains(&p.y) && (p.x - TOP.0).abs() < 5.
}

pub(super) fn connect(layout: &mut Layout) {
    // A freshwater pool caught behind the beach. The next hollow east
    // has silted up to a little green below the crest.
    layout.lakes.push(Lake { centre: Vec2::new(2050., 3606.), r: 20., level: 3., deep: 2. });
    layout.dunes.push(Dunes {
        line: vec![(2296., 3584., 17.), (2392., 3576., 24.), (2480., 3584., 20.), (2600., 3600., 14.)],
        wind: Vec2::new(0.94, 0.34).normalize(),
        apart: 56., high: 6., flats: 2.8,
    });
    let turf = |line| Flow { line, side: 27., ragged: 7., heaps: 0.65, bare: 0.12 };
    let basalt = |line| Flow { line, side: 16., ragged: 6., heaps: 2.6, bare: 0.94 };
    layout.flows.extend([
        turf(vec![(2192., 3576., 24., 12.), (2240., 3592., 23., 6.)]),
        // An old wave-cut bench. Follow the lagoon below the bluff or
        // climb the long back and curl down past the outer stacks.
        turf(vec![
            (2304., 3600., 19., 3.), (2272., 3576., 15., 9.),
            (2232., 3544., 17., 19.), (2184., 3528., 17., 27.),
            (2144., 3544., 21., 35.), (2104., 3544., 15., 33.),
            (2056., 3520., 15., 26.), (2016., 3536., 14., 19.),
            (1992., 3576., 14., 13.), (2000., 3624., 16., 7.),
            (2040., 3664., 19., 2.5),
        ]),
        // The turf between the two crags runs straight down to the spit.
        turf(vec![
            (2144., 3544., 14., 35.), (2144., 3568., 11., 34.),
            (2144., 3616., 10., 10.), (2144., 3632., 14., 3.),
        ]),
        basalt(vec![(2104., 3568., 9., 38.), (2112., 3592., 6., 58.), (2112., 3608., 4., 23.)]),
        basalt(vec![(2184., 3576., 7., 47.), (2184., 3592., 6., 35.)]),
        basalt(vec![(2080., 3504., 7., 44.), (2064., 3480., 5., 65.), (2056., 3464., 4., 26.)]),
        basalt(vec![(2024., 3480., 6., 39.), (2016., 3464., 4., 20.)]),
        basalt(vec![(1960., 3552., 6., 28.), (1952., 3536., 4., 15.)]),
        // Shingle lies in the lee of the last broken tooth. Leave a
        // channel on either side of it, the northern one deeper.
        basalt(vec![(1872., 3736., 5., 19.), (1872., 3720., 4., 9.)]),
        Flow {
            line: vec![
                (2040., 3664., 15., 2.5), (2000., 3680., 12., -1.1),
                (1944., 3696., 11., -1.1), (1920., 3712., 12., 0.2),
                (1904., 3736., 17., 1.9), (1920., 3760., 13., 0.4),
                (1944., 3776., 11., -0.72), (2000., 3784., 10., -0.72),
                (2032., 3808., 16., 1.8),
            ],
            side: 15., ragged: 4., heaps: 0.12, bare: 0.,
        },
    ]);
    layout.roads.extend([
        RoadPlan {
            name: "Pales Track", kind: Surface::Dirt, half_width: 1.6, max_grade: 0.16,
            through: vec![
                (2735., 3730.), (2696., 3696.), (2672., 3648.), (2624., 3624.),
                (2576., 3608.), (2520., 3616.), (2472., 3608.), (2430., 3596.),
                (2384., 3584.), (2344., 3584.), (2304., 3600.), (2248., 3616.),
                (2192., 3632.), (2144., 3632.), (2096., 3656.), TOE,
            ],
        },
        RoadPlan {
            name: "Crest Track", kind: Surface::Dirt, half_width: 1.35, max_grade: 0.21,
            through: vec![
                (2304., 3600.), (2272., 3576.), (2232., 3544.), (2184., 3528.),
                TOP, (2104., 3544.), (2056., 3520.), (2016., 3536.), (1992., 3576.),
                (2000., 3624.), TOE,
            ],
        },
        RoadPlan {
            name: "Cockle Lane", kind: Surface::Dirt, half_width: 1.6, max_grade: 0.14,
            through: vec![(2040., 3889.), (2056., 3856.), BEACH],
        },
        RoadPlan {
            name: FORD, kind: Surface::Sand, half_width: 2.4, max_grade: 0.12,
            through: vec![TOE, (2000., 3680.), (1944., 3696.), (1904., 3736.), (1944., 3776.), (2000., 3784.), BEACH],
        },
    ]);
    layout.places.extend([
        Place { name: CREST, pos: TOP.into(), radius: 15. },
        Place { name: FORD, pos: Vec2::new(1904., 3736.), radius: 10. },
    ]);
}

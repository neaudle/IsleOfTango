// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A broken comb of basalt shelters a deep inlet north of Windy Head.

use crate::world::{Flow, Layout, Place, RoadPlan, Surface};
use glam::Vec2;

pub(super) const BAY: &str = "Eider Bight";
pub(super) const PLUME: &str = "The Plume";
const FORK: (f32, f32) = (1160., 1936.);
const BEACH: (f32, f32) = (1160., 2048.);
const PASS: (f32, f32) = (992., 2048.);
pub(super) const SEAT: (Vec2, Vec2) = (Vec2::new(985., 2057.), Vec2::new(1168., 2292.));

const STRAND: &[(f32, f32, f32, f32)] = &[
    (864., 2000., 19., 5.), (832., 1976., 23., 2.),
    (792., 1984., 28., 1.), (760., 2016., 20., 0.3),
    (744., 2056., 17., -0.78), (728., 2088., 14., -0.84),
    (712., 2120., 15., -0.6), (720., 2152., 18., 0.8),
    (752., 2168., 17., 1.5), (776., 2152., 12., 0.4),
];

pub(super) fn threads(p: Vec2) -> bool {
    if (PASS.0..BEACH.0).contains(&p.x) && (p.y - PASS.1).abs() < 5. {
        return true;
    }
    // Keep a way through the willows at the end of the track.
    (700.0..870.0).contains(&p.x) && (1970.0..2176.0).contains(&p.y)
        && STRAND.windows(2).any(|pair| {
            let a = Vec2::new(pair[0].0, pair[0].1);
            let d = Vec2::new(pair[1].0, pair[1].1) - a;
            let t = ((p - a).dot(d) / d.length_squared()).clamp(0., 1.);
            p.distance_squared(a + d * t) < 16.
        })
}

pub(super) fn connect(layout: &mut Layout) {
    let turf = |line| Flow { line, side: 36., ragged: 11., heaps: 0.8, bare: 0.08 };
    let rock = |line| Flow { line, side: 24., ragged: 9., heaps: 3.8, bare: 0.95 };
    layout.flows.extend([
        // The lower shelf wraps around the back of the bay and rises to
        // meet the old track on the head. A broad green at the waterline.
        turf(vec![
            (1376., 1904., 23., 20.), (1320., 1904., 27., 14.),
            (1256., 1888., 32., 8.), (1200., 1904., 35., 6.),
            (1160., 1936., 43., 6.), (1144., 1992., 45., 5.),
            (1160., 2048., 45., 4.), (1152., 2096., 30., 10.),
            (1120., 2152., 24., 18.), (1128., 2200., 19., 25.),
            (1160., 2256., 24., 33.),
        ]),
        turf(vec![(1192., 1936., 35., 7.), (1200., 2016., 36., 5.)]),
        turf(vec![(1240., 1896., 33., 9.), (1216., 1864., 22., 17.), (1160., 1832., 14., 8.)]),
        turf(vec![(1192., 2176., 30., 17.), (1176., 2224., 31., 29.)]),
        turf(vec![(1256., 1944., 28., 6.), (1232., 1984., 25., 4.)]),
        // The old flow fans out below the divide.
        turf(vec![
            (1160., 1936., 25., 6.), (1104., 1912., 25., 14.),
            (1040., 1904., 31., 24.), (984., 1928., 29., 35.),
            (952., 1968., 23., 45.), (960., 2016., 22., 54.),
            (992., 2048., 24., 60.), (984., 2096., 17., 53.),
            (944., 2128., 18., 43.), (896., 2136., 16., 33.),
            (848., 2112., 23., 24.), (824., 2072., 26., 16.),
            (832., 2024., 33., 8.), (864., 2000., 27., 5.),
        ]),
        // Straight up the grassy chute from the beach. The lip eases
        // before the track so there's room to stop at the top.
        turf(vec![
            (992., 2048., 17., 60.), (1016., 2048., 14., 58.),
            (1064., 2048., 13., 37.), (1128., 2048., 17., 7.),
            (1160., 2048., 18., 4.),
        ]),
        // A sloping strand below the end of the track. At low water
        // the sand bar curls right round the foot of the offshore stack.
        Flow {
            line: STRAND.to_vec(),
            side: 22., ragged: 6., heaps: 0.18, bare: 0.,
        },
        rock(vec![(1064., 1872., 9., 35.), (1024., 1856., 12., 63.), (1000., 1832., 5., 29.)]),
        rock(vec![(944., 1920., 11., 64.), (912., 1944., 15., 99.), (896., 1976., 6., 43.)]),
        rock(vec![(896., 2016., 7., 38.), (920., 2056., 14., 117.), (944., 2072., 7., 83.)]),
        // A sloping strand below the end of the track. At low water
        // the sand bar curls right round the foot of the offshore stack.
        Flow {
            line: vec![
                (864., 2000., 19., 5.), (832., 1976., 23., 2.),
                (792., 1984., 28., 1.), (760., 2016., 20., 0.3),
                (744., 2056., 17., -0.78), (728., 2088., 14., -0.84),
                (712., 2120., 15., -0.6), (720., 2152., 18., 0.8),
                (752., 2168., 17., 1.5), (776., 2152., 12., 0.4),
            ],
            side: 22., ragged: 6., heaps: 0.18, bare: 0.,
        },
        rock(vec![(1064., 1984., 14., 56.), (1032., 2000., 8., 89.), (1016., 2016., 5., 68.)]),
        rock(vec![(1040., 2088., 8., 72.), (1048., 2112., 7., 44.)]),
        rock(vec![(888., 2168., 9., 54.), (856., 2192., 6., 27.)]),
        rock(vec![(800., 2200., 6., 36.), (784., 2208., 4., 17.)]),
        rock(vec![(752., 2136., 5., 28.), (744., 2112., 3., 12.)]),
    ]);
    layout.roads.extend([
        RoadPlan {
            name: "Eider Road", kind: Surface::Gravel, half_width: 1.8, max_grade: 0.15,
            through: vec![
                (1400., 1910.), (1360., 1904.), (1320., 1904.), (1256., 1888.),
                (1200., 1904.), FORK, (1144., 1992.), BEACH, (1152., 2096.),
                (1120., 2152.), (1128., 2200.), (1160., 2256.), (1168., 2292.),
            ],
        },
        RoadPlan {
            name: "Plume Track", kind: Surface::Dirt, half_width: 1.35, max_grade: 0.23,
            through: vec![
                FORK, (1104., 1912.), (1040., 1904.), (984., 1928.), (952., 1968.),
                (960., 2016.), PASS, (984., 2096.), (944., 2128.), (896., 2136.),
                (848., 2112.), (824., 2072.), (832., 2024.), (864., 2000.),
            ],
        },
    ]);
    layout.places.extend([
        Place { name: BAY, pos: BEACH.into(), radius: 16. },
        Place { name: PLUME, pos: PASS.into(), radius: 14. },
    ]);
}

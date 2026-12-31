// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The east. Ice came down behind the eastern peak and let the sea in after
//! it: the Hush, a crooked arm of quiet water. What it left on the seaward
//! side is the Thumb, a horn of its own.
//!
//! The Hush Road goes round by the shore, up the dry end of the same valley
//! past a tarn, and along the north coast to Whale Cove, so that the Bay Road
//! and the Far Road are two halves of one loop. The Stile Track goes over the
//! mountain instead, from the Shoulder: much shorter, and steep.

use super::{cone, dome};
use crate::world::{Bump, Hillside, Lake, Place, RoadPlan, Surface, Vale};
use glam::Vec2;

pub const HUSH: &str = "The Hush";
pub const STILE: &str = "The Stile";
pub const THUMB: &str = "The Thumb";
pub const HUSH_ROAD: &str = "Hush Road";
pub const STILE_TRACK: &str = "Stile Track";
/// The beach at the head of the water, and the top of the pass.
const HEAD: Vec2 = Vec2::new(3622.0, 1812.0);
const TOP: Vec2 = Vec2::new(3380.0, 2052.0);
/// Far enough from the road that its cutting does not let the water out.
const TARN: Vec2 = Vec2::new(3657.0, 1660.0);
const TIP: Vec2 = Vec2::new(3842.0, 1806.0);

pub(super) fn bumps() -> Vec<Bump> {
    vec![
        // The eastern peak has two tops, just below the snow.
        cone(3345.0, 1800.0, 170.0, 60.0),
        cone(3404.0, 1868.0, 180.0, 110.0),
        // The Thumb: a fin, let down to the north by a long ridge.
        cone(3842.0, 1818.0, 180.0, 92.0),
        cone(3812.0, 1748.0, 170.0, 50.0),
        dome(3782.0, 1672.0, 150.0, 46.0),
        // The arm that shelters the Hush from the south.
        dome(3780.0, 2220.0, 210.0, 48.0),
    ]
}

pub(super) fn vales() -> Vec<Vale> {
    let vale = |line: &[(f32, f32, f32, f32)]| Vale { line: line.into() };
    vec![
        vale(&[
            (4000.0, 2110.0, -18.0, 90.0),
            (3890.0, 2090.0, -16.0, 66.0),
            (3780.0, 2050.0, -14.0, 48.0),
            (3700.0, 1985.0, -13.0, 42.0),
            (3660.0, 1905.0, -9.0, 36.0),
            (3640.0, 1845.0, -2.0, 32.0),
            (3634.0, 1800.0, 5.0, 30.0),
            // The dry end of it, over a low sill to the other coast.
            (3640.0, 1752.0, 16.0, 28.0),
            (3641.0, 1710.0, 26.0, 36.0),
            (3642.0, 1668.0, 26.0, 42.0),
            (3634.0, 1600.0, 25.0, 34.0),
            (3636.0, 1530.0, 12.0, 40.0),
            (3650.0, 1470.0, 1.0, 50.0),
        ]),
        // Where the road gets over the arm.
        vale(&[(3640.0, 2270.0, 42.0, 16.0), (3700.0, 2195.0, 44.0, 14.0), (3735.0, 2150.0, 36.0, 12.0), (3760.0, 2110.0, 20.0, 10.0)]),
        // Two hollows the ice left high on the peak, with what there is of
        // the mountain standing up between them.
        vale(&[(3300.0, 1964.0, 211.0, 20.0), (3290.0, 2030.0, 203.0, 22.0), (3266.0, 2110.0, 163.0, 20.0)]),
        vale(&[(3262.0, 1700.0, 188.0, 18.0), (3230.0, 1650.0, 164.0, 26.0), (3200.0, 1600.0, 146.0, 30.0)]),
    ]
}

/// The ridge up the Thumb from the sill: as steep as turf can be driven on
/// tyres with lugs. At the far end of it there is nothing but air.
pub(super) fn hills() -> [Hillside; 4] {
    // They overlap, and agree on how high it is at each z.
    [(3772.0, 1622.0), (3794.0, 1664.0), (3804.0, 1712.0), (3808.0, 1764.0)].map(|(x, z)| Hillside {
        centre: Vec2::new(x, z),
        reach: 26.0,
        foot: 78.0,
        bow: 0.0,
        ragged: 10.0,
        up: vec![(1806.0, 111.0), (1780.0, 107.0), (1700.0, 77.0), (1640.0, 54.0), (1595.0, 36.0), (1565.0, 24.0)],
    })
}

pub(super) fn lakes() -> Vec<Lake> {
    vec![Lake { centre: TARN, r: 24.0, level: 23.0, deep: 4.0 }, Lake { centre: Vec2::new(3302.0, 1956.0), r: 13.0, level: 211.0, deep: 2.6 }]
}

pub(super) fn roads() -> Vec<RoadPlan> {
    vec![
        RoadPlan {
            name: HUSH_ROAD,
            kind: Surface::Gravel,
            half_width: 1.9,
            max_grade: 0.15,
            through: [(3078.0, 2800.0), (3112.0, 2778.0)]
                .into_iter()
                // Along the top of what the ice left, between the ponds and the dunes.
                .chain(super::teacups::BANK.map(|(x, z, _)| (x, z)))
                .chain([
                    (3640.0, 2282.0),
                    (3690.0, 2206.0),
                    // Over the arm, and there is the water.
                    (3722.0, 2165.0),
                    (3728.0, 2135.0),
                    (3698.0, 2102.0),
                    (3678.0, 2074.0),
                    (3648.0, 2038.0),
                    (3624.0, 2006.0),
                    (3610.0, 1975.0),
                    (3598.0, 1935.0),
                    (3588.0, 1870.0),
                    (HEAD.x, HEAD.y),
                    (3622.0, 1770.0),
                    (3606.0, 1724.0),
                    (3594.0, 1668.0),
                    (3604.0, 1610.0),
                    (3612.0, 1550.0),
                    (3590.0, 1500.0),
                    (3536.0, 1452.0),
                    (3474.0, 1400.0),
                    (3414.0, 1330.0),
                    (3364.0, 1262.0),
                    (3300.0, 1204.0),
                    (3246.0, 1136.0),
                    (3222.0, 1064.0),
                    (3214.0, 990.0),
                    (3196.0, 911.0),
                ])
                .collect(),
        },
        // Through the wood to where the climb up the Thumb starts, and no further.
        RoadPlan {
            name: "Thumb Track",
            kind: Surface::Dirt,
            half_width: 1.1,
            max_grade: 0.38,
            through: vec![(3604.0, 1610.0), (3640.0, 1604.0), (3690.0, 1598.0), (3734.0, 1605.0), (3764.0, 1620.0), (3780.0, 1640.0)],
        },
        RoadPlan {
            name: STILE_TRACK,
            kind: Surface::Dirt,
            half_width: 1.2,
            max_grade: 0.32,
            through: vec![
                (2951.0, 2272.0),
                (2992.0, 2250.0),
                (3040.0, 2232.0),
                (3090.0, 2200.0),
                (3130.0, 2150.0),
                (3176.0, 2128.0),
                (3222.0, 2144.0),
                (3260.0, 2124.0),
                (3280.0, 2088.0),
                (3322.0, 2062.0),
                (TOP.x, TOP.y),
                (3440.0, 2072.0),
                (3500.0, 2086.0),
                (3556.0, 2082.0),
                (3600.0, 2096.0),
                (3606.0, 2130.0),
                (3574.0, 2154.0),
                (3564.0, 2182.0),
                (3598.0, 2202.0),
                (3646.0, 2214.0),
                (3690.0, 2206.0),
            ],
        },
    ]
}

pub(super) fn places() -> Vec<Place> {
    [(HUSH, HEAD, 18.0), (STILE, TOP, 14.0), (THUMB, TIP, 22.0)].map(|(name, pos, radius)| Place { name, pos, radius }).into()
}

/// Benches, and what each looks at: down the water from behind the beach, and
/// up it from where the road comes over the arm. Both are on the level.
pub(super) const SEATS: [(Vec2, Vec2); 2] = [(Vec2::new(3641.0, 1802.0), Vec2::new(3650.0, 1990.0)), (Vec2::new(3733.0, 2178.0), Vec2::new(3690.0, 1960.0))];

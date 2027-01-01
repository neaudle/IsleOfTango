// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The other island, over the sound from Saltgrass and the Nab. The few
//! who live there are in `moor`. Where Tango is a volcano, this is the edge of something much
//! older: a pile of lava flows tipped up to the south-east (`world/slab.rs`).
//! From home it is a long wedge on the horizon.
//!
//! The near side is low, with a bar of sand, the Pales, and a lagoon behind
//! it. The Rise Road goes up the long slope, along the top of the cliffs past
//! the Brink and down again, and nothing on it is hard. Up the western glen
//! the Slap Track goes through a gap in the cliffs and down to the sand on the
//! ocean side. Round the foot of the cliffs there is only the beach, and
//! across the glens only the shelves in the rock. The eastern glen leads
//! to Crook Tarn, with a steep way up the side gully to the high road.
//!
//! It is a long paddle: on floats from the slip on the Nab, by way of two skerries.

use crate::world::{Flow, Hillside, Lake, Layout, Place, RoadPlan, Slab, Surface};
use glam::Vec2;

pub const LANDING: &str = "Selkie Landing";
pub const PALES: &str = "The Pales";
pub const BRINK: &str = "The Brink";
pub const SLAP: &str = "The Slap";
pub const OCEAN_SIDE: &str = "Ocean Side";
pub const GANNET_END: &str = "Gannet End";
pub const RISE_ROAD: &str = "Rise Road";
pub const LAGOON_ROAD: &str = "Lagoon Road";
pub const CROOK: &str = "Crook Tarn";
pub const TARN_TRACK: &str = "Tarn Track";
pub const CROOK_BANK: &str = "Crook Bank";
pub const SLAP_TRACK: &str = "Slap Track";

/// Everything south of this is over the sound, m.
pub const SHORE: f32 = 3420.0;
/// Where to put in on the Nab, and the two rocks on the way over.
pub const FROM: [Vec2; 3] = [Vec2::new(3061.0, 3054.0), Vec2::new(3046.0, 3100.0), Vec2::new(3034.0, 3200.0)];
pub const SKERRIES: [Vec2; 2] = [Vec2::new(3052.0, 3318.0), Vec2::new(3000.0, 3440.0)];

/// The foot of the slip at the landing.
pub const PUT_IN: Vec2 = Vec2::new(2948.0, 3572.0);

const SHORE_BEND: (f32, f32) = (2984.0, 4464.0);
const LAND: (f32, f32) = (2944.0, 3604.0);
const TOP: (f32, f32) = (3474.0, 4568.0);
const GAP: (f32, f32) = (2272.0, 4640.0);
pub(super) const SAND: (f32, f32) = (2300.0, 4880.0);
const WEST: (f32, f32) = (1642.0, 4220.0);
/// Where the Rise Road comes back down to the lagoon.
const FOOT: (f32, f32) = (2560.0, 3806.0);

fn slab() -> Slab {
    Slab {
        coast: vec![
            // The low side, west to east.
            (1560.0, 4180.0), (1700.0, 3960.0), (1900.0, 3820.0), (2080.0, 3770.0), (2300.0, 3800.0), (2520.0, 3750.0),
            (2680.0, 3640.0), (2860.0, 3560.0), (2990.0, 3560.0),
            // The cliffs, up to the Brink, round it and back.
            (3080.0, 3640.0), (3180.0, 3800.0), (3350.0, 3950.0), (3540.0, 4130.0), (3690.0, 4370.0), (3690.0, 4620.0),
            (3530.0, 4820.0), (3220.0, 4935.0), (2900.0, 4950.0), (2600.0, 4910.0), (2420.0, 4880.0), (2310.0, 4880.0),
            (2200.0, 4870.0), (2100.0, 4840.0), (1900.0, 4780.0), (1690.0, 4620.0), (1560.0, 4420.0),
        ],
        up: Vec2::new(0.35, 0.937),
        from: 4280.0,
        over: 1260.0,
        top: 200.0,
        glens: vec![
            // Right through, from the lagoon to the ocean.
            vec![
                (2240.0, 3830.0, 3.0, 80.0), (2220.0, 3960.0, 12.0, 60.0), (2230.0, 4120.0, 27.0, 50.0), (2240.0, 4300.0, 42.0, 42.0),
                (2250.0, 4480.0, 57.0, 32.0), (GAP.0, GAP.1, 68.0, 22.0), (2290.0, 4740.0, 37.0, 24.0), (2310.0, 4840.0, 4.0, 40.0),
            ],
            // Out of a hollow below the Brink.
            vec![
                (3030.0, 4490.0, 112.0, 52.0), (2960.0, 4330.0, 90.0, 40.0), (2900.0, 4180.0, 60.0, 40.0), (2820.0, 4040.0, 35.0, 45.0),
                (2720.0, 3900.0, 15.0, 55.0), (2640.0, 3770.0, 3.5, 70.0),
            ],
            // A hanging tributary. Leave a prow between its head and the back
            // wall of the tarn, with room to turn below the last shelf.
            vec![
                (2868.0, 4630.0, 162.0, 15.0), (2852.0, 4554.0, 137.0, 24.0),
                (2910.0, 4518.0, 124.0, 18.0), (2980.0, 4460.0, 111.0, 24.0),
            ],
        ],
    }
}

/// The tarn in the hollow under the Brink.
pub const TARN: Lake = Lake { centre: Vec2::new(3034.0, 4478.0), r: 36.0, level: 110.0, deep: 5.0 };

fn flows() -> Vec<Flow> {
    let bar = |line| Flow { line, side: 24.0, ragged: 9.0, heaps: 0.0, bare: 0.0 };
    let rock = |at: Vec2, half: f32, top: f32, side: f32| {
        let line = vec![(at.x, at.y, half, top), (at.x + half * 0.7, at.y + half * 0.4, half * 0.8, top * 0.8)];
        Flow { line, side, ragged: 5.0, heaps: 0.0, bare: 0.0 }
    };
    // A wheel has to find the bottom well before it is out of the water, at any tide.
    let skerry = |at: Vec2, half: f32, top: f32| [(half + 18.0, -2.4, 24.0), (half + 3.0, 0.9, 16.0), (half - 5.0, top, 13.0)].map(|(half, top, side)| rock(at, half, top, side));
    let mut flows = vec![
        // The lagoon, and the bar at the mouth of it, which is dry at low water.
        Flow { line: vec![(2590.0, 3690.0, 34.0, -3.5), (2420.0, 3700.0, 56.0, -6.0), (2240.0, 3710.0, 52.0, -5.5), (2120.0, 3716.0, 30.0, -3.0), (2060.0, 3726.0, 26.0, -0.7), (2010.0, 3734.0, 20.0, -2.0)], side: 34.0, ragged: 8.0, heaps: 0.0, bare: 0.0 },
        // The Pales, from a corner of the shore nearly to the other side.
        bar(vec![(2690.0, 3640.0, 26.0, 3.0), (2570.0, 3610.0, 24.0, 2.8), (2430.0, 3596.0, 27.0, 3.4), (2290.0, 3604.0, 24.0, 3.0), (2160.0, 3632.0, 22.0, 2.6), (2060.0, 3672.0, 13.0, 1.0)]),
        // Stacks: off Gannet End, and off the Brink.
        rock(Vec2::new(1500.0, 4196.0), 17.0, 34.0, 11.0),
        rock(Vec2::new(1466.0, 4268.0), 12.0, 21.0, 10.0),
        rock(Vec2::new(3786.0, 4650.0), 20.0, 62.0, 13.0),
    ];
    flows.extend(skerry(SKERRIES[0], 14.0, 3.2));
    flows.extend(skerry(SKERRIES[1], 17.0, 4.0));
    flows
}

fn roads() -> Vec<RoadPlan> {
    let road = |name, kind, half_width, max_grade, through| RoadPlan { name, kind, half_width, max_grade, through };
    vec![
        road("Landing Yard", Surface::Gravel, 5.0, 0.04, vec![(2936.0, 3606.0), LAND, (2953.0, 3603.0)]),
        road("Brink Yard", Surface::Gravel, 5.0, 0.03, vec![(3467.0, 4562.0), TOP, (3480.0, 4573.0)]),
        road(LAGOON_ROAD, Surface::Gravel, 1.9, 0.12, vec![
            LAND, (2880.0, 3622.0), (2810.0, 3660.0), (2735.0, 3730.0), (2650.0, 3790.0), FOOT, (2440.0, 3842.0), (2330.0, 3866.0),
            (2230.0, 3884.0), (2120.0, 3876.0), (2000.0, 3896.0), (1880.0, 3942.0), (1790.0, 4020.0), (1712.0, 4116.0), WEST,
        ]),
        // Up off the beach, slantwise, for whoever has come over the water.
        road("Landing Slip", Surface::Dirt, 1.6, 0.17, vec![(2852.0, 3637.0), (2862.0, 3616.0), (2888.0, 3600.5), (2918.0, 3584.0), PUT_IN.into()]),
        road(RISE_ROAD, Surface::Gravel, 1.9, 0.135, vec![
            LAND, (2990.0, 3650.0), (2996.0, 3730.0), (2950.0, 3800.0), (2968.0, 3872.0), (3060.0, 3900.0), (3130.0, 3950.0),
            (3110.0, 4030.0), (3060.0, 4100.0), (3104.0, 4170.0), (3200.0, 4190.0), (3270.0, 4240.0), (3254.0, 4320.0),
            (3200.0, 4386.0), (3240.0, 4452.0), (3340.0, 4480.0), (3420.0, 4520.0), TOP,
            // Along the top.
            (3440.0, 4602.0), (3388.0, 4632.0), (3300.0, 4662.0), (3170.0, 4696.0), (3020.0, 4712.0), (2860.0, 4696.0), (2710.0, 4650.0),
            // And down between the glens.
            (2600.0, 4570.0), (2530.0, 4480.0), (2570.0, 4390.0), (2640.0, 4310.0), (2626.0, 4240.0), (2606.0, 4170.0), (2530.0, 4134.0), (2452.0, 4106.0),
            (2446.0, 4060.0), (2490.0, 4022.0), (2570.0, 3980.0), (2550.0, 3900.0), FOOT,
        ]),
        road(SLAP_TRACK, Surface::Dirt, 1.3, 0.3, vec![
            (2230.0, 3884.0), (2222.0, 3980.0), (2246.0, 4100.0), (2234.0, 4220.0), (2258.0, 4340.0), (2242.0, 4460.0), (2264.0, 4560.0), GAP,
            (2296.0, 4690.0), (2276.0, 4740.0), (2312.0, 4784.0), (2306.0, 4836.0), SAND,
        ]),
        super::moor::lane(),
        // The easy way round continues up the slip. The cut climbs the bank
        // in one go, then slips between Lintel House and Slip House.
        road(super::moor::CREEL, Surface::Gravel, 3.7, 0.005, vec![(2878.0, 3592.0), (2891.0, 3592.0)]),
        road("Kit's Cut", Surface::Dirt, 1.4, 0.26, vec![
            (2894.0, 3594.5), (2904.0, 3596.0), (2912.0, 3599.5), (2919.0, 3606.0),
            (2922.0, 3612.0), (2924.0, 3624.0), (2925.0, 3640.0), (2925.0, 3651.0),
        ]),
        // Follow the foot of the scarps, crossing the floor where it widens.
        road(TARN_TRACK, Surface::Dirt, 1.45, 0.21, vec![
            (2650.0, 3790.0), (2658.0, 3832.0), (2700.0, 3860.0), (2744.0, 3912.0),
            (2750.0, 3962.0), (2782.0, 4000.0), (2844.0, 4052.0), (2852.0, 4096.0),
            (2844.0, 4136.0), (2864.0, 4172.0), (2920.0, 4212.0), (2944.0, 4254.0),
            (2934.0, 4328.0), (2952.0, 4374.0), (2986.0, 4416.0), SHORE_BEND,
        ]),
        road(CROOK_BANK, Surface::Dirt, 1.05, 0.38, vec![
            SHORE_BEND, (2958.0, 4486.0), (2916.0, 4500.0), (2890.0, 4532.0),
            (2848.0, 4540.0), (2836.0, 4558.0), (2874.0, 4604.0), (2874.0, 4640.0),
            (2860.0, 4696.0),
        ]),
    ]
}

pub(super) fn connect(layout: &mut Layout) {
    layout.slabs.push(slab());
    layout.lakes.push(TARN);
    layout.flows.extend(flows());
    // A shallow launch below a level working yard, and a second shelf for the green.
    // Keep a little fall inland of the pitch without sending every kick down to the sea.
    layout.hills.extend([
        Hillside {
            centre: super::moor::BOAT, reach: 14.0, foot: 32.0, bow: 0.0, ragged: 0.0,
            up: vec![(3616.0, 9.0), (3600.0, 3.2), (3592.0, 2.5), (3584.0, 1.6), (3568.0, -1.5)],
        },
        Hillside {
            centre: super::moor::GREEN, reach: 16.0, foot: 32.0, bow: 0.0, ragged: 0.0,
            up: vec![(3688.0, 21.2), (3672.0, 19.5), (3656.0, 19.5), (3640.0, 16.0)],
        },
    ]);
    layout.roads.extend(roads());
    bill(layout);
    let place = |name, at: (f32, f32), radius| Place { name, pos: at.into(), radius };
    layout.places.extend([
        place(LANDING, LAND, 16.0),
        place(super::moor::HAGG, (2925.0, 3656.0), 17.0),
        place(super::moor::CREEL, (2885.0, 3594.0), 14.0),
        place(PALES, (2430.0, 3596.0), 30.0),
        place(BRINK, TOP, 16.0),
        place(SLAP, GAP, 14.0),
        place(OCEAN_SIDE, SAND, 20.0),
        place(GANNET_END, WEST, 16.0),
        place(CROOK, SHORE_BEND, 18.0),
    ]);
}

/// A broken spur on the sound side. The track ends on the broad part
/// of the saddle. From there the turf curls round behind the bare face.
fn bill(layout: &mut Layout) {
    let spur = |line, side, ragged, heaps, bare| Flow { line, side, ragged, heaps, bare };
    layout.flows.extend([
        // A low apron inside the bay, exposed below the neck.
        spur(vec![
            (3172.0, 3872.0, 36.0, 6.0), (3240.0, 3852.0, 25.0, 3.0),
            (3304.0, 3804.0, 19.0, 4.0), (3328.0, 3744.0, 8.0, 2.0),
        ], 28.0, 14.0, 0.8, 0.1),
        spur(vec![
            (3168.0, 3944.0, 46.0, 68.0), (3248.0, 3904.0, 22.0, 60.0),
            (3312.0, 3856.0, 17.0, 52.0), (3384.0, 3840.0, 39.0, 55.0),
        ], 42.0, 15.0, 1.2, 0.05),
        // A shallow gully drains between the two shoulders to the saddle.
        spur(vec![
            (3432.0, 3824.0, 26.0, 58.0), (3480.0, 3776.0, 37.0, 70.0),
            (3536.0, 3704.0, 31.0, 98.0),
        ], 27.0, 7.0, 1.2, 0.18),
        // The long way up, along the eastern rim.
        spur(vec![
            (3384.0, 3840.0, 34.0, 54.0), (3504.0, 3824.0, 29.0, 74.0),
            (3552.0, 3752.0, 33.0, 94.0), (3528.0, 3680.0, 32.0, 109.0),
            (3512.0, 3632.0, 15.0, 114.0),
        ], 38.0, 12.0, 1.0, 0.12),
        // A shorter, steeper line straight up the breast.
        spur(vec![
            (3400.0, 3824.0, 26.0, 55.0), (3448.0, 3752.0, 22.0, 99.0),
            (3496.0, 3696.0, 28.0, 105.0),
        ], 31.0, 12.0, 1.6, 0.32),
        spur(vec![(3424.0, 3736.0, 9.0, 95.0), (3432.0, 3704.0, 6.0, 137.0)], 23.0, 8.0, 2.4, 0.96),
        spur(vec![(3464.0, 3616.0, 8.0, 74.0), (3456.0, 3584.0, 5.0, 46.0)], 17.0, 7.0, 2.0, 0.92),
    ]);
    let saddle = Vec2::new(3376.0, 3832.0);
    layout.roads.push(RoadPlan {
        name: "Bill Track",
        kind: Surface::Dirt,
        half_width: 1.5,
        max_grade: 0.14,
        through: vec![
            (3130.0, 3950.0), (3176.0, 3944.0), (3212.0, 3920.0),
            (3256.0, 3904.0), (3288.0, 3872.0), (3320.0, 3856.0),
            (3352.0, 3852.0), saddle.into(),
        ],
    });
    layout.places.extend([
        Place { name: "Bill Saddle", pos: saddle, radius: 17.0 },
        Place { name: "The Bill", pos: Vec2::new(3512.0, 3632.0), radius: 19.0 },
    ]);
}

/// Benches, and what each looks at: home over the sound, out from the Brink, the stacks, the tarn and the bay below the Bill.
pub(super) const SEATS: [(Vec2, Vec2); 5] = [
    (Vec2::new(2930.0, 3597.5), Vec2::new(2620.0, 2400.0)),
    (Vec2::new(3489.0, 4571.0), Vec2::new(3786.0, 4650.0)),
    (Vec2::new(1630.0, 4222.0), Vec2::new(1500.0, 4200.0)),
    (Vec2::new(2995.0, 4450.0), TARN.centre),
    (Vec2::new(3366.0, 3825.0), Vec2::new(3160.0, 3680.0)),
];

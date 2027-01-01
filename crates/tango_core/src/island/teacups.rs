// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the ice left when it came down the south side of the eastern peak,
//! between Saltgrass and the sea. It started in the Cold Shoulder, a hollow
//! with a tarn high above the Stile Track, and cut a glen from there to the plain.
//!
//! The Long Bank is as far as it got: a crooked heap of all it had carried,
//! and the Hush Road goes along the top. Behind it lumps of ice were left
//! to melt, and are the Teacups. A river under the ice laid down the
//! Wriggle, a ridge that goes between them, just wide enough for a track, and
//! round by the easy side to the Stile Track. Straight on up the glen is for
//! lugged tyres. From the Stile Track the Hollow Brae goes up to the tarn.
//!
//! In front of the Bank the wind has made dunes of the rest, the Marram. They
//! are ramps going north-east and walls coming back.

use crate::world::dunes::Dunes;
use crate::world::{Flow, Lake, Layout, Place, RoadPlan, Surface, Vale};
use glam::Vec2;

pub const TEACUPS: &str = "The Teacups";
pub const MARRAM: &str = "The Marram";
pub const COLD_SHOULDER: &str = "Cold Shoulder";
pub const WRIGGLE: &str = "Wriggle Track";
pub const HOLLOW_BRAE: &str = "Hollow Brae";
pub const MARRAM_TRACK: &str = "Marram Track";

/// Along the top of the Long Bank: x, z and how high. The Hush Road goes by it.
pub(super) const BANK: [(f32, f32, f32); 12] = [
    (3160.0, 2752.0, 20.0),
    (3208.0, 2722.0, 21.0),
    (3246.0, 2680.0, 24.0),
    (3292.0, 2650.0, 21.0),
    (3344.0, 2634.0, 23.0),
    (3392.0, 2604.0, 24.5),
    (3424.0, 2560.0, 24.0),
    (3464.0, 2522.0, 22.0),
    (3512.0, 2494.0, 25.0),
    (3540.0, 2446.0, 29.0),
    (3562.0, 2394.0, 30.0),
    (3602.0, 2342.0, 36.0),
];

/// Where the Wriggle leaves the Bank, and where it runs between the water.
const LEAVES: (f32, f32) = (3344.0, 2634.0);
const BETWEEN: (f32, f32) = (3342.0, 2516.0);
/// Along it: x, z and how high it stands.
const RIDGE: [(f32, f32, f32); 9] = [
    (LEAVES.0, LEAVES.1, 23.0),
    (3326.0, 2602.0, 21.0),
    (3334.0, 2566.0, 19.5),
    (3352.0, 2540.0, 19.0),
    (BETWEEN.0, BETWEEN.1, 18.5),
    (3322.0, 2486.0, 20.0),
    (3336.0, 2450.0, 22.0),
    (3356.0, 2416.0, 24.0),
    (3334.0, 2388.0, 29.0),
];
/// Down the middle of the glen from the Stile Track: x, z and how high.
pub const GLEN: [(f32, f32, f32); 7] =
    [(3224.0, 2147.0, 136.0), (3232.0, 2182.0, 125.0), (3250.0, 2232.0, 106.0), (3292.0, 2270.0, 84.0), (3314.0, 2318.0, 63.0), (3300.0, 2364.0, 44.0), (3322.0, 2408.0, 25.0)];
const STAND: (f32, f32) = (3462.0, 2612.0);
/// Just short of the lip of the hollow. The water shows from the top, and a track over it would let it out.
pub(super) const HOLLOW: (f32, f32) = (3292.0, 1981.0);

pub(super) fn connect(layout: &mut Layout) {
    // The glen, and the plain it opens on to. They are apart so that one eases
    // into the other, where a line that widened at once would leave a step.
    let vale = |line: &[(f32, f32, f32, f32)]| Vale { line: line.into() };
    layout.vales.extend([
        vale(&GLEN.map(|(x, z, h)| (x, z, h - 3.0, 15.0))),
        vale(&[(3332.0, 2424.0, 20.0, 44.0), (3340.0, 2452.0, 15.0, 72.0), (3334.0, 2520.0, 13.0, 86.0), (3300.0, 2590.0, 13.0, 66.0)]),
    ]);
    let cup = |x, z, r, level, deep| Lake { centre: Vec2::new(x, z), r, level, deep };
    layout.lakes.extend([
        cup(3396.0, 2504.0, 34.0, 13.5, 6.0),
        cup(3293.0, 2522.0, 33.0, 13.0, 6.0),
        cup(3276.0, 2434.0, 19.0, 16.0, 3.5),
        cup(3426.0, 2418.0, 21.0, 18.0, 4.0),
    ]);
    // It is all gravel underneath, and turf has long since covered it.
    let heap = |line: &[(f32, f32, f32)], half, side, ragged, heaps| Flow {
        line: line.iter().map(|&(x, z, h)| (x, z, half, h)).collect(),
        side,
        ragged,
        heaps,
        bare: 0.0,
    };
    // Neither has anything on top to hide what is to be seen from it.
    layout.flows.extend([heap(&BANK, 4.0, 34.0, 5.0, 0.0), heap(&RIDGE, 3.0, 19.0, 3.0, 0.0)]);
    // What has washed down the glen since lies in it at an even slope.
    layout.flows.push(heap(&GLEN, 12.0, 40.0, 3.0, 0.0));
    layout.dunes.push(Dunes {
        line: vec![(3336.0, 2728.0, 34.0), (3400.0, 2692.0, 52.0), (3478.0, 2640.0, 64.0), (3556.0, 2574.0, 60.0), (3618.0, 2494.0, 48.0), (3660.0, 2430.0, 30.0)],
        wind: Vec2::new(0.919, -0.394),
        apart: 58.0,
        high: 8.5,
        flats: 2.9,
    });
    let road = |name, half_width, max_grade, through| RoadPlan { name, kind: Surface::Dirt, half_width, max_grade, through };
    let mut wriggle: Vec<(f32, f32)> = RIDGE.iter().map(|&(x, z, _)| (x, z)).collect();
    wriggle.extend([(3294.0, 2376.0), (3252.0, 2374.0), (3214.0, 2354.0), (3186.0, 2318.0), (3146.0, 2280.0), (3096.0, 2248.0), (3054.0, 2228.0)]);
    layout.roads.extend([
        road(WRIGGLE, 1.3, 0.22, wriggle),
        // Off the Stile Track and up to the lip of the hollow, which hides what is in it.
        road(HOLLOW_BRAE, 1.2, 0.34, vec![(3322.0, 2062.0), (3296.0, 2058.0), (3270.0, 2046.0), (3262.0, 2024.0), (3266.0, 2004.0), (3280.0, 1992.0), HOLLOW]),
        // Down to the sand and no further: the wind would only have it back.
        road(MARRAM_TRACK, 1.3, 0.24, vec![(3392.0, 2604.0), (3414.0, 2616.0), (3438.0, 2606.0), STAND]),
        road("Lee Brae", 1.3, 0.26, vec![(3562.0, 2394.0), (3588.0, 2392.0), (3606.0, 2408.0), (3612.0, 2430.0)]),
    ]);
    let place = |name, pos, radius| Place { name, pos, radius };
    layout.places.extend([place(TEACUPS, BETWEEN.into(), 14.0), place(MARRAM, STAND.into(), 16.0), place(COLD_SHOULDER, HOLLOW.into(), 14.0)]);
}

/// Benches, and what each looks at: over the water to the mountain, and out over the sand.
pub(super) const SEATS: [(Vec2, Vec2); 2] =
    [(Vec2::new(3389.0, 2598.5), Vec2::new(3330.0, 2100.0)), (Vec2::new(3544.5, 2449.0), Vec2::new(3600.0, 2600.0))];

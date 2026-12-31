// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The hill behind Saltgrass. Halfway up to the mountain it stops for breath:
//! the Mantel, a shelf of grass right over the village with a tarn on it. The
//! Natter runs out of that, falls off the edge where the whole harbour can see
//! it, and comes down past the end of the houses to the bay.
//!
//! The Natter Track winds up from the Saddle Road by the pool under the falls,
//! no steeper than any rover can climb with somebody on the trailer. From the
//! end of it the Tarn Track goes round on to the shelf, and the High Mantel
//! leaves that for the Kettle Track.
//!
//! The Banister is the edge of a sheet of lava that stood up in a crack in the
//! hill, and has outlasted the hill: a crest no wider than it needs to be from
//! the west end of the Mantel nearly down to Loft Row, with the last teeth of
//! the rock on one hand and nothing on the other. Going down it wants steady
//! hands and nothing else. Going up, the last bank below the end of it wants
//! bush tyres.

use crate::world::river::Bend;
use crate::world::{Flow, Lake, Layout, Place, RoadPlan, Surface};
use glam::Vec2;

pub const MANTEL: &str = "The Mantel";
pub const NATTER: &str = "The Natter";
pub const BANISTER: &str = "The Banister";
pub const NATTER_TRACK: &str = "Natter Track";
pub const TARN_TRACK: &str = "Tarn Track";
pub const HIGH_MANTEL: &str = "High Mantel";

const TARN: Lake = Lake { centre: Vec2::new(2724.0, 2024.0), r: 27.0, level: 111.6, deep: 4.5 };
/// Where the water goes over the edge, where it lands, and the pool it has made there.
pub const LIP: Vec2 = Vec2::new(2722.0, 2083.0);
pub const LANDS: Vec2 = Vec2::new(2720.5, 2099.0);
pub const POOL: Vec2 = Vec2::new(2720.0, 2105.0);

/// Where somebody has left the back half of a rover, with the whole village to look at.
pub(super) const FRAME_AT: Vec2 = Vec2::new(2759.0, 2061.0);

/// The stream, in three lengths: it goes under the Saddle Road and the Bay Road.
/// Anything nearer than 9 m to the middle of one of those cuts the edge off it.
pub(super) fn streams() -> [Vec<Bend>; 3] {
    let stream = |line: &[(f32, f32, f32, f32, f32)]| line.iter().map(|&(x, z, level, half, deep)| Bend { at: Vec2::new(x, z), level, half, deep }).collect();
    [
        stream(&[
            // Out of the tarn, and as shallow as it gets where it can be driven through.
            (2725.0, 2047.0, 111.58, 2.4, 0.4),
            (2726.0, 2060.0, 111.56, 2.4, 0.22),
            (2724.0, 2071.0, 111.3, 2.8, 0.16),
            (LIP.x, LIP.y, 110.8, 1.9, 0.3),
            (2721.0, 2095.0, 88.0, 1.8, 0.4),
            (LANDS.x, LANDS.y, 84.6, 3.0, 0.8),
            (POOL.x, POOL.y, 84.4, 6.5, 1.1),
            (2722.0, 2114.0, 84.2, 5.0, 0.6),
            (2726.0, 2123.0, 82.6, 1.6, 0.35),
            // Down between the steps of the hill.
            (2728.0, 2142.0, 77.0, 1.3, 0.35),
            (2738.0, 2164.0, 70.0, 1.2, 0.35),
            (2752.0, 2186.0, 63.4, 1.3, 0.35),
            (2758.0, 2212.0, 56.6, 1.2, 0.35),
            (2755.0, 2238.0, 50.0, 1.3, 0.35),
            (2761.0, 2262.0, 44.4, 1.3, 0.35),
            (2766.0, 2284.0, 39.2, 1.2, 0.35),
            (2767.0, 2297.0, 37.0, 1.1, 0.35),
        ]),
        // Along the foot of the bank where the village stops.
        stream(&[
            (2764.0, 2317.0, 34.6, 1.1, 0.35),
            (2760.0, 2336.0, 29.0, 1.2, 0.35),
            (2755.0, 2358.0, 23.6, 1.3, 0.35),
            (2757.0, 2384.0, 20.6, 1.4, 0.35),
            (2766.0, 2410.0, 16.6, 1.3, 0.35),
            (2777.0, 2432.0, 13.0, 1.1, 0.35),
        ]),
        stream(&[(2791.0, 2460.0, 9.4, 1.1, 0.35), (2793.0, 2476.0, 5.2, 1.4, 0.35), (2790.0, 2494.0, 1.8, 1.8, 0.35), (2788.0, 2512.0, -0.3, 3.0, 0.4), (2787.0, 2530.0, -2.6, 4.6, 0.5)]),
    ]
}

/// Along the top of the Banister, from the Mantel down: x, z, half how wide, how high.
pub const CREST: [(f32, f32, f32, f32); 8] = [
    (2668.0, 2058.0, 9.0, 123.5),
    (2640.0, 2082.0, 7.0, 122.0),
    (2620.0, 2118.0, 6.0, 111.0),
    (2596.0, 2150.0, 6.0, 99.8),
    (2564.0, 2176.0, 6.0, 88.4),
    (2540.0, 2206.0, 6.0, 77.4),
    (2524.0, 2230.0, 7.0, 69.4),
    // The end of it goes into the hill over Loft Row.
    (2520.0, 2246.0, 9.0, 64.4),
];
/// Half how wide it is kept clear, m.
const LANE: f32 = 3.4;

/// Where the rock beside it still stands higher than the top: x, z and by how much, m.
const POSTS: [(f32, f32, f32); 6] = [(2619.0, 2093.0, 6.0), (2598.0, 2127.0, 8.0), (2571.0, 2153.0, 6.0), (2541.0, 2182.0, 9.0), (2518.0, 2211.0, 6.5), (2502.0, 2244.0, 8.0)];

/// How far along the Banister the nearest spot on it is from here, m, and how high the top is there.
fn beside(p: Vec2) -> (f32, f32) {
    let near = |w: &[(f32, f32, f32, f32)]| {
        let (a, b) = (Vec2::new(w[0].0, w[0].1), Vec2::new(w[1].0, w[1].1));
        let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        (p.distance(a + (b - a) * t), w[0].3 + (w[1].3 - w[0].3) * t)
    };
    CREST.windows(2).map(near).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap()
}

/// Whether this is along the top of the Banister, where nothing can take root.
pub(super) fn threads(p: Vec2) -> bool {
    beside(p).0 < LANE
}

fn flows() -> Vec<Flow> {
    let post = |&(x, z, up): &(f32, f32, f32)| {
        let top = beside(Vec2::new(x, z)).1 + up;
        Flow { line: vec![(x, z, 2.5, top), (x + 3.0, z - 3.0, 2.0, top - 1.5)], side: 7.5, ragged: 1.0, heaps: 0.0, bare: 0.0 }
    };
    // Turf along the top of it, and the sides too steep for any.
    let mut all = vec![Flow { line: CREST.into(), side: 10.0, ragged: 3.0, heaps: 0.3, bare: 0.0 }];
    all.extend(POSTS.iter().map(post));
    all
}

/// Where the easy going stops, where the way on up leaves it, and where it ends by the tarn.
const FORK: (f32, f32) = (2838.0, 2036.0);
const PAST: (f32, f32) = (2794.0, 2014.0);
const SHORE: (f32, f32) = (2772.0, 2038.0);

fn roads() -> Vec<RoadPlan> {
    let road = |name, half_width, max_grade, through| RoadPlan { name, kind: Surface::Dirt, half_width, max_grade, through };
    vec![
        // It goes a long way round so as to be a way up with a trailer as well.
        road(NATTER_TRACK, 1.35, 0.13, vec![
            (2894.0, 2280.3), (2882.0, 2264.0), (2862.0, 2252.0), (2842.0, 2240.0), (2818.0, 2234.0), (2796.0, 2224.0),
            (2786.0, 2208.0), (2798.0, 2194.0), (2822.0, 2188.0), (2846.0, 2180.0), (2856.0, 2164.0), (2844.0, 2150.0),
            (2822.0, 2142.0), (2800.0, 2138.0), (2780.0, 2133.0), (2763.0, 2131.0), (2748.0, 2123.0), (2753.0, 2111.0),
            (2776.0, 2114.0), (2801.0, 2115.0), (2822.0, 2106.0), (2836.0, 2086.0), (2838.0, 2062.0),
            FORK,
        ]),
        road(TARN_TRACK, 1.35, 0.17, vec![
            FORK, (2832.0, 2012.0), (2816.0, 1995.0), (2801.0, 1997.0), PAST, (2786.0, 2032.0), SHORE,
        ]),
        road(HIGH_MANTEL, 1.2, 0.25, vec![
            PAST, (2792.0, 1990.0), (2791.0, 1968.0), (2778.0, 1945.0), (2767.0, 1918.0), (2772.0, 1890.0), (2770.0, 1862.0), (2764.6, 1826.5),
        ]),
    ]
}

/// Laid after everything it joins.
pub(super) fn connect(layout: &mut Layout) {
    layout.lakes.push(TARN);
    layout.flows.extend(flows());
    layout.roads.extend(roads());
    let place = |name, pos: (f32, f32), radius| Place { name, pos: pos.into(), radius };
    layout.places.extend([place(MANTEL, SHORE, 16.0), place(NATTER, (2738.0, 2118.0), 10.0), place(BANISTER, (2644.0, 2073.0), 14.0)]);
}

/// Benches, and what each looks at: from the edge down over all the roofs to
/// the bay, and from the track at the falls.
pub(super) const SEATS: [(Vec2, Vec2); 2] = [(Vec2::new(2764.0, 2064.0), Vec2::new(2640.0, 2560.0)), (Vec2::new(2741.0, 2114.5), LIP)];

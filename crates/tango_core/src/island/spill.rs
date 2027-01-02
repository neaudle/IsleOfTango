// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Spill. The Kettle has no way out over its rim, but it leaks: the water
//! comes out of the mountain under the notch, falls down the front of it in
//! one white thread that shows from a long way off, runs across a shelf, drops
//! off the edge of that into a pool, and goes down a green valley to the bay.
//!
//! A track goes up beside it. In dry weather any rover gets as far as the
//! pool, over one ford. The way on to the shelf goes across just above the
//! falls, in water that takes a rover on road springs off its wheels and
//! over the edge. After rain the first ford is like that too.
//!
//! On the shelf is the Warm, a hot spring, and somebody has left a duck in it.

use crate::world::river::Bend;
use crate::world::{Lake, Look, Obstacle, Place, RoadPlan, Surface, World};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::TAU;

pub const SPILL_POOL: &str = "Spill Pool";
pub const THE_WARM: &str = "The Warm";
pub const SPILL_TRACK: &str = "Spill Track";
pub const SHELF_TRACK: &str = "Shelf Track";
/// The hot spring on the shelf.
pub const WARM: Vec2 = Vec2::new(2147.0, 2133.0);
/// Rain here is what makes the river rise.
pub const HILL: Vec2 = Vec2::new(2235.0, 1900.0);
/// Where the track goes through the water: below the pool, and above the falls.
pub const FORD: Vec2 = Vec2::new(2176.0, 2354.0);
pub const LIP: Vec2 = Vec2::new(2181.0, 2136.0);
/// The foot of the falls.
pub const FOOT: Vec2 = Vec2::new(2152.0, 2178.0);

pub(super) fn stream() -> Vec<Bend> {
    [
        // Out of the rock and down the front of the mountain.
        (2262.0, 1826.0, 312.0, 1.6, 0.35),
        (2252.0, 1858.0, 300.0, 1.8, 0.35),
        (2226.0, 1900.0, 269.0, 1.7, 0.35),
        (2215.0, 1940.0, 243.0, 1.9, 0.35),
        (2214.0, 1980.0, 211.0, 1.8, 0.35),
        (2204.0, 2020.0, 186.0, 2.0, 0.35),
        (2196.0, 2050.0, 162.0, 2.0, 0.35),
        (2189.0, 2085.0, 132.0, 2.2, 0.35),
        // Across the shelf, past the ford, and off the edge.
        (2188.0, 2108.0, 111.0, 2.8, 0.45),
        (2186.0, 2120.0, 108.8, 2.8, 0.4),
        (LIP.x, LIP.y, 107.6, 3.0, 0.28),
        (2174.0, 2150.0, 106.2, 2.6, 0.35),
        (2167.0, 2160.0, 105.0, 2.4, 0.4),
        (2157.0, 2172.0, 82.0, 2.4, 0.4),
        (FOOT.x, FOOT.y, 74.4, 3.2, 0.8),
        (2146.0, 2186.0, 74.0, 8.5, 1.3),
        (2137.0, 2197.0, 73.8, 7.5, 0.9),
        (2128.0, 2210.0, 72.6, 2.6, 0.4),
        // The valley.
        (2118.0, 2236.0, 64.0, 2.3, 0.4),
        (2126.0, 2264.0, 57.0, 2.4, 0.4),
        (2142.0, 2290.0, 49.0, 2.3, 0.4),
        (2156.0, 2318.0, 41.5, 2.5, 0.4),
        (2170.0, 2342.0, 36.6, 3.2, 0.25),
        (FORD.x, FORD.y, 36.0, 3.8, 0.13),
        (2182.0, 2366.0, 34.8, 3.2, 0.25),
        (2196.0, 2396.0, 26.5, 2.4, 0.4),
        (2204.0, 2432.0, 20.0, 2.6, 0.45),
        (2212.0, 2470.0, 10.8, 2.8, 0.45),
        (2222.0, 2506.0, 3.2, 3.2, 0.45),
        (2232.0, 2532.0, -0.1, 4.2, 0.45),
        (2242.0, 2556.0, -2.4, 6.0, 0.5),
    ]
    .map(|(x, z, level, half, deep)| Bend { at: Vec2::new(x, z), level, half, deep })
    .into()
}

pub(super) fn lakes() -> Vec<Lake> {
    // No deeper, or tall wheels leave the bottom and Chompy will not reach out.
    vec![Lake { centre: WARM, r: 5.0, level: 108.7, deep: 0.28 }]
}

pub(super) fn roads() -> Vec<RoadPlan> {
    vec![
        RoadPlan {
            name: SPILL_TRACK,
            kind: Surface::Dirt,
            half_width: 1.3,
            max_grade: 0.3,
            through: vec![
                (2148.0, 2776.0),
                (2126.0, 2756.0),
                (2108.0, 2722.0),
                (2100.0, 2680.0),
                (2102.0, 2630.0),
                (2112.0, 2580.0),
                (2132.0, 2530.0),
                (2150.0, 2480.0),
                (2160.0, 2430.0),
                (2158.0, 2385.0),
                (2163.0, 2362.0),
                (FORD.x, FORD.y),
                (2190.0, 2346.0),
                (2196.0, 2325.0),
                (2182.0, 2300.0),
                (2170.0, 2272.0),
                (2160.0, 2244.0),
                (2159.0, 2224.0),
                (2158.0, 2213.0),
                (2155.0, 2203.0),
                // Into the still side of the pool: it is also the way out of it.
                (2150.0, 2195.0),
            ],
        },
        RoadPlan {
            name: SHELF_TRACK,
            kind: Surface::Dirt,
            half_width: 1.1,
            max_grade: 0.33,
            through: vec![
                (2160.0, 2240.0),
                (2184.0, 2236.0),
                (2212.0, 2238.0),
                (2234.0, 2224.0),
                (2236.0, 2200.0),
                (2224.0, 2176.0),
                (2210.0, 2154.0),
                (2196.0, 2140.0),
                (LIP.x, LIP.y),
                (2168.0, 2135.5),
                (2159.0, 2138.5),
                // Over the low side of its rim and down into the water.
                (2152.0, 2136.0),
                (2148.6, 2134.0),
            ],
        },
    ]
}

pub(super) fn places() -> Vec<Place> {
    vec![Place { name: SPILL_POOL, pos: Vec2::new(2157.0, 2206.0), radius: 9.0 }, Place { name: THE_WARM, pos: WARM, radius: 18.0 }]
}

/// Benches, and what each looks at: the falls, and from the Warm the whole bay.
pub(super) const SEATS: [(Vec2, Vec2); 2] = [(Vec2::new(2160.5, 2211.0), Vec2::new(2158.0, 2172.0)), (Vec2::new(2147.0, 2145.5), Vec2::new(2240.0, 2700.0))];

/// Boulders that have come down it, lying along the edges, with a heap of
/// them where the falls land. The fords and the track are clear.
pub(crate) fn boulders(world: &World) -> Vec<Obstacle> {
    let mut out = Vec::new();
    for (i, (r, way)) in world.river.reaches.iter().zip(&world.river.across).enumerate().filter(|(_, (r, _))| r.at.y > 3.0) {
        let pick = |k: usize, salt: u32| world.scatter(i as i32, k as i32, 1800 + salt);
        for (k, side) in [-1.0, 1.0].into_iter().enumerate() {
            let at = r.at.xz() + way.perp() * side * (r.half * (0.82 + 0.5 * pick(k, 0)) + 0.5 * pick(k, 1));
            let near = |p: Vec2, room: f32| p.distance(at) < room;
            let heap = near(FOOT, 9.0);
            if pick(k, 2) > if heap { 0.9 } else { 0.24 } || near(FORD, 13.0) || near(LIP, 14.0) || !world.off_road(at.x, at.y, 2.5) || world.settled(at) || super::stitch::threads(at) {
                continue;
            }
            let s = 0.22 + (0.5 + 0.5 * heap as u8 as f32) * pick(k, 3).powi(2);
            let half = Vec3::new(s * (0.8 + 0.5 * pick(k, 4)), s * (0.6 + 0.4 * pick(k, 5)), s * (0.8 + 0.5 * pick(k, 6)));
            let centre = Vec3::new(at.x, world.height(at.x, at.y) + half.y * 0.45, at.y);
            out.push(Obstacle { building: None, look: Look::Rock, centre, half, yaw: pick(k, 7) * TAU, tint: (pick(k, 8) * 255.0) as u8 });
        }
    }
    out
}

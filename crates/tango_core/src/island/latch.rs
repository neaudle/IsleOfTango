// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The mountain in the west, between the shore road and the Spill. Fire made
//! the one next to it and ice made this: a hollow scooped out of the south
//! side with a tarn in it, the Saucer, and the Cowlick standing up behind.
//!
//! The Saucer Road goes up to the water in hairpins that anything can climb,
//! or anybody with the nerve can come straight down across. The Latch Track
//! goes on over the saddle and down to the Bight Track. The Squeeze is a crack
//! through the east arm, half the distance to the Warm, floored with what fell
//! in, for anybody who can keep off the thickets. The Cowlick is climbed by the
//! curl of turf round the back of it, on tyres that hold there.

use super::cone;
use crate::world::{Cleft, Flow, Lake, Layout, Place, RoadPlan, Surface, Vale};
use glam::Vec2;

pub const SAUCER: &str = "The Saucer";
pub const LATCH: &str = "The Latch";
pub const SQUEEZE: &str = "The Squeeze";
pub const COWLICK: &str = "The Cowlick";
pub const SAUCER_ROAD: &str = "Saucer Road";
pub const LATCH_TRACK: &str = "Latch Track";

const WATER: Vec2 = Vec2::new(1668.0, 2424.0);
const LEVEL: f32 = 118.0;
const YARD: (f32, f32) = (1648.0, 2480.0);
/// The top of the pass.
const COL: (f32, f32) = (1558.0, 2270.0);
const TOP: Vec2 = Vec2::new(1718.0, 2216.0);

/// Where the way down to the Squeeze from the Bight Track stops, short of the walls.
const MOUTH: Vec2 = Vec2::new(1903.0, 2162.0);

/// Down the middle of the Squeeze, from the Saucer out to the shelf: x, z, how high.
pub const CRACK: [(f32, f32, f32); 7] =
    [(1702.0, 2402.0, 122.0), (1732.0, 2364.0, 126.0), (1768.0, 2318.0, 131.0), (1798.0, 2270.0, 136.0), (1838.0, 2225.0, 139.0), (1882.0, 2184.0, 138.0), (MOUTH.x, MOUTH.y, 137.0)];

/// Whether this is right down the middle of the Squeeze, or along the top of
/// the curl, which the wind keeps bare. Nothing stands in either. The crack is
/// damp and out of the wind, so everywhere else in it something has taken root.
pub(super) fn threads(p: Vec2) -> bool {
    let near = |a: Vec2, b: Vec2| {
        let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        p.distance(a + (b - a) * t) < LANE
    };
    CRACK.windows(2).any(|w| near(Vec2::new(w[0].0, w[0].1), Vec2::new(w[1].0, w[1].1))) || CURL.windows(2).any(|w| near(Vec2::new(w[0].0, w[0].1), Vec2::new(w[1].0, w[1].1)))
}

/// Up the spur to the top of the Cowlick: x, z, half how wide, how high. The
/// hill is let down to meet the Bight Track after this, by as much as 21 m in
/// the middle, so it is laid that much too high and comes out at an even climb.
pub const CURL: [(f32, f32, f32, f32); 7] =
    [(1598.0, 2142.0, 7.0, 134.0), (1640.0, 2112.0, 7.0, 148.0), (1688.0, 2098.0, 7.0, 173.0), (1736.0, 2106.0, 7.0, 203.0), (1764.0, 2136.0, 7.0, 225.0), (1760.0, 2176.0, 7.0, 224.0), (1724.0, 2210.0, 8.0, 243.0)];

/// Half how wide that is, m: room for a rover, and not for a careless one.
const LANE: f32 = 3.2;

fn roads() -> Vec<RoadPlan> {
    let road = |name, kind, half_width, max_grade, through| RoadPlan { name, kind, half_width, max_grade, through };
    vec![
        // Room to turn a trailer by the water.
        road("Saucer Yard", Surface::Gravel, 4.4, 0.03, vec![(1658.0, 2482.0), YARD, (1638.0, 2476.0)]),
        road(SAUCER_ROAD, Surface::Gravel, 1.9, 0.145, vec![
            (1624.0, 2660.0), (1665.0, 2644.0), (1716.0, 2630.0), (1748.0, 2612.0), (1744.0, 2588.0),
            (1700.0, 2584.0), (1642.0, 2582.0), (1602.0, 2572.0), (1590.0, 2550.0), (1610.0, 2534.0),
            (1660.0, 2532.0), (1702.0, 2526.0), (1732.0, 2508.0), (1724.0, 2488.0), (1692.0, 2484.0), (1658.0, 2482.0),
        ]),
        road(LATCH_TRACK, Surface::Dirt, 1.3, 0.24, vec![
            (1638.0, 2476.0), (1606.0, 2452.0), (1582.0, 2416.0), (1584.0, 2380.0), (1598.0, 2350.0),
            (1588.0, 2318.0), (1564.0, 2296.0), COL, (1562.0, 2236.0), (1582.0, 2200.0),
            (1584.0, 2164.0), (1556.0, 2132.0), (1536.0, 2096.0), (1548.0, 2056.0), (1580.0, 2020.0), (1592.0, 1988.0), (1600.0, 1962.0),
        ]),
        // The Bight Track stands on a bank here that nothing climbs.
        road("Squeeze Brae", Surface::Dirt, 1.2, 0.27, vec![(1917.0, 2114.0), (1908.0, 2126.0), (1903.0, 2142.0), MOUTH.into()]),
    ]
}

/// Laid after everything it joins, so that it meets their roads at grade.
pub(super) fn connect(layout: &mut Layout) {
    // The Cowlick, and the lesser top on the far side of the saddle.
    layout.bumps.extend([cone(1586.0, 2236.0, 190.0, 118.0), cone(1488.0, 2306.0, 150.0, 74.0)]);
    let vale = |line: &[(f32, f32, f32, f32)]| Vale { line: line.into() };
    layout.vales.extend([
        // The hollow, its lip, and down the front to the Brow Track.
        vale(&[(1668.0, 2404.0, 121.0, 44.0), (1666.0, 2450.0, 121.0, 46.0), (1658.0, 2500.0, 118.0, 34.0), (1654.0, 2560.0, 90.0, 40.0), (1640.0, 2620.0, 64.0, 44.0)]),
        // Up out of it to the saddle, and down behind.
        vale(&[(1610.0, 2420.0, 126.0, 20.0), (1590.0, 2345.0, 143.0, 14.0), (1558.0, 2270.0, 156.0, 11.0), (1572.0, 2200.0, 143.0, 16.0), (1560.0, 2110.0, 118.0, 26.0), (1590.0, 2010.0, 92.0, 34.0)]),
    ]);
    layout.lakes.push(Lake { centre: WATER, r: 33.0, level: LEVEL, deep: 5.0 });
    layout.clefts.push(Cleft { line: CRACK.into(), half: 8.0, side: 13.0 });
    // What has come off its walls since.
    let rubble = CRACK[1..6].iter().map(|&(x, z, h)| (x, z, 7.0, h + 0.6)).collect();
    layout.flows.push(Flow { line: rubble, side: 7.0, ragged: 3.0, heaps: 1.3, bare: 0.22 });
    // The Cowlick curls: a spur of turf that goes up round the back of it.
    layout.flows.push(Flow { line: CURL.into(), side: 24.0, ragged: 4.0, heaps: 0.4, bare: 0.0 });
    layout.roads.extend(roads());
    let place = |name, pos, radius| Place { name, pos, radius };
    layout.places.extend([place(SAUCER, YARD.into(), 14.0), place(LATCH, COL.into(), 13.0), place(SQUEEZE, MOUTH, 14.0), place(COWLICK, TOP, 15.0)]);
}

/// Benches, and what each looks at: over the water at the headwall, from the
/// saddle out to sea, and from the top of the Cowlick, whoever it was that
/// carried one up there, down over all of that to the bay.
pub(super) const SEATS: [(Vec2, Vec2); 3] =
    [(Vec2::new(1650.0, 2470.0), Vec2::new(1650.0, 2260.0)), (Vec2::new(1565.2, 2273.5), Vec2::new(1300.0, 1900.0)), (Vec2::new(1715.0, 2219.0), Vec2::new(1900.0, 2900.0))];

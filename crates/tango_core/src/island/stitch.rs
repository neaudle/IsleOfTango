// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The moors of the other island (`sound`), and the wall across them.
//!
//! The Stitch is a dyke (`world/dyke.rs`): one straight seam of hard rock
//! from the western cliffs to the eastern, that stands up out of the turf the
//! whole way. Every road over there goes through it somewhere, each by a gap
//! of its own, so whoever has found the wall can follow it to a road.
//!
//! On the western moor ice scooped hollows that have filled up: the
//! Looking Glasses. The Peat Road goes up between them, through the wall and
//! on to High Roost, and takes any rover. The Thread runs out of the highest
//! of them and has sawn a slot through the wall, Needle's Eye, on its way down
//! to the sea: the short way, up the bed of the burn on tyres with lugs. On the middle moor
//! a bank of turf goes up on to the wall, and along the top is the Thimble,
//! with the eastern glen under it.

use crate::world::dyke::Dyke;
use crate::world::river::Bend;
use crate::world::{Flow, Lake, Layout, Place, RoadPlan, Surface};
use glam::Vec2;

pub const STITCH: &str = "The Stitch";
pub const EYE: &str = "Needle's Eye";
pub const GLASSES: &str = "The Looking Glasses";
pub const THIMBLE: &str = "The Thimble";
pub const PEAT_ROAD: &str = "Peat Road";

/// Where on the wall is, going by how far east.
pub fn seam(x: f32) -> Vec2 {
    Vec2::new(x, 4360.0 - 0.163 * (x - 1650.0))
}

/// Where the Thread has cut it.
pub const SAWN: f32 = 2012.0;

/// Off the moor south of it, round on to the top, and along that.
pub const UP: [(f32, f32); 7] =
    [(2654.0, 4280.0), (2666.0, 4250.0), (2685.0, 4222.0), (2712.0, 4200.0), (2744.0, 4186.0), (2774.0, 4177.0), (2801.0, 4173.0)];
/// Off the turf into the bed of the Thread, through the wall, and out again below the lake.
pub const THROUGH: [(f32, f32); 8] = [(1996.0, 4244.0), (2007.0, 4263.0), (2018.0, 4279.0), (SAWN, 4301.0), (2002.0, 4315.0), (1990.0, 4328.0), (1973.0, 4333.0), (1954.0, 4336.0)];

fn dykes() -> Vec<Dyke> {
    let run = |ends: &[(f32, f32, f32)], broken, bare| {
        let line = ends.iter().map(|&(x, half, up)| (seam(x).x, seam(x).y, half, up)).collect();
        Dyke { line, side: 8.0, broken, bare }
    };
    vec![
        // The Gannet Track goes round the end of this one.
        run(&[(1614.0, 3.0, 9.0), (1650.0, 4.0, 12.0), (1683.0, 4.0, 14.0)], 0.32, 0.9),
        // As far as the Peat Road.
        run(&[(1720.0, 4.0, 14.0), (1770.0, 4.0, 10.0), (1831.0, 4.5, 16.0)], 0.32, 0.9),
        run(&[(1870.0, 4.5, 15.0), (1930.0, 4.0, 10.0), (1980.0, 4.0, 15.0)], 0.32, 0.9),
        // Whole where the burn goes through it.
        run(&[(1980.0, 4.0, 15.0), (SAWN, 4.5, 17.0), (2050.0, 4.0, 14.0)], 0.0, 0.9),
        run(&[(2050.0, 4.0, 14.0), (2130.0, 4.0, 11.0), (2175.0, 4.0, 13.0)], 0.32, 0.9),
        // Down over the edge of the glen to the Slap Track, and on from it.
        run(&[(2175.0, 4.0, 13.0), (2222.0, 4.0, 13.0)], 0.2, 0.9),
        run(&[(2265.0, 4.0, 14.0), (2330.0, 4.0, 11.0), (2420.0, 4.0, 10.0)], 0.32, 0.9),
        // Some of it has fallen altogether, and leaves a door for whoever comes over the grass.
        run(&[(2452.0, 4.0, 9.0), (2520.0, 4.0, 12.0), (2596.0, 4.5, 16.0)], 0.32, 0.9),
        // The Rise Road, coming down.
        run(&[(2638.0, 4.5, 16.0), (2676.0, 5.0, 13.0)], 0.0, 0.9),
        // The top of this one is turf, and wide enough for wheels.
        run(&[(2676.0, 7.0, 13.0), (2760.0, 6.0, 13.0), (2784.0, 7.0, 14.0), (2804.0, 11.0, 14.0)], 0.0, 0.3),
        Dyke {
            line: vec![(UP[0].0, UP[0].1, 5.0, 0.0), (UP[1].0, UP[1].1, 6.0, 4.0), (UP[2].0, UP[2].1, 7.0, 8.0), (UP[3].0, UP[3].1, 7.0, 12.0), (UP[4].0, UP[4].1, 7.0, 13.0)],
            side: 14.0,
            broken: 0.0,
            bare: 0.0,
        },
        // Past the Tarn Track, and up the other side of the glen.
        run(&[(2888.0, 4.0, 13.0), (2930.0, 4.0, 11.0), (2985.0, 4.0, 12.0), (3057.0, 4.5, 16.0)], 0.32, 0.9),
        // The Rise Road again, going up.
        run(&[(3099.0, 4.5, 16.0), (3170.0, 4.0, 11.0), (3210.0, 4.0, 10.0)], 0.32, 0.9),
        run(&[(3246.0, 4.0, 11.0), (3330.0, 4.0, 15.0), (3400.0, 3.5, 11.0), (3450.0, 3.0, 7.0)], 0.3, 0.9),
    ]
}

/// What is left of it out in the sea, at either end.
fn stacks() -> Vec<Flow> {
    let stack = |x: f32, half: f32, top: f32| {
        let (a, b) = (seam(x), seam(x + half * 1.6));
        Flow { line: vec![(a.x, a.y, half, top), (b.x, b.y, half * 0.8, top * 0.7)], side: 11.0, ragged: 3.0, heaps: 0.0, bare: 0.8 }
    };
    vec![stack(1540.0, 9.0, 22.0), stack(3520.0, 11.0, 30.0), stack(3572.0, 7.0, 16.0)]
}

/// The head of the Thread, under the wall on the uphill side.
pub const HEAD: Lake = Lake { centre: Vec2::new(1920.0, 4375.0), r: 26.0, level: 57.5, deep: 4.0 };

/// The largest of them, with a tongue of turf out into the middle.
const BROAD: Lake = Lake { centre: Vec2::new(1868.0, 4086.0), r: 30.0, level: 24.0, deep: 4.0 };

/// Turf that the ice went round: spits and small islands, so that no two of them have the same shore.
fn turf() -> Vec<Flow> {
    let spit = |line: &[(f32, f32, f32, f32)]| Flow { line: line.into(), side: 9.0, ragged: 2.0, heaps: 0.0, bare: 0.0 };
    vec![
        // Wide enough to drive out on and turn round.
        spit(&[(1834.0, 4096.0, 4.0, 26.4), (1846.0, 4093.0, 4.0, 25.8), (1855.0, 4091.0, 5.0, 25.6)]),
        spit(&[(1890.0, 4108.0, 5.0, 26.0), (1881.0, 4100.0, 2.5, 25.2)]),
        spit(&[(1923.0, 4388.0, 4.0, 60.0), (1930.0, 4382.0, 3.0, 59.4)]),
        spit(&[(1900.0, 4358.0, 5.0, 59.6), (1910.0, 4364.0, 3.0, 58.6)]),
        spit(&[(1812.0, 4422.0, 6.0, 61.0), (1818.0, 4412.0, 3.0, 60.0)]),
        // What holds the water in on the downhill side of it.
        spit(&[(1846.0, 4051.0, 3.0, 25.2), (1868.0, 4045.0, 4.0, 25.4), (1892.0, 4053.0, 3.0, 25.4)]),
        // The rib that keeps the higher of two from running into the lower.
        spit(&[(1824.0, 4373.0, 4.0, 60.4), (1806.0, 4377.0, 4.0, 60.6), (1794.0, 4388.0, 4.0, 60.8), (1791.0, 4402.0, 5.0, 61.0), (1795.0, 4424.0, 5.0, 61.4)]),
        spit(&[(1907.0, 4024.0, 5.0, 17.4), (1902.0, 4014.0, 3.0, 16.4)]),
        spit(&[(1758.0, 4074.0, 5.0, 25.0), (1767.0, 4079.0, 3.0, 24.2)]),
        spit(&[(1946.0, 4192.0, 5.0, 39.4), (1941.0, 4199.0, 3.0, 38.6)]),
        spit(&[(2008.0, 4036.0, 5.0, 20.0), (2014.0, 4030.0, 2.5, 19.0)]),
    ]
}

fn lakes() -> Vec<Lake> {
    let glass = |x, z, r, level, deep| Lake { centre: Vec2::new(x, z), r, level, deep };
    vec![
        HEAD,
        glass(1824.0, 4405.0, 21.0, 59.0, 3.5),
        glass(1766.0, 4376.0, 17.0, 51.6, 3.0),
        // Below the wall, with the Peat Road between them.
        BROAD,
        glass(1775.0, 4084.0, 20.0, 23.2, 3.0),
        glass(1897.0, 4006.0, 22.0, 15.4, 3.0),
        glass(2020.0, 4024.0, 18.0, 18.0, 3.0),
        glass(1935.0, 4206.0, 20.0, 37.5, 3.0),
    ]
}

/// Down the natural hollow of the moor to the sea, over the edge of one of
/// the old flows and under the Lagoon Road.
fn thread() -> [Vec<Bend>; 2] {
    let stream = |line: &[(f32, f32, f32, f32, f32)]| line.iter().map(|&(x, z, level, half, deep)| Bend { at: Vec2::new(x, z), level, half, deep }).collect();
    [
        stream(&[
            (1941.0, 4367.0, 57.48, 1.6, 0.3),
            (1961.0, 4359.5, 57.46, 1.5, 0.2),
            (1973.0, 4349.0, 55.4, 1.5, 0.16),
            (1986.0, 4342.0, 53.0, 1.4, 0.16),
            // Down a cascade to where it is nearly level, and wheels can follow it.
            (1999.0, 4327.0, 46.8, 1.8, 0.14),
            (2003.0, 4315.0, 46.0, 2.2, 0.12),
            // The Eye.
            (SAWN, 4301.0, 45.3, 2.2, 0.12),
            (2019.0, 4283.0, 44.4, 2.5, 0.12),
            (2020.0, 4266.0, 43.2, 2.5, 0.12),
            (2032.0, 4248.0, 41.2, 1.6, 0.16),
            (2026.0, 4228.0, 40.0, 1.3, 0.2),
            (2009.0, 4214.0, 39.0, 2.0, 0.22),
            (2004.0, 4194.0, 37.6, 1.2, 0.25),
            (1991.0, 4178.0, 36.0, 1.3, 0.3),
            // It drops off the edge here.
            (1984.0, 4167.0, 30.4, 2.4, 0.6),
            (1980.0, 4158.0, 30.1, 4.4, 0.9),
            (1970.0, 4144.0, 27.6, 1.3, 0.3),
            (1970.0, 4126.0, 24.8, 1.3, 0.25),
            (1954.0, 4110.0, 23.0, 2.2, 0.25),
            (1959.0, 4090.0, 21.4, 1.3, 0.25),
            (1972.0, 4072.0, 20.0, 1.7, 0.25),
            (1968.0, 4050.0, 18.6, 2.6, 0.2),
            (1952.0, 4034.0, 17.4, 1.5, 0.2),
            (1953.0, 4012.0, 15.8, 1.4, 0.2),
            (1964.0, 3992.0, 13.8, 1.9, 0.25),
            (1956.0, 3970.0, 12.0, 1.3, 0.3),
            (1942.0, 3956.0, 10.6, 1.8, 0.3),
            (1946.0, 3932.0, 8.6, 1.3, 0.35),
        ]),
        stream(&[(1941.0, 3905.0, 6.4, 1.4, 0.35), (1934.0, 3880.0, 4.4, 1.7, 0.3), (1928.0, 3856.0, 2.4, 2.2, 0.3), (1922.0, 3834.0, 0.2, 3.2, 0.35), (1916.0, 3812.0, -2.2, 4.6, 0.5)]),
    ]
}

/// Where the Peat Road leaves the Lagoon Road, where it runs between three of
/// the lakes, where it goes through the wall and where it comes out on the Gannet Track.
const FOOT: (f32, f32) = (1846.0, 3970.0);
const BETWEEN: (f32, f32) = (1821.0, 4078.0);
const GATE: (f32, f32) = (1850.0, 4327.0);
const OUT: (f32, f32) = (1932.0, 4589.0);

fn peat_road() -> RoadPlan {
    RoadPlan {
        name: PEAT_ROAD,
        kind: Surface::Dirt,
        half_width: 1.45,
        max_grade: 0.19,
        through: vec![
            FOOT, (1857.0, 3990.0), (1850.0, 4018.0), (1828.0, 4044.0), BETWEEN, (1826.0, 4108.0), (1844.0, 4134.0),
            (1876.0, 4146.0), (1893.0, 4174.0), (1884.0, 4222.0), (1862.0, 4262.0), (1850.0, 4300.0), GATE, (1856.0, 4354.0),
            (1870.0, 4392.0), (1878.0, 4430.0), (1908.0, 4478.0), (1938.0, 4530.0), (1940.0, 4566.0), OUT,
        ],
    }
}

/// Laid after the tracks that it runs between.
pub(super) fn connect(layout: &mut Layout) {
    layout.dykes.extend(dykes());
    layout.flows.extend(stacks());
    layout.flows.extend(turf());
    layout.lakes.extend(lakes());
    layout.river.extend(thread());
    layout.roads.push(peat_road());
    let place = |name, pos: Vec2, radius| Place { name, pos, radius };
    layout.places.extend([
        place(GLASSES, BETWEEN.into(), 14.0),
        place(STITCH, GATE.into(), 12.0),
        place(EYE, seam(SAWN), 8.0),
        place(THIMBLE, seam(2801.0), 10.0),
    ]);
}

/// Whether this is on the way up to the Thimble or through the Eye, where nothing gets to stay.
pub(super) fn threads(p: Vec2) -> bool {
    UP.windows(2).chain(THROUGH.windows(2)).any(|w| {
        let (a, b) = (Vec2::from(w[0]), Vec2::from(w[1]));
        let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        p.distance(a + (b - a) * t) < 4.0
    })
}

/// Benches, and what each looks at: over the largest of the Glasses at the
/// wall, and from the Thimble up the glen.
pub(super) const SEATS: [(Vec2, Vec2); 2] = [(Vec2::new(1828.5, 4066.0), Vec2::new(1890.0, 4110.0)), (Vec2::new(2806.0, 4178.0), Vec2::new(3000.0, 4440.0))];

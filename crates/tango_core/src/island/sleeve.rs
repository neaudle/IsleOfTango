// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The north side of the eastern peak. Ice sat in a hollow up there too, and
//! left Button Lake, a tarn. What runs out of it has cut the Sleeve: a deep
//! wooded ravine all the way down to the Cuff, where the Hush Road goes over
//! the water and it comes out on the shore.
//!
//! The Sleeve Track winds up through the trees, over two fords and past the
//! Plunge, where the water falls into a pool, to the tarn. Half way, at the
//! Elbow, the Hem comes in along the shelf from the Far Road, nearly level.
//! From the tarn the Yoke Track goes over the shoulder of the mountain, with
//! the sea on both sides, and down to the Far Road below Wind Gap. Any rover
//! can do all of it.
//!
//! The Seam is the other way up: a rib along the edge of the ravine, straight
//! from the Hush Road to the tarn, with nothing on either hand. The Seam Brae
//! takes anybody as far as the lookout on it. The long pitch above that is for
//! tyres that hold. Anybody with the nerve can come down it.

use crate::world::river::Bend;
use crate::world::{Flow, Lake, Layout, Place, RoadPlan, Surface, Vale};
use glam::Vec2;

pub const CUFF: &str = "The Cuff";
pub const PLUNGE: &str = "The Plunge";
pub const ELBOW: &str = "The Elbow";
pub const BUTTON: &str = "Button Lake";
pub const SEAM_TOP: &str = "Seam Lookout";
pub const YOKE: &str = "The Yoke";
pub const SLEEVE_TRACK: &str = "Sleeve Track";
pub const HEM: &str = "The Hem";
pub const YOKE_TRACK: &str = "Yoke Track";
pub const PLUNGE_TRACK: &str = "Plunge Track";
pub const SEAM_BRAE: &str = "Seam Brae";

/// Well back from the Seam: it has a brim for 50 m round it, and that would be a wall across the end.
pub const TARN: Lake = Lake { centre: Vec2::new(3222.0, 1637.0), r: 22.0, level: 151.0, deep: 4.0 };
/// Where the upper of the two falls comes down, then the lower, and the pool that has made.
pub const STEP: Vec2 = Vec2::new(3210.0, 1535.0);
pub const FALLS: Vec2 = Vec2::new(3222.0, 1486.0);
pub const POOL: Vec2 = Vec2::new(3226.0, 1474.0);
/// Where the track goes through the water, from the sea up.
pub const FORDS: [Vec2; 2] = [Vec2::new(3242.0, 1276.0), Vec2::new(3240.0, 1398.0)];

/// Where the way to the pool leaves the track.
const TURN: (f32, f32) = (3210.0, 1431.0);
const PLUNGE_AT: (f32, f32) = (3215.0, 1458.0);
const ELBOW_AT: (f32, f32) = (3158.0, 1462.0);
/// On the rim the ice left. From behind it there is no seeing the water.
const SHORE: (f32, f32) = (3195.0, 1625.0);
pub(super) const YOKE_AT: (f32, f32) = (3124.0, 1736.0);
const LOOKOUT: (f32, f32) = (3308.0, 1386.0);
const BEACH: (f32, f32) = (3288.0, 1134.0);

/// Up the Seam: x, z, half how wide, how high.
pub const SEAM: [(f32, f32, f32, f32); 10] = [
    // Off the road up the seaward end of it, as easy as a track, to where it is level.
    (3386.0, 1334.0, 9.0, 41.0),
    (3352.0, 1350.0, 10.0, 51.5),
    (3324.0, 1357.0, 10.0, 58.0),
    (3311.0, 1378.0, 12.0, 64.0),
    (3307.0, 1392.0, 12.0, 65.5),
    // The pitch.
    (3300.0, 1416.0, 9.0, 76.5),
    (3286.0, 1456.0, 9.0, 95.0),
    (3289.0, 1496.0, 9.0, 112.5),
    (3275.0, 1537.0, 10.0, 131.5),
    (3261.0, 1573.0, 12.0, 149.0),
];
/// The other end of it, a nose between the ravine and the road.
const NOSE: [(f32, f32, f32, f32); 4] = [(3318.0, 1366.0, 10.0, 60.0), (3325.0, 1336.0, 10.0, 53.0), (3332.0, 1308.0, 9.0, 40.0), (3344.0, 1284.0, 8.0, 31.0)];

/// The burn, in two lengths: it goes under the Hush Road.
fn streams() -> [Vec<Bend>; 2] {
    let stream = |line: &[(f32, f32, f32, f32, f32)]| line.iter().map(|&(x, z, level, half, deep)| Bend { at: Vec2::new(x, z), level, half, deep }).collect();
    [
        stream(&[
            (3219.0, 1617.0, 150.98, 2.2, 0.35),
            (3223.0, 1603.0, 150.95, 1.9, 0.3),
            (3215.0, 1589.0, 150.0, 1.7, 0.3),
            (3203.0, 1576.0, 149.0, 1.9, 0.3),
            (3205.0, 1561.0, 146.0, 1.6, 0.3),
            // The upper falls, on to a step in the rock.
            (3208.0, 1548.0, 143.0, 1.8, 0.3),
            (STEP.x, STEP.y, 115.0, 2.0, 0.4),
            (3212.0, 1526.0, 112.4, 4.0, 0.7),
            (3214.0, 1512.0, 111.6, 2.4, 0.3),
            (3216.0, 1500.0, 109.8, 1.8, 0.3),
            // And the lower, into the Plunge.
            (3219.5, 1490.0, 84.0, 1.9, 0.4),
            (FALLS.x, FALLS.y, 78.2, 4.6, 0.9),
            (3223.5, 1481.0, 78.1, 7.6, 1.1),
            (POOL.x, POOL.y, 78.0, 9.0, 1.2),
            (3228.5, 1466.0, 77.9, 7.8, 1.0),
            (3231.0, 1459.0, 77.6, 4.2, 0.5),
            (3236.0, 1448.0, 74.6, 1.8, 0.35),
            // Down through the wood.
            (3246.0, 1428.0, 65.0, 1.7, 0.35),
            (3243.0, 1410.0, 54.8, 2.4, 0.25),
            (FORDS[1].x, FORDS[1].y, 53.6, 3.4, 0.12),
            (3237.0, 1386.0, 52.0, 2.4, 0.25),
            (3232.0, 1358.0, 44.0, 1.8, 0.35),
            (3244.0, 1328.0, 36.0, 1.9, 0.35),
            (3247.0, 1302.0, 29.8, 1.9, 0.35),
            (3245.0, 1288.0, 27.4, 2.6, 0.22),
            (FORDS[0].x, FORDS[0].y, 26.6, 3.6, 0.12),
            (3242.0, 1264.0, 25.4, 2.6, 0.25),
            (3254.0, 1236.0, 19.0, 1.9, 0.35),
            (3250.0, 1210.0, 15.0, 1.9, 0.35),
            (3258.0, 1188.0, 12.4, 1.6, 0.35),
            (3260.0, 1174.0, 11.2, 1.2, 0.35),
        ]),
        stream(&[(3277.0, 1156.0, 7.0, 1.3, 0.35), (3290.0, 1150.0, 3.6, 1.8, 0.35), (3306.0, 1142.0, 0.8, 2.6, 0.35), (3324.0, 1132.0, -0.8, 4.0, 0.4), (3344.0, 1122.0, -3.0, 6.0, 0.5)]),
    ]
}

fn roads() -> Vec<RoadPlan> {
    let road = |name, half_width, max_grade, through| RoadPlan { name, kind: Surface::Dirt, half_width, max_grade, through };
    vec![
        road(SLEEVE_TRACK, 1.35, 0.23, vec![
            (3236.0, 1112.0), (3228.0, 1136.0), (3222.0, 1166.0), (3230.0, 1196.0), (3224.0, 1228.0), (3222.0, 1256.0), (3230.0, 1272.0),
            FORDS[0].into(), (3256.0, 1282.0), (3270.0, 1298.0), (3276.0, 1322.0), (3264.0, 1342.0), (3256.0, 1362.0), (3262.0, 1382.0), (3254.0, 1395.0),
            FORDS[1].into(), (3224.0, 1400.0), (3208.0, 1391.0), (3191.0, 1399.0), (3195.0, 1418.0), TURN, (3200.0, 1446.0), (3178.0, 1446.0), ELBOW_AT,
            // Up the side of it by the bends, with the falls to be seen from the ends of them.
            (3128.0, 1466.0), (3098.0, 1462.0), (3084.0, 1474.0), (3096.0, 1488.0), (3122.0, 1490.0), (3143.0, 1493.0), (3153.0, 1505.0), (3142.0, 1517.0),
            (3120.0, 1518.0), (3092.0, 1526.0), (3086.0, 1542.0), (3104.0, 1554.0), (3136.0, 1556.0), (3158.0, 1566.0), (3174.0, 1582.0), (3183.0, 1600.0), (3191.0, 1613.0), SHORE,
        ]),
        // To the still side of the pool.
        road(PLUNGE_TRACK, 1.2, 0.26, vec![TURN, (3215.0, 1444.0), PLUNGE_AT]),
        road(HEM, 1.4, 0.15, vec![
            (2988.0, 1402.0), (3010.0, 1412.0), (3036.0, 1432.0), (3064.0, 1428.0), (3092.0, 1440.0), (3124.0, 1448.0), ELBOW_AT,
        ]),
        road(YOKE_TRACK, 1.3, 0.25, vec![
            SHORE, (3193.0, 1636.0), (3183.0, 1641.0), (3170.0, 1640.0), (3158.0, 1638.0), (3151.0, 1646.0), (3164.0, 1662.0), (3186.0, 1676.0), (3190.0, 1694.0), (3172.0, 1706.0),
            (3146.0, 1712.0), YOKE_AT, (3104.0, 1766.0), (3070.0, 1772.0), (3044.0, 1796.0),
            (3056.0, 1824.0), (3038.0, 1848.0), (3010.0, 1842.0), (2984.0, 1866.0), (2956.0, 1880.0), (2936.0, 1904.0), (2912.0, 1898.0), (2888.0, 1880.0), (2862.0, 1882.0),
        ]),
        road(SEAM_BRAE, 1.2, 0.31, vec![(3401.0, 1310.0), (3408.0, 1328.0), (3402.0, 1346.0), (3384.0, 1350.0), (3364.0, 1338.0), (3346.0, 1344.0), (3334.0, 1359.0), (3317.0, 1361.0), (3313.0, 1373.0), LOOKOUT]),
        road("Cuff Track", 1.3, 0.2, vec![(3250.0, 1142.0), (3268.0, 1136.0), BEACH]),
    ]
}

/// Whether this is along the top of the Seam, where the wind lets nothing take root.
pub(super) fn threads(p: Vec2) -> bool {
    let near = |w: &[(f32, f32, f32, f32)]| {
        let (a, b) = (Vec2::new(w[0].0, w[0].1), Vec2::new(w[1].0, w[1].1));
        p.distance(a + (b - a) * ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0))
    };
    SEAM.windows(2).any(|w| near(w) < 5.0)
}

/// Laid after the roads it joins.
pub(super) fn connect(layout: &mut Layout) {
    let vale = |line: &[(f32, f32, f32, f32)]| Vale { line: line.into() };
    layout.vales.extend([
        // The ravine, as far up as the foot of the falls, and the step above them.
        vale(&[
            (3224.0, 1482.0, 79.0, 14.0), (3234.0, 1440.0, 71.0, 12.0), (3242.0, 1398.0, 54.4, 17.0), (3238.0, 1350.0, 43.0, 15.0), (3246.0, 1300.0, 31.0, 14.0),
            (3240.0, 1262.0, 26.0, 18.0), (3250.0, 1210.0, 16.0, 18.0), (3262.0, 1168.0, 11.0, 18.0),
        ]),
        vale(&[(3209.0, 1540.0, 117.0, 8.0), (3217.0, 1506.0, 111.5, 9.0)]),
        // The way through at the Yoke.
        vale(&[(3176.0, 1704.0, 185.0, 9.0), (YOKE_AT.0, YOKE_AT.1, 194.0, 10.0), (3090.0, 1772.0, 186.0, 9.0)]),
    ]);
    layout.lakes.push(TARN);
    let rib = |line: &[(f32, f32, f32, f32)], side, ragged| Flow { line: line.into(), side, ragged, heaps: 0.0, bare: 0.0 };
    layout.flows.extend([rib(&NOSE, 28.0, 8.0), rib(&SEAM, 26.0, 4.0)]);
    layout.river.extend(streams());
    layout.roads.extend(roads());
    let place = |name, pos: (f32, f32), radius| Place { name, pos: pos.into(), radius };
    layout.places.extend([place(CUFF, BEACH, 14.0), place(PLUNGE, PLUNGE_AT, 11.0), place(ELBOW, ELBOW_AT, 12.0), place(SEAM_TOP, LOOKOUT, 12.0), place(BUTTON, SHORE, 14.0), place(YOKE, YOKE_AT, 14.0)]);
}

/// Benches, and what each looks at: the falls, out to sea from the Seam, and home from the top of the pass.
pub(super) const SEATS: [(Vec2, Vec2); 3] = [(Vec2::new(3318.0, 1379.0), Vec2::new(3440.0, 1100.0)), (Vec2::new(3209.0, 1460.0), FALLS), (Vec2::new(3118.0, 1754.0), Vec2::new(2700.0, 2500.0))];

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The back of the volcano. The Kettle boiled over on this side once: a cone
//! of red cinders, the Clinker, and below it the Boilover, black lava that ran
//! out over the shelf and made two new capes with a cove between them.
//!
//! The West Road comes up the shore from the Brow Track, by way of Windy Head
//! and Long Bight, and goes over the lava. The Back Road comes along the north
//! shelf from Farside. They were one road until the Slip came down across it.
//! Now there is a gap of heaps and loose ground that takes some driving, or
//! the beach under it, for as long as the tide is out.
//!
//! From Long Bight a track goes over the saddle to the Warm: a long way, and
//! an easy one, to the same shelf as the ford above the falls.

use crate::world::{Cinders, Flow, Layout, Place, RoadPlan, Surface, Vale};
use glam::Vec2;

pub const WINDY_HEAD: &str = "Windy Head";
pub const LONG_BIGHT: &str = "Long Bight";
pub const CLINKER: &str = "The Clinker";
pub const CLINKER_COVE: &str = "Clinker Cove";
pub const SLIP: &str = "The Slip";
pub const WEST_ROAD: &str = "West Road";
pub const BACK_ROAD: &str = "Back Road";
pub const BIGHT_TRACK: &str = "Bight Track";
pub const CLINKER_TRACK: &str = "Clinker Track";

const VENT: Vec2 = Vec2::new(1545.0, 1250.0);
const HEAD: (f32, f32) = (1168.0, 2292.0);
const RIM: (f32, f32) = (1541.0, 1292.0);
const COVE: (f32, f32) = (1262.0, 1425.0);
/// Loose enough for water to go straight through, and grown over since.
const RUBBLE: f32 = 0.22;
/// Where the road stops at either side of the Slip.
const EAST_END: (f32, f32) = (2196.0, 722.0);
const WEST_END: (f32, f32) = (1925.0, 765.0);

fn flows() -> Vec<Flow> {
    let lava = |line| Flow { line, side: 17.0, ragged: 26.0, heaps: 4.6, bare: 1.0 };
    let turf = |line| Flow { line, side: 13.0, ragged: 16.0, heaps: 0.5, bare: 0.0 };
    vec![
        // Windy Head: a flow so old that it is all turf, with a cliff to the
        // sea and two pieces of it standing off the end.
        turf(vec![(1300.0, 2286.0, 62.0, 41.0), (1215.0, 2290.0, 74.0, 37.0), (1150.0, 2280.0, 40.0, 33.0)]),
        Flow { line: vec![(1062.0, 2246.0, 5.0, 31.0), (1052.0, 2256.0, 3.0, 24.0)], side: 12.0, ragged: 4.0, heaps: 0.0, bare: 0.0 },
        Flow { line: vec![(1024.0, 2296.0, 3.0, 17.0), (1030.0, 2306.0, 3.0, 13.0)], side: 12.0, ragged: 4.0, heaps: 0.0, bare: 0.0 },
        // The Boilover.
        lava(vec![(1510.0, 1272.0, 12.0, 80.0), (1482.0, 1286.0, 20.0, 66.0), (1440.0, 1302.0, 44.0, 52.0), (1375.0, 1310.0, 74.0, 34.0), (1290.0, 1298.0, 84.0, 20.0), (1210.0, 1268.0, 74.0, 14.0), (1140.0, 1236.0, 46.0, 9.0)]),
        lava(vec![(1440.0, 1330.0, 44.0, 48.0), (1385.0, 1430.0, 50.0, 30.0), (1310.0, 1510.0, 56.0, 19.0), (1225.0, 1552.0, 46.0, 11.0), (1180.0, 1566.0, 28.0, 7.0)]),
        // Black sand has washed into the cove between them.
        Flow { line: vec![(1306.0, 1424.0, 24.0, 4.0), (1282.0, 1424.0, 30.0, 2.2), (1246.0, 1424.0, 36.0, -0.4), (1190.0, 1424.0, 44.0, -5.0)], side: 16.0, ragged: 6.0, heaps: 0.0, bare: 0.0 },
        // What came down in the Slip, and as far out as the sea has spread it.
        Flow { line: vec![(2062.0, 850.0, 44.0, 44.0), (2062.0, 760.0, 70.0, 21.0), (2060.0, 700.0, 74.0, 11.0), (2058.0, 652.0, 50.0, 4.0)], side: 20.0, ragged: 14.0, heaps: 3.0, bare: RUBBLE },
        // It took the road with it. What is left of the line sags across the middle.
        Flow { line: vec![(2196.0, 720.0, 20.0, 35.0), (2150.0, 713.0, 24.0, 25.0), (2060.0, 716.0, 30.0, 18.0), (1984.0, 740.0, 26.0, 23.0), (1950.0, 754.0, 22.0, 30.0), (1918.0, 768.0, 16.0, 36.0)], side: 26.0, ragged: 6.0, heaps: 1.5, bare: RUBBLE },
        Flow { line: vec![(2226.0, 618.0, 20.0, 1.2), (2160.0, 580.0, 30.0, -0.7), (2058.0, 556.0, 34.0, -0.7), (1950.0, 610.0, 32.0, -0.7), (1872.0, 706.0, 20.0, 1.2)], side: 26.0, ragged: 6.0, heaps: 0.0, bare: 0.0 },
    ]
}

fn roads() -> Vec<RoadPlan> {
    let road = |name, kind, half_width, max_grade, through| RoadPlan { name, kind, half_width, max_grade, through };
    vec![
        road(WEST_ROAD, Surface::Gravel, 1.8, 0.14, vec![
            (1367.0, 2721.0), (1338.0, 2680.0), (1318.0, 2620.0), (1300.0, 2560.0), (1285.0, 2500.0),
            (1264.0, 2440.0), (1250.0, 2380.0), (1250.0, 2310.0), (1262.0, 2240.0), (1280.0, 2180.0),
            (1291.0, 2120.0), (1304.0, 2060.0), (1334.0, 2010.0), (1375.0, 1965.0), (1400.0, 1910.0),
            (1413.0, 1860.0), (1444.0, 1800.0), (1484.0, 1742.0), (1500.0, 1675.0), (1492.0, 1610.0),
            (1474.0, 1550.0), (1440.0, 1490.0), (1404.0, 1430.0), (1386.0, 1370.0), (1384.0, 1300.0),
            (1400.0, 1230.0), (1427.0, 1160.0), (1466.0, 1100.0), (1520.0, 1058.0), (1572.0, 1020.0),
            (1630.0, 985.0), (1690.0, 945.0), (1745.0, 905.0), (1800.0, 865.0), (1850.0, 825.0),
            (1890.0, 790.0), WEST_END,
        ]),
        road(BACK_ROAD, Surface::Gravel, 1.8, 0.14, vec![
            (2957.0, 908.0), (2926.0, 888.0), (2890.0, 868.0), (2856.0, 843.0), (2822.0, 806.0),
            (2782.0, 766.0), (2724.0, 728.0), (2655.0, 716.0), (2590.0, 716.0), (2525.0, 706.0),
            (2460.0, 712.0), (2395.0, 714.0), (2330.0, 706.0), (2262.0, 706.0), EAST_END,
        ]),
        road(BIGHT_TRACK, Surface::Dirt, 1.3, 0.24, vec![
            (1403.0, 1903.0), (1465.0, 1922.0), (1530.0, 1945.0), (1600.0, 1962.0), (1680.0, 1976.0),
            (1750.0, 1998.0), (1815.0, 2036.0), (1876.0, 2084.0), (1932.0, 2122.0), (1990.0, 2134.0),
            (2050.0, 2118.0), (2096.0, 2108.0), (2132.0, 2106.0), (2156.0, 2113.0), (2167.0, 2124.0), (2168.0, 2135.5),
        ]),
        // Room to stand and turn on the rim.
        road("Clinker Yard", Surface::Dirt, 4.0, 0.03, vec![(1534.0, 1290.5), RIM, (1548.0, 1292.0)]),
        // Round the back of the cone and up on to its rim. It is the long
        // way: anybody with the wheels for it goes straight up the cinders.
        road(CLINKER_TRACK, Surface::Dirt, 1.2, 0.24, vec![
            (1440.0, 1137.0), (1488.0, 1110.0), (1545.0, 1106.0), (1600.0, 1128.0), (1632.0, 1168.0),
            (1640.0, 1216.0), (1633.0, 1262.0), (1608.0, 1296.0), (1572.0, 1302.0), (1548.0, 1292.0),
        ]),
        // Down to the beach from either side of the Slip.
        road("Slip Brae", Surface::Dirt, 1.3, 0.3, vec![(2266.0, 706.0), (2236.0, 694.0), (2218.0, 670.0), (2226.0, 644.0), (2230.0, 624.0)]),
        road("Kelp Brae", Surface::Dirt, 1.3, 0.3, vec![(1878.0, 800.0), (1852.0, 788.0), (1842.0, 762.0), (1854.0, 734.0), (1868.0, 710.0), (1885.0, 684.0)]),
        road("Cove Brae", Surface::Dirt, 1.3, 0.26, vec![(1386.0, 1366.0), (1362.0, 1384.0), (1336.0, 1408.0), (1310.0, 1422.0), (1286.0, 1426.0), COVE]),
        road("Head Track", Surface::Dirt, 1.3, 0.2, vec![(1250.0, 2310.0), (1216.0, 2302.0), HEAD]),
    ]
}

pub(super) fn connect(layout: &mut Layout) {
    // The hollow the Slip left in the mountain.
    layout.vales.push(Vale { line: vec![(2046.0, 990.0, 205.0, 16.0), (2054.0, 930.0, 104.0, 44.0), (2062.0, 860.0, 40.0, 62.0), (2062.0, 760.0, 14.0, 84.0), (2058.0, 660.0, 0.0, 100.0)] });
    layout.flows.extend(flows());
    layout.cinders.push(Cinders { vent: VENT, rim: 42.0, top: 118.0, bowl: 27.0, gap: (Vec2::new(1448.0, 1300.0), 44.0) });
    layout.roads.extend(roads());
    let place = |name, at: (f32, f32), radius| Place { name, pos: at.into(), radius };
    layout.places.extend([
        place(WINDY_HEAD, HEAD, 14.0),
        place(LONG_BIGHT, (1406.0, 1890.0), 16.0),
        place(CLINKER_COVE, COVE, 16.0),
        place(CLINKER, RIM, 12.0),
        place(SLIP, EAST_END, 14.0),
    ]);
}

/// Benches, and what each looks at: the stacks, and over the lava to the sea.
pub(super) const SEATS: [(Vec2, Vec2); 2] = [(Vec2::new(1164.0, 2286.0), Vec2::new(1050.0, 2262.0)), (Vec2::new(1531.6, 1291.5), Vec2::new(1200.0, 1400.0))];

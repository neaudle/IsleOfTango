// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The east side of the volcano, over the Far Road. Ice sat in it for long
//! enough to leave the Pocket: a green hollow with a tarn, under the biggest wall
//! on the island. The ice in the valley below went deeper, so the Pocket hangs
//! over that, and from the road there is only a notch to say it is there.
//!
//! The Pocket Track goes up beside the step. Most of the way up, the Belt turns
//! off south round the mountain to the Kettle Track, easily and with nothing on
//! the outside. From the top the Shirt Tail runs down the north side to the Back
//! Road. The Buckle is the horn between the Pocket and the Belt, up a spine of turf that
//! only lugged tyres hold on. Behind it a gully goes up to a notch and over
//! into the Pocket, the short way. The step itself is a way down for the brave.

use crate::world::{Flow, Lake, Layout, Place, RoadPlan, Surface, Vale};
use glam::Vec2;

pub const POCKET: &str = "The Pocket";
pub const BUCKLE: &str = "The Buckle";
pub const POCKET_TRACK: &str = "Pocket Track";
pub const BELT: &str = "The Belt";
pub const SHIRT_TAIL: &str = "Shirt Tail";

const WATER: Vec2 = Vec2::new(2738.0, 1428.0);
const LEVEL: f32 = 160.0;
/// Far enough from the water that its cutting does not let that out.
const YARD: (f32, f32) = (2798.0, 1456.0);

/// Up the spine from the Buckle Brae to the top of the Buckle: x, z, half how wide, how high.
pub const SPINE: [(f32, f32, f32, f32); 8] = [
    (2735.0, 1768.0, 8.0, 157.0), (2743.0, 1742.0, 8.0, 167.0), (2747.0, 1710.0, 7.0, 179.5), (2750.0, 1675.0, 7.0, 193.5),
    (2752.0, 1640.0, 7.0, 207.5), (2753.0, 1605.0, 7.0, 221.5), (2752.0, 1570.0, 7.0, 235.0), (2745.0, 1538.0, 9.0, 245.0),
];
const TOP: Vec2 = Vec2::new(2745.0, 1538.0);

/// Up the gully behind it, over the notch between it and the mountain, and
/// down to the water: x, z.
pub const GULLY: [(f32, f32); 10] = [
    (2724.0, 1766.0), (2719.0, 1710.0), (2721.0, 1660.0), (2723.0, 1610.0), (2724.0, 1575.0),
    (2718.0, 1552.0), (2703.0, 1528.0), (2696.0, 1500.0), (2707.0, 1478.0), (2734.0, 1476.0),
];

/// Whether this is along the top of the spine or down the middle of the gully.
/// The wind keeps the one bare, and snow going down it the other.
pub(super) fn threads(p: Vec2) -> bool {
    let near = |a: Vec2, b: Vec2| {
        let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        p.distance(a + (b - a) * t) < 3.4
    };
    SPINE.windows(2).any(|w| near(Vec2::new(w[0].0, w[0].1), Vec2::new(w[1].0, w[1].1))) || GULLY.windows(2).any(|w| near(w[0].into(), w[1].into()))
}

/// Laid after the roads it joins, so that it meets them at grade.
pub(super) fn connect(layout: &mut Layout) {
    // The hollow. It rises a little to the lip, so that the water shows from
    // there, and then the mountain falls away in front of it.
    layout.vales.push(Vale { line: vec![(2738.0, 1424.0, 162.0, 42.0), (2766.0, 1438.0, 162.5, 42.0), (2806.0, 1464.0, 165.6, 27.0)] });
    // The gully. Without it the spine is only a shelf, and tips everybody off.
    layout.vales.push(Vale {
        line: vec![
            (2722.0, 1762.0, 152.0, 7.0), (2719.0, 1710.0, 164.5, 6.0), (2721.0, 1660.0, 178.5, 6.0), (2723.0, 1610.0, 192.5, 6.0),
            (2724.0, 1574.0, 203.0, 7.0), (2718.0, 1552.0, 204.0, 8.0), (2703.0, 1528.0, 195.0, 10.0), (2696.0, 1500.0, 183.0, 10.0), (2707.0, 1478.0, 172.0, 10.0), (2732.0, 1474.0, 164.0, 10.0),
        ],
    });
    layout.lakes.push(Lake { centre: WATER, r: 29.0, level: LEVEL, deep: 5.0 });
    layout.flows.push(Flow { line: SPINE.into(), side: 16.0, ragged: 2.0, heaps: 0.0, bare: 0.0 });
    let road = |name, kind, half_width, max_grade, through| RoadPlan { name, kind, half_width, max_grade, through };
    layout.roads.extend([
        // Room to turn a trailer, looking at the wall.
        road("Pocket Yard", Surface::Gravel, 4.4, 0.04, vec![(2806.0, 1464.0), YARD, (2792.0, 1448.0)]),
        road(POCKET_TRACK, Surface::Gravel, 1.7, 0.181, vec![
            (2914.0, 1530.0), (2902.0, 1564.0), (2884.0, 1608.0), (2861.0, 1650.0), (2834.0, 1663.0),
            (2820.0, 1637.0), (2828.0, 1586.0), (2828.0, 1540.0), (2820.0, 1500.0), (2806.0, 1464.0),
        ]),
        road(BELT, Surface::Dirt, 1.3, 0.22, vec![
            // A bank digs 32 m into whatever is beside it, and the spine is to be let be.
            // It leaves the track square on, or the one's bank would be in the other.
            (2828.0, 1540.0), (2812.0, 1543.0), (2804.0, 1562.0), (2801.0, 1588.0), (2798.0, 1616.0), (2794.0, 1648.0), (2790.0, 1684.0),
            (2786.0, 1722.0), (2780.0, 1756.0), (2766.0, 1786.0), (2744.0, 1812.0), (2722.0, 1834.0), (2706.0, 1849.0), (2690.0, 1862.0),
        ]),
        // To the foot of the spine and of the gully, and no further.
        road("Buckle Brae", Surface::Dirt, 1.2, 0.26, vec![(2706.0, 1849.0), (2711.0, 1828.0), (2720.0, 1800.0), (2726.0, 1780.0), (2734.0, 1768.0)]),
        road(SHIRT_TAIL, Surface::Dirt, 1.3, 0.3, vec![
            (2792.0, 1448.0), (2799.0, 1412.0), (2801.0, 1370.0), (2803.0, 1320.0), (2800.0, 1270.0), (2803.0, 1220.0),
            (2796.0, 1170.0), (2784.0, 1120.0), (2790.0, 1070.0), (2800.0, 1020.0), (2794.0, 970.0), (2784.0, 920.0),
            (2794.0, 870.0), (2812.0, 830.0), (2822.0, 806.0),
        ]),
    ]);
    let place = |name, pos, radius| Place { name, pos, radius };
    layout.places.extend([place(POCKET, YARD.into(), 14.0), place(BUCKLE, TOP, 12.0)]);
}

/// Benches, and what each looks at: over the water at the wall, and from the
/// Buckle down the whole valley to the far shore.
pub(super) const SEATS: [(Vec2, Vec2); 2] = [(Vec2::new(2789.0, 1455.0), Vec2::new(2600.0, 1420.0)), (Vec2::new(2748.0, 1534.0), Vec2::new(2960.0, 900.0))];

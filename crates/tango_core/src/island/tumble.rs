// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Tumble: half a mile of the great cliffs over the sound that has come
//! down into the sea (`world/slump.rs`). From the edge below the Rise Road
//! there are towers and a tarn to look down on, and no plain way to them.
//!
//! The Tumble Track goes in along the shore from Ocean Side, up the street
//! between the two rows of blocks and round the end of the highest into the
//! Lap, a green hollow with a tarn that shows from nowhere but above. Any
//! rover gets there. The Gangway is the other way out: a slice of the cliff
//! that never quite let go, straight up the wall to the Rise Road, on tyres
//! that hold. Anybody with the nerve can come down it. The Candle Track goes on
//! east through the wood to the beach, which is all there is under the Brink.

use crate::world::slump::{Block, Slump};
use crate::world::{Flow, Lake, Layout, Place, RoadPlan, Surface};
use glam::Vec2;

pub const LAP: &str = "The Lap";
pub const GANGWAY: &str = "The Gangway";
pub const TUMBLE_TRACK: &str = "Tumble Track";
pub const CANDLE_TRACK: &str = "Candle Track";

const GREEN: (f32, f32) = (2848.0, 4880.0);
const TARN: Lake = Lake { centre: Vec2::new(2908.0, 4887.0), r: 25.0, level: 37.0, deep: 4.0 };

/// Up the wall from the Lap: x, z, half how wide, how high. Easy enough to be
/// tempted by, with the steep of it two thirds of the way up.
pub const CLIMB: [(f32, f32, f32, f32); 9] = [
    (2850.0, 4886.0, 11.0, 38.5), (2834.0, 4862.0, 10.0, 43.0), (2800.0, 4838.0, 8.0, 55.0), (2740.0, 4812.0, 7.0, 74.0), (2682.0, 4801.0, 7.0, 94.0),
    (2625.0, 4798.0, 7.0, 120.0), (2580.0, 4780.0, 7.0, 142.0), (2558.0, 4748.0, 8.0, 151.0), (2562.0, 4716.0, 9.0, 156.0),
];

fn slump() -> Slump {
    let block = |back, crest: &[(f32, f32, f32)]| Block { crest: crest.into(), back };
    Slump {
        wall: vec![(2400.0, 4790.0), (2540.0, 4788.0), (2640.0, 4772.0), (2760.0, 4758.0), (2880.0, 4752.0), (3000.0, 4757.0), (3120.0, 4752.0), (3240.0, 4738.0), (3340.0, 4726.0), (3480.0, 4700.0)],
        shore: vec![(2330.0, 4884.0), (2420.0, 4912.0), (2490.0, 4958.0), (2560.0, 5030.0), (2650.0, 5110.0), (2750.0, 5150.0), (2840.0, 5160.0), (2920.0, 5128.0), (3000.0, 5158.0), (3110.0, 5176.0), (3220.0, 5140.0), (3310.0, 5060.0), (3380.0, 4975.0), (3460.0, 4900.0), (3580.0, 4830.0)],
        blocks: vec![
            // The one the Lap is behind, and the next along.
            block(0.33, &[(2730.0, 4984.0, 50.0), (2800.0, 4980.0, 66.0), (2900.0, 4990.0, 73.0), (2985.0, 4978.0, 60.0)]),
            block(0.36, &[(3092.0, 4936.0, 50.0), (3160.0, 4926.0, 66.0), (3250.0, 4906.0, 56.0)]),
            // The low one at the way in.
            block(0.3, &[(2516.0, 4940.0, 25.0), (2590.0, 4946.0, 37.0), (2650.0, 4958.0, 31.0)]),
            // The outer row, that has gone furthest.
            block(0.3, &[(2640.0, 5046.0, 30.0), (2710.0, 5074.0, 45.0), (2800.0, 5092.0, 38.0)]),
            block(0.3, &[(2900.0, 5082.0, 36.0), (2980.0, 5092.0, 48.0), (3060.0, 5104.0, 40.0)]),
            block(0.32, &[(3140.0, 5082.0, 52.0), (3210.0, 5050.0, 43.0), (3280.0, 4984.0, 28.0)]),
        ],
        ledge: CLIMB.into(),
        ends: (2530.0, 3370.0),
        fade: 110.0,
    }
}

/// What still stands of the wall between where the blocks came out of it.
fn towers() -> Vec<Flow> {
    let tower = |x: f32, z: f32, half: f32, top: f32| Flow { line: vec![(x, z, half, top), (x + half, z + half * 0.4, half * 0.7, top * 0.94)], side: 13.0, ragged: 4.0, heaps: 0.0, bare: 0.0 };
    vec![
        // The Candle, by itself at the end of the street.
        tower(3052.0, 5012.0, 5.0, 84.0),
        // A broken comb along the highest crest, and two on the next.
        tower(2832.0, 4986.0, 6.0, 92.0),
        tower(2868.0, 4992.0, 8.0, 108.0),
        tower(2906.0, 4994.0, 5.0, 95.0),
        tower(3150.0, 4932.0, 7.0, 96.0),
        tower(3184.0, 4926.0, 4.0, 82.0),
        // One that got as far as the sea.
        tower(2866.0, 5196.0, 7.0, 34.0),
        tower(2894.0, 5210.0, 4.0, 19.0),
    ]
}

pub(super) fn connect(layout: &mut Layout) {
    layout.slumps.push(slump());
    layout.lakes.push(TARN);
    layout.flows.extend(towers());
    layout.roads.push(RoadPlan {
        name: TUMBLE_TRACK,
        kind: Surface::Dirt,
        half_width: 1.35,
        max_grade: 0.2,
        through: vec![
            super::sound::SAND, (2344.0, 4868.0), (2400.0, 4868.0), (2460.0, 4880.0), (2520.0, 4892.0), (2580.0, 4898.0),
            (2640.0, 4906.0), (2684.0, 4936.0), (2692.0, 4984.0), (2716.0, 5026.0), (2772.0, 5046.0), (2840.0, 5046.0),
            (2904.0, 5042.0), (2966.0, 5044.0), (3018.0, 5030.0), (3034.0, 4990.0), (3034.0, 4944.0), (3018.0, 4906.0),
            // Behind the water, under the comb, to where the wall can be got at.
            (2984.0, 4896.0), (2950.0, 4914.0), (2912.0, 4927.0), (2876.0, 4920.0), (2856.0, 4902.0), GREEN,
        ],
    });
    // Through the wood behind the outer row, and down to the beach under the Brink.
    layout.roads.push(RoadPlan {
        name: CANDLE_TRACK,
        kind: Surface::Dirt,
        half_width: 1.15,
        max_grade: 0.24,
        through: vec![
            (3034.0, 4958.0), (3066.0, 4972.0), (3116.0, 4976.0), (3164.0, 4984.0), (3212.0, 4972.0), (3256.0, 4954.0),
            (3300.0, 4938.0), (3338.0, 4908.0), (3372.0, 4872.0),
        ],
    });
    let place = |name, at: (f32, f32), radius| Place { name, pos: at.into(), radius };
    let top = CLIMB[CLIMB.len() - 1];
    layout.places.extend([place(LAP, GREEN, 16.0), place(GANGWAY, (top.0, top.1), 14.0)]);
}

/// Whether this is up the middle of the Gangway, where nothing gets to stay.
pub(super) fn threads(p: Vec2) -> bool {
    CLIMB.windows(2).any(|w| {
        let (a, b) = (Vec2::new(w[0].0, w[0].1), Vec2::new(w[1].0, w[1].1));
        let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        p.distance(a + (b - a) * t) < 4.0
    })
}

/// Benches, and what each looks at: out to sea from the high road, a few steps
/// from where the ground stops and all of it shows, and over the tarn at the wall.
pub(super) const SEATS: [(Vec2, Vec2); 2] = [(Vec2::new(2850.0, 4742.5), Vec2::new(2900.0, 5000.0)), (Vec2::new(2860.0, 4887.0), Vec2::new(2960.0, 4880.0))];

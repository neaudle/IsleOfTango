// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::FINDS;
use crate::world::World;
use glam::{Vec2, Vec3Swizzles};

pub struct Site {
    pub name: &'static str,
    pub upgrades: &'static str,
    pickup_tag: &'static str,
    park: Vec2,
    pub road: &'static str,
    approach: Vec2,
    toward: Vec2,
}

impl Site {
    /// Use the original pickup site, even if the part has moved.
    pub fn at_pickup(&self) -> (Vec2, Vec2) {
        let pickup = FINDS
            .iter()
            .find(|find| find.tag == self.pickup_tag)
            .expect("upgrade site must have an authored pickup");
        (self.park, pickup.at)
    }

    /// Project the start of the final approach onto the road as laid on this island.
    pub fn on_road(&self, world: &World) -> Option<(Vec2, Vec2)> {
        // Road names can repeat on different parts of the island.
        let at = world
            .roads
            .iter()
            .filter(|road| road.name == self.road && road.takes_wheels())
            .flat_map(|road| road.pts.windows(2))
            .filter_map(|pair| {
                let start = pair[0].xz();
                let along = pair[1].xz() - start;
                let length_squared = along.length_squared();
                if length_squared == 0.0 {
                    return None;
                }
                let t = ((self.approach - start).dot(along) / length_squared).clamp(0.0, 1.0);
                Some(start + along * t)
            })
            .min_by(|a, b| {
                a.distance_squared(self.approach)
                    .total_cmp(&b.distance_squared(self.approach))
            })?;
        Some((at, self.toward))
    }
}

/// Final approaches to the caches in the island's stock. For the Button the
/// approach starts at the slip, where Button Brae ends at the water.
pub const SITES: &[Site] = &[
    Site {
        name: "Saltgrass Depot",
        upgrades: "Hard hat",
        pickup_tag: "hard-hat",
        park: Vec2::new(2596.0, 2372.0),
        road: "Depot Yard",
        approach: Vec2::new(2595.0, 2376.0),
        toward: Vec2::new(2596.0, 2372.0),
    },
    Site {
        name: "The Shoulder",
        upgrades: "Bush wheels",
        pickup_tag: "bush-wheel-a",
        park: Vec2::new(2939.0, 2279.0),
        road: "Shoulder Yard",
        approach: Vec2::new(2941.0, 2274.0),
        toward: Vec2::new(2941.0, 2274.0),
    },
    Site {
        name: "The Lid",
        upgrades: "Rally motor",
        pickup_tag: "rally-motor",
        park: Vec2::new(2186.0, 1213.0),
        // The Cornice ends where the off-road route over the snow saddles begins.
        road: "Cornice Track",
        approach: Vec2::new(2453.0, 1359.0),
        toward: Vec2::new(2455.0, 1356.0),
    },
    Site {
        name: "The Mantel",
        upgrades: "Frame, wheels and wings",
        pickup_tag: "ladder-frame",
        park: Vec2::new(2763.0, 2058.0),
        road: "Tarn Track",
        approach: Vec2::new(2772.0, 2038.0),
        toward: Vec2::new(2765.0, 2053.0),
    },
    Site {
        name: "Jetty Run-up",
        upgrades: "Wind-up motor",
        pickup_tag: "wind-up-motor",
        park: Vec2::new(2691.5, 2510.5),
        road: "Jetty",
        approach: Vec2::new(2642.0, 2512.0),
        toward: Vec2::new(2657.0, 2512.0),
    },
    Site {
        name: "Farside Strand",
        upgrades: "Sombrero",
        pickup_tag: "sombrero",
        park: Vec2::new(2994.0, 911.0),
        road: "Cove Road",
        approach: Vec2::new(2989.0, 911.0),
        toward: Vec2::new(2994.0, 911.0),
    },
    Site {
        name: "The Hook",
        upgrades: "Pulsejets",
        pickup_tag: "jet-a",
        park: Vec2::new(1458.0, 2938.0),
        road: "Hook Road",
        approach: Vec2::new(1462.0, 2936.0),
        toward: Vec2::new(1458.0, 2938.0),
    },
    Site {
        name: "The Fling",
        upgrades: "Spring legs",
        pickup_tag: "leg-a",
        park: Vec2::new(2470.0, 2319.0),
        road: "Loft Row",
        approach: Vec2::new(2479.5, 2322.4),
        toward: Vec2::new(2474.0, 2320.0),
    },
    Site {
        name: "The Gut",
        upgrades: "Spring leg",
        pickup_tag: "leg-c",
        park: Vec2::new(3100.0, 2933.0),
        road: "Bay Road",
        approach: Vec2::new(3101.0, 2933.0),
        toward: Vec2::new(3097.5, 2935.0),
    },
    Site {
        name: "The Nab",
        upgrades: "Floats",
        pickup_tag: "float-a",
        park: Vec2::new(3100.0, 3161.0),
        road: "Lookout Yard",
        approach: Vec2::new(3104.0, 3167.0),
        toward: Vec2::new(3100.0, 3161.0),
    },
    Site {
        name: "The Button",
        upgrades: "Paddle wheels and cap",
        pickup_tag: "paddle-a",
        park: Vec2::new(3007.0, 3083.0),
        road: "Button Brae",
        approach: Vec2::new(3065.0, 3042.0),
        toward: Vec2::new(3032.0, 3064.0),
    },
];

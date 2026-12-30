// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Saltgrass, the harbour village: three streets one above another up the
//! hill over the bay. The Quay runs along the water, the Bay Road crosses the
//! middle by the depot, and Loft Row looks down on all of it. The Jetty Brae
//! is the quick way from the depot to the water, and steps go straight up and
//! down between the streets for anybody on foot.
//!
//! Houses stand beside a street and are known by name. The people in them go
//! by the name too (`Home::named`), so a street can move and take its houses
//! and everybody's day with it.
//!
//! It takes somebody half an island hour to walk a hundred metres. Give a
//! household a house near whatever fills its day.

use super::VILLAGE;
use crate::world::{Hillside, Look, RoadPlan, Surface};
use glam::Vec2;

pub(super) const MAIN: &str = "Bay Road";
pub(super) const QUAY: &str = "The Quay";
pub(super) const LOFT: &str = "Loft Row";
const BRAE: &str = "Jetty Brae";
const QUAY_STEPS: &str = "Quay Steps";
const LOFT_STEPS: &str = "Loft Steps";
/// The three streets people live on, the pub's first.
pub(super) const STREETS: [&str; 3] = [MAIN, QUAY, LOFT];

pub(super) const FAR_HOUSE: &str = "Far House";

/// The level grass between the Quay and the beach.
pub(super) const GREEN: Vec2 = Vec2::new(2600.0, 2503.0);

/// The hill the village is built on, from the bed of the bay up to where the
/// mountain takes over. The shelves are where the streets go.
pub(super) fn hill() -> Hillside {
    Hillside {
        centre: VILLAGE + Vec2::new(0.0, 5.0),
        reach: 138.0,
        foot: 212.0,
        bow: 14.0,
        up: vec![
            (2600.0, -13.0),
            (2562.0, -7.5),
            (2546.0, -2.3),
            (2537.0, 0.9),
            (2524.0, 3.2),
            (2510.0, 4.6),
            (2478.0, 5.4),
            (2460.0, 9.5),
            (2436.0, 15.5),
            (2410.0, 21.3),
            (2398.0, 22.0),
            (2354.0, 22.8),
            (2336.0, 30.0),
            (2322.0, 34.6),
            (2310.0, 36.0),
            (2290.0, 43.5),
            (2262.0, 52.0),
            (2230.0, 60.0),
            (2180.0, 74.0),
        ],
    }
}

pub(super) fn roads() -> Vec<RoadPlan> {
    vec![
        // Along the water from one end of the village to the other, and up to
        // the Bay Road at both.
        RoadPlan {
            name: QUAY,
            kind: Surface::Asphalt,
            half_width: 2.2,
            max_grade: 0.15,
            through: vec![
                (2452.0, 2440.0),
                (2466.0, 2461.0),
                (2488.0, 2478.0),
                (2520.0, 2486.0),
                (2560.0, 2490.0),
                (2600.0, 2491.0),
                (2640.0, 2489.0),
                (2680.0, 2484.0),
                (2712.0, 2474.0),
                (2738.0, 2458.0),
                (2762.0, 2438.0),
            ],
        },
        // Down from the depot to the water in one long bend.
        RoadPlan {
            name: BRAE,
            kind: Surface::Gravel,
            half_width: 1.9,
            max_grade: 0.2,
            through: vec![(2622.0, 2402.0), (2630.0, 2412.0), (2644.0, 2422.0), (2656.0, 2438.0), (2657.0, 2456.0), (2648.0, 2473.0), (2629.0, 2491.0)],
        },
        // Along the hill above the depot, from the Saddle Road to the last house.
        RoadPlan {
            name: LOFT,
            kind: Surface::Gravel,
            half_width: 1.8,
            max_grade: 0.14,
            through: vec![(2700.0, 2332.0), (2678.0, 2320.0), (2650.0, 2313.0), (2620.0, 2314.0), (2590.0, 2318.0), (2560.0, 2316.0), (2530.0, 2314.0), (2506.0, 2316.0), (2487.0, 2322.0)],
        },
        steps(LOFT_STEPS, &[(2545.0, 2316.0), (2550.0, 2340.0), (2560.0, 2366.0), (2566.0, 2401.0)]),
        steps("Depot Steps", &[(2601.0, 2317.0), (2600.0, 2336.0), (2598.0, 2358.0)]),
        steps(QUAY_STEPS, &[(2566.0, 2403.0), (2570.0, 2430.0), (2567.0, 2458.0), (2570.0, 2490.0)]),
    ]
}

/// A footway straight up the hill, as steep as it comes.
fn steps(name: &'static str, through: &[(f32, f32)]) -> RoadPlan {
    RoadPlan { name, kind: Surface::Dirt, half_width: 0.8, max_grade: 0.55, through: through.to_vec() }
}

/// Which side of its street a house stands: above or below one that runs
/// along the hill, west or east of one that climbs it.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Side {
    Above,
    Below,
    West,
    East,
}

/// A piece of ground for a house: what it is called, the street, which side of
/// that and how far along it, which is the x of the front door on a street
/// along the hill and the z of it on one that climbs. The door is always to
/// the street.
pub(super) struct Lot {
    pub name: &'static str,
    pub street: &'static str,
    pub side: Side,
    pub along: f32,
}

impl Lot {
    /// How far a spot on the street is from this house's front door, along it.
    pub fn off(&self, p: Vec2) -> f32 {
        (if self.climbs() { p.y } else { p.x } - self.along).abs()
    }

    fn climbs(&self) -> bool {
        matches!(self.side, Side::West | Side::East)
    }

    /// From the street towards the house.
    pub fn out(&self, along: Vec2) -> Vec2 {
        let across = along.perp();
        let way = match self.side {
            Side::Above => Vec2::NEG_Y,
            Side::Below => Vec2::Y,
            Side::West => Vec2::NEG_X,
            Side::East => Vec2::X,
        };
        across * across.dot(way).signum()
    }
}

/// What there always is in the yard of a house, because whoever lives there
/// spends the day at it. The rest of a yard is anybody's guess.
pub(super) fn keeps(house: &str) -> &'static [Look] {
    match house {
        "Yard House" => &[Look::Leanto, Look::Woodpile],
        "Boat House" | "Dinghy House" => &[Look::Dinghy, Look::Woodpile],
        "Green Boat" => &[Look::Dinghy, Look::DryRack],
        "Pot House" => &[Look::Pots, Look::Woodpile],
        "Jetty Road" => &[Look::Pots, Look::DryRack, Look::Dinghy],
        "Smokehouse" | "Drying House" => &[Look::DryRack],
        "Washing House" | "Line House" => &[Look::Line, Look::Woodpile],
        "Long Yard" | "Window House" => &[Look::Line, Look::Woodpile, Look::Tank],
        "Glass House" => &[Look::Line],
        "Stove House" | "Red Steps" | "Rope House" => &[Look::Woodpile, Look::Tank],
        FAR_HOUSE => &[Look::DryRack, Look::Woodpile, Look::Dinghy],
        _ => &[],
    }
}

/// Every house in the village, street by street. A new one goes anywhere there
/// is room. Never give an old name to another house: people live by them.
pub(super) fn lots() -> Vec<Lot> {
    use Side::{Above, Below, East, West};
    let row = |street, side, houses: &[(f32, &'static str)]| houses.iter().map(|&(along, name)| Lot { name, street, side, along }).collect::<Vec<_>>();
    [
        // Whoever has to do with boats, and the children, who have to do with the green.
        row(
            QUAY,
            Above,
            &[
                (2498.0, "Pot House"),
                (2513.0, "Gull House"),
                (2528.0, "Boat House"),
                (2543.0, "Dinghy House"),
                (2585.0, "Line House"),
                (2600.0, "Washing House"),
                (2615.0, "Skiff House"),
                (2669.0, "Green Boat"),
                (2684.0, "Jetty Road"),
                (2700.0, "Tide House"),
            ],
        ),
        // One over another up the slope between, their doors on the steps and the brae.
        row(QUAY_STEPS, West, &[(2430.0, "Kittiwake House"), (2446.0, "Half Way"), (2462.0, "Limpet House")]),
        row(QUAY_STEPS, East, &[(2437.0, "Blue Door"), (2453.0, "Candle House"), (2469.0, "Low Gable")]),
        row(BRAE, West, &[(2428.0, "Bend House"), (2445.0, "Cart House"), (2463.0, "Slow House")]),
        row(BRAE, East, &[(2441.0, "Bramble House"), (2458.0, "Brae Foot")]),
        row(LOFT_STEPS, West, &[(2342.0, "Rope House"), (2358.0, "Thrift House"), (2374.0, "Steep House")]),
        row(LOFT_STEPS, East, &[(2345.0, "Marram House")]),
        row(MAIN, Above, &[(2492.0, "Stove House"), (2508.0, "Tin House"), (2524.0, "Slate House"), (2541.0, "Bench House"), (2616.0, "Yard House"), (2632.0, "Red Steps"), (2697.0, "Post House"), (2714.0, "Lamp House")]),
        row(MAIN, Below, &[(2500.0, "Kelp House"), (2516.0, "Cork House"), (2532.0, "Storm House"), (2548.0, "Salt House"), (2612.0, "Bay Corner"), (2664.0, "Last House"), (2680.0, "Hook House"), (2696.0, "Drying House")]),
        // Up out of the way of the carts, for the view and the radio.
        row(
            LOFT,
            Above,
            &[
                (2506.0, "Window House"),
                (2521.0, "Long Yard"),
                (2536.0, "Wren House"),
                (2553.0, "Sky House"),
                (2569.0, "Smokehouse"),
                (2585.0, "Swallow House"),
                (2617.0, "Top Step"),
                (2633.0, "Ptarmigan House"),
                (2649.0, "Cloud House"),
            ],
        ),
        row(LOFT, Below, &[(2514.0, "Lee House"), (2530.0, "Glass House"), (2573.0, "Heather House"), (2589.0, "Swift House"), (2613.0, "Barrel House"), (2628.0, "Tern House"), (2644.0, "Lark House")]),
        // Not in the village at all: by itself over the mountain, where the road ends.
        row(super::FAR_ROAD, East, &[(934.0, FAR_HOUSE)]),
    ]
    .into_iter()
    .flatten()
    .collect()
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The authored shape of the island: landforms, roads, named places and what
//! stands in the village. Everything else grows from this plan.
//!
//! Saltgrass is on its southern bay, with a loop of road up over the Shoulder
//! behind. From there the Far Road goes on through Wind Gap to a beach on the
//! other side, and a track climbs off it to the lake in the old volcano.
//! West of the village the Spill comes down off the volcano to the bay (`spill`).
//! West along the bay is the Lamp, an island at high water (`lamp`). East
//! along it, over a broken bridge, is the Nab (`nab`). Behind the eastern peak
//! the sea comes in at the Hush (`hush`), on the long way round to the far shore.
//! On the way there the road goes between ponds and dunes that the ice left (`teacups`).
//! North of that peak a wooded ravine comes down from a pass to the same road (`sleeve`).
//! Round the back of the volcano is the broken road across the lava (`lee`), and
//! between that and the Spill a mountain that ice made, with a pass over it (`latch`).
//! High on the volcano over the Far Road is a hollow with roads round it (`pocket`).
//! Below the Bay Road there is a swing (`swing`).
//! Under the Saddle Road there is grass with sheep on it, and a fold for them (`woolgather`).
//! Where Loft Row runs out there is something to throw things with (`fling`).
//! Above Loft Row there is a hot spring, and a bath for it to run to (`simmer`).
//! Over all that is a shelf in the hill, with a stream that falls off it (`mantel`).
//! On the beach by the Jetty somebody keeps a boat (`slip`).
//! Over the sound to the south is the other island (`sound`), and the few houses on it (`moor`).
//! Part of the cliffs on the ocean side of that has come down (`tumble`).
//! A wall of rock goes right across its moors, with small lakes on either side (`stitch`).
//! Above the Slap a track doubles back to a notch overlooking the sound (`comb`).
//! East of Rise Road the track round the Elbow links Bill Saddle to the Brink (`elbow`).

mod bellows;
mod bite;
mod choir;
mod collar;
mod cornice;
mod fan;
mod brambles;
mod bridle;
mod chimes;
mod comb;
mod curl;
mod clasp;
mod elbow;
pub mod fling;
mod gannet;
mod growth;
mod hush;
mod households;
pub mod lamp;
pub mod latch;
pub mod lee;
mod lots;
pub mod mantel;
mod mirror;
mod pales;
mod plumage;
mod concertina;
pub mod moor;
pub mod nab;
mod residents;
pub(crate) mod saltgrass;
pub mod simmer;
pub mod swing;
pub mod sleeve;
pub mod slip;
pub mod plans;
pub mod pocket;
pub mod sound;
pub mod spill;
pub mod stitch;
mod stock;
pub mod teacups;
pub mod tumble;
mod west;
mod whaleback;
pub mod woolgather;
pub(crate) use brambles::brambles;
pub use growth::{cover_in, wild};
pub use hush::{HUSH, STILE, THUMB};
pub use residents::*;

pub mod upgrade_sites;

use crate::cargo::{Item, ItemKind};
use lots::{House, clear_of_roads, streets};
pub use lots::{Lots, lots};
use crate::people::{Act, Build, Cut, Extra, Features, Hair, Kind, Marking, Resident, Spot, heading_to};
use crate::people::kickabout::{HALF, POST, Pitch, TALL};
use crate::world::halls::Hall;
use crate::world::{Bump, Crater, Finger, Lake, Layout, Look, Obstacle, Place, RoadPlan, Sign, Surface, Vale, World};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::PI;

/// Where the rover lives: the depot yard in the harbour village.
pub const START: Vec2 = Vec2::new(2596.0, 2372.0);
/// Heading the rover faces at the start, radians clockwise from north.
pub const START_HEADING: f32 = 2.6;
/// Where the trailer stands when nobody has it, and which way its bar points: past
/// the rover's nose, turned so that it only has to be driven by and backed up to.
pub const TRAILER: (Vec2, f32) = (Vec2::new(2600.4, 2375.2), 2.75);
/// Where the mast is that a lantern goes up before a gale (`weather::Weather::signal`).
pub const MAST: Vec2 = Vec2::new(2607.6, 2382.4);
pub const JETTY: &str = "Saltgrass Jetty";
const VILLAGE: Vec2 = Vec2::new(2600.0, 2400.0);
/// Where the one house on the far shore is, about.
const FAR_HOUSE: Vec2 = Vec2::new(2966.0, 932.0);

/// Something for the rover, waiting to be found.
struct Find {
    kind: ItemKind,
    tag: &'static str,
    at: Vec2,
    yaw: f32,
}

const WHEELS_AT: Vec2 = Vec2::new(2939.6, 2282.8);

const RIG: Vec2 = Vec2::new(1458.7, 2933.7);

/// Exhaust fans out behind the test rig and burns the turf away.
pub(crate) fn scorch(x: f32, z: f32) -> f32 {
    let dz = RIG.y - z;
    if !(-0.5..6.0).contains(&dz) { return 0.0; }
    let cross = (x - RIG.x + 0.365 * dz).abs();
    (1.0 - cross / (0.72 + 0.17 * dz)).max(0.0) * (1.5 - dz * 0.25).min(1.0)
}

/// Old wheel lines off the made roads. The same rut shapes set the surface
/// and the depth felt by the tyres. Leave firm ground around the bog.
pub(crate) fn wheel_marks(x: f32, z: f32) -> Option<(Surface, f32)> {
    let (surface, across, width) = if (2273.0..2282.0).contains(&z) && (x - 2944.0).abs() < 7.0 {
        let t = (z - 2273.0) / 9.0;
        (Surface::Mud, x - 2947.0 + 6.0 * t, 1.1 + 1.4 * (t * PI).sin())
    } else if (2657.0..2691.0).contains(&x) && (z - 2507.0).abs() < 9.0 {
        let t = (x - 2657.0) / 34.0;
        (Surface::Dirt, z - 2512.0 + 6.0 * t + 4.2 * (t * PI).sin(), 1.12)
    } else {
        return None;
    };
    let rut = (1.0 - (across.abs() - 0.61).abs() / 0.32).max(0.0);
    (across.abs() < width).then_some((surface, 0.065 * rut * rut))
}

const fn beside(site: Vec2) -> Vec2 {
    Vec2::new(site.x + 0.45, site.y + 0.35)
}

const FINDS: &[Find] = &[
    Find { kind: ItemKind::HardHat, tag: "hard-hat", at: Vec2::new(2592.6, 2369.6), yaw: 0.6 },
    Find { kind: ItemKind::BushWheel, tag: "bush-wheel-a", at: beside(WHEELS_AT), yaw: 0.4 },
    Find { kind: ItemKind::BushWheel, tag: "bush-wheel-b", at: Vec2::new(WHEELS_AT.x + 0.85, WHEELS_AT.y + 0.2), yaw: 1.3 },
    Find { kind: ItemKind::BushWheel, tag: "bush-wheel-c", at: Vec2::new(WHEELS_AT.x + 0.3, WHEELS_AT.y + 0.75), yaw: 2.2 },
    Find { kind: ItemKind::BushWheel, tag: "bush-wheel-d", at: Vec2::new(WHEELS_AT.x + 0.75, WHEELS_AT.y + 0.6), yaw: 0.1 },
    Find { kind: ItemKind::RallyMotor, tag: "rally-motor", at: beside(LID_AT), yaw: 0.9 },
    // On the shelf over the village, as far up as any rover can haul a load.
    Find { kind: ItemKind::RearDeck, tag: "rear-deck", at: Vec2::new(mantel::FRAME_AT.x - 0.2, mantel::FRAME_AT.y + 0.45), yaw: 0.5 },
    Find { kind: ItemKind::OpenPlatform, tag: "open-platform", at: Vec2::new(mantel::FRAME_AT.x + 0.15, mantel::FRAME_AT.y + 1.12), yaw: 0.5 },
    Find { kind: ItemKind::LadderFrame, tag: "ladder-frame", at: beside(mantel::FRAME_AT), yaw: 0.5 },
    Find { kind: ItemKind::RoadWheel, tag: "frame-wheel-a", at: Vec2::new(mantel::FRAME_AT.x + 0.95, mantel::FRAME_AT.y + 0.25), yaw: 0.2 },
    Find { kind: ItemKind::RoadWheel, tag: "frame-wheel-b", at: Vec2::new(mantel::FRAME_AT.x + 0.9, mantel::FRAME_AT.y + 0.6), yaw: 1.1 },
    Find { kind: ItemKind::SwivelWheel, tag: "swivel-a", at: Vec2::new(mantel::FRAME_AT.x - 0.8, mantel::FRAME_AT.y + 0.4), yaw: 0.5 },
    Find { kind: ItemKind::SwivelWheel, tag: "swivel-b", at: Vec2::new(mantel::FRAME_AT.x - 0.8, mantel::FRAME_AT.y + 0.85), yaw: 1.1 },
    // By the run up to the heap, for whoever wonders how to get further off it.
    Find { kind: ItemKind::Clockwork, tag: "wind-up-motor", at: beside(Vec2::new(2690.0, 2506.0)), yaw: 0.5 },
    Find { kind: ItemKind::Sombrero, tag: "sombrero", at: beside(Vec2::new(2998.0, 911.0)), yaw: 0.0 },
    // At the far end of the longest road there is, with nobody within earshot.
    Find { kind: ItemKind::PulseJet, tag: "jet-a", at: beside(west::JETS_AT), yaw: 0.35 },
    Find { kind: ItemKind::PulseJet, tag: "jet-b", at: Vec2::new(west::JETS_AT.x + 0.85, west::JETS_AT.y + 0.5), yaw: 0.6 },
    // Behind the Fling, which came by its spring from somewhere, and one more at the
    // near end of the bridge with a hole in it, where a pair of them goes straight over.
    Find { kind: ItemKind::SpringLeg, tag: "leg-a", at: Vec2::new(fling::MIDDLE.x - 5.5, fling::MIDDLE.y - 6.8), yaw: 0.5 },
    Find { kind: ItemKind::SpringLeg, tag: "leg-b", at: Vec2::new(fling::MIDDLE.x - 4.4, fling::MIDDLE.y - 7.6), yaw: 1.2 },
    Find { kind: ItemKind::SpringLeg, tag: "leg-c", at: Vec2::new(nab::BAY_ROAD_ENDS.0 - 4.5, nab::BAY_ROAD_ENDS.1 - 5.0), yaw: 0.9 },
    // Over the Gut, and what they are for: the rock that shows from there.
    Find { kind: ItemKind::Float, tag: "float-a", at: nab::FLOATS_AT, yaw: 0.5 },
    Find { kind: ItemKind::Float, tag: "float-b", at: Vec2::new(nab::FLOATS_AT.x + 0.35, nab::FLOATS_AT.y + 0.12), yaw: 0.35 },
    Find { kind: ItemKind::PaddleWheel, tag: "paddle-a", at: Vec2::new(nab::BUTTON_AT.x + 1.45, nab::BUTTON_AT.y + 0.45), yaw: 0.4 },
    Find { kind: ItemKind::PaddleWheel, tag: "paddle-b", at: Vec2::new(nab::BUTTON_AT.x + 1.95, nab::BUTTON_AT.y + 0.55), yaw: 0.65 },
    Find { kind: ItemKind::CaptainsCap, tag: "captains-cap", at: beside(nab::BUTTON_AT), yaw: 0.9 },
];

/// How high a bench's seat is off the ground, m.
pub(crate) const SEAT: f32 = 0.58;
/// The shoulder above the village that the Saddle Road climbs to, and the
/// road down the far side of it.
pub const SHOULDER: &str = "The Shoulder";
pub const WRACK_SANDS: &str = "Wrack Sands";
pub const SHOULDER_ROAD: &str = "Shoulder Road";
pub const WIND_GAP: &str = "Wind Gap";
pub const KETTLE_LAKE: &str = "The Kettle";
pub const LID: &str = "The Lid";
pub const FARSIDE: &str = "Farside Strand";
pub const WHALEBACK: &str = "Whaleback";
pub const FAR_ROAD: &str = "Far Road";
pub const KETTLE_TRACK: &str = "Kettle Track";
fn dome(x: f32, z: f32, r: f32, h: f32) -> Bump {
    Bump { x, z, r, h, cone: 0.0 }
}
fn cone(x: f32, z: f32, r: f32, h: f32) -> Bump {
    Bump { x, z, r, h, cone: 1.0 }
}
pub fn layout() -> Layout {
    let bumps = vec![
        // Lowland lobes that set the coast.
        dome(2300.0, 1900.0, 1500.0, 62.0),
        dome(3250.0, 2250.0, 1100.0, 58.0),
        dome(1500.0, 2550.0, 800.0, 52.0),
        dome(2900.0, 1100.0, 900.0, 50.0),
        // The harbour bay, open to the south, between two headlands.
        dome(2620.0, 2930.0, 640.0, -90.0),
        dome(3080.0, 2880.0, 300.0, 40.0),
        dome(2080.0, 2900.0, 330.0, 44.0),
        // The foot of the old volcano. The top of it is `kettle`.
        cone(2250.0, 1450.0, 1050.0, 520.0),
        // The eastern peak and the ridge out to the west point.
        cone(3350.0, 1850.0, 700.0, 310.0),
        cone(1650.0, 2250.0, 560.0, 190.0),
        // The bay on the far side, open to the north.
        dome(2990.0, 700.0, 330.0, -34.0),
    ];
    let mut layout = Layout {
        hills: [saltgrass::hill()].into_iter().chain(nab::hills()).chain(whaleback::hills()).chain(hush::hills()).collect(),
        craters: vec![kettle()],
        slabs: Vec::new(),
        vales: [far_vale()].into_iter().chain(hush::vales()).collect(),
        lakes: vec![
            Lake { centre: KETTLE, r: 128.0, level: BRIM, deep: 26.0 },
            Lake { centre: HALFWAY, r: 48.0, level: 98.0, deep: 5.0 },
        ]
        .into_iter()
        .chain(spill::lakes())
        .chain(hush::lakes())
        .collect(),
        clefts: Vec::new(),
        slumps: Vec::new(),
        flows: Vec::new(),
        cinders: Vec::new(),
        dunes: Vec::new(),
        dykes: Vec::new(),
        river: [spill::stream()].into_iter().chain(mantel::streams()).collect(),
        bumps: bumps.into_iter().chain(lamp::bumps()).chain(hush::bumps()).collect(),
        roads: roads().into_iter().chain(simmer::roads()).chain(fling::roads()).chain(slip::roads()).chain(saltgrass::roads()).chain(lamp::roads()).chain(spill::roads()).chain(nab::roads()).chain(whaleback::roads()).chain(hush::roads()).collect(),
        places: places().into_iter().chain(lamp::places()).chain(simmer::places()).chain(fling::places()).chain(swing::places()).chain(spill::places()).chain(nab::places()).chain(whaleback::places()).chain(hush::places()).collect(),
        heaps: vec![saltgrass::HEAP],
        kept: vec![(VILLAGE, 190.0), (FAR_HOUSE, 30.0), lamp::KEPT, moor::KEPT],
    };
    west::connect(&mut layout);
    lee::connect(&mut layout);
    latch::connect(&mut layout);
    pocket::connect(&mut layout);
    sound::connect(&mut layout);
    gannet::connect(&mut layout);
    stitch::connect(&mut layout);
    comb::connect(&mut layout);
    tumble::connect(&mut layout);
    teacups::connect(&mut layout);
    sleeve::connect(&mut layout);
    mantel::connect(&mut layout);
    bridle::connect(&mut layout);
    elbow::connect(&mut layout);
    clasp::connect(&mut layout);
    bellows::connect(&mut layout);
    chimes::connect(&mut layout);
    west::wick(&mut layout);
    curl::connect(&mut layout);
    bite::connect(&mut layout);
    choir::connect(&mut layout);
    collar::connect(&mut layout);
    cornice::connect(&mut layout);
    fan::connect(&mut layout);
    mirror::connect(&mut layout);
    pales::connect(&mut layout);
    plumage::connect(&mut layout);
    concertina::connect(&mut layout);
    woolgather::connect(&mut layout);
    layout
}

/// The highest ground there is, on the far side of the crater from the notch.
const LID_AT: Vec2 = Vec2::new(2190.0, 1213.0);
/// The middle of the crater, and how high the lake in it stands.
const KETTLE: Vec2 = Vec2::new(2230.0, 1470.0);
const BRIM: f32 = 330.0;
/// The middle of the tarn below the pass.
const HALFWAY: Vec2 = Vec2::new(2985.0, 1535.0);

/// The top of the old volcano fell in and filled up. One side of it is broken,
/// towards Saltgrass, so that from the harbour there is a notch against the
/// sky; the lake is behind that. From the notch the rim goes up clockwise, at
/// first over grit and then, past the snow line, over snow no steeper than
/// lugged tyres will climb and road tyres will not.
fn kettle() -> Crater {
    Crater {
        centre: KETTLE,
        floor: 132.0,
        level: BRIM + 0.5,
        rim: vec![
            (6.0, 411.0, 250.0),
            (19.0, 393.0, 247.0),
            (31.0, 390.0, 246.0),
            (47.0, 358.0, 243.0),
            (55.0, 356.0, 240.0),
            (65.0, BRIM + 3.0, 236.0),
            (74.0, BRIM + 3.0, 236.0),
            (84.0, 344.0, 238.0),
            (140.0, 393.0, 244.0),
            (190.0, 428.0, 252.0),
            (246.0, 467.0, 262.0),
            (262.0, 470.0, 262.0),
            (286.0, 445.0, 258.0),
            (302.0, 452.0, 254.0),
            (318.0, 433.0, 252.0),
            (334.0, 425.0, 252.0),
            (350.0, 404.0, 250.0),
        ],
        foot: 640.0,
    }
}

/// The valley down from the pass to the far shore, with a tarn at the head of it.
fn far_vale() -> Vale {
    Vale {
        line: vec![
            (2856.0, 1830.0, 113.0, 18.0),
            (2838.0, 1735.0, 118.0, 24.0),
            (2900.0, 1640.0, 111.0, 34.0),
            (2965.0, 1540.0, 99.0, 62.0),
            (2985.0, 1430.0, 91.0, 60.0),
            (2965.0, 1280.0, 67.0, 70.0),
            (2935.0, 1130.0, 40.0, 78.0),
            (2935.0, 980.0, 13.0, 90.0),
            (2958.0, 905.0, 3.4, 110.0),
            (2968.0, 850.0, 0.5, 120.0),
            (2980.0, 780.0, -6.0, 130.0),
        ],
    }
}

fn roads() -> Vec<RoadPlan> {
    vec![
        // The one well-kept road: around the bay, through the village.
        RoadPlan {
            name: "Bay Road",
            kind: Surface::Asphalt,
            half_width: 2.6,
            max_grade: 0.10,
            through: vec![
                nab::BAY_ROAD_ENDS,
                (3096.0, 2880.0),
                (3078.0, 2800.0),
                (2990.0, 2610.0),
                (2800.0, 2455.0),
                (2600.0, 2400.0),
                (2400.0, 2460.0),
                (2230.0, 2600.0),
                (2140.0, 2800.0),
            ],
        },
        // The depot yard, a patch of asphalt off the Bay Road.
        RoadPlan {
            name: "Depot Yard",
            kind: Surface::Asphalt,
            half_width: 7.0,
            max_grade: 0.03,
            // From the near edge of the road: any closer and its round end
            // comes out on the far side.
            through: vec![(2599.0, 2393.6), (2597.0, 2384.0), (2594.0, 2362.0)],
        },
        // A stone jetty out into the bay.
        RoadPlan {
            name: "Jetty",
            kind: Surface::Gravel,
            half_width: 2.2,
            max_grade: 0.16,
            through: vec![(2640.0, 2489.0), (2641.0, 2505.0), (2642.0, 2530.0), (2644.0, 2570.0)],
        },
        // The level ground on the shoulder. It comes before the Saddle Road, which
        // then meets it level instead of being banked up to it.
        RoadPlan {
            name: "Shoulder Yard",
            kind: Surface::Gravel,
            half_width: 6.0,
            max_grade: 0.03,
            through: vec![(2938.0, 2264.0), (2944.0, 2268.0), (2951.0, 2272.0)],
        },
        // Up to the shoulder, as far as the road goes.
        RoadPlan {
            name: "Saddle Road",
            kind: Surface::Gravel,
            half_width: 2.0,
            max_grade: 0.15,
            through: vec![
                (2640.0, 2408.0),
                (2700.0, 2332.0),
                (2762.0, 2308.0),
                (2828.0, 2302.0),
                (2885.0, 2284.0),
                (2934.0, 2262.0),
            ],
        },
        // The other way home from it: down over the grass to the Bay Road.
        RoadPlan {
            name: SHOULDER_ROAD,
            kind: Surface::Gravel,
            half_width: 1.9,
            max_grade: 0.13,
            through: vec![(2951.0, 2272.0), (2964.0, 2304.0), (2962.0, 2345.0), (2942.0, 2384.0), (2938.0, 2416.0), (2952.0, 2446.0), (2940.0, 2474.0), (2908.0, 2484.0), (2878.0, 2487.0), (2857.5, 2490.5)],
        },
        // Down off the Bay Road to the sands, trodden by one person.
        RoadPlan {
            name: "Wrack Track",
            kind: Surface::Dirt,
            half_width: 1.1,
            max_grade: 0.3,
            through: vec![(2923.7, 2542.4), (2913.0, 2546.0), (2903.5, 2551.5)],
        },
        // On from the Shoulder, over the gap between the mountains and down
        // the valley behind them to the far shore.
        RoadPlan {
            name: FAR_ROAD,
            kind: Surface::Gravel,
            half_width: 2.0,
            max_grade: 0.155,
            through: vec![
                (2944.0, 2266.0),
                (2927.0, 2215.0),
                (2906.0, 2140.0),
                (2900.0, 2060.0),
                (2886.0, 1980.0),
                (2866.0, 1900.0),
                (2848.0, 1810.0),
                (2838.0, 1730.0),
                (2866.0, 1660.0),
                (2902.0, 1600.0),
                (2914.0, 1530.0),
                (2930.0, 1460.0),
                (2982.0, 1408.0),
                (2996.0, 1356.0),
                (2955.0, 1310.0),
                (2909.0, 1270.0),
                (2916.0, 1215.0),
                (2970.0, 1180.0),
                (2982.0, 1125.0),
                (2934.0, 1085.0),
                (2889.0, 1040.0),
                (2896.0, 980.0),
                (2944.0, 940.0),
                (2960.0, 903.0),
            ],
        },
        // Round the mountain from the gap and in by the notch to the lake.
        RoadPlan {
            name: KETTLE_TRACK,
            kind: Surface::Dirt,
            half_width: 1.3,
            max_grade: 0.32,
            through: vec![
                (2846.0, 1800.0),
                (2790.0, 1816.0),
                (2740.0, 1838.0),
                (2690.0, 1862.0),
                (2640.0, 1884.0),
                (2590.0, 1908.0),
                (2545.0, 1920.0),
                (2505.0, 1925.0),
                (2465.0, 1926.0),
                (2428.0, 1921.0),
                (2402.0, 1906.0),
                (2395.0, 1884.0),
                (2411.0, 1865.0),
                (2446.0, 1858.0),
                (2481.0, 1850.0),
                (2502.0, 1828.0),
                (2492.0, 1800.0),
                (2460.0, 1784.0),
                (2422.0, 1770.0),
                (2385.0, 1757.0),
                (2350.0, 1745.0),
                (2318.0, 1720.0),
                (2298.0, 1680.0),
                (2284.0, 1640.0),
                (2278.0, 1612.0),
            ],
        },
        // Up the rim from the notch, as far as anybody has kept it clear of snow.
        RoadPlan {
            name: "Rim Track",
            kind: Surface::Dirt,
            half_width: 1.2,
            max_grade: 0.34,
            through: vec![(2307.0, 1699.0), (2275.0, 1706.0), (2230.0, 1712.0), (2185.0, 1708.0), (2135.0, 1694.0), (2090.0, 1669.0), (2053.0, 1640.0)],
        },
    ]
}

fn places() -> Vec<Place> {
    let place = |name, x: f32, z: f32, radius| Place { name, pos: Vec2::new(x, z), radius };
    vec![
        place("Saltgrass Depot", 2594.0, 2364.0, 9.0),
        place(JETTY, 2643.0, 2560.0, 9.0),
        place(SHOULDER, 2946.0, 2269.0, 9.0),
        place(WRACK_SANDS, 2908.0, 2558.0, 24.0),
        place(crate::otters::COVE, crate::otters::BEACH.x, crate::otters::BEACH.y, 9.0),
        place(WIND_GAP, 2836.0, 1742.0, 12.0),
        place(KETTLE_LAKE, 2278.0, 1612.0, 16.0),
        place(LID, LID_AT.x, LID_AT.y, 12.0),
        place(FARSIDE, 2962.0, 900.0, 22.0),
    ]
}

/// The building that can be driven into: the depot, a round-roofed tin hut
/// off the old airfield, with its door to the yard.
pub fn halls(world: &World) -> Vec<Hall> {
    vec![Hall::new(world, Vec2::new(2586.9, 2366.2), 1.706, Vec2::new(4.6, 5.8))]
}

/// Where the bench somebody works at in a hall is, in its own frame.
fn bench_in(hall: &Hall) -> Vec2 {
    Vec2::new(1.15 - hall.half.x, -1.4)
}

/// Houses, sheds and other solid things, stood on the finished ground.
pub fn furnish(world: &World, lots: Lots) -> Vec<Obstacle> {
    let mut out: Vec<Obstacle> = lots.houses.iter().flat_map(|h| h.stood(world)).collect();
    out.extend(world.plots.halls.iter().flat_map(Hall::boxes));
    let mut stand = |look, x: f32, z: f32, half: Vec3, yaw: f32, tint: u8| {
        // Sit each box on its lowest corner's ground so nothing floats.
        let (s, c) = yaw.sin_cos();
        let mut low = f32::MAX;
        let mut high = f32::MIN;
        for (dx, dz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (0.0, 0.0)] {
            let (lx, lz) = (dx * half.x, dz * half.z);
            let h = world.height(x + c * lx + s * lz, z - s * lx + c * lz);
            low = low.min(h);
            high = high.max(h);
        }
        let top = high + half.y * 2.0;
        let bottom = low - 0.6;
        out.push(Obstacle {
            building: None,
            look,
            centre: Vec3::new(x, (top + bottom) * 0.5, z),
            half: Vec3::new(half.x, (top - bottom) * 0.5, half.z),
            yaw,
            tint,
        });
    };
    // The bench in the workshop.
    for hall in &world.plots.halls {
        let p = hall.out(bench_in(hall));
        stand(Look::Workbench, p.x, p.y, Vec3::new(0.4, 0.43, 1.7), hall.yaw, 0);
    }
    let clear_of_roads = |c: Vec2, reach: f32| clear_of_roads(world, c, reach);
    let Lots { houses, names, taken: plots } = lots;
    // What is built on round a house: a lean-to, the oil tank and the
    // woodpile. Each stands close in against its own walls, clear of the
    // door, the roads and the neighbours. Loose items are in `stock`.
    for House { centre, half, yaw, kind, .. } in houses.into_iter().filter(|h| h.yard) {
        let pick = |salt: u32| world.scatter(centre.x as i32, centre.y as i32, 300 + salt);
        let (s, c) = yaw.sin_cos();
        let at = |lx: f32, lz: f32| centre + Vec2::new(c * lx + s * lz, -s * lx + c * lz);
        let free = |spot: Vec2, reach: f32| {
            clear_of_roads(spot, reach + 0.6)
                && world.ground(spot.x, spot.y).water.is_none()
                && world.slope_at(spot.x, spot.y) < 0.35
                && plots.iter().all(|(c, r)| *c == centre || c.distance(spot) > r + reach + 0.4)
        };
        let keeps = names.iter().find(|n| n.0 == centre).map_or(&[][..], |n| if moor::keeps(n.1).is_empty() { saltgrass::keeps(n.1) } else { moor::keeps(n.1) });
        let side = if pick(1) < 0.5 { -1.0 } else { 1.0 };
        let (hx, hz) = (half.x, half.y);
        // Look, spot in the house's own frame, half size, chance.
        // A house modelled inside and out has its lean-to where it shuts out no window,
        // on whichever side has room for one.
        let leanto = match kind {
            None => Some((Vec2::new(side * (hx + 1.15), -hz * 0.25), hz * 0.62)),
            Some(kind) => {
                let layout = kind.layout();
                [side, -side].into_iter().find_map(|s| layout.lean_to(s, 1.15)).map(|(at, deep)| (at - layout.middle(), deep))
            }
        };
        let (lean, deep) = leanto.unwrap_or((Vec2::new(side * (hx + 1.15), -hz * 0.25), hz * 0.62));
        let side = lean.x.signum();
        let yard = [
            (Look::Leanto, lean.x, lean.y, Vec3::new(1.15, 1.0, deep), if leanto.is_some() { 0.5 } else { -1.0 }),
            (Look::Tank, -hx * 0.42, -(hz + 0.6), Vec3::new(0.85, 0.62, 0.42), 0.62),
            (Look::Woodpile, -side * (hx + 0.42), -hz * 0.2, Vec3::new(0.32, 0.5, 1.2), 0.5),
        ];
        for (k, (look, lx, lz, size, chance)) in yard.into_iter().enumerate() {
            let spot = at(lx, lz);
            if (pick(20 + k as u32) > chance && !keeps.contains(&look)) || !free(spot, size.x.max(size.z)) {
                continue;
            }
            // A lean-to remembers which side its house is on.
            let tint = if look == Look::Leanto { (side > 0.0) as u8 } else { (pick(40 + k as u32) * 255.0) as u8 };
            stand(look, spot.x, spot.y, size, yaw, tint);
        }
    }
    // Lamps on poles down the village streets, one side then the other.
    for street in streets(world) {
        let (mut since, mut n) = (20.0, 0);
        for pair in street.pts.windows(2) {
            let (a, b) = (pair[0].xz(), pair[1].xz());
            since += a.distance(b);
            if a.distance(VILLAGE) > 175.0 || since < 44.0 {
                continue;
            }
            let along = (b - a).normalize_or_zero();
            let side = if n % 2 == 0 { 1.0 } else { -1.0 };
            let spot = a + Vec2::new(-along.y, along.x) * side * (street.half_width + 1.7);
            if world.off_road(spot.x, spot.y, 1.2) && world.ground(spot.x, spot.y).water.is_none() && plots.iter().all(|(c, r)| c.distance(spot) > r + 0.5) {
                // Its arm reaches out over the road.
                let over = -Vec2::new(-along.y, along.x) * side;
                stand(Look::StreetLamp, spot.x, spot.y, Vec3::new(0.08, 2.3, 0.08), over.x.atan2(over.y), 0);
                since = 0.0;
                n += 1;
            }
        }
    }
    // The jetty: a lamp and two bollards at its head, and timber piles round
    // the stone where boats come alongside.
    if let Some(jetty) = world.roads.iter().find(|r| r.name == "Jetty") {
        let end = jetty.pts[jetty.pts.len() - 1].xz();
        let along = (end - jetty.pts[jetty.pts.len() - 6].xz()).normalize_or_zero();
        let across = Vec2::new(-along.y, along.x);
        let yaw = heading_to(along);
        // How far it is from a spot on the jetty to the edge of the water, going one way.
        let shore = |from: Vec2, dir: Vec2| (1..160).map(|k| k as f32 * 0.25).find(|d| {
            let g = world.ground(from.x + dir.x * d, from.y + dir.y * d);
            g.water.is_some_and(|w| w - g.height > 0.15)
        });
        for side in [-1.0, 1.0] {
            let post = end + along * 2.4 + across * side * 2.6;
            stand(Look::Bollard, post.x, post.y, Vec3::new(0.13, 0.28, 0.13), yaw, 0);
            // Piles down both faces of the last stretch.
            for k in 0..9 {
                let from = end - along * (k as f32 * 3.2 - 4.0);
                if let Some(d) = shore(from, across * side) {
                    let p = from + across * side * (d - 0.15);
                    stand(Look::Pile, p.x, p.y, Vec3::new(0.14, 0.75, 0.14), yaw + k as f32, k as u8);
                }
            }
        }
        let lamp = end + along * 1.2 - across * 3.4;
        stand(Look::StreetLamp, lamp.x, lamp.y, Vec3::new(0.08, 2.3, 0.08), across.x.atan2(across.y), 0);
    }
    if !world.places.is_empty() {
        stand(Look::Mast, MAST.x, MAST.y, Vec3::new(0.1, 3.6, 0.1), -2.45, 0);
    }
    // Remains of the work that brought the spares here. Use the same solid
    // footprints as other roadside furniture. Leave room for the arm and trailer.
    use crate::world::Equipment::*;
    for (gear, x, z, yaw) in [
        (Jack, 2942.6, 2281.8, 0.6),
        (Timbers, 2766.3, 2049.2, -0.7),
        (Sledge, 2183.3, 1211.9, 1.84),
        (Cans, 2187.3, 1215.7, -0.3),
        (TestRig, RIG.x, RIG.y, 0.35),
        (Cradle, 2997.2, 3084.6, -0.6),
        (LifeRing, 3092.2, 3159.6, 0.85),
        (Springs, 2471.9, 2317.4, -0.25),
        (Springs, 3095.3, 2933.0, 0.9),
        (Winch, 2685.3, 2503.1, 0.26),
        (Timbers, 2666.3, 2509.6, -0.33),
        (Timbers, 2589.0, 2370.8, 1.4),
        (Cradle, 3002.0, 909.0, 1.1),
    ] {
        stand(Look::Equipment(gear), x, z, gear.size() * 0.5, yaw, 0);
    }
    for (look, at, half, yaw, tint) in lamp::things(world).into_iter().chain(nab::things()).chain(simmer::things()) {
        stand(look, at.x, at.y, half, yaw, tint);
    }
    // A bench wherever a road was worth driving for what there is to see: over
    // the bay, down the valley, across the lake and out to sea.
    for (seat, view) in [
        (Vec2::new(2936.6, 2272.6), Vec2::new(2700.0, 2560.0)),
        (Vec2::new(2843.5, 1722.0), Vec2::new(2985.0, 1480.0)),
        (Vec2::new(2270.0, 1609.0), KETTLE),
        (Vec2::new(2950.0, 893.0), Vec2::new(2990.0, 600.0)),
    ]
    .into_iter()
    .chain(saltgrass::SEATS)
    .chain(spill::SEATS)
    .chain(hush::SEATS)
    .chain(teacups::SEATS)
    .chain(sleeve::SEATS)
    .chain(lee::SEATS)
    .chain(latch::SEATS)
    .chain(pocket::SEATS)
    .chain(mantel::SEATS)
    .chain(sound::SEATS)
    .chain(tumble::SEATS)
    .chain(stitch::SEATS)
    .chain([concertina::SEAT, plumage::SEAT, pales::SEAT, mirror::SEAT, cornice::SEAT, collar::SEAT, fan::SEAT, choir::SEAT, bite::SEAT, west::SEAT, comb::SEAT, curl::SEAT, elbow::SEAT, clasp::SEAT, bellows::SEAT, chimes::SEAT])
    {
        stand(Look::Bench, seat.x, seat.y, Vec3::new(1.05, 0.5 * SEAT, 0.21), (view - seat).x.atan2((view - seat).y), 1);
    }
    // Marker poles down the gravel roads, one side then the other, so the
    // way still shows in fog and under snow.
    for road in world.roads.iter().filter(|r| r.kind == Surface::Gravel && r.name != "Jetty" && !r.name.ends_with("Yard")) {
        for (n, i) in (6..road.pts.len() - 1).step_by(14).enumerate() {
            let (a, b) = (road.pts[i].xz(), road.pts[i + 1].xz());
            let along = (b - a).normalize_or_zero();
            let side = if n % 2 == 0 { 1.0 } else { -1.0 };
            let at = a + Vec2::new(-along.y, along.x) * side * (road.half_width + 1.5);
            if world.off_road(at.x, at.y, 1.1) && !world.settled(at) && world.ground(at.x, at.y).water.is_none() {
                stand(Look::Post, at.x, at.y, Vec3::new(0.04, 0.6, 0.04), heading_to(along), (n % 2) as u8);
            }
        }
    }
    let facing = |d: Vec2| d.x.atan2(d.y);
    for pitch in pitches(world) {
        for (end, side) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
            let at = pitch.at(Vec2::new(end * HALF.x, side * (POST + 0.05)));
            stand(Look::GoalPost, at.x, at.y, Vec3::new(0.05, TALL * 0.5, 0.05), facing(-pitch.along * end), (end > 0.0) as u8);
        }
    }
    out.extend(nab::built(world));
    out.extend(simmer::built(world));
    out.extend(swing::built(world));
    out.extend(fling::built(world));
    out.extend(woolgather::built(world));
    out.extend(slip::built(world));
    out.extend(plans::built(world));
    out.extend(culverts(world));
    out
}

/// The stones round both mouths of every pipe that goes under a road.
fn culverts(world: &World) -> Vec<Obstacle> {
    let mouth = |water: Vec3, out: Vec2| {
        // At the very end of the channel, with its back in the bank.
        let at = water.xz() - out * 1.3;
        Obstacle { building: None, look: Look::Culvert, centre: Vec3::new(at.x, water.y + 0.25, at.y), half: Vec3::new(1.25, 0.85, 0.2), yaw: out.x.atan2(out.y), tint: 0 }
    };
    let both = |(from, to): (Vec3, Vec3)| {
        let way = (to.xz() - from.xz()).normalize();
        [mouth(from, -way), mouth(to, way)]
    };
    world.river.pipes().flat_map(both).collect()
}

/// The village: what it is called and where the middle of it is.
pub fn village() -> (&'static str, Vec2) {
    ("Saltgrass", VILLAGE)
}

/// Where football is played: on the green below the houses, beside the
/// jetty road, and between the houses at Hagg End.
pub fn pitches(world: &World) -> Vec<Pitch> {
    if world.place_named(JETTY).is_none() {
        return Vec::new();
    }
    vec![Pitch { ball: "saltgrass-ball", centre: saltgrass::GREEN, along: Vec2::X }, moor::pitch()]
}

/// One of up to six places round the middle of a pitch, to stand until there
/// are enough for a game (`people::kickabout`).
pub(crate) fn kick_off(pitch: &Pitch, place: usize) -> Spot {
    let at = pitch.at(Vec2::from_angle((place as f32 + 0.5) * PI / 3.0) * 2.4);
    Spot { at, face: heading_to(pitch.centre - at), act: Act::Football }
}

/// Whether a spot is clear of everything already standing, by `room` metres.
pub(crate) fn clear_of_things(world: &World, at: Vec2, room: f32) -> bool {
    world.obstacles_near(at.x, at.y).all(|o| {
        let q = o.to_local(Vec3::new(at.x, o.centre.y, at.y)).abs();
        q.x > o.half.x + room || q.z > o.half.z + room
    })
}

/// The signposts at the junctions, and the posts they stand on. Each board
/// is worked out from the roads as built: which way the route sets off, and
/// how far it is.
pub fn signs(world: &World) -> (Vec<Sign>, Vec<Obstacle>) {
    let wanted: Vec<(f32, f32, &[&str])> = vec![
        (2611.0, 2392.0, &[JETTY, SHOULDER, WRACK_SANDS, nab::GUT]),
        (2646.0, 2399.0, &[SHOULDER, JETTY]),
        // Where Loft Row leaves the Saddle Road.
        (2696.0, 2326.0, &[fling::FLING, simmer::SIMMER, SHOULDER, "Saltgrass Depot"]),
        // Where the track to the sheepfold leaves it.
        (2848.0, 2301.0, &[woolgather::WOOLGATHER, SHOULDER, "Saltgrass Depot"]),
        // Where the Saddle Road meets the shoulder, and the foot of the Shoulder Road.
        (2938.0, 2256.0, &["Saltgrass Depot", WRACK_SANDS]),
        // Where the Far Road leaves it, and where the Kettle Track leaves that.
        (2950.0, 2262.0, &[WIND_GAP, KETTLE_LAKE, FARSIDE, STILE]),
        (2850.0, 1796.0, &[KETTLE_LAKE, FARSIDE, SHOULDER]),
        // Off the Far Road to the Pocket, half way up, and where the other two ways up to it leave.
        (2918.0, 1534.0, &[pocket::POCKET, FARSIDE, WIND_GAP]),
        (2822.0, 1535.0, &[pocket::POCKET, KETTLE_LAKE, "Saltgrass Depot"]),
        (2690.0, 1858.0, &[pocket::POCKET, KETTLE_LAKE, WIND_GAP]),
        (2285.0, 1616.0, &[cornice::CORNICE, WIND_GAP]),
        (2826.0, 802.0, &[pocket::POCKET, lee::SLIP, FARSIDE]),
        (2726.0, 735.0, &[bridle::LAKE, lee::SLIP, FARSIDE]),
        (2954.0, 906.0, &[whaleback::COVE, WIND_GAP]),
        (2948.0, 2380.0, &[choir::CHOIR, SHOULDER, WRACK_SANDS]),
        (3153.0, 2751.0, &[choir::CHOIR, nab::GUT, teacups::TEACUPS]),
        // Both ends of the Hush Road, and where the Stile Track comes down to it.
        (3082.0, 2793.0, &[HUSH, "Saltgrass Depot", nab::GUT]),
        // Off the Long Bank to either side, and where the Wriggle comes out on the Stile Track.
        (3344.0, 2642.0, &[teacups::TEACUPS, HUSH, "Saltgrass Depot"]),
        (3398.0, 2600.0, &[teacups::MARRAM, HUSH, "Saltgrass Depot"]),
        (3050.0, 2234.0, &[teacups::TEACUPS, STILE, SHOULDER]),
        (3326.0, 2058.0, &[teacups::COLD_SHOULDER, STILE, SHOULDER]),
        (3692.0, 2212.0, &[HUSH, STILE, "Saltgrass Depot"]),
        (3720.0, 2136.0, &[chimes::CHIMES, HUSH, STILE]),
        (3596.0, 2338.0, &[chimes::CHIMES, HUSH, "Saltgrass Depot"]),
        (3200.0, 918.0, &[HUSH, whaleback::COVE, FARSIDE]),
        (2977.0, 1174.0, &[clasp::POOL, FARSIDE, WIND_GAP]),
        (3218.0, 1220.0, &[clasp::POOL, sleeve::CUFF, sleeve::PLUNGE]),
        // Either end of the way through the Sleeve, and where the Hem joins it.
        (3230.0, 1118.0, &[sleeve::PLUNGE, sleeve::YOKE, whaleback::COVE, HUSH]),
        (2996.0, 1396.0, &[sleeve::ELBOW, WIND_GAP, FARSIDE]),
        (3412.0, 1336.0, &[sleeve::SEAM_TOP, sleeve::CUFF, HUSH]),
        (3156.0, 1456.0, &[sleeve::BUTTON, sleeve::PLUNGE, sleeve::CUFF, FARSIDE]),
        (3118.0, 1734.0, &[collar::COLLAR, sleeve::BUTTON, WIND_GAP]),
        (3288.0, 1987.0, &[collar::COLLAR, STILE]),
        (2866.0, 1888.0, &[sleeve::YOKE, sleeve::BUTTON, WIND_GAP, SHOULDER]),
        (2858.0, 2484.0, &[SHOULDER, "Saltgrass Depot", WRACK_SANDS, nab::GUT]),
        // At the foot of the Natter Track, and where the High Mantel leaves for the Kettle Track.
        (2899.0, 2272.0, &[mantel::NATTER, mantel::MANTEL, SHOULDER, "Saltgrass Depot"]),
        (2801.0, 2010.0, &[mantel::MANTEL, mantel::NATTER, KETTLE_LAKE]),
        // The west end of the village, where the road leaves for the headland.
        (2440.0, 2434.0, &[lamp::LAMP, mirror::MIRROR, spill::SPILL_POOL, "Saltgrass Depot"]),
        (2223., 2243., &[mirror::MIRROR, spill::THE_WARM, spill::SPILL_POOL]),
        // Where the Spill Track leaves the Bay Road.
        (2146.0, 2770.0, &[spill::SPILL_POOL, "Saltgrass Depot", lamp::LAMP]),
        // Where the Hook Road leaves for the west, and both ends of the Brow Track.
        (2047.0, 2997.0, &[west::HOOK, lamp::LAMP, "Saltgrass Depot"]),
        // Up the west side: off the Brow Track, at Long Bight, at the foot of the
        // Clinker, and at the far end of the Back Road.
        (1363.0, 2717.0, &[lee::LONG_BIGHT, lee::WINDY_HEAD, west::BROW, west::HOOK]),
        (1333.0, 2686.0, &[bite::BITE, lee::WINDY_HEAD, west::HOOK]),
        (1258.0, 2436.0, &[bite::BAR, lee::WINDY_HEAD, west::BROW]),
        (1495., 1678., &[concertina::FOLD, KETTLE_LAKE, lee::CLINKER_COVE, lee::LONG_BIGHT]),
        (1399.0, 1898.0, &[plumage::BAY, spill::THE_WARM, lee::CLINKER_COVE, lee::WINDY_HEAD]),
        (1164., 1931., &[plumage::PLUME, lee::WINDY_HEAD, lee::CLINKER_COVE]),
        (1173., 2297., &[plumage::BAY, west::BROW]),
        (1436.0, 1143.0, &[lee::CLINKER, lee::CLINKER_COVE, lee::LONG_BIGHT]),
        (2951.0, 901.0, &[lee::SLIP, KETTLE_LAKE]),
        (2102.0, 2636.0, &[west::BROW, spill::SPILL_POOL, "Saltgrass Depot"]),
        (1892.0, 2672.0, &[west::WICK, west::BROW, spill::SPILL_POOL]),
        (1408.0, 2821.0, &[west::HOOK, lamp::LAMP, west::BROW]),
        // Both ends of the way over the western mountain, and the water in the middle.
        (1621.0, 2656.0, &[latch::SAUCER, latch::LATCH, west::BROW, spill::SPILL_POOL]),
        (1636.0, 2482.0, &[latch::LATCH, west::BROW]),
        (1915.0, 2110.0, &[latch::SQUEEZE, spill::THE_WARM, lee::LONG_BIGHT]),
        (1596.0, 1966.0, &[latch::LATCH, latch::SAUCER, spill::THE_WARM, lee::LONG_BIGHT]),
        // Over the sound: at the landing, and where the other roads leave the lagoon.
        (2952.0, 3612.0, &[sound::BRINK, sound::SLAP, sound::GANNET_END]),
        (2741.0, 3726.0, &[sound::PALES, sound::LANDING, sound::SLAP]),
        (2303.0, 3593.0, &[pales::CREST, pales::FORD, sound::LANDING]),
        (2046.0, 3886.0, &[pales::FORD, sound::LANDING, sound::GANNET_END]),
        (2656.0, 3794.0, &[sound::CROOK, sound::LANDING, sound::SLAP]),
        (2866.0, 4692.0, &[sound::CROOK, sound::BRINK, sound::LANDING]),
        (3136.0, 3956.0, &[elbow::ELBOW, sound::LANDING, sound::BRINK]),
        (3426.0, 4516.0, &[elbow::ELBOW, sound::BRINK, sound::LANDING]),
        (2606.0, 4566.0, &[comb::COMB, sound::BRINK, sound::LANDING]),
        (2574.0, 4397.0, &[bellows::PASS, comb::COMB, sound::LANDING]),
        (2938.0, 4257.0, &[bellows::PASS, sound::CROOK, sound::LANDING]),
        (2556.0, 3812.0, &[sound::BRINK, sound::SLAP, sound::LANDING]),
        (2474.0, 3827.0, &[fan::FAN, sound::LANDING, sound::SLAP]),
        (2439.0, 4060.0, &[fan::FAN, sound::BRINK, sound::LANDING]),
        (2236.0, 3890.0, &[sound::SLAP, sound::OCEAN_SIDE, sound::GANNET_END, sound::LANDING]),
        (2006.0, 3901.0, &[curl::CURL, sound::LANDING, sound::GANNET_END]),
        (2216.0, 3986.0, &[curl::CURL, sound::SLAP, sound::LANDING]),
        (1648.0, 4220.0, &[gannet::ROOST, sound::LANDING]),
        // Both ends of the Peat Road.
        (1850.0, 3972.0, &[stitch::GLASSES, stitch::STITCH, gannet::ROOST, sound::GANNET_END]),
        (1928.0, 4584.0, &[stitch::STITCH, stitch::GLASSES, gannet::ROOST, sound::GANNET_END]),
        // Where the Slap Track comes out on the sand.
        (2308.0, 4870.0, &[tumble::LAP, sound::SLAP]),
    ];
    let mut signs = Vec::new();
    let mut posts = Vec::new();
    for (x, z, names) in wanted.into_iter() {
        // The nearest bit of verge: off the carriageway, clear of walls.
        let near = Vec2::new(x, z);
        let mut spot = None;
        'search: for ring in 0..40 {
            for k in 0..16 {
                let a = k as f32 / 16.0 * std::f32::consts::TAU;
                let at = near + Vec2::new(a.cos(), a.sin()) * ring as f32 * 0.5;
                // Room for the boards to swing clear of any wall.
                let walled = world.obstacles.iter().any(|o| {
                    let q = o.to_local(Vec3::new(at.x, o.centre.y, at.y)).abs();
                    q.x < o.half.x + 3.0 && q.z < o.half.z + 3.0
                });
                if world.off_road(at.x, at.y, 1.0) && !walled && world.ground(at.x, at.y).water.is_none() {
                    spot = Some(at);
                    break 'search;
                }
            }
        }
        let Some(pos) = spot else {
            continue;
        };
        let mut fingers = Vec::new();
        for name in names {
            let Some(place) = world.place_named(name) else {
                continue;
            };
            let route = world.route(pos, world.places[place].pos);
            let metres: f32 = route.windows(2).map(|w| w[0].distance(w[1])).sum();
            // Point the way the road goes once it has left the junction.
            let mut gone = 0.0;
            let mut ahead = *route.last().unwrap_or(&pos);
            for w in route.windows(2) {
                gone += w[0].distance(w[1]);
                if gone > 40.0 {
                    ahead = w[1];
                    break;
                }
            }
            if metres < 30.0 || ahead.distance(pos) < 5.0 {
                continue;
            }
            fingers.push(Finger { place, heading: heading_to(ahead - pos), metres, kind: world.ground(ahead.x, ahead.y).surface });
        }
        let ground = world.height(pos.x, pos.y);
        let half = Vec3::new(0.06, 1.35, 0.06);
        posts.push(Obstacle { building: None, look: Look::Signpost, centre: Vec3::new(pos.x, ground + half.y - 0.3, pos.y), half, yaw: 0.0, tint: signs.len() as u8 });
        signs.push(Sign { pos, fingers });
    }
    (signs, posts)
}

/// The loose things the island starts with, each where somebody left it
/// (`island/stock/`). Each has a tag of its own (`tagged`).
pub fn stock(world: &World) -> Vec<Item> {
    let start = Vec3::new(START.x, world.height(START.x, START.y), START.y);
    stock::things(world).into_iter().chain(crate::rover::parts::own(start)).collect()
}

/// A thing of this kind lying on the ground at `(x, z)`, turned `yaw`.
fn on(world: &World, kind: ItemKind, x: f32, z: f32, yaw: f32) -> Item {
    Item::on_ground(kind, world, x, z, yaw)
}

/// Where in a list of things the one with this tag is.
pub fn tagged(items: &[Item], tag: &str) -> Option<usize> {
    items.iter().position(|i| i.tag == tag)
}

/// Just outside the front door of the house that is called this.
fn door_of(world: &World, name: &str) -> Vec2 {
    world.plot_named(name).map_or(START, |p| p.out(Vec2::new(0.0, p.half.y + 0.9)))
}

fn build(kind: Kind, height: f32, bulk: f32, tail: f32, lids: f32, colours: [u32; 6], extra: Extra) -> Build {
    let [fur, pale, paws, hair, top, legs] = colours;
    Build { kind, height, bulk, tail, lids, fur, pale, paws, hair, top, legs, cut: Cut::Jumper, trim: pale, extra, face: Features { iris: 0x8a5a2c, marking: Marking::Plain, mark: hair, hair: Hair::Bare, rest: 0.1, wry: 0.0, fang: false } }
}

/// Who lives here.
/// People with a part of their own to play are a file each under
/// `island/residents/`, the rest of the neighbours a file to a house under
/// `island/households/`.
pub fn people(world: &World) -> Vec<Resident> {
    let mut all = residents::residents(world);
    all.extend(households::everybody(world));
    all.extend(moor::people(world));
    for p in &mut all {
        p.house = crate::homes::house_at(world, p.door);
    }
    all
}

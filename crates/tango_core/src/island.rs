// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The authored shape of the island: landforms, roads, named places and what
//! stands in the village. Everything else grows from this plan.
//!
//! Saltgrass is on its southern bay, with a loop of road up over the Shoulder
//! behind. From there the Far Road goes on through Wind Gap to a beach on the
//! other side, and a track climbs off it to the lake in the old volcano.
//! West along the bay is the Lamp, an island at high water (`lamp`).

mod growth;
mod households;
pub mod lamp;
mod lots;
mod residents;
mod saltgrass;
mod stock;
pub use growth::{cover_in, wild};
pub use residents::*;

use crate::cargo::{Item, ItemKind};
use lots::{House, clear_of_roads, streets};
pub use lots::{Lots, lots};
use crate::people::{Act, Build, Cut, Extra, Features, Hair, Kind, Marking, Resident, Spot, heading_to, taproom};
use crate::people::kickabout::{HALF, POST, Pitch, TALL};
use crate::world::halls::Hall;
use crate::world::{Bump, Crater, Finger, Lake, Layout, Look, Obstacle, Place, PlaceKind, RoadPlan, Sign, Surface, Vale, World};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::PI;

/// Where the rover lives: the depot yard in the harbour village.
pub const START: Vec2 = Vec2::new(2596.0, 2372.0);
/// Heading the rover faces at the start, radians clockwise from north.
pub const START_HEADING: f32 = 2.6;
pub const JETTY: &str = "Saltgrass Jetty";
const VILLAGE: Vec2 = Vec2::new(2600.0, 2400.0);
/// The corner of the depot yard where people pass the time.
const CORNER: Vec2 = Vec2::new(2605.8, 2378.87);
/// Where the one house on the far shore is, about.
const FAR_HOUSE: Vec2 = Vec2::new(2966.0, 932.0);
/// Whereabouts the evening fire is.
const FIRE: Vec2 = Vec2::new(2612.0, 2372.0);

/// The pub's front step, as a stop in somebody's day: they go in from it.
fn inn_step(world: &World) -> Option<Spot> {
    let ob = &world.obstacles[taproom::find(world)?];
    let out = ob.dir_to_world(Vec3::Z).xz();
    Some(Spot { at: ob.centre.xz() + out * (ob.half.z + 0.9), face: heading_to(-out), act: Act::Drink })
}

/// Something for the rover, waiting to be found.
struct Find {
    kind: ItemKind,
    tag: &'static str,
    at: Vec2,
    yaw: f32,
    /// It lies under a pennant on a whip, to be seen from a long way below.
    pennant: bool,
}

impl Find {
    /// Where it lies: beside the foot of its pennant.
    fn lies(&self) -> Vec2 {
        self.at + if self.pennant { Vec2::new(0.45, 0.35) } else { Vec2::ZERO }
    }
}

/// The tyres lie by the road. The motor is on top of the island, at the end
/// of snow that wants those tyres: `feel way` with points along the rim says
/// which parts arrive (see `kettle`). The sombrero is just a long way off.
const FINDS: [Find; 5] = [
    Find { kind: ItemKind::HardHat, tag: "hard-hat", at: Vec2::new(2592.6, 2369.6), yaw: 0.6, pennant: false },
    Find { kind: ItemKind::BushTyres, tag: "bush-tyres", at: Vec2::new(2941.6, 2276.8), yaw: 0.4, pennant: true },
    Find { kind: ItemKind::LongSprings, tag: "long-springs", at: Vec2::new(2904.5, 2556.0), yaw: 1.2, pennant: true },
    Find { kind: ItemKind::RallyMotor, tag: "rally-motor", at: LID_AT, yaw: 0.9, pennant: true },
    Find { kind: ItemKind::Sombrero, tag: "sombrero", at: Vec2::new(2998.0, 911.0), yaw: 0.0, pennant: true },
];

/// How far from an evening fire's barrel the benches stand, m.
pub(crate) const HEARTH: f32 = 1.8;
/// The shoulder above the village that the Saddle Road climbs to, and the
/// road down the far side of it.
pub const SHOULDER: &str = "The Shoulder";
pub const WRACK_SANDS: &str = "Wrack Sands";
pub const SHOULDER_ROAD: &str = "Shoulder Road";
pub const WIND_GAP: &str = "Wind Gap";
pub const KETTLE_LAKE: &str = "The Kettle";
pub const LID: &str = "The Lid";
pub const FARSIDE: &str = "Farside Strand";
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
    Layout {
        hills: vec![saltgrass::hill()],
        craters: vec![kettle()],
        vales: vec![far_vale()],
        lakes: vec![
            Lake { centre: KETTLE, r: 128.0, level: BRIM, deep: 26.0 },
            Lake { centre: HALFWAY, r: 48.0, level: 98.0, deep: 5.0 },
        ],
        bumps: bumps.into_iter().chain(lamp::bumps()).collect(),
        roads: roads().into_iter().chain(saltgrass::roads()).chain(lamp::roads()).collect(),
        places: places().into_iter().chain(lamp::places()).collect(),
        kept: vec![(VILLAGE, 190.0), (FAR_HOUSE, 30.0), lamp::KEPT],
    }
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
            (8.0, 455.0, 250.0),
            (24.0, 428.0, 247.0),
            (40.0, 441.0, 246.0),
            (54.0, 396.0, 240.0),
            (65.0, BRIM + 3.0, 236.0),
            (74.0, BRIM + 3.0, 236.0),
            (84.0, 344.0, 238.0),
            (140.0, 393.0, 244.0),
            (190.0, 428.0, 252.0),
            (246.0, 467.0, 262.0),
            (262.0, 470.0, 262.0),
            (286.0, 447.0, 258.0),
            (302.0, 460.0, 254.0),
            (318.0, 431.0, 252.0),
            (334.0, 470.0, 252.0),
            (350.0, 440.0, 250.0),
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
                (3100.0, 2960.0),
                (3080.0, 2800.0),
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
    let place = |name, kind, x: f32, z: f32, radius, note| Place {
        name,
        kind,
        pos: Vec2::new(x, z),
        radius,
        note,
        charger: false,
    };
    vec![
        Place {
            name: "Saltgrass Depot",
            kind: PlaceKind::Depot,
            pos: Vec2::new(2594.0, 2364.0),
            radius: 9.0,
            note: "Home. The yard charger works if you park close. Behind the shed are logs, humps and banks to try the rover on before the hills do. The Bay Road runs both ways round the water. The Jetty Brae drops from it to the Quay, and the Saddle Road climbs to the Shoulder.",
            charger: true,
        },
        place(
            JETTY,
            PlaceKind::Shore,
            2643.0,
            2560.0,
            9.0,
            "The end of the stone jetty. From here the whole village fits in one look, roofs, washing and all.",
        ),
        place(
            SHOULDER,
            PlaceKind::Lookout,
            2946.0,
            2269.0,
            9.0,
            "A bench on the shoulder above the bay, with all of Saltgrass laid out below. The Saddle Road gives out here, and the Shoulder Road runs down the other side to the Bay Road.",
        ),
        place(
            WRACK_SANDS,
            PlaceKind::Shore,
            2908.0,
            2558.0,
            24.0,
            "A pocket of black sand below the Bay Road, where the tide sets down whatever it is tired of carrying.",
        ),
        Place {
            name: crate::otters::COVE,
            kind: PlaceKind::Shore,
            pos: crate::otters::BEACH,
            radius: 9.0,
            note: "The crook of the bay, where the swell gives up and the kelp lies flat. Sea otters raft here, wound up in the weed so they do not drift off asleep. They do not care for noise or hurry. Stand still a while and see who comes to look at you.",
            charger: false,
        },
        place(
            WIND_GAP,
            PlaceKind::Lookout,
            2836.0,
            1742.0,
            12.0,
            "The one low place between the mountains, and the wind knows it. Behind you is the bay. Ahead the road goes down past a tarn and a wood to a sea you cannot see from Saltgrass.",
        ),
        place(
            KETTLE_LAKE,
            PlaceKind::Shore,
            2278.0,
            1612.0,
            16.0,
            "The old mountain fell in and filled with rain and rock flour. The Rim Track goes up from the notch to the snow. Road tyres have never got further than that.",
        ),
        place(LID, PlaceKind::Lookout, LID_AT.x, LID_AT.y, 12.0, "The top of the island. Both shores at once, and the lake straight down."),
        place(
            FARSIDE,
            PlaceKind::Shore,
            2962.0,
            900.0,
            22.0,
            "Black sand looking north at nothing but weather. One house, one light, and whatever came in on the last tide.",
        ),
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

/// In front of the workbench in the depot, facing it.
fn at_bench(world: &World, along: f32) -> Option<Spot> {
    let hall = world.plots.halls.first()?;
    let bench = bench_in(hall);
    let at = hall.out(bench + Vec2::new(0.85, along));
    Some(Spot { at, face: heading_to(hall.out(bench + Vec2::new(0.0, along)) - at), act: Act::Sort })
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
            look,
            centre: Vec3::new(x, (top + bottom) * 0.5, z),
            half: Vec3::new(half.x, (top - bottom) * 0.5, half.z),
            yaw,
            tint,
        });
    };
    // What is in the workshop, and the charger post beside its yard.
    for hall in &world.plots.halls {
        let mut put = |look, at: Vec2, half: Vec3, tint| {
            let p = hall.out(at);
            stand(look, p.x, p.y, half, hall.yaw, tint);
        };
        put(Look::Workbench, bench_in(hall), Vec3::new(0.4, 0.43, 1.7), 0);
        let (x, z) = (hall.half.x, -hall.half.y);
        put(Look::Barrel, Vec2::new(x - 1.2, z + 1.1), Vec3::new(0.3, 0.45, 0.3), 1);
        put(Look::Barrel, Vec2::new(x - 1.9, z + 0.75), Vec3::new(0.3, 0.45, 0.3), 40);
    }
    stand(Look::Charger, 2590.6, 2358.0, Vec3::new(0.22, 0.6, 0.22), 0.13, 0);
    stand(Look::Crate, 2589.5, 2374.5, Vec3::new(0.45, 0.4, 0.6), 0.5, 1);
    stand(Look::Crate, 2589.2, 2376.2, Vec3::new(0.4, 0.3, 0.4), 1.1, 2);
    let clear_of_roads = |c: Vec2, reach: f32| clear_of_roads(world, c, reach);
    let Lots { houses, names, taken: mut plots } = lots;
    let mut afloat: Vec<Obstacle> = Vec::new();
    // A fire barrel for the evening, on the nearest level bit of green
    // to where people work, and two benches round it open to the street.
    if !streets(world).is_empty() {
        let level = (0..60 * 16).map(|k| FIRE + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 16.0) * (k / 16) as f32 * 0.5).find(|&c| {
            clear_of_roads(c, 2.6)
                && world.slope_at(c.x, c.y) < 0.14
                && world.ground(c.x, c.y).water.is_none()
                && CORNER.distance(c) > 5.0
                && plots.iter().all(|(p, r)| p.distance(c) > r + 3.1)
        });
        let c = level.expect("level ground near the depot");
        plots.push((c, 3.0));
        let road = world.roads.iter().flat_map(|r| &r.pts).map(|p| p.xz()).min_by(|a, b| a.distance(c).total_cmp(&b.distance(c))).unwrap_or(c + Vec2::Y);
        // The open corner, between local +x and +z, looks at the road.
        let open = road - c;
        let yaw = open.x.atan2(open.y) - std::f32::consts::FRAC_PI_4;
        let (s, k) = yaw.sin_cos();
        let at = |x: f32, z: f32| c + Vec2::new(k * x + s * z, -s * x + k * z);
        stand(Look::Brazier, c.x, c.y, Vec3::new(0.29, 0.4, 0.29), yaw, 0);
        for (spot, turn) in [(at(0.0, -HEARTH), 0.0), (at(-HEARTH, 0.0), std::f32::consts::FRAC_PI_2)] {
            stand(Look::Bench, spot.x, spot.y, Vec3::new(1.05, 0.5 * crate::people::SEAT, 0.21), yaw + turn, 1);
        }
    }
    // What gathers round a house that is lived in or was: a lean-to, the
    // oil tank, firewood, washing, and by the harbour the gear of the
    // fishing. Each stands close in against its own walls, clear of the
    // door, the roads and the neighbours.
    // Tove's boat gear, on the green.
    plots.push((residents::tove::TOOL_BOX, 6.0));
    for House { centre, half, yaw, harbour, .. } in houses.into_iter().filter(|h| h.yard) {
        let pick = |salt: u32| world.scatter(centre.x as i32, centre.y as i32, 300 + salt);
        let (s, c) = yaw.sin_cos();
        let at = |lx: f32, lz: f32| centre + Vec2::new(c * lx + s * lz, -s * lx + c * lz);
        let free = |spot: Vec2, reach: f32| {
            clear_of_roads(spot, reach + 0.6)
                && world.ground(spot.x, spot.y).water.is_none()
                && world.slope_at(spot.x, spot.y) < 0.35
                && plots.iter().all(|(c, r)| *c == centre || c.distance(spot) > r + reach + 0.4)
        };
        let keeps = names.iter().find(|n| n.0 == centre).map_or(&[][..], |n| saltgrass::keeps(n.1));
        let side = if pick(1) < 0.5 { -1.0 } else { 1.0 };
        let (hx, hz) = (half.x, half.y);
        // The yard things each house might have: look, spot in the house's
        // own frame, half size, turn, chance.
        let mut yard: Vec<(Look, f32, f32, Vec3, f32, f32)> = vec![
            (Look::Leanto, side * (hx + 1.15), -hz * 0.25, Vec3::new(1.15, 1.0, hz * 0.62), 0.0, 0.5),
            (Look::Tank, -hx * 0.42, -(hz + 0.6), Vec3::new(0.85, 0.62, 0.42), 0.0, 0.62),
            (Look::Woodpile, -side * (hx + 0.42), -hz * 0.2, Vec3::new(0.32, 0.5, 1.2), 0.0, 0.5),
            (Look::Barrel, -side * (hx + 0.42), hz - 0.35, Vec3::new(0.3, 0.45, 0.3), 0.0, 0.45),
            (Look::Line, side * hx * 0.2, -(hz + 3.4), Vec3::new(2.0, 0.95, 0.06), (pick(9) - 0.5) * 0.5, 0.42),
        ];
        if harbour {
            yard.push((Look::Pots, side * (hx + 0.2), hz + 1.6, Vec3::new(0.62, 0.5, 0.62), pick(10) * 1.5, 0.38));
            yard.push((Look::DryRack, -side * (hx + 2.6), -hz * 0.4, Vec3::new(0.25, 0.95, 1.3), (pick(11) - 0.5) * 0.4, 0.3));
            yard.push((Look::Dinghy, -side * (hx + 1.9), hz * 0.9, Vec3::new(0.62, 0.3, 1.45), (pick(12) - 0.5) * 1.2, 0.26));
        }
        for (k, (look, lx, lz, size, turn, chance)) in yard.into_iter().enumerate() {
            let spot = at(lx, lz);
            if (pick(20 + k as u32) > chance && !keeps.contains(&look)) || !free(spot, size.x.max(size.z)) {
                continue;
            }
            // A lean-to remembers which side its house is on.
            let tint = if look == Look::Leanto { (side > 0.0) as u8 } else { (pick(40 + k as u32) * 255.0) as u8 };
            stand(look, spot.x, spot.y, size, yaw + turn, tint);
            // And past the end of the firewood, what it is split on: in line
            // with it, or there is no way through by the drying rack.
            let block = at(-side * (hx + 0.5), lz - 1.75);
            if look == Look::Woodpile && free(block, 0.3) {
                stand(Look::Block, block.x, block.y, Vec3::new(0.2, 0.21, 0.2), yaw, tint);
            }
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
    // The jetty: a lamp and two bollards at its head, timber piles round
    // the stone where boats come alongside, pots stacked out of the way
    // and a couple of boats lying off on their moorings.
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
            // A boat a few metres off each face, bow to the weather.
            let from = end - along * (5.0 + side * 6.0);
            if let Some(d) = shore(from, across * side) {
                // Far enough off that low water does not sit it on the bottom.
                let deep = |d: &f32| {
                    let p = from + across * side * d;
                    world.height(p.x, p.y) < -(crate::tide::RANGE + 0.7)
                };
                let d = (0..80).map(|k| d + 4.5 + k as f32 * 0.25).find(deep).unwrap_or(d + 4.5);
                let p = from + across * side * d;
                afloat.push(Obstacle { look: Look::Boat, centre: Vec3::new(p.x, 0.12, p.y), half: Vec3::new(0.85, 0.42, 2.5), yaw: yaw + 0.5 * side + 0.2, tint: (side > 0.0) as u8 });
            }
        }
        let lamp = end + along * 1.2 - across * 3.4;
        stand(Look::StreetLamp, lamp.x, lamp.y, Vec3::new(0.08, 2.3, 0.08), across.x.atan2(across.y), 0);
        let pots = end - along * 9.0 - across * 4.6;
        stand(Look::Pots, pots.x, pots.y, Vec3::new(0.62, 0.5, 0.62), yaw + 0.4, 7);
        let more = end - along * 10.6 - across * 4.9;
        stand(Look::Pots, more.x, more.y, Vec3::new(0.62, 0.32, 0.62), yaw - 0.3, 3);
    }
    stand(Look::JettyCharger, 2646.9, 2567.0, Vec3::new(0.22, 0.6, 0.22), 0.06, 0);
    let gear = residents::tove::TOOL_BOX;
    stand(Look::Crate, gear.x, gear.y, Vec3::new(0.3, 0.3, 0.3), 0.4, 2);
    for find in FINDS.iter().filter(|f| f.pennant) {
        stand(Look::Pennant, find.at.x, find.at.y, Vec3::new(0.02, 1.7, 0.02), find.yaw, 0);
    }
    for (look, at, half, yaw, tint) in lamp::things(world) {
        stand(look, at.x, at.y, half, yaw, tint);
    }
    // A bench wherever a road was worth driving for what there is to see: over
    // the bay, down the valley, across the lake and out to sea.
    for (seat, view) in [
        (Vec2::new(2936.6, 2272.6), Vec2::new(2700.0, 2560.0)),
        (Vec2::new(2843.5, 1722.0), Vec2::new(2985.0, 1480.0)),
        (Vec2::new(2270.0, 1609.0), KETTLE),
        (Vec2::new(2950.0, 893.0), Vec2::new(2990.0, 600.0)),
    ] {
        stand(Look::Bench, seat.x, seat.y, Vec3::new(1.05, 0.5 * crate::people::SEAT, 0.21), (view - seat).x.atan2((view - seat).y), 1);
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
    // Cabbages, by the road above the steep end of the village: on the
    // nearest bit of verge to that with room for a table and a customer.
    if !streets(world).is_empty() {
        let level = (0..40 * 16).map(|k| STALL + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 16.0) * (k / 16) as f32 * 0.5).find(|&c| {
            clear_of_roads(c, 0.9)
                && world.slope_at(c.x, c.y) < 0.16
                && world.ground(c.x, c.y).water.is_none()
                && plots.iter().all(|(p, r)| p.distance(c) > r + 1.7)
        });
        let c = level.expect("level ground for a stall");
        let road = world.roads.iter().flat_map(|r| &r.pts).map(|p| p.xz()).min_by(|a, b| a.distance(c).total_cmp(&b.distance(c))).unwrap_or(c + Vec2::Y);
        stand(Look::Stall, c.x, c.y, Vec3::new(0.72, 0.4, 0.3), facing(road - c), 0);
    }
    out.extend(afloat);
    // The frame of a roof over the benches at the fire, waiting for its boards.
    let roof = out.iter().find(|o| o.look == Look::Brazier).map(crate::works::frame);
    out.extend(roof.into_iter().flatten());
    out
}

/// About where the vegetable stall goes.
const STALL: Vec2 = Vec2::new(2557.0, 2396.0);

fn stall(world: &World) -> Option<&Obstacle> {
    world.obstacles.iter().find(|o| o.look == Look::Stall)
}

/// The middle of a cabbage in one of the four places on a stall.
fn stall_place(world: &World, slot: usize) -> Option<Vec3> {
    let ob = stall(world)?;
    let r = ItemKind::Cabbage.build().0.y;
    Some(ob.centre + ob.dir_to_world(Vec3::new(-0.45 + 0.3 * slot as f32, 0.0, 0.06)) + Vec3::Y * (ob.half.y + r))
}

/// In front of a stall by the cabbage in this place, with elbow room for
/// whoever is there already.
fn stall_front(world: &World, slot: usize) -> Option<Spot> {
    let ob = stall(world)?;
    let out = ob.dir_to_world(Vec3::Z).xz();
    let along = ob.dir_to_world(Vec3::X).xz() * 0.55 * (slot as f32 - 1.5);
    Some(Spot { at: ob.centre.xz() + along + out * (ob.half.z + 0.6),face: heading_to(-out), act: Act::Shop })
}

/// The village: what it is called and where the middle of it is.
pub fn village() -> (&'static str, Vec2) {
    ("Saltgrass", VILLAGE)
}

/// Where football is played: on the green below the houses, beside the
/// jetty road.
pub fn pitches(world: &World) -> Vec<Pitch> {
    world.place_named(JETTY).map(|_| Pitch { ball: "saltgrass-ball", centre: saltgrass::GREEN, along: Vec2::X }).into_iter().collect()
}

/// One of up to six places round the middle of a pitch, to stand until there
/// are enough for a game (`people::kickabout`).
fn kick_off(world: &World, place: usize) -> Option<Spot> {
    let pitch = pitches(world).into_iter().next()?;
    let at = pitch.at(Vec2::from_angle((place as f32 + 0.5) * PI / 3.0) * 2.4);
    Some(Spot { at, face: heading_to(pitch.centre - at), act: Act::Football })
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
        (2611.0, 2392.0, &[JETTY, SHOULDER, WRACK_SANDS]),
        (2646.0, 2399.0, &[SHOULDER, JETTY]),
        // Where the Saddle Road meets the shoulder, and the foot of the Shoulder Road.
        (2938.0, 2256.0, &["Saltgrass Depot", WRACK_SANDS]),
        // Where the Far Road leaves it, and where the Kettle Track leaves that.
        (2950.0, 2262.0, &[WIND_GAP, KETTLE_LAKE, FARSIDE]),
        (2850.0, 1796.0, &[KETTLE_LAKE, FARSIDE, SHOULDER]),
        (2858.0, 2484.0, &[SHOULDER, "Saltgrass Depot", WRACK_SANDS]),
        // The west end of the village, where the road leaves for the headland.
        (2432.0, 2440.0, &[lamp::LAMP, lamp::STRAND_END, "Saltgrass Depot"]),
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
        posts.push(Obstacle { look: Look::Signpost, centre: Vec3::new(pos.x, ground + half.y - 0.3, pos.y), half, yaw: 0.0, tint: signs.len() as u8 });
        signs.push(Sign { pos, fingers });
    }
    (signs, posts)
}

/// The loose things the island starts with, each where somebody left it
/// (`island/stock/`). Each has a tag of its own (`tagged`).
pub fn stock(world: &World) -> Vec<Item> {
    stock::things(world)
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

/// Who lives here and what their days look like.
/// People with a part of their own to play are a file each under
/// `island/residents/`, the rest of the neighbours a file to a house under
/// `island/households/`.
pub fn people(world: &World) -> Vec<Resident> {
    let mut all = residents::residents(world);
    all.extend(households::everybody(world));
    crate::people::rooms::move_in(&mut all, world);
    all
}

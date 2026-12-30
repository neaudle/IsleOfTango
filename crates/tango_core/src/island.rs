// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The authored shape of the two islands: landforms, roads, named places and
//! what stands in the settlements. Everything else grows from this plan.
//!
//! West is the high volcanic island with the harbour village in its southern
//! bay, and a sawyers' village over the pass at the head of the Long Sound. East, across the Narrows, is the low green island: sheep country,
//! with the hamlet of Ramsfold above its landing and grow rooms in the old
//! bunker on the hill. A ferry runs between the two slips.

mod errands;
mod growth;
mod households;
mod lots;
mod residents;
mod runs;
mod sights;
mod stavewick;
mod stock;
mod towns;
pub use errands::*;
pub use growth::{cover_in, wild};
pub(crate) use households::by_fire;
pub use residents::*;
pub use runs::*;
pub use sights::sights;
pub use stavewick::{SAW_REACH, STAVEWICK_MILL};
pub use towns::{STAVEWICK, Town};

use crate::cargo::{Item, ItemKind};
use lots::{House, clear_of_roads, streets, wool_shed};
pub use lots::{Lots, lots};
use crate::people::{Act, Build, Cut, Errand, Extra, Features, Hair, Kind, Marking, Resident, Spot, heading_to, taproom};
use crate::people::kickabout::{HALF, POST, Pitch, TALL};
use crate::world::halls::Hall;
use crate::world::spans::SpanPlan;
use crate::world::{BurnPlan, Bump, Cliff, Finger, Lake, Layout, Look, Obstacle, Place, PlaceKind, RoadPlan, STRAND, Sign, Spine, Surface, Trough, World};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::PI;

/// Where the rover lives: the depot yard in the harbour village.
pub const START: Vec2 = Vec2::new(2596.0, 2372.0);
/// Heading the rover faces at the start, radians clockwise from north.
pub const START_HEADING: f32 = 2.6;
pub const JETTY: &str = "Saltgrass Jetty";
/// The empty battery cradle beside the jetty's charger post, and how close
/// to its middle a battery has to lie to make contact.
pub const JETTY_CRADLE: Vec2 = Vec2::new(2645.6, 2567.0);
pub const CRADLE_REACH: f32 = 0.26;
/// The skiff hauled out on the green beside the jetty road.
pub const SKIFF: Vec2 = Vec2::new(2641.0, 2452.0);
/// The lighthouse islet off the east headland, and what stands on it.
pub const HOLM: &str = "Tern Holm";
pub const LIGHT: Vec2 = Vec2::new(3136.0, 3214.5);
const HOLM_BENCH: Vec2 = Vec2::new(3129.5, 3207.5);
const HOLM_HOUSE: Vec2 = Vec2::new(3150.0, 3208.0);
/// The hot spring on the shelf above the village: where the water comes up,
/// the gap it goes through, the pool and where that runs off to.
pub const SPRING: crate::world::spring::Plan = crate::world::spring::Plan {
    vent: Vec2::new(2381.0, 2272.0),
    gap: Vec2::new(2386.4, 2282.6),
    pool: Vec2::new(2392.0, 2296.0),
    sink: Vec2::new(2395.0, 2313.0),
};
pub const KETTLE_SPRING: &str = "Kettle Spring";
const TWIN_CAIRNS: &str = "Twin Cairns";
pub const SPRING_TRACK: &str = "Spring Track";
const SPRING_HOUSE: Vec2 = Vec2::new(2376.2, 2298.6);
/// The rail the towels hang on.
const TOWELS: Vec2 = Vec2::new(2387.0, 2304.4);
/// Where round the pool people get in, radians from east towards south.
const BATHS: [f32; 6] = [2.62, 3.2, 3.75, 0.35, -0.2, -0.75];
/// Which of those is Sanna's.
pub const SANNA_SEAT: usize = 1;

/// At the edge of the pool, about to get in.
pub fn bathing(world: &World, place: usize) -> Option<Spot> {
    let pool = world.spring.as_ref()?.plan.pool;
    let a = BATHS[place % BATHS.len()];
    let out = Vec2::from_angle(a);
    Some(Spot { at: pool + out * (crate::world::spring::edge(a) + 0.8), face: heading_to(-out), act: Act::Soak })
}
/// The clock at the end of the Bay Road that tells the tide.
pub const TIDE_CLOCK: Vec2 = Vec2::new(3095.4, 2950.0);
/// The radio relay at the top of the Saddle Road.
pub const RELAY: Vec2 = Vec2::new(2844.3, 1655.5);
/// Where each lost thing lies until somebody brings it in.
pub const FLOAT_AT: Vec2 = Vec2::new(2622.0, 596.0);
pub const LAMP_AT: Vec2 = Vec2::new(1259.6, 2695.2);
pub const PADDLE_AT: Vec2 = Vec2::new(2150.0, 2262.0);
const VILLAGE: Vec2 = Vec2::new(2600.0, 2400.0);
/// The ends of the road either side of the burn at Kelp Ford, where the last
/// bridge was and the next could be, and the road-mender's house.
const KELP_EAST: Vec2 = Vec2::new(2081.6, 2557.7);
const KELP_WEST: Vec2 = Vec2::new(2059.6, 2561.9);
const FORD_HOUSE: Vec2 = Vec2::new(2109.0, 2568.6);

/// The pub's front step, as a stop in somebody's day: they go in from it.
fn inn_step(world: &World) -> Option<Spot> {
    let ob = &world.obstacles[taproom::find(world)?];
    let out = ob.dir_to_world(Vec3::Z).xz();
    Some(Spot { at: ob.centre.xz() + out * (ob.half.z + 0.9), face: heading_to(-out), act: Act::Drink })
}

/// The hamlet above the east landing, where the Fold Road passes the wool shed.
pub const RAMSFOLD: Vec2 = Vec2::new(5420.0, 2400.0);
/// The seaward ends of the two ferry slips. The ferry runs straight between them.
pub const SLIP_WEST: Vec2 = Vec2::new(3650.0, 2505.0);
pub const SLIP_EAST: Vec2 = Vec2::new(5150.0, 2480.0);
pub const WEST_SLIP: &str = "Narrows Slip";
pub const WORKS: &str = "Ramsfold Works";
pub const EAST_SLIP: &str = "Ramsfold Landing";
pub const LAMP_ROOMS: &str = "Lamp Rooms";
/// Along the Fold Road through Ramsfold, and square across it to the south.
pub const FOLD_ALONG: Vec2 = Vec2::new(0.943, -0.333);
pub const FOLD_SOUTH: Vec2 = Vec2::new(0.333, 0.943);
/// The sheep pen, north of the road at the west end of the hamlet.
pub const PEN: Vec2 = Vec2::new(5395.8, 2391.6);
pub const PEN_HALF: Vec2 = Vec2::new(6.0, 4.5);
/// Where the greens were left for collection, outside the Lamp Rooms.
pub const GREENS_AT: Vec2 = Vec2::new(6366.2, 1667.4);
/// On the level verge of the Neck Track, below the last climb to Gannet Neck,
/// where the old line's snow tractor gave out.
pub const TRACKS_AT: Vec2 = Vec2::new(1074.0, 1987.3);

/// A point on a slip: `back` metres inland of its seaward end and `side`
/// metres to the south of its centreline.
pub fn on_slip(east: bool, back: f32, side: f32) -> Vec2 {
    let axis = (SLIP_EAST - SLIP_WEST).normalize();
    let south = Vec2::new(-axis.y, axis.x);
    if east { SLIP_EAST + axis * back + south * side } else { SLIP_WEST - axis * back + south * side }
}
/// The shelters by the slips, west and east: how far inland of the end of
/// the slip each stands, and how far off its centreline.
const SHELTERS: [(f32, f32); 2] = [(58.0, -8.5), (17.0, -8.5)];

/// A point in the shelter's own frame at one of the slips: x along its back
/// wall, y out through its open front. That looks across the slip and half
/// round to the sea, so that the boat is seen coming.
pub fn at_shelter(east: bool, p: Vec2) -> Vec2 {
    let (back, side) = SHELTERS[east as usize];
    let out = shelter_front(east);
    on_slip(east, back, side) + Vec2::new(out.y, -out.x) * p.x + out * p.y
}

fn shelter_front(east: bool) -> Vec2 {
    let (back, side) = SHELTERS[east as usize];
    let o = on_slip(east, back, side);
    ((on_slip(east, back, side + 1.0) - o) * 0.8 + (on_slip(east, back - 1.0, side) - o) * 0.6).normalize()
}
/// How far from an evening fire's barrel the benches stand, m.
const HEARTH: f32 = 1.8;
/// The cottage across the road from the skipper's, above the west slip.
const SLIP_HOUSE: Vec2 = Vec2::new(3537.0, 2491.5);
pub const HUT: &str = "Halfway Hut";
/// The shoulder above the village where the dish stands that Tango TV comes
/// in by, and the road down the far side of it.
pub const TV_DISH: &str = "Tango TV";
pub const DISH_ROAD: &str = "Dish Road";
pub const DISH: Vec2 = Vec2::new(2945.5, 2278.8);
/// The box Renn works off, beside it.
const DISH_BOX: Vec2 = Vec2::new(2942.6, 2275.6);
/// The village's set, on the edge of the depot yard with its face to it.
pub(crate) const TELLY: Vec2 = Vec2::new(2606.4, 2365.5);
/// The two dinner tins in [`stock()`], by tag: one goes up the hill full each
/// afternoon, the other comes down empty.
pub const TINS: [&str; 2] = ["dinner-tin", "spare-tin"];

/// The crates the tins stand on between journeys: Maro's sorting crate in
/// the depot yard and a box by the relay.
const DEPOT_SHELF: Vec2 = Vec2::new(2589.2, 2376.2);
const MAST_SHELF: Vec2 = Vec2::new(2843.9, 1660.2);

/// Where a tin stands on a shelf, and where somebody stands to reach it.
/// Each tin has its own place, so two can stand side by side.
pub fn tin_shelf(world: &World, mast: bool, slot: usize) -> (Vec3, Vec2) {
    let near = if mast { MAST_SHELF } else { DEPOT_SHELF };
    let top = crate_top(world, near) + Vec3::Y * (ItemKind::Tin.build().0.y - ItemKind::Parcel.build().0.y);
    let at = top + Vec3::X * (slot as f32 - 0.5) * 0.19;
    (at, top.xz() + if mast { Vec2::new(0.95, 0.0) } else { Vec2::new(0.05, 1.0) })
}
/// The rescue hut on the first shelf of the Saddle Road, and the way its door faces.
const HUT_AT: Vec2 = Vec2::new(2810.2, 2054.5);
const HUT_YAW: f32 = -0.29;
/// The far places of either island: the head of the sea loch behind the
/// volcano, the low end of the ridge beside it, and the bar of the lagoon.
pub const SOUND: &str = "Long Sound";
const SOUND_HEAD: Vec2 = Vec2::new(1692.0, 1844.0);
pub const GANNET_NECK: &str = "Gannet Neck";
pub const LONG_BAR: &str = "Long Bar";

fn dome(x: f32, z: f32, r: f32, h: f32) -> Bump {
    Bump { x, z, r, h, cone: 0.0 }
}
fn cone(x: f32, z: f32, r: f32, h: f32) -> Bump {
    Bump { x, z, r, h, cone: 1.0 }
}
/// A ridge or a headland through points of x, z, height, and how far out its
/// foot is either side.
fn spine(crest: &[(f32, f32, f32, f32)]) -> Spine {
    Spine { crest: crest.iter().map(|&(x, z, h, _)| Vec3::new(x, h, z)).collect(), reach: crest.iter().map(|c| c.3).collect() }
}
/// A valley or a sound through points of x, z and floor height.
fn trough(half: f32, wall: f32, floor: &[(f32, f32, f32)]) -> Trough {
    Trough { half, wall, floor: floor.iter().map(|&(x, z, h)| Vec3::new(x, h, z)).collect() }
}
fn cliff(x: f32, z: f32, reach: f32, height: f32) -> Cliff {
    Cliff { centre: Vec2::new(x, z), reach, height }
}

pub fn layout() -> Layout {
    let bumps = vec![
        // West island: lowland lobes that set the coast.
        dome(2300.0, 1900.0, 1500.0, 62.0),
        dome(3250.0, 2250.0, 1100.0, 58.0),
        dome(1500.0, 2550.0, 800.0, 52.0),
        dome(2900.0, 1100.0, 900.0, 50.0),
        // The harbour bay, open to the south, between two headlands.
        dome(2620.0, 2930.0, 640.0, -90.0),
        dome(3080.0, 2880.0, 300.0, 40.0),
        dome(2080.0, 2900.0, 330.0, 44.0),
        // Tern Holm off the east headland, and the shoal between them that
        // the sea leaves bare twice a day.
        dome(3124.0, 3222.0, 118.0, 47.0),
        dome(3106.0, 3112.0, 122.0, 31.0),
        // The old volcano and its crater.
        cone(2250.0, 1450.0, 1050.0, 520.0),
        dome(2250.0, 1450.0, 150.0, -70.0),
        // The eastern peak and the ridge out to the west point.
        cone(3350.0, 1850.0, 700.0, 310.0),
        cone(1650.0, 2250.0, 560.0, 190.0),
        // East island: broad, low and rolling, with one flat-topped hill.
        dome(6100.0, 2000.0, 1500.0, 56.0),
        dome(6900.0, 2600.0, 900.0, 50.0),
        dome(5500.0, 2700.0, 800.0, 48.0),
        dome(6350.0, 1600.0, 520.0, 110.0),
        dome(6350.0, 2900.0, 450.0, -50.0),
        // Stacks: what the sea has left of the headlands.
        dome(1235.0, 545.0, 60.0, 74.0),
        dome(2440.0, 215.0, 48.0, 62.0),
        dome(6720.0, 760.0, 70.0, 70.0),
        dome(6840.0, 3680.0, 60.0, 66.0),
    ];
    let lakes = vec![
        Lake { centre: Vec2::new(2080.0, 2200.0), radius: 115.0, level: 4.0 },
        // The lochans behind the Table, strung along one old channel.
        Lake { centre: Vec2::new(6640.0, 1980.0), radius: 88.0, level: 3.0 },
        Lake { centre: Vec2::new(6790.0, 2180.0), radius: 120.0, level: 3.5 },
        Lake { centre: Vec2::new(6700.0, 2430.0), radius: 78.0, level: 2.5 },
    ];
    let spines = vec![
        // Gannet Arm: the west ridge run down into the sea south of the
        // Long Sound.
        spine(&[(1560.0, 2230.0, 190.0, 420.0), (1230.0, 2130.0, 120.0, 330.0), (930.0, 1960.0, 30.0, 170.0)]),
        // The sound's north wall, and Skua Head beyond it.
        spine(&[(2000.0, 1300.0, 260.0, 480.0), (1640.0, 1080.0, 165.0, 430.0), (1440.0, 850.0, 120.0, 330.0)]),
        // The arm between Skua Bay and the black sand.
        spine(&[(2250.0, 1050.0, 210.0, 380.0), (2330.0, 740.0, 110.0, 270.0), (2390.0, 470.0, 62.0, 200.0)]),
        // East island: the north-west horn, on the far side of the voe.
        spine(&[(5480.0, 2060.0, 36.0, 420.0), (5270.0, 1690.0, 58.0, 380.0), (5380.0, 1380.0, 36.0, 210.0)]),
        // The south hill, with the lagoon behind it.
        spine(&[(6900.0, 2750.0, 44.0, 480.0), (6960.0, 3080.0, 96.0, 450.0), (6830.0, 3380.0, 48.0, 260.0)]),
        // What the lagoon has silted up to: sands at low water.
        spine(&[(6190.0, 2760.0, -2.0, 620.0), (6120.0, 2990.0, -2.0, 620.0), (6440.0, 3010.0, -3.2, 560.0)]),
        // The Long Bar that keeps the ocean out of it, all but the gap at
        // its east end.
        spine(&[(5700.0, 3060.0, 20.0, 260.0), (5960.0, 3190.0, 6.0, 110.0), (6230.0, 3250.0, 6.0, 105.0), (6440.0, 3230.0, 5.0, 95.0)]),
    ];
    let troughs = vec![
        // The Long Sound, and the valley the same ice cut on up to the pass.
        trough(95.0, 85.0, &[(900.0, 1050.0, -46.0), (1250.0, 1400.0, -34.0), (1560.0, 1680.0, -20.0), (1700.0, 1810.0, 1.0), (1790.0, 1930.0, 20.0)]),
        // The low pass at the top of that valley, right through to the south.
        trough(38.0, 60.0, &[(1790.0, 1930.0, 20.0), (1840.0, 2050.0, 40.0), (1850.0, 2160.0, 52.0), (1855.0, 2290.0, 54.0), (1890.0, 2420.0, 44.0)]),
        // Skua Bay, and the hanging valley above it under the crater.
        trough(110.0, 70.0, &[(1960.0, 350.0, -40.0), (2030.0, 620.0, -18.0), (2090.0, 800.0, 6.0), (2130.0, 1000.0, 120.0), (2160.0, 1190.0, 215.0)]),
        // East island: the voe, shallow and nearly through to the road.
        trough(100.0, 26.0, &[(5600.0, 900.0, -36.0), (5720.0, 1400.0, -9.0), (5690.0, 1700.0, -3.0), (5790.0, 1940.0, 3.0)]),
    ];
    let cliffs = vec![
        cliff(1430.0, 830.0, 330.0, 66.0),
        cliff(2390.0, 470.0, 200.0, 44.0),
        // The north side of the Table falls straight into the sea.
        cliff(6480.0, 1300.0, 430.0, 46.0),
        cliff(6920.0, 3320.0, 300.0, 38.0),
    ];
    Layout { bumps, spines, troughs, cliffs, lakes, roads: roads().into_iter().chain(stavewick::roads()).collect(), burns: burns(), places: places(), pads: vec![(VILLAGE, 190.0), (RAMSFOLD, 120.0), (SPRING.pool, 33.0)], kept: vec![(STAVEWICK + Vec2::new(20.0, 25.0), 105.0), ((KELP_EAST + KELP_WEST) * 0.5, 15.0)], spring: Some(SPRING), spans: vec![SpanPlan { name: "Kelp Bridge", from: KELP_EAST, to: KELP_WEST }] }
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
        // Over the sands to the holm, laid for low water.
        RoadPlan {
            name: STRAND,
            kind: Surface::Gravel,
            half_width: 1.7,
            max_grade: 0.12,
            through: vec![(3100.0, 2960.0), (3104.0, 3000.0), (3116.0, 3050.0), (3110.0, 3100.0), (3122.0, 3150.0), (3127.0, 3180.0), (3136.0, 3202.0)],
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
            through: vec![(2622.0, 2404.0), (2632.0, 2440.0), (2640.0, 2500.0), (2644.0, 2570.0)],
        },
        // The level ground by the dish. It comes before the Saddle Road, which
        // then meets it level instead of being banked up to it.
        RoadPlan {
            name: "Dish Yard",
            kind: Surface::Gravel,
            half_width: 6.0,
            max_grade: 0.03,
            through: vec![(2938.0, 2264.0), (2944.0, 2268.0), (2951.0, 2272.0)],
        },
        // The long way over the island: gravel, with switchbacks.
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
                // Along the shoulder past the dish, then up in two pulls
                // with a level breather between them.
                (2934.0, 2262.0),
                (2962.0, 2236.0),
                (2968.0, 2204.0),
                (2944.0, 2178.0),
                (2900.0, 2162.0),
                (2866.0, 2140.0),
                (2856.0, 2108.0),
                (2834.0, 2084.0),
                (2812.0, 2074.0),
                (2700.0, 2040.0),
                (2640.0, 1960.0),
                (2700.0, 1860.0),
                (2800.0, 1800.0),
                (2860.0, 1720.0),
                (2850.0, 1650.0),
                (2930.0, 1520.0),
                (3010.0, 1400.0),
                (2940.0, 1280.0),
                (2860.0, 1180.0),
                (2930.0, 1060.0),
                (2960.0, 940.0),
                (2900.0, 820.0),
                (2885.0, 745.0),
                // Down across the face of the bluff to the black sand.
                (2850.0, 690.0),
                (2790.0, 655.0),
                (2725.0, 628.0),
                (2675.0, 608.0),
                (2640.0, 601.0),
            ],
        },
        // The other way home from it: down over the grass to the Bay Road.
        RoadPlan {
            name: DISH_ROAD,
            kind: Surface::Gravel,
            half_width: 1.9,
            max_grade: 0.13,
            through: vec![(2951.0, 2272.0), (2964.0, 2304.0), (2962.0, 2345.0), (2942.0, 2384.0), (2938.0, 2416.0), (2952.0, 2446.0), (2940.0, 2474.0), (2908.0, 2484.0), (2878.0, 2487.0), (2857.5, 2490.5)],
        },
        // The lay-by cut into the hill for the rescue hut.
        RoadPlan {
            name: "Hut Yard",
            kind: Surface::Gravel,
            half_width: 7.0,
            max_grade: 0.03,
            through: vec![(2805.5, 2070.0), (2808.0, 2062.0), (2811.0, 2052.0)],
        },
        // The short way: a rutted track straight up the hill. It ends
        // where it meets the Saddle Road: any nearer the top it banks that up.
        RoadPlan {
            name: "Goat Track",
            kind: Surface::Dirt,
            half_width: 1.2,
            max_grade: 0.5,
            through: vec![(2668.0, 2372.0), (2660.0, 2200.0), (2740.0, 1950.0), (2800.0, 1800.0)],
        },
        // West along the coast to the point.
        RoadPlan {
            name: "Point Road",
            kind: Surface::Gravel,
            half_width: 1.8,
            max_grade: 0.14,
            through: vec![
                (2232.0, 2598.0),
                (2100.0, 2560.0),
                (1950.0, 2600.0),
                (1800.0, 2640.0),
                (1650.0, 2700.0),
                (1500.0, 2720.0),
                (1350.0, 2705.0),
                (1262.0, 2700.0),
            ],
        },
        // What is left of the old line of it at Kelp Ford: a few yards of
        // road to each bank, and no bridge.
        RoadPlan { name: "Kelp Bridge East", kind: Surface::Gravel, half_width: 2.2, max_grade: 0.14, through: vec![(2097.0, 2560.1), (2089.0, 2557.9), KELP_EAST.into()] },
        RoadPlan { name: "Kelp Bridge West", kind: Surface::Gravel, half_width: 2.2, max_grade: 0.14, through: vec![(2047.0, 2568.7), (2053.0, 2565.1), KELP_WEST.into()] },
        // Off the Point Road, over the pass the ice left between the ridge
        // and the volcano, and down its valley to the head of the sound.
        RoadPlan {
            name: "Sound Road",
            kind: Surface::Gravel,
            half_width: 1.8,
            max_grade: 0.14,
            through: vec![
                (1950.0, 2600.0),
                (1925.0, 2500.0),
                (1885.0, 2400.0),
                (1850.0, 2290.0),
                (1862.0, 2170.0),
                (1838.0, 2060.0),
                (1812.0, 1985.0),
                (1772.0, 1912.0),
                (1725.0, 1862.0),
                (1688.0, 1842.0),
            ],
        },
        // Round Gannet Arm the hard way: along under the ridge beside the
        // sound, over the neck and down the ocean shore to the Point.
        RoadPlan {
            name: "Neck Track",
            kind: Surface::Dirt,
            half_width: 1.3,
            max_grade: 0.24,
            through: vec![
                (1688.0, 1842.0),
                (1630.0, 1896.0),
                (1572.0, 1892.0),
                (1500.0, 1868.0),
                (1420.0, 1885.0),
                (1330.0, 1925.0),
                (1220.0, 1945.0),
                (1110.0, 1985.0),
                (1030.0, 1985.0),
                (985.0, 2030.0),
                (1010.0, 2110.0),
                (1055.0, 2210.0),
                (1100.0, 2310.0),
                (1165.0, 2380.0),
                (1195.0, 2480.0),
                (1210.0, 2580.0),
                (1240.0, 2660.0),
                (1275.0, 2701.0),
            ],
        },
        // Up to the tarn.
        RoadPlan {
            name: "Tarn Track",
            kind: Surface::Dirt,
            half_width: 1.2,
            max_grade: 0.3,
            through: vec![(2100.0, 2560.0), (2125.0, 2420.0), (2165.0, 2330.0), (2166.0, 2290.0), (2156.0, 2266.0)],
        },
        // Down off the Bay Road to the sands with the whale, trodden by one
        // person and whatever she drags.
        RoadPlan {
            name: "Wrack Track",
            kind: Surface::Dirt,
            half_width: 1.1,
            max_grade: 0.3,
            through: vec![(2923.7, 2542.4), (2913.0, 2546.0), (2903.5, 2551.5)],
        },
        // The ferry slip on the east shore: a paved ramp straight down into
        // the Narrows, in line with the one across the water.
        slip("Narrows Slip", false),
        // Out of the bay and round the low shoulder of the hill to the slip.
        RoadPlan {
            name: "Narrows Road",
            kind: Surface::Gravel,
            half_width: 2.0,
            max_grade: 0.13,
            through: vec![(3080.0, 2800.0), (3160.0, 2722.0), (3260.0, 2645.0), (3380.0, 2582.0), (3490.0, 2535.0), on_slip(false, 80.0, 0.0).into()],
        },
        slip("Ramsfold Slip", true),
        // The east island's one made road: up from the landing, through
        // Ramsfold and across the sheep walks to the foot of the Table.
        RoadPlan {
            name: "Fold Road",
            kind: Surface::Gravel,
            half_width: 2.0,
            max_grade: 0.13,
            through: vec![
                on_slip(true, 80.0, 0.0).into(),
                (5290.0, 2455.0),
                (5350.0, 2425.0),
                (5420.0, 2400.0),
                (5500.0, 2372.0),
                (5600.0, 2312.0),
                (5720.0, 2240.0),
                (5850.0, 2150.0),
                (5980.0, 2062.0),
                (6080.0, 1985.0),
            ],
        },
        // South over the sheep walks and out along the bar, as far as there
        // is anything to stand on.
        RoadPlan {
            name: "Bar Track",
            kind: Surface::Dirt,
            half_width: 1.4,
            max_grade: 0.2,
            through: vec![
                (5500.0, 2372.0),
                (5525.0, 2470.0),
                (5560.0, 2610.0),
                (5590.0, 2750.0),
                (5660.0, 2890.0),
                (5720.0, 2990.0),
                (5800.0, 3080.0),
                (5900.0, 3145.0),
                (6015.0, 3188.0),
                (6120.0, 3218.0),
                (6218.0, 3244.0),
                (6310.0, 3238.0),
            ],
        },
        // The shepherds' way up from the bar. Crest the lip above the lagoon,
        // drop into the hollow and follow the west bank up towards the ford.
        RoadPlan {
            name: "Cairn Track",
            kind: Surface::Dirt,
            half_width: 1.35,
            max_grade: 0.27,
            through: vec![
                (5720.0, 2990.0),
                (5770.0, 2958.0),
                (5827.0, 2934.0),
                (5878.0, 2895.0),
                (5892.0, 2857.0),
                (5884.0, 2826.0),
                (5855.0, 2781.0),
                (5850.0, 2750.0),
                (5864.0, 2724.0),
                (5910.0, 2685.0),
                (5965.0, 2655.0),
                (5998.0, 2600.0),
                (6010.0, 2554.0),
                (6048.0, 2500.0),
                (6086.0, 2444.0),
                (6073.0, 2371.0),
                (6026.0, 2304.0),
                (6012.0, 2250.0),
                (6024.0, 2170.0),
                (6008.0, 2107.0),
                (5980.0, 2062.0),
            ],
        },
        // The yard in front of the wool shed.
        RoadPlan {
            name: "Fold Yard",
            kind: Surface::Gravel,
            half_width: 6.0,
            max_grade: 0.03,
            through: vec![(5421.7, 2404.8), (5424.0, 2411.3), (5427.3, 2420.7)],
        },
        // The yard in front of the works, along the road below the hamlet.
        RoadPlan {
            name: "Works Yard",
            kind: Surface::Gravel,
            half_width: 5.5,
            max_grade: 0.03,
            through: vec![(5280.8, 2451.6), (5287.1, 2448.6), (5293.4, 2445.7)],
        },
        // Up the hill to the grow rooms: steep, rutted and worth the view.
        RoadPlan {
            name: "Table Track",
            kind: Surface::Dirt,
            half_width: 1.3,
            max_grade: 0.34,
            through: vec![(6080.0, 1985.0), (6135.0, 1905.0), (6195.0, 1842.0), (6265.0, 1790.0), (6325.0, 1730.0), (6372.0, 1676.0)],
        },
        RoadPlan {
            name: "Lamp Yard",
            kind: Surface::Gravel,
            half_width: 9.0,
            max_grade: 0.03,
            through: vec![(6372.0, 1676.0), (6372.5, 1667.0), (6373.0, 1658.0)],
        },
        // Between the last two houses of the village and up the slope behind
        // them to the hot spring, in three easy legs.
        RoadPlan {
            name: SPRING_TRACK,
            kind: Surface::Dirt,
            half_width: 1.6,
            max_grade: 0.26,
            through: vec![
                (2465.0, 2443.0),
                (2467.5, 2425.0),
                (2473.0, 2398.0),
                (2478.0, 2355.0),
                (2487.0, 2322.0),
                (2489.0, 2306.0),
                (2483.0, 2294.0),
                (2471.0, 2293.0),
                (2462.0, 2305.0),
                (2448.0, 2329.0),
                (2424.0, 2355.0),
                (2412.0, 2354.0),
                (2407.0, 2338.0),
                (2404.0, 2303.0),
            ],
        },
    ]
}

/// Running water. Where a burn goes through a road there is a ford:
/// shallow enough to roll through in a dry spell, and another matter
/// after rain. Lay one where the road is on the ground, not on a bank.
fn burns() -> Vec<BurnPlan> {
    vec![
        // Out of the tarn by a notch in its rim, and down beside the track
        // to the lagoon behind the Bay Road. No road goes through it.
        BurnPlan {
            name: "Tarn Burn",
            through: vec![(2170.0, 2268.0), (2178.0, 2286.0), (2181.0, 2306.0), (2184.0, 2338.0), (2191.0, 2370.0), (2196.0, 2400.0), (2210.0, 2430.0), (2225.0, 2455.0), (2240.0, 2480.0), (2254.0, 2505.0), (2262.0, 2530.0), (2266.0, 2548.0)],
            ford: None,
        },
        // Off the west ridge by its own little valley, through the Point
        // Road and into the bay.
        BurnPlan {
            name: "Kelp Burn",
            through: vec![(2000.0, 2300.0), (2018.0, 2344.0), (2045.0, 2384.0), (2049.0, 2429.0), (2048.0, 2475.0), (2057.0, 2520.0), (2074.0, 2562.0), (2090.0, 2580.0), (2110.0, 2594.0), (2146.0, 2626.0), (2170.0, 2648.0)],
            ford: Some((
                "Kelp Ford",
                "The burn off the west ridge goes through the Point Road here on its last run down to the bay. In a dry spell it is a splash. After a day of rain it is the whole reason people ask before setting out for the Point. The staff in the stream shows the depth; a cooler riding low takes the current on its side.",
            )),
        },
        // Round the foot of the Table and away south to the long bay.
        BurnPlan {
            name: "Fold Water",
            through: vec![(6062.0, 1878.0), (6042.0, 1955.0), (6030.0, 2024.0), (6052.0, 2095.0), (6125.0, 2150.0), (6150.0, 2215.0), (6128.0, 2290.0), (6148.0, 2350.0), (6150.0, 2450.0), (6152.0, 2520.0), (6158.0, 2600.0), (6163.0, 2700.0)],
            ford: Some((
                "Fold Wath",
                "The slow water round the foot of the Table lies across the Fold Road on its way to the grow rooms. Sheep will not cross it. The staff in the stream shows whether a cooler should.",
            )),
        },
    ]
}

fn slip(name: &'static str, east: bool) -> RoadPlan {
    RoadPlan {
        name,
        kind: Surface::Asphalt,
        // Wider than the deck, so a rover coming off a little askew still
        // lands on something hard and not with one side in the beach.
        half_width: 3.6,
        max_grade: 0.12,
        through: vec![on_slip(east, 80.0, 0.0).into(), on_slip(east, 40.0, 0.0).into(), on_slip(east, 0.0, 0.0).into()],
    }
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
    let mut all = vec![
        Place {
            name: "Saltgrass Depot",
            kind: PlaceKind::Depot,
            pos: Vec2::new(2594.0, 2364.0),
            radius: 9.0,
            note: "Home. The yard charger works if you park close. Behind the shed are logs, humps and banks to try the rover on before the hills do. The Bay Road runs both ways round the water, and the gravel behind the houses climbs towards the notch in the skyline.",
            charger: true,
        },
        place(
            JETTY,
            PlaceKind::Shore,
            2643.0,
            2560.0,
            9.0,
            "The end of the stone jetty. From here the whole village fits in one look, and across the strait the low green island sits on the horizon. The ferry to it goes from the slip round the headland.",
        ),
        Place {
            name: HUT,
            kind: PlaceKind::Shelter,
            pos: Vec2::new(2807.5, 2063.0),
            radius: 9.0,
            note: "A rescue hut on the one level shelf of the climb, about halfway. Somebody keeps the stove laid and the charging post live, and what is left by the post is there for whoever needs it. From the bench the whole bay is laid out below, and the hard part of the road is still above.",
            charger: true,
        },
        place(
            TV_DISH,
            PlaceKind::Lookout,
            2946.0,
            2269.0,
            9.0,
            "The dish on the shoulder above the bay. It takes the picture off the mast on Windy Saddle and throws it down to every set in Saltgrass. The Saddle Road goes on up the mountain from here, and the Dish Road runs down the other side to the Bay Road.",
        ),
        place(
            "Windy Saddle",
            PlaceKind::Lookout,
            2850.0,
            1650.0,
            16.0,
            "The top of the Saddle Road, with both coasts in view. The rutted Goat Track drops straight back to the village from here: shorter, steeper, and it shows where others lost their grip.",
        ),
        place(
            "Cinder Strand",
            PlaceKind::Shore,
            2636.0,
            600.0,
            24.0,
            "Black sand on the north shore, soft enough to swallow a wheel. Nobody keeps this end of the road, and whatever the sea throws up here lies until somebody comes for it.",
        ),
        place(
            crate::drift::SANDS,
            PlaceKind::Shore,
            2908.0,
            2558.0,
            24.0,
            "A pocket of black sand below the Bay Road, where the tide sets down whatever it is tired of carrying. Somebody has been leaning the best of it together.",
        ),
        place(
            "Lantern Point",
            PlaceKind::Shore,
            1266.0,
            2700.0,
            14.0,
            "The western tip. The Point Road ends at the old signal mast and the sea takes over.",
        ),
        Place {
            name: SOUND,
            kind: PlaceKind::Shore,
            pos: SOUND_HEAD,
            radius: 14.0,
            note: "The head of the Long Sound. Ice came down off the volcano, cut this as deep as the mountain is high, and let the sea in when it left. It is always quieter here than on the other side of the pass. Whoever put up the charging post runs it off the stream, and there are roofs up the valley side behind it. A dirt track goes on round the shore to Gannet Neck, and it is too steep for front wheels alone.",
            charger: true,
        },
        place(
            GANNET_NECK,
            PlaceKind::Lookout,
            1030.0,
            1985.0,
            16.0,
            "The sound on one hand and the whole ocean on the other. The ridge goes down into the water just past the bench.",
        ),
        place(
            LONG_BAR,
            PlaceKind::Shore,
            6300.0,
            3238.0,
            16.0,
            "Four hundred metres of black sand between the ocean and the lagoon. The waves break on one side and you could float a paper boat on the other. The track gives out here; at the gap past the end the tide goes in and out like breath.",
        ),
        place(
            TWIN_CAIRNS,
            PlaceKind::Lookout,
            5850.0,
            2750.0,
            12.0,
            "The shepherds built the first pile to find the turn in fog. The second went up when a lamb took to sleeping behind the first. Look between them for the end of Long Bar.",
        ),
        place(
            "Mirror Tarn",
            PlaceKind::Water,
            2156.0,
            2266.0,
            16.0,
            "A cold lake in a bowl the ice left behind. The track stops at the water. The slope above keeps going, to the snow and the crater.",
        ),
        place(
            KETTLE_SPRING,
            PlaceKind::Water,
            2394.0,
            2299.0,
            14.0,
            "The old volcano still has some heat to spare. It comes out of the rocks here, runs down through a gap between two boulders and fills a pool. On a still day the steam shows from the village.",
        ),
        place(
            "The Kettle",
            PlaceKind::Summit,
            2250.0,
            1450.0,
            190.0,
            "The crater of the old volcano. No road comes here. You found a way anyway.",
        ),
        Place {
            name: WEST_SLIP,
            kind: PlaceKind::Shore,
            pos: on_slip(false, 20.0, 0.0),
            radius: 13.0,
            note: "The ferry slip on the east shore. The boat leaves here at six, ten, two and six, and lies here overnight; the board by the ramp has the times. Drive on when the ramp is down and stand clear of it when the lamp starts flashing.",
            charger: false,
        },
        Place {
            name: EAST_SLIP,
            kind: PlaceKind::Shore,
            pos: on_slip(true, 20.0, 0.0),
            radius: 13.0,
            note: "The low island's one way in. The boat goes back at eight, twelve, four and eight. The road climbs from the slip to the roofs of Ramsfold, and the hill with the flat top stands behind everything.",
            charger: false,
        },
        Place {
            name: "Ramsfold",
            kind: PlaceKind::Village,
            pos: Vec2::new(5426.0, 2416.0),
            radius: 9.0,
            note: "A handful of houses, a sheep pen and the wool shed, on the first rise above the landing. The post in the shed yard charges if you park close. Everything here smells of lanolin, and the grass is cropped as short as a carpet.",
            charger: true,
        },
        Place {
            name: HOLM,
            kind: PlaceKind::Lookout,
            pos: Vec2::new(3137.0, 3204.5),
            radius: 11.0,
            note: "An island twice a day, and the end of a road the rest of the time. The light has stood here since before the village had a jetty, and it burns for as long as somebody brings it oil. The clock at the end of the Bay Road says how long the sands stay bare. The post by the road charges, for anybody who lost count.",
            charger: true,
        },
        Place {
            name: WORKS,
            kind: PlaceKind::Depot,
            pos: Vec2::new(5287.1, 2448.6),
            radius: 8.0,
            note: "The big red shed below Ramsfold, where the airfield kept its tractors. It has the long welding bed, the heavy parts, and a rack like the one at the depot. The two workshops look after each other's parts, so what you leave at one is waiting at the other.",
            charger: true,
        },
        place(
            LAMP_ROOMS,
            PlaceKind::Lookout,
            6373.0,
            1667.0,
            15.0,
            "An old gun bunker dug into the Table, turned into grow rooms: salad under pink lamps the whole year round. The yard has its back to the hill and looks east over nothing but open sea; the bench is there for that.",
        ),
    ];
    all.push(stavewick::place());
    all.extend(sights::places());
    all
}

/// The buildings that can be driven into: the depot, a round-roofed tin hut
/// off the old airfield, with its door to the yard, and the bigger one that
/// went over to Ramsfold for the tractors.
pub fn halls(world: &World) -> Vec<Hall> {
    vec![
        Hall::new(world, Vec2::new(2586.9, 2366.2), 1.706, Vec2::new(4.6, 5.8)),
        Hall::new(world, Vec2::new(5284.5, 2443.2), 0.434, Vec2::new(5.4, 7.0)).heavy(2),
    ]
}

/// Where the two benches in a hall are, in its own frame: the one somebody
/// works at, and the low one the parts for sale stand on.
fn bench_in(hall: &Hall) -> Vec2 {
    Vec2::new(1.15 - hall.half.x, -1.4)
}
fn counter_in(hall: &Hall) -> Vec2 {
    Vec2::new(hall.half.x - 1.2, -1.0)
}
/// Half how high the counter is, m.
const COUNTER_TALL: f32 = 0.22;

/// In front of the workbench in the depot (0) or the works (1), facing it.
fn at_bench(world: &World, hall: usize, along: f32) -> Option<Spot> {
    let hall = world.plots.halls.get(hall)?;
    let bench = bench_in(hall);
    let at = hall.out(bench + Vec2::new(0.85, along));
    Some(Spot { at, face: heading_to(hall.out(bench + Vec2::new(0.0, along)) - at), act: Act::Sort })
}

/// A part lying on the depot's floor, in its own frame, turned this much
/// from square to the door.
fn on_floor(world: &World, kind: ItemKind, at: Vec2, turn: f32) -> Item {
    let (at, yaw) = world.plots.halls.first().map_or((START + at, turn), |h| (h.out(at), h.yaw + turn));
    on(world, kind, at.x, at.y, yaw)
}

/// A part standing on the counter in the depot (0) or the works (1), this far
/// along it.
fn on_counter(world: &World, hall: usize, kind: ItemKind, along: f32) -> Item {
    let hall = world.plots.halls.get(hall);
    let at = hall.map_or(START, |h| h.out(counter_in(h) + Vec2::new(0.0, along)));
    let yaw = hall.map_or(0.0, |h| h.yaw - PI / 2.0);
    let mut it = on(world, kind, at.x, at.y, yaw);
    it.pos.y = hall.map_or(it.pos.y, |h| h.floor + COUNTER_TALL * 2.0 + it.half.y + 0.002);
    it.home.0 = it.pos;
    it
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
        // A bunker is dug into its hillside: only the downhill wall shows.
        let top = if look == Look::Bunker { low } else { high } + half.y * 2.0;
        let bottom = low - 0.6;
        out.push(Obstacle {
            look,
            centre: Vec3::new(x, (top + bottom) * 0.5, z),
            half: Vec3::new(half.x, (top - bottom) * 0.5, half.z),
            yaw,
            tint,
        });
    };
    // What is in the workshops, and the charger posts beside their yards.
    for hall in &world.plots.halls {
        let mut put = |look, at: Vec2, half: Vec3, tint| {
            let p = hall.out(at);
            stand(look, p.x, p.y, half, hall.yaw, tint);
        };
        put(Look::Workbench, bench_in(hall), Vec3::new(0.4, 0.43, 1.7), 0);
        put(Look::Workbench, counter_in(hall), Vec3::new(0.38, COUNTER_TALL, 1.7), 1);
        let (x, z) = (hall.half.x, -hall.half.y);
        put(Look::Barrel, Vec2::new(x - 1.2, z + 1.1), Vec3::new(0.3, 0.45, 0.3), 1);
        put(Look::Barrel, Vec2::new(x - 1.9, z + 0.75), Vec3::new(0.3, 0.45, 0.3), 40);
    }
    stand(Look::Charger, 2590.6, 2358.0, Vec3::new(0.22, 0.6, 0.22), 0.13, 0);
    stand(Look::Charger, 5291.9, 2441.4, Vec3::new(0.22, 0.6, 0.22), 0.43, 0);
    stand(Look::Crate, 2589.5, 2374.5, Vec3::new(0.45, 0.4, 0.6), 0.5, 1);
    stand(Look::Crate, 2589.2, 2376.2, Vec3::new(0.4, 0.3, 0.4), 1.1, 2);
    let clear_of_roads = |c: Vec2, reach: f32| clear_of_roads(world, c, reach);
    let Lots { houses, sheds, taken: mut plots } = lots;
    let mut afloat: Vec<Obstacle> = Vec::new();
    for (spot, yaw, tint) in sheds {
        stand(Look::Shed, spot.x, spot.y, Vec3::new(2.0, 1.1, 1.5), yaw, tint);
    }
    // A fire barrel for each settlement, on the nearest level bit of green
    // to where people work, and two benches round it open to the street.
    for near in Town::ALL.into_iter().filter(|t| t.on(world)).map(Town::hearth) {
        let level = (0..60 * 16).map(|k| near + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 16.0) * (k / 16) as f32 * 0.5).find(|&c| {
            clear_of_roads(c, 2.6)
                && world.slope_at(c.x, c.y) < 0.14
                && world.ground(c.x, c.y).water.is_none()
                && Town::ALL.iter().all(|t| t.board().0.distance(c) > 5.0)
                && plots.iter().all(|(p, r)| p.distance(c) > r + 3.1)
        });
        let Some(c) = level else { continue };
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
    plots.push((SKIFF, 6.0));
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
            if pick(20 + k as u32) > chance || !free(spot, size.x.max(size.z)) {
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
    for (_, street, middle, within) in streets(world) {
        let (mut since, mut n) = (20.0, 0);
        for pair in street.pts.windows(2) {
            let (a, b) = (pair[0].xz(), pair[1].xz());
            since += a.distance(b);
            if a.distance(middle) > within || since < 44.0 {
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
                    world.land_height(p.x, p.y) < -(crate::tide::RANGE + 0.7)
                };
                let d = (0..80).map(|k| d + 4.5 + k as f32 * 0.25).find(deep).unwrap_or(d + 4.5);
                let p = from + across * side * d;
                afloat.push(Obstacle { look: Look::Boat, centre: Vec3::new(p.x, world.high_water(p.x, p.y) + 0.12, p.y), half: Vec3::new(0.85, 0.42, 2.5), yaw: yaw + 0.5 * side + 0.2, tint: (side > 0.0) as u8 });
            }
        }
        let lamp = end + along * 1.2 - across * 3.4;
        stand(Look::StreetLamp, lamp.x, lamp.y, Vec3::new(0.08, 2.3, 0.08), across.x.atan2(across.y), 0);
        let pots = end - along * 9.0 - across * 4.6;
        stand(Look::Pots, pots.x, pots.y, Vec3::new(0.62, 0.5, 0.62), yaw + 0.4, 7);
        let more = end - along * 10.6 - across * 4.9;
        stand(Look::Pots, more.x, more.y, Vec3::new(0.62, 0.32, 0.62), yaw - 0.3, 3);
    }
    // The ferry: a board with the times at each slip.
    if world.deck.is_some() {
        for east in [false, true] {
            let at = on_slip(east, 22.0, 4.9);
            stand(Look::Timetable, at.x, at.y, Vec3::new(0.55, 0.95, 0.05), heading_to(on_slip(east, 30.0, 0.0) - on_slip(east, 0.0, 0.0)), east as u8);
        }
        // Somewhere to wait for it out of the wind, with a bench along the back.
        for east in [false, true] {
            let out = shelter_front(east);
            let yaw = out.x.atan2(out.y);
            let (wall, seat) = (at_shelter(east, Vec2::ZERO), at_shelter(east, Vec2::new(0.0, crate::people::BENCH_OUT)));
            stand(Look::Shelter, wall.x, wall.y, Vec3::new(1.55, 1.15, 0.06), yaw, east as u8);
            stand(Look::Bench, seat.x, seat.y, Vec3::new(1.15, 0.5 * crate::people::SEAT, 0.21), yaw, 1);
        }
        stand(Look::Woodpile, SLIP_HOUSE.x - 3.7, SLIP_HOUSE.y + 0.2, Vec3::new(0.32, 0.5, 1.2), 0.12, 90);
        stand(Look::Block, SLIP_HOUSE.x - 4.2, SLIP_HOUSE.y - 1.55, Vec3::new(0.2, 0.21, 0.2), 0.12, 90);
        stand(Look::Barrel, SLIP_HOUSE.x + 3.75, SLIP_HOUSE.y + 1.6, Vec3::new(0.3, 0.45, 0.3), 0.12, 40);
        // Ramsfold: the wool shed with its door to the yard, the carding
        // engine by the door, a crate for the fleeces and a charging post.
        let door_wall = wool_shed() - FOLD_ALONG * 5.0;
        stand(Look::Depot, wool_shed().x, wool_shed().y, Vec3::new(4.0, 2.0, 5.0), (-FOLD_ALONG.x).atan2(-FOLD_ALONG.y), 1);
        let (engine, fleeces, post) = (door_wall + FOLD_SOUTH * 3.3 - FOLD_ALONG * 0.6, door_wall - FOLD_SOUTH * 3.1 - FOLD_ALONG * 0.5, RAMSFOLD + FOLD_SOUTH * 22.0 + FOLD_ALONG * 5.0);
        stand(Look::Engine, engine.x, engine.y, Vec3::new(0.3, 0.42, 0.45), heading_to(FOLD_ALONG), 0);
        stand(Look::Crate, fleeces.x, fleeces.y, Vec3::new(0.42, 0.34, 0.5), 0.3, 1);
        stand(Look::Charger, post.x, post.y, Vec3::new(0.22, 0.6, 0.22), 0.3, 0);
        // The pen: four runs of fence with a gap in the road side for a gate.
        let north = -FOLD_SOUTH;
        let (along_yaw, across_yaw) = (FOLD_ALONG.y.atan2(FOLD_ALONG.x) * -1.0, north.y.atan2(north.x) * -1.0);
        let rail = |len: f32| Vec3::new(len, 0.5, 0.05);
        let far = PEN + north * PEN_HALF.y;
        stand(Look::Fence, far.x, far.y, rail(PEN_HALF.x), along_yaw, 0);
        for end in [-1.0, 1.0] {
            let side = PEN + FOLD_ALONG * PEN_HALF.x * end;
            stand(Look::Fence, side.x, side.y, rail(PEN_HALF.y), across_yaw, 0);
            // The road side, left open for two metres in the middle.
            let near = PEN - north * PEN_HALF.y + FOLD_ALONG * (PEN_HALF.x * 0.5 + 0.5) * end;
            stand(Look::Fence, near.x, near.y, rail(PEN_HALF.x * 0.5 - 0.5), along_yaw, 0);
        }
        // The Lamp Rooms: the bunker with its door to the yard, and trays
        // of seedlings hardening off outside.
        stand(Look::Bunker, 6359.6, 1664.0, Vec3::new(3.0, 1.1, 2.2), std::f32::consts::FRAC_PI_2, 1);
        stand(Look::Crate, 6364.6, 1659.6, Vec3::new(0.5, 0.3, 0.35), 0.05, 3);
        stand(Look::Crate, 6364.5, 1668.6, Vec3::new(0.5, 0.3, 0.35), -0.08, 3);
        stand(Look::Bench, 6380.6, 1663.0, Vec3::new(0.75, 0.24, 0.2), std::f32::consts::FRAC_PI_2, 0);
    }
    stand(Look::JettyCharger, 2646.9, 2567.0, Vec3::new(0.22, 0.6, 0.22), 0.06, 0);
    // From the seat, the gap frames the far end of Long Bar.
    stand(Look::Bench, 5854.0, 2751.0, Vec3::new(1.05, 0.5 * crate::people::SEAT, 0.21), 0.74, 1);
    stand(Look::Cairn, 5856.2, 2756.5, Vec3::new(0.5, 0.6, 0.5), 0.2, 0);
    stand(Look::Cairn, 5859.3, 2753.6, Vec3::new(0.5, 0.6, 0.5), 1.3, 0);
    // Landmarks out of town.
    stand(Look::Mast, 1258.0, 2694.0, Vec3::new(0.35, 5.0, 0.35), 0.0, 0);
    stand(Look::Cairn, 2856.0, 1644.0, Vec3::new(0.5, 0.6, 0.5), 0.4, 0);
    // The old bunker beside the saddle, its door to the road, and the relay
    // somebody keeps running out of it.
    stand(Look::Bunker, 2840.5, 1650.0, Vec3::new(3.0, 1.1, 2.2), std::f32::consts::FRAC_PI_2, 0);
    stand(Look::Relay, RELAY.x, RELAY.y, Vec3::new(0.16, 2.7, 0.16), 0.3, 0);
    stand(Look::Crate, 2845.0, 1657.7, Vec3::new(0.32, 0.26, 0.32), 0.7, 1);
    stand(Look::Crate, MAST_SHELF.x, MAST_SHELF.y, Vec3::new(0.3, 0.2, 0.3), 0.3, 2);
    // A skiff up on trestles for the winter's work, and a box for the tools.
    stand(Look::Skiff, SKIFF.x, SKIFF.y, Vec3::new(0.74, 0.52, 2.2), 0.1, 0);
    stand(Look::Crate, 2639.4, 2455.4, Vec3::new(0.3, 0.3, 0.3), 0.4, 2);
    // Tango TV: the dish on the shoulder, a bench that looks out over the
    // bay beside it, and the set down in the village that it is all for.
    if world.place_named(TV_DISH).is_some() {
        stand(Look::Dish, DISH.x, DISH.y, Vec3::new(0.3, 2.2, 0.3), (RELAY - DISH).x.atan2((RELAY - DISH).y), 0);
        stand(Look::Crate, DISH_BOX.x, DISH_BOX.y, Vec3::new(0.32, 0.26, 0.32), 0.4, 1);
        let (seat, view) = (Vec2::new(2936.6, 2272.6), Vec2::new(2700.0, 2560.0));
        stand(Look::Bench, seat.x, seat.y, Vec3::new(1.05, 0.5 * crate::people::SEAT, 0.21), (view - seat).x.atan2((view - seat).y), 1);
        let to = Vec2::new(2594.0, 2372.0) - TELLY;
        stand(Look::Telly, TELLY.x, TELLY.y, Vec3::new(0.52, 0.86, 0.36), to.x.atan2(to.y), 0);
    }
    // The rescue hut halfway up the Saddle Road: door and bench to the view,
    // a charging post at the corner.
    let hut = Obstacle { look: Look::Hut, centre: Vec3::new(HUT_AT.x, 0.0, HUT_AT.y), half: Vec3::new(2.3, 1.25, 1.9), yaw: HUT_YAW, tint: 0 };
    let by_hut = |x: f32, z: f32| hut.centre.xz() + hut.dir_to_world(Vec3::new(x, 0.0, z)).xz();
    stand(Look::Hut, HUT_AT.x, HUT_AT.y, hut.half, HUT_YAW, 0);
    let (post, seat) = (by_hut(3.4, 2.3), by_hut(-3.9, 1.6));
    stand(Look::Charger, post.x, post.y, Vec3::new(0.22, 0.6, 0.22), HUT_YAW, 0);
    stand(Look::Bench, seat.x, seat.y, Vec3::new(0.75, 0.24, 0.2), HUT_YAW, 0);
    // The far places: a post at the head of the sound for whoever has to get
    // back over the pass, and somewhere to sit and look at each of them.
    if world.place_named(SOUND).is_some() {
        stand(Look::Charger, 1688.5, 1849.5, Vec3::new(0.22, 0.6, 0.22), 0.6, 0);
        for (seat, view) in [(Vec2::new(1696.0, 1836.0), Vec2::new(1500.0, 1600.0)), (Vec2::new(950.0, 1980.0), Vec2::new(700.0, 1700.0)), (Vec2::new(6306.0, 3243.5), Vec2::new(6500.0, 3600.0))] {
            stand(Look::Bench, seat.x, seat.y, Vec3::new(1.05, 0.5 * crate::people::SEAT, 0.21), (view - seat).x.atan2((view - seat).y), 1);
        }
    }
    // What stands of the whale on Wrack Sands whatever the sea has had off
    // it: the two feet of its jaw and the root of its tail. The rest is
    // loose things (`drift`).
    if let Some(yard) = crate::drift::Yard::find(world) {
        let turn = -yard.back.y.atan2(yard.back.x);
        for side in [-1.0, 1.0] {
            let foot = yard.nose + yard.back.perp() * crate::drift::JAW * side;
            stand(Look::Whale, foot.x, foot.y, Vec3::new(0.06, 0.24, 0.06), turn, 0);
        }
        let tail = yard.along(crate::drift::LONG);
        stand(Look::Whale, tail.x, tail.y, Vec3::new(0.3, 0.2, 0.09), turn, 1);
    }
    // Kettle Spring: the two boulders the runnel goes between, a rail for the
    // towels, somewhere to get your boots off and a lamp to do it by.
    if let Some(spring) = &world.spring {
        let (gap, down, pool) = (spring.plan.gap, spring.down(), spring.plan.pool);
        for (side, half) in [(-1.0, Vec3::new(0.95, 0.6, 1.3)), (1.0, Vec3::new(1.15, 0.8, 1.45))] {
            let at = gap + down.perp() * side * (crate::world::spring::GAP.x + half.x);
            stand(Look::Rock, at.x, at.y, half, down.x.atan2(down.y), (120.0 + 60.0 * side) as u8);
        }
        stand(Look::Line, TOWELS.x, TOWELS.y, Vec3::new(1.6, 0.95, 0.06), 0.25, 60);
        let (seat, lamp) = (pool + Vec2::new(6.4, -4.2), pool + Vec2::new(3.9, -6.9));
        stand(Look::Bench, seat.x, seat.y, Vec3::new(0.95, 0.5 * crate::people::SEAT, 0.21), (pool - seat).x.atan2((pool - seat).y), 1);
        stand(Look::StreetLamp, lamp.x, lamp.y, Vec3::new(0.08, 2.3, 0.08), (pool - lamp).x.atan2((pool - lamp).y), 0);
    }
    // Tern Holm: the light, its keepers' charging post and the bench that
    // looks back at the village, and at the end of the Bay Road the clock
    // that says when to go over.
    if world.place_named(HOLM).is_some() {
        stand(Look::Light, LIGHT.x, LIGHT.y, Vec3::new(1.5, 4.2, 1.5), PI, 0);
        stand(Look::Charger, 3140.4, 3202.6, Vec3::new(0.22, 0.6, 0.22), 0.4, 0);
        let bench = HOLM_BENCH;
        stand(Look::Bench, bench.x, bench.y, Vec3::new(1.05, 0.5 * crate::people::SEAT, 0.21), (VILLAGE - bench).x.atan2((VILLAGE - bench).y), 1);
        stand(Look::TideClock, TIDE_CLOCK.x, TIDE_CLOCK.y, Vec3::new(0.62, 1.15, 0.09), PI, 0);
    }
    // Tall poles over the sands, standing clear of the highest water: from
    // half tide up they are all there is to see of the road.
    for road in world.roads.iter().filter(|r| r.name == STRAND) {
        let (mut since, mut n) = (6.0, 0);
        for pair in road.pts.windows(2) {
            let (a, b) = (pair[0].xz(), pair[1].xz());
            since += a.distance(b);
            let along = (b - a).normalize_or_zero();
            let at = a + Vec2::new(-along.y, along.x) * if n % 2 == 0 { 1.0 } else { -1.0 } * (road.half_width + 1.1);
            let h = world.land_height(at.x, at.y);
            if since >= 9.0 && h < 0.6 {
                stand(Look::Post, at.x, at.y, Vec3::new(0.06, 0.5 * (1.3 - h), 0.06), heading_to(along), (n % 2) as u8);
                (since, n) = (0.0, n + 1);
            }
        }
    }
    // Marker poles down the gravel roads, one side then the other, so the
    // way still shows in fog and under snow.
    for road in world.roads.iter().filter(|r| r.kind == Surface::Gravel && r.name != "Jetty" && r.name != STRAND && !r.name.ends_with("Yard")) {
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
    // The job boards, one to a settlement, and what the regular loads fill: a drying
    // rack and a wool bin along the edge of the depot yard, and a trough
    // outside the pen. Each board looks at whoever drives into its yard.
    let facing = |d: Vec2| d.x.atan2(d.y);
    for (n, town) in Town::ALL.into_iter().enumerate().filter(|(_, t)| t.on(world)) {
        let (at, out) = town.board();
        stand(Look::JobBoard, at.x, at.y, Vec3::new(crate::board::half_width(town), 1.18, 0.08), facing(out), n as u8);
    }
    stand(Look::Store, 2605.4, 2383.4, Vec3::new(0.3, 0.8, 1.0), 0.1, FISH_RUN as u8);
    stand(Look::Store, 2605.4, 2386.1, Vec3::new(0.4, 0.36, 0.7), 0.1, WOOL_RUN as u8);
    if Town::Stavewick.on(world) {
        stand(Look::Store, 2605.6, 2388.6, Vec3::new(0.4, 0.4, 0.95), 0.1, PLANKS_RUN as u8);
        for (look, at, half, yaw, tint) in stavewick::things() {
            stand(look, at.x, at.y, half, yaw, tint);
        }
    }
    // By the end of the road at each place a bridge is wanted.
    for (k, span) in world.spans.iter().enumerate() {
        let (at, back) = (span.at(3.1, -5.0), -span.way());
        stand(Look::Works, at.x, at.y, Vec3::new(0.6, 0.85, 0.06), facing(back + span.way().perp() * -0.7), k as u8);
    }
    if world.deck.is_some() {
        let trough = PEN + FOLD_SOUTH * (PEN_HALF.y + 0.45) - FOLD_ALONG * 3.1;
        stand(Look::Store, trough.x, trough.y, Vec3::new(0.9, 0.2, 0.2), -FOLD_ALONG.y.atan2(FOLD_ALONG.x), FEED_RUN as u8);
    }
    for pitch in pitches(world) {
        for (end, side) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
            let at = pitch.at(Vec2::new(end * HALF.x, side * (POST + 0.05)));
            stand(Look::GoalPost, at.x, at.y, Vec3::new(0.05, TALL * 0.5, 0.05), facing(-pitch.along * end), (end > 0.0) as u8);
        }
    }
    // Cabbages, by the road above the steep end of each village: on the
    // nearest bit of verge to that with room for a table and a customer.
    for (east, near) in STALLS.into_iter().enumerate().take(if world.deck.is_some() { 2 } else { 1 }) {
        let level = (0..40 * 16).map(|k| near + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 16.0) * (k / 16) as f32 * 0.5).find(|&c| {
            clear_of_roads(c, 0.9)
                && world.slope_at(c.x, c.y) < 0.16
                && world.ground(c.x, c.y).water.is_none()
                && plots.iter().all(|(p, r)| p.distance(c) > r + 1.7)
        });
        let Some(c) = level else { continue };
        let road = world.roads.iter().flat_map(|r| &r.pts).map(|p| p.xz()).min_by(|a, b| a.distance(c).total_cmp(&b.distance(c))).unwrap_or(c + Vec2::Y);
        stand(Look::Stall, c.x, c.y, Vec3::new(0.72, 0.4, 0.3), facing(road - c), east as u8);
    }
    out.extend(afloat);
    out
}

/// About where the vegetable stalls go, west and east.
const STALLS: [Vec2; 2] = [Vec2::new(2734.0, 2420.0), Vec2::new(5350.0, 2418.0)];

fn stall(world: &World, east: bool) -> Option<&Obstacle> {
    world.obstacles.iter().find(|o| o.look == Look::Stall && o.tint == east as u8)
}

/// The middle of a cabbage in one of the four places on a stall.
fn stall_place(world: &World, east: bool, slot: usize) -> Option<Vec3> {
    let ob = stall(world, east)?;
    let r = ItemKind::Cabbage.build().0.y;
    Some(ob.centre + ob.dir_to_world(Vec3::new(-0.45 + 0.3 * slot as f32, 0.0, 0.06)) + Vec3::Y * (ob.half.y + r))
}

/// In front of a stall by the cabbage in this place, with elbow room for
/// whoever is there already.
fn stall_front(world: &World, east: bool, slot: usize) -> Option<Spot> {
    let ob = stall(world, east)?;
    let out = ob.dir_to_world(Vec3::Z).xz();
    let along = ob.dir_to_world(Vec3::X).xz() * 0.55 * (slot as f32 - 1.5);
    Some(Spot { at: ob.centre.xz() + along + out * (ob.half.z + 0.6),face: heading_to(-out), act: Act::Shop })
}

/// Where football is played: on the green below the houses, beside the
/// jetty road, and over the water by the wool shed.
pub fn pitches(world: &World) -> Vec<Pitch> {
    let mut all = Vec::new();
    if world.place_named(JETTY).is_some() {
        all.push(Pitch { ball: "saltgrass-ball", centre: Vec2::new(2656.0, 2444.0), along: Vec2::from_angle(PI / 8.0) });
    }
    if world.deck.is_some() {
        all.push(Pitch { ball: "ramsfold-ball", centre: Vec2::new(5452.0, 2417.0), along: Vec2::from_angle(7.0 * PI / 8.0) });
    }
    all
}

/// One of up to six places round the middle of a pitch, to stand until there
/// are enough for a game (`people::kickabout`).
fn kick_off(world: &World, town: Town, place: usize) -> Option<Spot> {
    let pitch = pitches(world).into_iter().find(|p| Town::at(p.centre) == town)?;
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
    let wanted: [(f32, f32, &[&str]); 20] = [
        (2611.0, 2392.0, &["Saltgrass Jetty", TV_DISH, "Lantern Point", WEST_SLIP]),
        (2646.0, 2399.0, &[TV_DISH, HUT,"Windy Saddle", "Cinder Strand"]),
        (2798.0, 2064.0, &["Windy Saddle", "Saltgrass Depot"]),
        (2853.0, 1663.0, &["Cinder Strand", HUT, "Saltgrass Depot"]),
        (2238.0, 2590.0, &["Lantern Point", "Mirror Tarn", "Saltgrass Depot"]),
        (2104.0, 2552.0, &["Mirror Tarn", "Lantern Point", "Saltgrass Depot"]),
        (2470.5, 2436.0, &[KETTLE_SPRING, "Lantern Point", "Saltgrass Depot"]),
        // The way to the ferry, and the posts of the low island.
        (3090.0, 2790.0, &[WEST_SLIP, HOLM, "Saltgrass Depot"]),
        (5240.0, 2470.0, &[WORKS, "Ramsfold", LAMP_ROOMS]),
        (5408.0, 2396.0, &[LAMP_ROOMS, EAST_SLIP]),
        (6074.0, 1994.0, &[LAMP_ROOMS, "Ramsfold", EAST_SLIP]),
        (5980.0, 2062.0, &[LAMP_ROOMS, TWIN_CAIRNS, "Ramsfold"]),
        (5720.0, 2990.0, &[LONG_BAR, TWIN_CAIRNS, "Ramsfold"]),
        // The far ends.
        (1955.0, 2592.0, &["Stavewick", SOUND, "Lantern Point", "Saltgrass Depot"]),
        (1764.0, 1906.0, &["Stavewick", SOUND, "Saltgrass Depot"]),
        (1696.0, 1852.0, &[GANNET_NECK, "Saltgrass Depot"]),
        (1270.0, 2690.0, &[GANNET_NECK, "Saltgrass Depot"]),
        (5506.0, 2380.0, &[LONG_BAR, "Ramsfold", LAMP_ROOMS]),
        // Where the Saddle Road passes the dish, and the foot of the Dish Road.
        (2938.0, 2256.0, &["Windy Saddle", HUT, "Saltgrass Depot", WEST_SLIP]),
        (2858.0, 2484.0, &[TV_DISH, "Saltgrass Depot", WEST_SLIP]),
    ];
    let mut signs = Vec::new();
    let mut posts = Vec::new();
    for (x, z, names) in wanted {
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

/// The loose things the island starts with, each where somebody left it:
/// what the errands are about (a file each under `island/errands/`), the
/// rest (`island/stock/`), then what the regular loads go round in
/// (`island/runs/`). Each has a tag of its own, which is how a save finds
/// it again.
pub fn stock(world: &World) -> Vec<Item> {
    let mut all = errands::things(world);
    all.extend(stock::things(world));
    all.extend(runs::things(world));
    all
}

/// A thing of this kind lying on the ground at `(x, z)`, turned `yaw`.
fn on(world: &World, kind: ItemKind, x: f32, z: f32, yaw: f32) -> Item {
    Item::on_ground(kind, world, x, z, yaw)
}

/// Where in a list of things the one with this tag is.
pub fn tagged(items: &[Item], tag: &str) -> Option<usize> {
    items.iter().position(|i| i.tag == tag)
}

/// Just outside the front door of the building nearest a spot.
fn door(world: &World, near: Vec2, look: Look) -> Vec2 {
    world
        .obstacles
        .iter()
        .filter(|o| o.look == look)
        .min_by(|a, b| a.centre.xz().distance(near).total_cmp(&b.centre.xz().distance(near)))
        .map(|o| o.centre.xz() + o.dir_to_world(Vec3::Z).xz() * (o.half.z + 0.9))
        .unwrap_or(near)
}

/// The top of the crate nearest a spot, where a parcel can be set down.
fn crate_top(world: &World, near: Vec2) -> Vec3 {
    world
        .obstacles
        .iter()
        .filter(|o| o.look == Look::Crate)
        .min_by(|a, b| a.centre.xz().distance(near).total_cmp(&b.centre.xz().distance(near)))
        .map(|o| o.centre + Vec3::Y * (o.half.y + ItemKind::Parcel.build().0.y + 0.002))
        .unwrap_or(Vec3::new(near.x, world.height(near.x, near.y) + 0.1, near.y))
}

/// Where a thing of this kind rests when it is set down on the ground at a spot.
fn laid(world: &World, kind: ItemKind, at: Vec2) -> Vec3 {
    Vec3::new(at.x, world.height(at.x, at.y) + kind.build().0.y + 0.002, at.y)
}

fn build(kind: Kind, height: f32, bulk: f32, tail: f32, lids: f32, colours: [u32; 6], extra: Extra) -> Build {
    let [fur, pale, paws, hair, top, legs] = colours;
    Build { kind, height, bulk, tail, lids, fur, pale, paws, hair, top, legs, cut: Cut::Jumper, trim: pale, extra, face: Features { iris: 0x8a5a2c, marking: Marking::Plain, mark: hair, hair: Hair::Bare, rest: 0.1, wry: 0.0, fang: false } }
}

/// Who lives here, what their days look like, and what each is waiting for.
/// People with a part of their own to play are a file each under
/// `island/residents/`, the rest of the neighbours a file to a house under
/// `island/households/`, and errands a file each under `island/errands/`.
pub fn people(world: &World) -> (Vec<Resident>, Vec<Errand>) {
    let mut all = residents::residents(world);
    all.extend(households::everybody(world));
    crate::people::rooms::move_in(&mut all, world);
    (all, errands::errands(world))
}

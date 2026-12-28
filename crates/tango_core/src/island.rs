// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The authored shape of the two islands: landforms, roads, named places and
//! what stands in the settlements. Everything else grows from this plan.
//!
//! West is the high volcanic island with the harbour village in its southern
//! bay. East, across the Narrows, is the low green island: sheep country,
//! with the hamlet of Ramsfold above its landing and grow rooms in the old
//! bunker on the hill. A ferry runs between the two slips.

use crate::cargo::{Item, ItemKind};
use crate::people::{Act, Build, Errand, Extra, Kind, Plan, Resident, Spot, Stage, heading_to};
use crate::noise::{fbm, smoothstep};
use crate::world::{BurnPlan, Bump, Finger, Growth, Lake, Layout, Look, Obstacle, Place, PlaceKind, RoadPlan, Sign, Surface, Tuft, WORLD_D, WORLD_W, World};
use glam::{Vec2, Vec3, Vec3Swizzles};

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
/// The radio relay at the top of the Saddle Road.
pub const RELAY: Vec2 = Vec2::new(2844.3, 1655.5);
/// Which of [`people`]'s errands is which.
pub const PAINT_ERRAND: usize = 0;
pub const RELAY_ERRAND: usize = 1;
/// The lost things, in the order [`people`] lists them after the parcels.
pub const FLOAT_ERRAND: usize = 2;
pub const LAMP_ERRAND: usize = 3;
pub const PADDLE_ERRAND: usize = 4;
/// Where each lost thing lies until somebody brings it in.
pub const FLOAT_AT: Vec2 = Vec2::new(2622.0, 596.0);
pub const LAMP_AT: Vec2 = Vec2::new(1259.6, 2695.2);
pub const PADDLE_AT: Vec2 = Vec2::new(2150.0, 2262.0);
const VILLAGE: Vec2 = Vec2::new(2600.0, 2400.0);
/// The hamlet above the east landing, where the Fold Road passes the wool shed.
pub const RAMSFOLD: Vec2 = Vec2::new(5420.0, 2400.0);
/// The seaward ends of the two ferry slips. The ferry runs straight between them.
pub const SLIP_WEST: Vec2 = Vec2::new(3650.0, 2505.0);
pub const SLIP_EAST: Vec2 = Vec2::new(5150.0, 2480.0);
pub const WEST_SLIP: &str = "Narrows Slip";
pub const EAST_SLIP: &str = "Ramsfold Landing";
pub const LAMP_ROOMS: &str = "Lamp Rooms";
/// The belt for the carding engine, and the crate of greens for the depot.
pub const BELT_ERRAND: usize = 5;
pub const GREENS_ERRAND: usize = 6;
pub const HALLA: usize = 4;
pub const SORREL: usize = 5;
pub const BRAM: usize = 6;
pub const KAEDE: usize = 7;
/// Along the Fold Road through Ramsfold, and square across it to the south.
pub const FOLD_ALONG: Vec2 = Vec2::new(0.943, -0.333);
pub const FOLD_SOUTH: Vec2 = Vec2::new(0.333, 0.943);
/// The sheep pen, north of the road at the west end of the hamlet.
pub const PEN: Vec2 = Vec2::new(5395.8, 2391.6);
pub const PEN_HALF: Vec2 = Vec2::new(6.0, 4.5);
/// Where the greens were left for collection, outside the Lamp Rooms.
pub const GREENS_AT: Vec2 = Vec2::new(6366.2, 1667.4);

/// A point on a slip: `back` metres inland of its seaward end and `side`
/// metres to the south of its centreline.
pub fn on_slip(east: bool, back: f32, side: f32) -> Vec2 {
    let axis = (SLIP_EAST - SLIP_WEST).normalize();
    let south = Vec2::new(-axis.y, axis.x);
    if east { SLIP_EAST + axis * back + south * side } else { SLIP_WEST - axis * back + south * side }
}
pub const HUT: &str = "Halfway Hut";
/// Who is who in [`people`], for the things only they do.
pub const MARO: usize = 0;
pub const TOVE: usize = 1;
pub const IBUKI: usize = 2;
pub const RENN: usize = 3;

/// Favourite outings, in order. The old mast, boat skids and fishing
/// grounds have personal connections, even before anything turns up there.
pub fn outings(who: usize) -> &'static [&'static str] {
    match who {
        MARO => &["Lantern Point", HUT, WEST_SLIP],
        TOVE => &["Mirror Tarn", JETTY],
        IBUKI => &["Cinder Strand", WEST_SLIP],
        RENN => &["The Kettle", "Cinder Strand", HUT],
        HALLA => &[EAST_SLIP, WEST_SLIP, "Ramsfold"],
        SORREL => &[LAMP_ROOMS, EAST_SLIP],
        BRAM => &[LAMP_ROOMS, EAST_SLIP],
        KAEDE => &["Ramsfold", EAST_SLIP],
        _ => &[],
    }
}
/// The two dinner tins in [`stock`], by tag: one goes up the hill full each
/// afternoon, the other comes down empty.
pub const TINS: [&str; 2] = ["dinner-tin", "spare-tin"];

/// What a neighbour would say somebody is doing at their work, for a
/// viewer who has not met them. `under_way` is whether the ferry is.
pub fn work_line(who: usize, act: crate::people::Act, at: Vec2, under_way: bool) -> Option<&'static str> {
    use crate::people::Act::*;
    let near = |p: Vec2, r: f32| at.distance(p) < r;
    Some(match (who, act) {
        (MARO, Stand) if near(SKIFF, 8.0) => "seeing how Tove's skiff is coming on",
        (MARO, Stand) => "keeping an eye on the depot yard",
        (MARO, Sort) => "going through the sorting crate",
        (TOVE, Sand) => "rubbing down her skiff",
        (TOVE, Paint) => "painting her skiff",
        (IBUKI, Fish) => "fishing off the end of the jetty",
        (IBUKI, Sort) => "seeing to his gear",
        (RENN, Tinker) => "at work on the relay",
        (RENN, Listen) => "listening to the relay run",
        (RENN, Stand) => "looking out over the bay",
        (HALLA, _) if under_way => "at the wheel",
        (HALLA, _) => "waiting on sailing time",
        (SORREL, Stand) if near(SLIP_EAST, 60.0) => "waiting for the boat to come in",
        (SORREL, Stand) if near(crate::flock::WALK, 30.0) => "standing among her sheep",
        (SORREL, Stand) => "minding the pen gate",
        (SORREL, Sort) => "seeing to the pen",
        (BRAM, Tinker) => "at the carding engine",
        (BRAM, Listen) => "listening to the carding engine run",
        (BRAM, Sort) => "sorting fleece",
        (KAEDE, Sort) => "picking over the salad trays",
        (KAEDE, Tinker) => "seeing to the lamps",
        (KAEDE, Stand) => "taking the air outside the Lamp Rooms",
        _ => return None,
    })
}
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

fn dome(x: f32, z: f32, r: f32, h: f32) -> Bump {
    Bump { x, z, r, h, cone: 0.0 }
}
fn cone(x: f32, z: f32, r: f32, h: f32) -> Bump {
    Bump { x, z, r, h, cone: 1.0 }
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
    ];
    let lakes = vec![
        Lake { centre: Vec2::new(2080.0, 2200.0), radius: 115.0, level: 4.0 },
    ];
    Layout { bumps, lakes, roads: roads(), burns: burns(), places: places(), pads: vec![(VILLAGE, 190.0), (RAMSFOLD, 120.0)] }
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
            through: vec![(2600.0, 2398.0), (2597.0, 2384.0), (2594.0, 2362.0)],
        },
        // A stone jetty out into the bay.
        RoadPlan {
            name: "Jetty",
            kind: Surface::Gravel,
            half_width: 2.2,
            max_grade: 0.16,
            through: vec![(2622.0, 2404.0), (2632.0, 2440.0), (2640.0, 2500.0), (2644.0, 2570.0)],
        },
        // The long way over the island: gravel, with switchbacks.
        RoadPlan {
            name: "Saddle Road",
            kind: Surface::Gravel,
            half_width: 2.0,
            max_grade: 0.15,
            through: vec![
                (2640.0, 2408.0),
                (2700.0, 2330.0),
                (2800.0, 2280.0),
                (2880.0, 2180.0),
                (2820.0, 2080.0),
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
        // The lay-by cut into the hill for the rescue hut.
        RoadPlan {
            name: "Hut Yard",
            kind: Surface::Gravel,
            half_width: 7.0,
            max_grade: 0.03,
            through: vec![(2805.5, 2070.0), (2808.0, 2062.0), (2811.0, 2052.0)],
        },
        // The short way: a rutted track straight up the hill.
        RoadPlan {
            name: "Goat Track",
            kind: Surface::Dirt,
            half_width: 1.2,
            max_grade: 0.5,
            through: vec![(2668.0, 2372.0), (2660.0, 2200.0), (2740.0, 1950.0), (2820.0, 1760.0), (2850.0, 1655.0)],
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
        // Up to the tarn.
        RoadPlan {
            name: "Tarn Track",
            kind: Surface::Dirt,
            half_width: 1.2,
            max_grade: 0.3,
            through: vec![(2100.0, 2560.0), (2125.0, 2420.0), (2165.0, 2330.0), (2166.0, 2290.0), (2156.0, 2266.0)],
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
        // The yard in front of the wool shed.
        RoadPlan {
            name: "Fold Yard",
            kind: Surface::Gravel,
            half_width: 6.0,
            max_grade: 0.03,
            through: vec![(5420.3, 2400.9), (5424.0, 2411.3), (5427.3, 2420.7)],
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
            through: vec![(6062.0, 1878.0), (6042.0, 1955.0), (6030.0, 2024.0), (6052.0, 2095.0), (6125.0, 2150.0), (6150.0, 2215.0), (6128.0, 2290.0), (6148.0, 2350.0), (6150.0, 2450.0), (6152.0, 2520.0), (6158.0, 2600.0)],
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
    vec![
        Place {
            name: "Saltgrass Depot",
            kind: PlaceKind::Depot,
            pos: Vec2::new(2594.0, 2364.0),
            radius: 9.0,
            note: "Home. The yard charger works if you park close. The Bay Road runs both ways round the water, and the gravel behind the houses climbs towards the notch in the skyline.",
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
            note: "A rescue hut on the one level shelf of the climb, about halfway. Somebody keeps the stove laid and the charging post live. From the bench the whole bay is laid out below, and the hard part of the road is still above.",
            charger: true,
        },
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
            "Lantern Point",
            PlaceKind::Shore,
            1266.0,
            2700.0,
            14.0,
            "The western tip. The Point Road ends at the old signal mast and the sea takes over.",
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
        place(
            LAMP_ROOMS,
            PlaceKind::Lookout,
            6373.0,
            1667.0,
            15.0,
            "An old gun bunker dug into the Table, turned into grow rooms: salad under pink lamps the whole year round. The yard has its back to the hill and looks east over nothing but open sea; the bench is there for that.",
        ),
    ]
}

/// Houses, sheds and other solid things, stood on the finished ground.
pub fn furnish(world: &World) -> Vec<Obstacle> {
    let mut out = Vec::new();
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
    // The depot shed and its charger post, beside the yard.
    stand(Look::Depot, 2583.0, 2366.0, Vec3::new(4.5, 2.2, 7.0), 0.13, 0);
    stand(Look::Charger, 2590.6, 2358.0, Vec3::new(0.22, 0.6, 0.22), 0.13, 0);
    stand(Look::Crate, 2589.5, 2374.5, Vec3::new(0.45, 0.4, 0.6), 0.5, 1);
    stand(Look::Crate, 2589.2, 2376.2, Vec3::new(0.4, 0.3, 0.4), 1.1, 2);
    // Houses line the Bay Road through the village, doors to the street,
    // with a second row climbing the slope behind.
    let bay = &world.roads[0];
    let clear_of_roads = |c: Vec2, reach: f32| {
        world.roads.iter().all(|r| r.pts.iter().all(|p| Vec2::new(p.x, p.z).distance(c) > reach + r.half_width + 1.0))
    };
    // What already has its ground: the depot, and in Ramsfold the wool
    // shed, its yard and the sheep pen.
    let shed_at = RAMSFOLD + FOLD_ALONG * 16.5 + FOLD_SOUTH * 14.0;
    let mut plots: Vec<(Vec2, f32)> = vec![(Vec2::new(2583.0, 2366.0), 9.0), (shed_at, 8.0), (PEN, 9.5), (RAMSFOLD + FOLD_SOUTH * 14.0, 9.0)];
    let mut tint = 0u8;
    // Every house that gets built: where, half its footprint, which way
    // its door faces and whether it is one of the harbour's.
    let mut houses: Vec<(Vec2, Vec2, f32, bool)> = Vec::new();
    let mut afloat: Vec<Obstacle> = Vec::new();
    let fold = world.roads.iter().find(|r| r.name == "Fold Road");
    let streets = [(Some(bay), VILLAGE, 175.0), (fold, RAMSFOLD, 96.0)];
    for (street, middle, within) in streets.into_iter().filter_map(|(r, m, w)| r.map(|r| (r, m, w))) {
    let bay = street;
    let mut since = 0.0;
    for pair in bay.pts.windows(2) {
        let (a, b) = (Vec2::new(pair[0].x, pair[0].z), Vec2::new(pair[1].x, pair[1].z));
        since += a.distance(b);
        if a.distance(middle) > within || since < 17.0 {
            continue;
        }
        since = 0.0;
        let along = (b - a).normalize();
        let uphill = Vec2::new(along.y, -along.x) * if along.x < 0.0 { 1.0 } else { -1.0 };
        for (side, back) in [(1.0, 0.0), (-1.0, 0.0), (1.0, 15.0)] {
            tint = tint.wrapping_add(1);
            let pick = |salt: u32| world.scatter(a.x as i32, a.y as i32 + back as i32, salt + side as u32);
            if pick(71) < 0.28 {
                continue;
            }
            let (hx, hz) = (3.1 + pick(72) * 1.3, 2.6 + pick(73) * 0.7);
            let out = uphill * side;
            let centre = a + out * (bay.half_width + 3.2 + hz + back);
            let reach = hx.hypot(hz);
            let g = world.ground(centre.x, centre.y);
            if g.height < 3.0 || world.slope_at(centre.x, centre.y) > 0.4 || !clear_of_roads(centre, reach) {
                continue;
            }
            if plots.iter().any(|(c, r)| c.distance(centre) < r + reach + 1.5) {
                continue;
            }
            plots.push((centre, reach));
            // The door is on the local +z wall: turn it to face the street.
            let yaw = (-out.x).atan2(-out.y) + (pick(74) - 0.5) * 0.12;
            stand(Look::House, centre.x, centre.y, Vec3::new(hx, 1.5, hz), yaw, tint % 6);
            houses.push((centre, Vec2::new(hx, hz), yaw, middle == VILLAGE));
            // Some yards have a shed out the back.
            if back == 0.0 && pick(75) > 0.62 {
                let spot = centre + out * (hz + 3.4) + along * (hx * 0.5);
                if clear_of_roads(spot, 2.8) && plots.iter().all(|(c, r)| c.distance(spot) > r + 3.2) {
                    plots.push((spot, 2.8));
                    stand(Look::Shed, spot.x, spot.y, Vec3::new(2.0, 1.1, 1.5), yaw + 0.3, (tint + 3) % 6);
                }
            }
        }
    }
    }
    // What gathers round a house that is lived in or was: a lean-to, the
    // oil tank, firewood, washing, and by the harbour the gear of the
    // fishing. Each stands close in against its own walls, clear of the
    // door, the roads and the neighbours.
    plots.push((SKIFF, 6.0));
    for &(centre, half, yaw, harbour) in &houses {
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
        }
    }
    // Lamps on poles down the village streets, one side then the other.
    for (street, middle, within) in streets.into_iter().filter_map(|(r, m, w)| r.map(|r| (r, m, w))) {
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
                let p = from + across * side * (d + 4.5);
                afloat.push(Obstacle { look: Look::Boat, centre: Vec3::new(p.x, world.water_level(p.x, p.y) + 0.12, p.y), half: Vec3::new(0.85, 0.42, 2.5), yaw: yaw + 0.5 * side + 0.2, tint: (side > 0.0) as u8 });
            }
        }
        let lamp = end + along * 1.2 - across * 3.4;
        stand(Look::StreetLamp, lamp.x, lamp.y, Vec3::new(0.08, 2.3, 0.08), across.x.atan2(across.y), 0);
        let pots = end - along * 9.0 - across * 4.6;
        stand(Look::Pots, pots.x, pots.y, Vec3::new(0.62, 0.5, 0.62), yaw + 0.4, 7);
        let more = end - along * 10.6 - across * 4.9;
        stand(Look::Pots, more.x, more.y, Vec3::new(0.62, 0.32, 0.62), yaw - 0.3, 3);
    }
    // The ferry: a board with the times at each slip, and the skipper's
    // house above the west one.
    if world.deck.is_some() {
        for east in [false, true] {
            let at = on_slip(east, 22.0, 4.9);
            stand(Look::Timetable, at.x, at.y, Vec3::new(0.55, 0.95, 0.05), heading_to(on_slip(east, 30.0, 0.0) - on_slip(east, 0.0, 0.0)), east as u8);
        }
        stand(Look::House, 3527.3, 2511.5, Vec3::new(3.3, 1.5, 2.8), 0.35, 3);
        // Ramsfold: the wool shed with its door to the yard, the carding
        // engine by the door, a crate for the fleeces and a charging post.
        let door_wall = shed_at - FOLD_ALONG * 5.0;
        stand(Look::Depot, shed_at.x, shed_at.y, Vec3::new(4.0, 2.0, 5.0), (-FOLD_ALONG.x).atan2(-FOLD_ALONG.y), 1);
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
    // The rescue hut halfway up the Saddle Road: door and bench to the view,
    // a charging post at the corner.
    let hut = Obstacle { look: Look::Hut, centre: Vec3::new(HUT_AT.x, 0.0, HUT_AT.y), half: Vec3::new(2.3, 1.25, 1.9), yaw: HUT_YAW, tint: 0 };
    let by_hut = |x: f32, z: f32| hut.centre.xz() + hut.dir_to_world(Vec3::new(x, 0.0, z)).xz();
    stand(Look::Hut, HUT_AT.x, HUT_AT.y, hut.half, HUT_YAW, 0);
    let (post, seat) = (by_hut(3.4, 2.3), by_hut(-3.9, 1.6));
    stand(Look::Charger, post.x, post.y, Vec3::new(0.22, 0.6, 0.22), HUT_YAW, 0);
    stand(Look::Bench, seat.x, seat.y, Vec3::new(0.75, 0.24, 0.2), HUT_YAW, 0);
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
    out.extend(afloat);
    out
}

/// Whether a spot is clear of everything already standing, by `room` metres.
fn clear_of_things(world: &World, at: Vec2, room: f32) -> bool {
    world.obstacles_near(at.x, at.y).all(|o| {
        let q = o.to_local(Vec3::new(at.x, o.centre.y, at.y)).abs();
        q.x > o.half.x + room || q.z > o.half.z + room
    })
}

/// The signposts at the junctions, and the posts they stand on. Each board
/// is worked out from the roads as built: which way the route sets off, and
/// how far it is.
pub fn signs(world: &World) -> (Vec<Sign>, Vec<Obstacle>) {
    let wanted: [(f32, f32, &[&str]); 10] = [
        (2611.0, 2392.0, &["Saltgrass Jetty", "Windy Saddle", "Lantern Point", WEST_SLIP]),
        (2646.0, 2399.0, &[HUT, "Windy Saddle", "Cinder Strand"]),
        (2798.0, 2064.0, &["Windy Saddle", "Saltgrass Depot"]),
        (2853.0, 1663.0, &["Cinder Strand", HUT, "Saltgrass Depot"]),
        (2238.0, 2590.0, &["Lantern Point", "Mirror Tarn", "Saltgrass Depot"]),
        (2104.0, 2552.0, &["Mirror Tarn", "Lantern Point", "Saltgrass Depot"]),
        // The way to the ferry, and the posts of the low island.
        (3090.0, 2790.0, &[WEST_SLIP, "Saltgrass Depot"]),
        (5240.0, 2470.0, &["Ramsfold", LAMP_ROOMS]),
        (5408.0, 2396.0, &[LAMP_ROOMS, EAST_SLIP]),
        (6074.0, 1994.0, &[LAMP_ROOMS, "Ramsfold", EAST_SLIP]),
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

/// How likely a rock is at a spot: ribs of bedrock come in bands and show
/// most where the land is steep or high.
fn rockiness(world: &World, x: f32, z: f32, slope: f32, h: f32) -> f32 {
    let rib = fbm(x / 95.0, z / 95.0, 3, world.seed ^ 81);
    (0.012 + 0.11 * smoothstep(0.35, 0.85, slope) + 0.17 * smoothstep(0.2, 0.5, rib) * smoothstep(0.08, 0.3, slope) + 0.05 * smoothstep(140.0, 300.0, h)).min(0.3)
}

/// What stands on the island that nobody built: boulders and ribs of rock
/// wherever the ground is steep or broken, and willow thickets in the
/// hollows out of the wind. All of it is solid.
pub fn wild(world: &World) -> Vec<Obstacle> {
    const STEP: f32 = 9.0;
    let mut out = Vec::new();
    for iz in 0..(WORLD_D / STEP) as i32 {
        for ix in 0..(WORLD_W / STEP) as i32 {
            let r = |salt: u32| world.scatter(ix, iz, salt);
            let (x, z) = ((ix as f32 + r(83)) * STEP, (iz as f32 + r(84)) * STEP);
            let h = world.landform(x, z);
            if h < 0.8 {
                continue;
            }
            let at = Vec2::new(x, z);
            let slope = world.slope_at(x, z);
            // Where a road was cut into the hill, the bank shows the bedrock.
            let shaped = world.road_shaped(x, z);
            let cutting = if shaped > 0.0 { smoothstep(0.6, 3.0, h - world.height(x, z)) * smoothstep(0.0, 0.25, shaped) } else { 0.0 };
            let rock = r(85) < rockiness(world, x, z, slope, h) + 0.3 * cutting;
            // Willows want shelter, soil and not too much height.
            let willow = !rock
                && h > 4.0
                && h < 190.0
                && slope < 0.55
                && r(87) < 0.75 * smoothstep(-0.15, 0.2, fbm(x / 60.0, z / 60.0, 2, world.seed ^ 86))
                && r(87) < 0.75 * smoothstep(2.2, 6.0, world.shelter(x, z));
            if !rock && !willow {
                continue;
            }
            if !world.off_road(x, z, 3.2) || world.settled(at) || world.places.iter().any(|p| p.kind != PlaceKind::Summit && p.pos.distance(at) < p.radius + 6.0) {
                continue;
            }
            let g = world.ground(x, z);
            if g.water.is_some() || g.surface == Surface::Water || !clear_of_things(world, at, 4.0) {
                continue;
            }
            if rock {
                // Mostly stones a wheel can find; now and then a real boulder.
                let big = r(88);
                let s = (0.16 + 1.5 * big.powi(4)) * (1.0 + 0.5 * smoothstep(0.5, 0.9, slope));
                let half = Vec3::new(s * (0.8 + 0.5 * r(89)), s * (0.5 + 0.4 * r(90)), s * (0.8 + 0.5 * r(91)));
                out.push(Obstacle { look: Look::Rock, centre: Vec3::new(x, g.height + half.y * 0.45, z), half, yaw: r(92) * std::f32::consts::TAU, tint: (r(93) * 255.0) as u8 });
            } else if g.surface == Surface::Grass || g.surface == Surface::Mud {
                let half = Vec3::new(0.8 + 0.7 * r(89), 0.55 + 0.45 * r(90), 0.8 + 0.7 * r(91));
                out.push(Obstacle { look: Look::Willow, centre: Vec3::new(x, g.height + half.y * 0.8, z), half, yaw: r(92) * std::f32::consts::TAU, tint: (r(93) * 255.0) as u8 });
            }
        }
    }
    out
}

/// The low growth that gives the turf its texture, for one patch of the
/// island: tawny tussocks, heath where it is steep or high, lupine where it
/// is damp and sheltered. A wheel goes straight over all of it. Asking for
/// neighbouring patches gives growth that meets without a seam.
pub fn cover_in(world: &World, min: Vec2, max: Vec2) -> Vec<Tuft> {
    const STEP: f32 = 2.8;
    let mut out = Vec::new();
    for iz in (min.y / STEP).floor() as i32 - 1..=(max.y / STEP).ceil() as i32 {
        for ix in (min.x / STEP).floor() as i32 - 1..=(max.x / STEP).ceil() as i32 {
            let r = |salt: u32| world.scatter(ix, iz, salt);
            let (x, z) = ((ix as f32 + r(94)) * STEP, (iz as f32 + r(95)) * STEP);
            if x < min.x || x >= max.x || z < min.y || z >= max.y {
                continue;
            }
            let h = world.landform(x, z);
            if !(2.5..380.0).contains(&h) {
                continue;
            }
            // Thick in places and thin in others, never quite bare.
            let patch = fbm(x / 48.0, z / 48.0, 3, world.seed ^ 96);
            if r(97) > 0.12 + 0.7 * smoothstep(-0.2, 0.3, patch) {
                continue;
            }
            if !world.off_road(x, z, 0.7) || world.settled(Vec2::new(x, z)) && r(101) < 0.8 {
                continue;
            }
            let g = world.ground(x, z);
            if g.surface != Surface::Grass || g.water.is_some() {
                continue;
            }
            let slope = world.slope_at(x, z);
            let kind = if h < 120.0 && r(98) < 0.45 * smoothstep(1.5, 5.0, world.shelter(x, z)) * smoothstep(0.0, 0.3, fbm(x / 21.0, z / 21.0, 2, world.seed ^ 102)) {
                Growth::Lupine
            } else if r(99) < 0.15 + 0.6 * smoothstep(0.3, 0.6, slope).max(smoothstep(110.0, 220.0, h)) {
                Growth::Heath
            } else {
                Growth::Tussock
            };
            out.push(Tuft { kind, pos: Vec3::new(x, g.height, z), size: 0.7 + 0.6 * r(100) });
        }
    }
    out
}

/// The loose things the island starts with, each where somebody left it.
pub fn stock(world: &World) -> Vec<Item> {
    // Each has a tag of its own, which is how a save finds it again. A new
    // thing can go anywhere in this list; a tag is never used twice.
    let on = |kind, x: f32, z: f32, yaw: f32, tag| Item::on_ground(kind, world, x, z, yaw).tagged(tag);
    vec![
        // The jetty charger's battery, waiting in the depot yard for a lift.
        on(ItemKind::Battery, 2596.4, 2373.9, 0.4, "jetty-battery"),
        on(ItemKind::Parcel, 2590.9, 2375.4, 1.2, "hull-paint"),
        on(ItemKind::Parcel, 2591.1, 2373.2, 0.2, "relay-part"),
        on(ItemKind::Tote, 2641.4, 2562.5, 2.0, "jetty-tote"),
        // Things the island lost and has not missed yet: a net float thrown
        // up on the black sand, the lamp off the old signal mast, and a
        // paddle left where a boat was last pulled out of the tarn.
        on(ItemKind::Float, FLOAT_AT.x, FLOAT_AT.y, 0.7, "net-float"),
        on(ItemKind::Lamp, LAMP_AT.x, LAMP_AT.y, 2.2, "signal-lamp"),
        on(ItemKind::Paddle, PADDLE_AT.x, PADDLE_AT.y, 0.9, "tarn-paddle"),
        // Renn's dinner, on the sorting crate until the depot's cooler takes
        // it up, and yesterday's tin waiting by the relay to come down.
        shelved(world, false, 0).tagged(TINS[0]),
        shelved(world, true, 1).tagged(TINS[1]),
        // A parcel for across the water, and what the far island sends back.
        on(ItemKind::Parcel, 2592.6, 2374.4, 2.6, "drive-belt"),
        on(ItemKind::Greens, GREENS_AT.x, GREENS_AT.y, 0.2, "lamp-room-greens"),
        // Timber for mending, two bundles to a stack: against the depot's
        // yard wall, and in the wool shed yard across the water.
        on(ItemKind::Boards, 2588.75, 2368.2, 0.13, "depot-boards-a"),
        on(ItemKind::Boards, 2589.05, 2368.3, 0.13, "depot-boards-b"),
        on(ItemKind::Boards, 5431.0, 2412.0, 0.3, "ramsfold-boards-a"),
        on(ItemKind::Boards, 5431.3, 2412.1, 0.3, "ramsfold-boards-b"),
    ]
}

/// Where in a list of things the one with this tag is.
pub fn tagged(items: &[Item], tag: &str) -> Option<usize> {
    items.iter().position(|i| i.tag == tag)
}

fn shelved(world: &World, mast: bool, slot: usize) -> Item {
    let mut tin = Item::at(ItemKind::Tin, tin_shelf(world, mast, slot).0, glam::Quat::IDENTITY);
    tin.carried = true;
    tin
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
    Build { kind, height, bulk, tail, lids, fur, pale, paws, hair, top, legs, extra }
}

/// Who lives here, what their days look like, and what each is waiting for.
/// Each errand names the thing in [`stock`] it is about by its tag.
pub fn people(world: &World) -> (Vec<Resident>, Vec<Errand>) {
    use std::f32::consts::{FRAC_PI_2, PI};
    let spot = |x: f32, z: f32, face: f32, act| Spot { at: Vec2::new(x, z), face, act };
    let round = |spots: Vec<Spot>, dwell: f32| Plan::Round { spots, dwell };
    let hm = |h: f32, m: f32| h * 60.0 + m;

    // The skiff's road side, bow to stern, facing the hull.
    let skiff = world.obstacles.iter().find(|o| o.look == Look::Skiff).copied();
    let beside = |across: f32, along: f32| skiff.map_or(SKIFF, |o| o.centre.xz() + o.dir_to_world(Vec3::new(across, 0.0, along)).xz());
    let hull = skiff.map_or(FRAC_PI_2, |o| heading_to(o.dir_to_world(Vec3::X).xz()));
    let at_hull = |along: f32| Spot { at: beside(-1.28, along), face: hull, act: Act::Sand };
    let paint_box = crate_top(world, Vec2::new(2639.4, 2455.4));
    let relay_box = crate_top(world, Vec2::new(2845.0, 1657.7));

    let yard = vec![
        spot(2589.3, 2377.4, 0.0, Act::Sort),
        spot(2584.6, 2374.3, -0.2, Act::Stand),
        spot(2600.8, 2378.0, -FRAC_PI_2, Act::Stand),
    ];
    let jetty = vec![
        spot(2643.6, 2571.0, PI, Act::Fish),
        spot(2643.6, 2571.0, PI, Act::Fish),
        spot(2642.3, 2562.6, -FRAC_PI_2, Act::Sort),
    ];
    let mast = Vec2::new(2845.1, 1654.9);
    let saddle = vec![
        spot(mast.x, mast.y, heading_to(RELAY - mast), Act::Tinker),
        spot(2845.6, 1660.2, PI, Act::Stand),
        spot(mast.x, mast.y, heading_to(RELAY - mast), Act::Tinker),
    ];
    // Ramsfold: the pen gate and the far corner of the pen for Sorrel, the
    // engine, the fleece crate and the yard for Bram.
    let shed_door = RAMSFOLD + FOLD_ALONG * 11.5 + FOLD_SOUTH * 14.0;
    let engine_at = shed_door + FOLD_SOUTH * 3.3 - FOLD_ALONG * 0.6;
    let fleece_box = crate_top(world, shed_door - FOLD_SOUTH * 3.1 - FOLD_ALONG * 0.5);
    let pen_side = vec![
        // Beside the gate, not in it: the flock comes through there.
        Spot { at: PEN + FOLD_SOUTH * (PEN_HALF.y + 1.0) + FOLD_ALONG * 2.1, face: heading_to(-FOLD_SOUTH), act: Act::Stand },
        Spot { at: PEN - FOLD_ALONG * (PEN_HALF.x + 0.9) - FOLD_SOUTH * 1.5, face: heading_to(FOLD_ALONG), act: Act::Sort },
        Spot { at: PEN + FOLD_SOUTH * (PEN_HALF.y + 0.9) + FOLD_ALONG * 3.0, face: heading_to(-FOLD_SOUTH), act: Act::Stand },
    ];
    // The near edge of the walk, where she stands among them.
    let on_walk = Spot { at: crate::flock::WALK + FOLD_SOUTH * 8.0, face: heading_to(-FOLD_SOUTH), act: Act::Stand };
    let wool = vec![
        Spot { at: engine_at - FOLD_ALONG * 0.95, face: heading_to(FOLD_ALONG), act: Act::Tinker },
        Spot { at: fleece_box.xz() - FOLD_ALONG * 0.95, face: heading_to(FOLD_ALONG), act: Act::Sort },
        Spot { at: engine_at - FOLD_ALONG * 0.95, face: heading_to(FOLD_ALONG), act: Act::Tinker },
    ];
    let lamp_rooms = vec![
        spot(6365.8, 1659.6, -FRAC_PI_2, Act::Sort),
        spot(6363.3, 1664.0, -FRAC_PI_2, Act::Tinker),
        spot(6365.7, 1668.6, -FRAC_PI_2, Act::Sort),
        spot(6379.5, 1664.6, FRAC_PI_2, Act::Stand),
    ];
    let people = vec![
        Resident::new(
            "Maro",
            "keeps the depot yard",
            build(Kind::Canine, 2.05, 1.12, 0.4, 0.25, [0xb7793f, 0xf0e2c4, 0x4a3020, 0x5a3a22, 0x2f5d73, 0x3a3d40], Extra::Cap(0xe0a81c)),
            door(world, Vec2::new(2613.6, 2391.6), Look::House),
            vec![
                (hm(6.0, 30.0), round(yard.clone(), 25.0)),
                // Mid-afternoon he wanders down to see how the skiff is coming on.
                (hm(15.0, 0.0), round(vec![Spot { at: beside(-2.3, -0.6), face: hull, act: Act::Stand }], 60.0)),
                (hm(15.0, 40.0), round(yard, 25.0)),
                (hm(18.0, 30.0), Plan::Home),
            ],
        ),
        Resident::new(
            "Tove",
            "is doing up her skiff on the green",
            build(Kind::Dragon, 2.2, 0.95, 0.62, 0.6, [0x8fa7b5, 0xe9e4d6, 0x3c4650, 0x2f3e5c, 0xc9a23a, 0x8fa7b5], Extra::Apron(0xd8cfb8)),
            door(world, Vec2::new(2649.8, 2427.0), Look::House),
            vec![(hm(7.0, 0.0), round(vec![at_hull(-1.25), at_hull(0.0), at_hull(1.25)], 20.0)), (hm(19.0, 0.0), Plan::Home)],
        ),
        Resident::new(
            "Ibuki",
            "fishes off the end of Saltgrass Jetty",
            build(Kind::Bear, 1.95, 1.36, 0.06, 0.45, [0x5b4a3f, 0xcbb89a, 0x2e2622, 0x5b4a3f, 0x8a2f3b, 0x4b5340], Extra::Beanie(0x1f7a78)),
            door(world, Vec2::new(2690.2, 2420.4), Look::House),
            vec![
                (hm(6.0, 0.0), round(jetty.clone(), 30.0)),
                (hm(10.0, 0.0), Plan::Home),
                (hm(11.0, 30.0), round(jetty, 30.0)),
                (hm(19.0, 30.0), Plan::Home),
            ],
        )
        // Fish bite in the rain.
        .hardy(),
        Resident::new(
            "Renn",
            "keeps the relay going up at Windy Saddle",
            build(Kind::Hare, 2.3, 0.86, 0.5, 0.1, [0xd9d2c0, 0xf6f3ea, 0x6b6258, 0xa8322d, 0x3f7f4f, 0x2b2d30], Extra::Scarf(0xeb792a)),
            door(world, Vec2::new(2840.5, 1650.0), Look::Bunker),
            vec![(hm(8.0, 0.0), round(saddle, 30.0)), (hm(21.0, 0.0), Plan::Home)],
        ),
        // Halla runs the ferry. Her place is on its deck, wherever that is.
        Resident::new(
            "Halla",
            "runs the ferry across the Narrows",
            build(Kind::Dragon, 2.0, 1.1, 0.5, 0.35, [0x4d6b5a, 0xd9d6b8, 0x2c3a33, 0x23312b, 0x1f3550, 0x2b2d30], Extra::Cap(0xe9e4d6)),
            door(world, Vec2::new(3527.3, 2511.5), Look::House),
            vec![(hm(4.0, 50.0), round(vec![spot(SLIP_WEST.x, SLIP_WEST.y, 0.0, Act::Stand)], 60.0)), (hm(21.0, 20.0), Plan::Home)],
        )
        .stationed(Vec2::new(-1.65, 0.4)),
        // Sorrel keeps the sheep, and goes down to see the afternoon boat in.
        Resident::new(
            "Sorrel",
            "keeps the sheep at Ramsfold",
            build(Kind::Canine, 1.9, 0.98, 0.45, 0.2, [0x2f2c2a, 0xe8e2d2, 0x1d1b1a, 0x2f2c2a, 0x9a3b2e, 0x5a5346], Extra::Scarf(0xd9c36a)),
            door(world, RAMSFOLD - FOLD_SOUTH * 12.0 + FOLD_ALONG * 14.0, Look::House),
            vec![
                // To the gate for them, up the hill with them behind her, and back to the pen's odd jobs.
                (hm(6.0, 35.0), round(vec![pen_side[0]], 60.0)),
                (hm(7.0, 0.0), round(vec![on_walk], 60.0)),
                (hm(7.0, 50.0), round(pen_side.clone(), 35.0)),
                // It is a long walk down: she sets out well before the boat is due.
                (hm(13.0, 15.0), round(vec![Spot { at: on_slip(true, 24.0, 1.9), face: heading_to(SLIP_WEST - SLIP_EAST), act: Act::Stand }], 60.0)),
                // Straight up to the walk from the boat, to stand among them until it is time, and down to see them in.
                (hm(16.0, 10.0), round(vec![on_walk], 60.0)),
                (hm(18.0, 40.0), round(vec![pen_side[0]], 60.0)),
                (hm(19.0, 45.0), Plan::Home),
            ],
        ),
        // Bram cards and bales the wool, when the engine runs.
        Resident::new(
            "Bram",
            "works the wool shed at Ramsfold",
            build(Kind::Bear, 2.1, 1.3, 0.05, 0.5, [0xa98a63, 0xe6d8bd, 0x4a3a28, 0xa98a63, 0x55663a, 0x3a3d40], Extra::Apron(0x6e5a44)),
            door(world, RAMSFOLD + FOLD_SOUTH * 30.0 - FOLD_ALONG * 20.0, Look::House),
            vec![(hm(7.0, 30.0), round(wool, 30.0)), (hm(18.0, 0.0), Plan::Home)],
        ),
        // Kaede grows salad under lamps in the old bunker on the Table.
        Resident::new(
            "Kaede",
            "grows greens in the Lamp Rooms",
            build(Kind::Hare, 2.15, 0.9, 0.4, 0.3, [0x8a6f5c, 0xf0e6d6, 0x4c3b30, 0x3b2a22, 0x7a4f8a, 0x4b5340], Extra::Beanie(0xc7d36a)),
            door(world, Vec2::new(6359.6, 1664.0), Look::Bunker),
            vec![(hm(7.0, 0.0), round(lamp_rooms, 40.0)), (hm(20.0, 0.0), Plan::Home)],
        ),
    ];
    let stock = stock(world);
    let thing = |tag: &str| tagged(&stock, tag).expect("an errand is about a thing in stock");
    let errand = |who, item, what, place, notes, bench: Vec3, stand: Vec2, work| Errand {
        who,
        item,
        what,
        place,
        notes,
        bench,
        bench_yaw: 0.0,
        stand,
        work,
        find: false,
        known: true,
        sender: None,
        stage: Stage::Waiting,
        progress: 0.0,
        delivered: None,
        finished: None,
        told: None,
    };
    // A lost thing: nobody is waiting on it, but its owner knows it on sight.
    let find = |who, item, what, place, notes, bench: Vec3, bench_yaw: f32, stand: Vec2| Errand {
        bench_yaw,
        find: true,
        known: false,
        ..errand(who, item, what, place, notes, bench, stand, 0.0)
    };
    // The float goes with Ibuki's gear on the jetty, the lamp on Maro's
    // crate in the yard, the paddle along the skiff's keel on the green.
    let float_rest = laid(world, ItemKind::Float, Vec2::new(2641.25, 2563.35));
    let lamp_rest = crate_top(world, Vec2::new(2589.5, 2374.5)) + Vec3::Y * (ItemKind::Lamp.build().0.y - ItemKind::Parcel.build().0.y);
    let paddle_rest = laid(world, ItemKind::Paddle, beside(-0.95, 0.2));
    let keel = skiff.map_or(0.0, |o| heading_to(o.dir_to_world(Vec3::Z).xz()));
    let greens_rest = laid(world, ItemKind::Greens, Vec2::new(2587.9, 2378.3));
    let errands = vec![
        errand(
            TOVE,
            thing("hull-paint"),
            "hull paint",
            "on the green beside the jetty road",
            [
                "Her skiff is rubbed down to bare wood and waiting on paint. The tin came in on the last boat.",
                "Painting the skiff, bow to stern, now the paint has reached her.",
                "The skiff on the green is red from bow to stern.",
            ],
            paint_box,
            paint_box.xz() + Vec2::new(-0.85, 0.0),
            150.0,
        ),
        errand(
            RENN,
            thing("relay-part"),
            "a relay part",
            "at the top of the Saddle Road",
            [
                "The Windy Saddle relay has gone dark for want of one part. It is a long climb with a parcel on the rack.",
                "Fitting the new part to the relay.",
                "The relay on the saddle is running again: its lamp is blinking.",
            ],
            relay_box,
            relay_box.xz() + Vec2::new(0.0, -0.85),
            70.0,
        ),
        find(
            IBUKI,
            thing("net-float"),
            "a glass net float",
            "Cinder Strand",
            [
                "Green glass in a rope sling, thrown up on the black sand. It came off somebody's gear. Anyone who fishes this water would know whose.",
                "",
                "Ibuki's. It went out with a net two winters back and he had stopped looking. It sits with his gear at the end of Saltgrass Jetty.",
            ],
            float_rest,
            0.6,
            float_rest.xz() + Vec2::new(0.85, 0.0),
        ),
        find(
            MARO,
            thing("signal-lamp"),
            "an old signal lamp",
            "Lantern Point",
            [
                "Brass, with the glass still whole, lying at the foot of the old signal mast. It is depot issue: there is a stores number stamped under the handle.",
                "",
                "Maro had it down in the stores book as lost with the mast. It stands on his crate in the depot yard, and he lights it when the day goes.",
            ],
            lamp_rest,
            0.5,
            lamp_rest.xz() + Vec2::new(0.0, 1.05),
        ),
        find(
            TOVE,
            thing("tarn-paddle"),
            "a paddle",
            "Mirror Tarn",
            [
                "A wooden paddle on the shore of the tarn, the blade worn pale. There is a streak of old red paint on the shaft. Somebody had a boat up here once.",
                "",
                "Tove's. It lies along the keel of her skiff on the green: the last time that boat was in the water was up at the tarn.",
            ],
            paddle_rest,
            keel,
            paddle_rest.xz() + skiff.map_or(Vec2::new(-0.8, 0.0), |o| o.dir_to_world(Vec3::NEG_X).xz() * 0.8),
        ),
        errand(
            BRAM,
            thing("drive-belt"),
            "a drive belt",
            "at the wool shed in Ramsfold, across the Narrows",
            [
                "The carding engine in the Ramsfold wool shed has stood idle since its belt went, and the clip is piling up. The belt is in the yard. The ferry goes from the slip at the end of the Narrows Road.",
                "Fitting the new belt to the carding engine.",
                "The carding engine at Ramsfold is turning again. You can hear it from the road.",
            ],
            fleece_box,
            fleece_box.xz() - FOLD_ALONG * 0.9,
            80.0,
        ),
        // Nobody at the depot asked for it; it is simply what the Lamp Rooms
        // send over when somebody is going that way.
        Errand {
            known: false,
            sender: Some(KAEDE),
            bench_yaw: 0.4,
            ..errand(
                MARO,
                thing("lamp-room-greens"),
                "a crate of greens",
                "Saltgrass Depot",
                [
                    "Lettuce and pea shoots from the Lamp Rooms, packed in damp moss. DEPOT is chalked on the slats. They will not thank you for a rough crossing.",
                    "",
                    "The greens from the Lamp Rooms reached the depot. Maro shares them out along the Bay Road.",
                ],
                greens_rest,
                greens_rest.xz() + Vec2::new(0.0, 0.95),
                0.0,
            )
        },
    ];
    (people, errands)
}

//! Deterministic furniture in room coordinates. The simulation owns bed and
//! dining places, and activity::seat uses the same household table and chairs.
use crate::{
    activity::{BENCHES, STOOLS, bench_x},
    style::{CREAM, SLATE, WOOD},
};
use bevy::prelude::*;
use sim_core::{Content, Object};

#[derive(Clone, Copy)]
pub enum Kind<'a> {
    /// Its beds, and where the door is on the front wall.
    Home(&'a [[f64; 2]], f32),
    /// A private room that opens off another room of the same household (a
    /// cottage bedroom or bathroom off its hall). The household's kitchen,
    /// table and cupboard stay in the hall; the annex keeps its own beds and
    /// one shelf, on its back wall or, where the beds stand against that wall,
    /// on a side wall beside them.
    Annex(&'a [[f64; 2]]),
    Cafe {
        tables: &'a [[f64; 2]],
        game_table: bool,
        beer_hall: bool,
        island_hall: bool,
        capacity: usize,
        /// The café that keeps a powered cold store has its fridge indoors.
        cold: bool,
        /// Where the door is on the front wall, and the floor kept clear in front of it.
        door_x: f32,
        entry: Rect,
    },
    /// A general store that also serves a small lunch. Its dining service
    /// makes the simulation treat it as a meal place, but most of its floor
    /// is shop: a counter by the door, a lunch corner at the service's own
    /// tables, open shelving in aisles, and a stockroom behind a partition
    /// where freight is set down and the ledger is kept (`store_plan`).
    Store {
        tables: &'a [[f64; 2]],
        entry: Rect,
    },
    Public,
    /// The classroom is set out by `school.rs`.
    School,
    Inspection,
    Repair,
    /// A town's repair shop: the benches of a public workroom, and the
    /// machines of `workshop_floor` round them. Where the door is, and
    /// whether it is the Lantern Bay smithy.
    Workshop(f32, bool),
    Clinic,
    /// Kittiwake's wash house: the copper, two tubs and the waiting bench.
    WashHouse,
    /// Kittiwake's smokehouse: the work benches, shelf and crates of a public
    /// workroom, plus the smoking cabinet against its left wall.
    Smokehouse,
    /// Kittiwake's weather hut: an observation room with the recording
    /// console and log desk, and an instrument bay behind a partition
    /// (`weather_plan`).
    WeatherStation,
}

pub fn kind(d: &Content, j: usize) -> Kind<'_> {
    let r = &d.rooms[j];
    if let Some(service) = d.objects.iter().find(|o| o.room == j) {
        if is_retail_store(&r.key) {
            return Kind::Store {
                tables: &service.tables,
                entry: entry_clearance(d, j),
            };
        }
        Kind::Cafe {
            tables: &service.tables,
            game_table: r.key == sim_core::table_game::VENUE,
            beer_hall: r.key == sim_core::BEER_HALL,
            island_hall: r.key == sim_core::ISLAND_HALL,
            capacity: r.capacity,
            cold: r.key == sim_core::power::CAFE,
            door_x: r.door_x as f32,
            entry: entry_clearance(d, j),
        }
    } else if sim_core::inn::is_guest_room(r) || r.private && d.household_room(j) != j {
        Kind::Annex(&r.beds)
    } else if r.private || !r.beds.is_empty() {
        Kind::Home(&r.beds, r.door_x as f32)
    } else if r.key == "reach-prep-room" {
        Kind::Inspection
    } else if r.key == "reach-repair-room" {
        Kind::Repair
    } else if r.key == sim_core::school::SCHOOLHOUSE {
        Kind::School
    } else if r.key == "reach-clinic" {
        Kind::Clinic
    } else if r.key == "kitt-wash-house" {
        Kind::WashHouse
    } else if r.key == SMOKEHOUSE {
        Kind::Smokehouse
    } else if r.key == WEATHER_HUT {
        Kind::WeatherStation
    } else if crate::workshop_floor::is_workshop(&r.key) {
        Kind::Workshop(r.door_x as f32, crate::workshop_floor::is_forge(&r.key))
    } else {
        Kind::Public
    }
}

/// Shop rooms laid out as stores rather than cafés. Every town's reserve
/// service stands in its shop, so a dining service alone does not say a
/// room is a café. The Island store sells off one shelf and only serves a
/// cold lunch, so it gets the store plan. The co-op shop and the Lantern Bay
/// market still use the café plan: their pantry cupboards and stock bins
/// (`storage_scenes`) stand against walls the café plan keeps clear, and
/// moving them is a separate pass.
pub const RETAIL_STORES: [&str; 1] = ["kitt-store"];

pub fn is_retail_store(key: &str) -> bool {
    RETAIL_STORES.contains(&key)
}

/// Where everything in a store stands, in room coordinates (front wall and
/// door at +z). The sim walks diners down the room's centre line (x = 0) and
/// along each lunch table's rows, so the shelving keeps to the right of it
/// and the lunch tables to the left.
pub struct StorePlan {
    /// Open shelf bays: centre and the way the open front faces. The first
    /// four are two back-to-back gondolas; customers walk the aisles between.
    pub bays: [(Vec2, Vec2); 4],
    /// The z of the partition between the shop floor and the stockroom.
    pub partition_z: f32,
    /// The stockroom doorway in the partition, as x from and to.
    pub doorway: (f32, f32),
    /// The pallet in the stockroom where a consignment is set down and
    /// counted before it goes on the shelf.
    pub pallet: Vec2,
    /// The ledger desk in the stockroom; its keeper stands on its -z side.
    pub desk: Vec2,
}

/// Height of the tops of a store bay's three goods boards.
pub const STORE_BOARDS: [f32; 3] = [0.25, 1.05, 1.85];

pub fn store_plan(size: Vec2) -> StorePlan {
    let (x, z) = (size.x / 2., size.y / 2.);
    // Both gondolas run front to back between the counter's cross aisle and
    // the back cross aisle in front of the partition.
    let mid = -z * 0.14;
    StorePlan {
        bays: [
            (Vec2::new(2.5, mid), Vec2::NEG_X),
            (Vec2::new(3.5, mid), Vec2::X),
            (Vec2::new(6.6, mid), Vec2::NEG_X),
            (Vec2::new(7.6, mid), Vec2::X),
        ],
        partition_z: -z * 0.5,
        // Opens onto the aisle between the two gondolas.
        doorway: (4.0, 6.6),
        pallet: Vec2::new(5.3, -z + 2.6),
        desk: Vec2::new(-x + 4., -z + 2.2),
    }
}

/// The floor in front of room `j`'s way in that furniture must leave clear:
/// the doorway, an open bench station's open front, or the stairwell.
pub fn entry_clearance(d: &Content, j: usize) -> Rect {
    let r = &d.rooms[j];
    let size = Vec2::new(r.width as f32, r.depth as f32);
    let gap = crate::interior::door_width(d, j);
    if gap > 0. {
        doorway_clearance(r.door_x as f32, size.y, gap)
    } else if crate::interior::open_station(d, j) {
        // An open bench station has no walls or door: its worker steps up
        // from the open front, which must stay as clear as a door.
        Rect::from_center_size(Vec2::new(0., size.y / 2. - 1.5), Vec2::new(3., 3.))
    } else {
        Rect::from_center_size(Vec2::ZERO, Vec2::new(2.4, 8.))
    }
}

/// The floor kept clear inside a front door `gap` wide at `door_x`, in a
/// room `depth` deep.
fn doorway_clearance(door_x: f32, depth: f32, gap: f32) -> Rect {
    Rect::from_center_size(Vec2::new(door_x, depth / 2. - 1.5), Vec2::new(gap, 3.))
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Item {
    Bed,
    Stove,
    Range,
    Shelf,
    /// The household cupboard shelf: narrower and head-high, so an islander
    /// can reach its top board. Shops and bedrooms keep the tall `Shelf`.
    HomeShelf,
    Table(f32),
    GameTable,
    DiceTable,
    Chair,
    /// A home's seat: backless, as the island sits, so a tail has
    /// somewhere to go.
    Stool,
    Counter,
    Bench,
    RepairBench,
    Crate,
    Copper,
    Tub,
    Settle,
    /// The wash-house settle drawn in to a width for two, for a home.
    HomeSettle,
    Smoker,
    IntakeRack,
    /// A store bay: the same frame as `Shelf` but bare, because what stands
    /// on it is the store's real stock (`storage_scenes::store_goods`).
    StoreShelf,
    /// A boarded stockroom partition this long, running along its right.
    Partition(f32),
    Pallet,
    Desk,
    /// Stand-in footprint of the authored recording console.
    Console,
    /// The chart board on the wall above the log desk.
    ChartBoard,
    /// The weather hut's service bench, with a barometer opened up on it
    /// and a spare anemometer head waiting its turn.
    InstrumentBench,
    /// A bedside table with a lamp, beside a bed's head.
    Nightstand,
    /// A low chest of drawers against a bedroom wall.
    Dresser,
    /// A woven rug on the floor beside a bed. Flat: it takes no floor.
    Rug,
    /// The household fridge, indoors against a kitchen wall. Where the
    /// simulation keeps a cold store it is drawn as the authored appliance
    /// (`fridge_scene`); elsewhere the stand-in is a screened larder
    /// cupboard of the same footprint.
    Fridge,
    /// A boarded partition inside a home, this long, running along its
    /// right. Drawn cut down to `HOME_WALL` so the room behind it shows
    /// when the roof is off.
    HomeWall(f32),
    /// A door post of the bedroom doorway, to the ceiling.
    Post,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    item: Item,
    at: Vec2,
    // Local +Z points out of the oven, or towards the chair back.
    front: Vec2,
}

/// Length of the household table, for four islanders on 0.8 m chairs.
/// `activity::STOOLS` and `goods::HOME_PLATES` are set out around it.
pub const HOME_TABLE: f32 = 2.6;

pub fn home_table(size: Vec2) -> Vec2 {
    if let Some(screen) = hut(size) {
        // Against the left wall of the long front room, nearer the door
        // than the stove: the way in passes it on the right.
        Vec2::new(-1.5, screen + 6.65)
    } else if cottage(size) {
        // Front left, clear of the wash stand on the left wall and of the
        // door, which a cottage has right of centre.
        Vec2::new(-size.x / 2. + 4.1, size.y / 2. - 2.25)
    } else {
        Vec2::new(-size.x * 0.12, size.y / 2. - 5.)
    }
}

/// A home of ordinary size, a single room some eight metres deep, as
/// against the lofts and keepers' quarters that are halls with beds in.
/// Its furniture stands closer: beds along the back wall from the left,
/// the stove in the back right corner, the table front left and the
/// cupboard on the right wall inside the door.
pub fn cottage(size: Vec2) -> bool {
    size.y < 11. || hut(size).is_some()
}

/// A wartime hut lived in (`sim_core::Room::hut`): narrow and deep, the
/// door in the end wall. Returns where its bedroom partition crosses it.
/// From the door back: coats and the cupboard, the table on the left, the
/// fridge and stove seats on the right, the wash stand and linen line on
/// the left, the stove backed onto the partition, and the beds behind it.
pub fn hut(size: Vec2) -> Option<f32> {
    sim_core::Room::hut(size.x.into(), size.y.into())
        .then(|| sim_core::Room::hut_partition(size.y.into()) as f32)
}

/// Where the wash stand and the linen line stand along the left wall.
fn left_wall(size: Vec2) -> [f32; 2] {
    if let Some(screen) = hut(size) {
        // Past the settle's corner by the stove.
        [screen + 3.4, screen + 5.05]
    } else if cottage(size) {
        // The linen line is in the bedroom, beside the first bed; the wash
        // stand is in the front room, clear of the bedroom partition.
        let linen = -size.y / 2. + 1.7;
        [0.9, linen]
    } else {
        [1.2, -2.]
    }
}

/// The household cupboard shelf on a home's right-hand wall: where it
/// stands and the way its open front faces. Straightening the cupboard is
/// done standing at it (`activity::station`).
pub fn home_shelf(size: Vec2) -> (Vec2, Vec2) {
    // In a cottage it stands by the front wall, leaving the right wall
    // between it and the stove for the settle.
    let along = match hut(size) {
        // Past the fridge, on the way out.
        Some(screen) => screen + 6.55,
        None if cottage(size) => size.y / 2. - 1.6,
        None => 1.5,
    };
    (Vec2::new(size.x / 2. - 1.05, along), Vec2::NEG_X)
}

/// Length of the home shelf along its wall.
pub const HOME_SHELF_WIDTH: f32 = 2.5;
/// Top of the home shelf's highest board, which stays empty for
/// `household_goods`.
pub const HOME_SHELF_TOP: f32 = 1.9;
/// The home stove is the authored `stove.glb` (2.18 x 1.86 m, hotplates at
/// 1.47 m) drawn at this scale, so its plates stand at a cook's waist: about
/// 1.53 x 1.3 m with the plates at 1.03 m. The canteen range keeps full size.
pub const HOME_STOVE_SCALE: f32 = 0.7;
/// Top of the authored stove's flue, where it meets the ceiling.
const STOVE_FLUE_TOP: f32 = 3.48;

/// The household fridge: 0.96 m wide, 0.91 m deep with its handles and
/// coil, 1.92 m to its top, origin on the floor, doors toward +Z.
pub const FRIDGE_MODEL: &str = "models/tango/home/home_fridge.glb#Scene0";

pub struct HomeFixture {
    pub model: &'static str,
    pub pose: Transform,
    pub chore: Option<&'static str>,
}

pub fn home_fixtures(size: Vec2, door_x: f32) -> [HomeFixture; 3] {
    let along = self::left_wall(size);
    let left_wall = -size.x / 2. + 0.6;
    let inward = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    // The coat rail hangs beside the door, on whichever side has the wall.
    // In a cottage the cupboard has the wall right of the door.
    let rail = if cottage(size) { door_x - 2.65 } else { door_x + 2.65 };
    [
        HomeFixture {
            model: "models/tango/home/wash_stand.glb#Scene0",
            pose: Transform::from_xyz(left_wall, 0., along[0]).with_rotation(inward),
            chore: Some("wash-up"),
        },
        HomeFixture {
            model: "models/tango/home/linen_line.glb#Scene0",
            pose: Transform::from_xyz(left_wall, 0., along[1]).with_rotation(inward),
            chore: Some("wash-linen"),
        },
        HomeFixture {
            model: "models/tango/home/peg_rail.glb#Scene0",
            pose: Transform::from_xyz(rail, 0., size.y / 2. - 0.35)
                .with_rotation(Quat::from_rotation_y(std::f32::consts::PI)),
            chore: None,
        },
    ]
}

// `counter_at` is also the origin for goods::build, activity::station and
// occupancy's counter line.
pub const CHAIR_CUSHION: f32 = 0.575;

pub const GAME_TABLE: Vec2 = Vec2::new(12.4, 8.);
// Half the table's 1.05 m top plus the chair's 0.41 m reach to its backrest,
// so the two seats sit close without overlapping the table.
pub const GAME_SEAT_OFFSET: f32 = 0.95;

/// The Beer Hall's dice table: a square top with a chair on each side, in
/// the corner left of the door, clear of the supper tables.
pub const DICE_TABLE: Vec2 = Vec2::new(-10., 5.2);
pub const DICE_SEAT_OFFSET: f32 = 0.98;

pub const COUNTER_TOP: f32 = 1.25;
pub const DINING_TOP: f32 = 0.95;

/// Where a meal service's counter stands in a room of `size`. The 32 x 22 m
/// halls, the 28 m beer hall and the larger Kittiwake hall keep it at (8, 6);
/// a smaller kitchen keeps its end 1.6 m off the right wall and its front
/// 5 m off the front wall, so the range still fits behind it.
pub fn counter_at(size: Vec2) -> Vec2 {
    Vec2::new(size.x / 2. - 6., size.y / 2. - 5.).min(HALL_COUNTER)
}

/// The counter's place in the 32 x 22 m halls.
const HALL_COUNTER: Vec2 = Vec2::new(8., 6.);

/// The x of the customers' line in front of the counter.
pub fn counter_queue_x(size: Vec2) -> f32 {
    counter_at(size).x + 2.
}

/// Half the doorway plus half the range, with a little air between.
const RANGE_DOOR_CLEARANCE: f32 = 3.65;

/// The range against the front wall behind the counter. In a narrow kitchen
/// where that would stand in the doorway, it moves along the wall to the
/// doorway's right.
pub fn range_at(size: Vec2, door_x: f32) -> Vec2 {
    let counter = counter_at(size);
    let x = if (counter.x - door_x).abs() < RANGE_DOOR_CLEARANCE {
        door_x + RANGE_DOOR_CLEARANCE
    } else {
        counter.x
    };
    Vec2::new(x, size.y / 2. - 1.35)
}

pub const CLINIC_DESK: Vec2 = Vec2::new(6., -2.);

pub fn clinic_chair(slot: usize) -> Vec2 {
    Vec2::new(-8., 1. + slot as f32 * 4.)
}

/// The wash-house tubs in the room's frame.
/// The coopered soaking tub: rim at 1.0 m, water at 0.78 m, open inside.
pub const TUB_MODEL: &str = "models/tango/wash_house/coopered_tub.glb#Scene0";
/// The backed settle by the door, its seat front toward +Z.
pub const SETTLE_MODEL: &str = "models/tango/wash_house/waiting_settle.glb#Scene0";
/// Hip height above the interior floor for a bather sat low in the tub,
/// so the 0.78 m waterline comes up to the chest.
pub const TUB_SEAT: f32 = 0.36;
/// Top of the settle's seat planks above the interior floor.
pub const SETTLE_SEAT: f32 = 0.46;
/// Length of the wash-house settle, and of the one in a home: room for two
/// islanders side by side with an arm's width to spare.
const SETTLE_LENGTH: f32 = 3.4;
pub const HOME_SETTLE_LENGTH: f32 = 2.3;
/// A bed's width, and how far its foot end lies from the bed spot the
/// simulation walks to (the headboard is 1.75 m the other way).
pub const BED_WIDTH: f32 = 1.5;
pub const BED_FOOT: f32 = 1.15;

pub fn wash_tubs(size: Vec2) -> [Vec2; 2] {
    [
        Vec2::new(-size.x * 0.22, -size.y * 0.12),
        Vec2::new(size.x * 0.06, -size.y * 0.12),
    ]
}

/// The room whose smoking cabinet is drawn.
pub const SMOKEHOUSE: &str = "kitt-smokehouse";
/// The smoking cabinet model (docs/visual/blender-props, batch 7). Its origin
/// is the floor centre of its bounding box, front (loading door and stoke
/// hole) toward +Z; the open door makes the box deeper than the cabinet.
pub const SMOKER_MODEL: &str = "models/tango/smokehouse/smoking_cabinet.glb#Scene0";
/// Uniform scale so the 2.6 m cabinet reads against residents at play zoom
/// in the 32 x 22 m room (the props page allows up to 1.5x).
pub const SMOKER_SCALE: f32 = 1.25;
/// The cabinet's back eaves, metres behind its origin at true size.
const SMOKER_BACK: f32 = 1.15;

/// Where the smoking cabinet stands: its roof eaves just off the left wall,
/// facing into the room, midway between the benches and the door.
pub fn smoker_spot(size: Vec2) -> Vec2 {
    Vec2::new(-size.x / 2. + 0.32 + SMOKER_BACK * SMOKER_SCALE, -1.5)
}

pub const SMOKE_PREP: Vec2 = Vec2::new(-5., 3.);
pub const SMOKE_DISPATCH: Vec2 = Vec2::new(6., 3.);
pub const SMOKE_LOADED: f32 = 0.25;
pub const SMOKE_UNLOAD: f32 = 0.78;
pub const SMOKE_SHELVED: f32 = 0.93;

pub fn smoker_anchor(size: Vec2, anchor: Vec3) -> Vec3 {
    let at = smoker_spot(size);
    Vec3::new(at.x, 0., at.y)
        + Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) * (anchor * SMOKER_SCALE)
}

/// The room laid out as a weather station.
pub const WEATHER_HUT: &str = "kitt-weather-hut";
/// The shared recording console (docs/visual/blender-props, batch 8): origin
/// at the floor centre of its box, gauge faces, open log and shelf toward +Z.
pub const CONSOLE_MODEL: &str = "models/tango/weather/weather_recording_console.glb#Scene0";
/// The props page allows up to 1.5x so the dials and the white screen carry
/// at play zoom in the 24 x 16 m hut.
pub const CONSOLE_SCALE: f32 = 1.4;
/// The console's back, metres behind its origin at true size.
const CONSOLE_BACK: f32 = 0.365;
/// The wind dial's face centre on the console at true size (its anchor
/// table); the live needle (`landmark::WindDial`) turns over it.
pub const CONSOLE_WIND_DIAL: Vec3 = Vec3::new(0.02, 1.06, -0.245);
/// Where the observer stands at true size to read the glass and write the log.
const CONSOLE_STAND: Vec2 = Vec2::new(-0.26, 0.75);

/// Where everything in the weather hut stands, in room coordinates (front
/// wall and door at +z). The observation room takes the left and middle of
/// the hut, where the door opens; the instrument bay is the right-hand end,
/// behind a boarded partition with a doorway toward the front.
pub struct WeatherPlan {
    /// The recording console, its back against the back wall.
    pub console: Vec2,
    /// The log desk against the left wall, with the chart board above it.
    pub log_desk: Vec2,
    /// The x of the partition that closes off the instrument bay.
    pub partition_x: f32,
    /// The doorway in the partition, as z from and to.
    pub doorway: (f32, f32),
    /// The service bench in the bay, against the back wall.
    pub bench: Vec2,
    /// The spares shelf on the bay's right wall.
    pub shelf: Vec2,
}

pub fn weather_plan(size: Vec2) -> WeatherPlan {
    let (x, z) = (size.x / 2., size.y / 2.);
    let partition_x = x - 8.;
    WeatherPlan {
        console: Vec2::new(-3., -z + 0.3 + CONSOLE_BACK * CONSOLE_SCALE),
        log_desk: Vec2::new(-x + 0.85, -z * 0.25),
        partition_x,
        doorway: (z - 4.6, z - 2.2),
        bench: Vec2::new(partition_x + 3.6, -z + 1.1),
        shelf: Vec2::new(x - 0.75, 0.6),
    }
}

/// Room-local place and the direction faced where the weather observer
/// stands for each duty, as `activity::station` draws it: under the
/// barometer at the console, at the log desk, or at the bay's bench.
pub enum WeatherStand {
    Console,
    LogDesk,
    Bench,
}

pub fn weather_stand(size: Vec2, at: WeatherStand) -> (Vec2, Vec2) {
    let plan = weather_plan(size);
    match at {
        WeatherStand::Console => (plan.console + CONSOLE_STAND * CONSOLE_SCALE, Vec2::NEG_Y),
        WeatherStand::LogDesk => (plan.log_desk + Vec2::X * 1.05, Vec2::NEG_X),
        WeatherStand::Bench => (plan.bench + Vec2::Y * 1.2, Vec2::NEG_Y),
    }
}

/// The waiting bench by the wash-house door.
pub fn wash_bench(size: Vec2) -> Vec2 {
    Vec2::new(-size.x * 0.3, size.y / 2. - 1.4)
}

/// Pieces placed so far in one room, for placing the next only where it
/// stays inside the walls, off the entry and clear of everything else.
struct Fit {
    inside: Rect,
    entry: Rect,
    taken: Vec<Rect>,
    pieces: Vec<Piece>,
}

impl Fit {
    fn new(size: Vec2, entry: Rect) -> Self {
        Self {
            // The walls are 0.54 m thick, centred on the room's edge.
            inside: Rect::from_center_size(Vec2::ZERO, size - Vec2::splat(0.54)),
            entry,
            taken: Vec::new(),
            pieces: Vec::new(),
        }
    }

    fn clear(&self, rect: Rect) -> bool {
        self.inside.contains(rect.min)
            && self.inside.contains(rect.max)
            && rect.intersect(self.entry).is_empty()
            && self.taken.iter().all(|t| rect.intersect(*t).is_empty())
    }

    /// Place a piece whose spot the simulation or a fixed plan decides.
    fn put(&mut self, item: Item, at: Vec2, front: Vec2) {
        let piece = Piece { item, at, front };
        self.taken.push(piece.footprint());
        self.pieces.push(piece);
    }

    /// Place every piece of a set, or none when any of them would not fit.
    fn try_all(&mut self, set: &[Piece]) -> bool {
        let rects: Vec<_> = set.iter().map(|p| p.footprint()).collect();
        let fits = rects.iter().enumerate().all(|(i, &rect)| {
            self.clear(rect) && rects[..i].iter().all(|o| rect.intersect(*o).is_empty())
        });
        if fits {
            self.taken.extend(rects);
            self.pieces.extend_from_slice(set);
        }
        fits
    }

    /// Place a piece at the first spot that fits.
    fn first_fit(&mut self, item: Item, spots: &[(Vec2, Vec2)]) -> bool {
        spots
            .iter()
            .any(|&(at, front)| self.try_all(&[Piece { item, at, front }]))
    }
}

/// A café table group: a table for four, or for six as four and two, with
/// its chairs, centred on `p` and facing `facing`.
fn table_group(p: Vec2, six: bool, facing: Vec2) -> Vec<Piece> {
    use Item::*;
    let across = Vec2::new(facing.y, -facing.x);
    let four = if six { p - across * 0.85 } else { p };
    let mut set = vec![Piece {
        item: Table(2.92),
        at: four,
        front: facing,
    }];
    if six {
        set.push(Piece {
            item: Table(1.38),
            at: p + across * 1.7,
            front: facing,
        });
    }
    for slot in 0..6 {
        if !six && slot % 3 == 2 {
            continue;
        }
        let ([x, z], back) = Object::chair_at([0., 0.], slot);
        let x = x as f32 + if six { 0. } else { 0.85 };
        set.push(Piece {
            item: Chair,
            at: p + across * x + facing * z as f32,
            front: facing * back as f32,
        });
    }
    set
}

/// The side of a bed that faces the middle of the room.
fn inward(bed: Vec2) -> f32 {
    if bed.x > 0. { -1. } else { 1. }
}

/// A table with a lamp beside each bed's head, on the side towards the
/// middle of the room when that is free.
fn nightstands(fit: &mut Fit, beds: &[[f64; 2]]) {
    for &[bx, bz] in beds {
        let bed = Vec2::new(bx as f32, bz as f32);
        let beside = |s: f32| (bed + Vec2::new(s * (BED_WIDTH / 2. + 0.36), -1.4), Vec2::Y);
        fit.first_fit(
            Item::Nightstand,
            &[beside(inward(bed)), beside(-inward(bed))],
        );
    }
}

/// A rug where the first sleeper's feet land, when the floor beside that
/// bed is open. Lay it last: it is flat and takes no floor.
fn bedside_rug(fit: &mut Fit, beds: &[[f64; 2]]) {
    let Some(&[bx, bz]) = beds.first() else {
        return;
    };
    let bed = Vec2::new(bx as f32, bz as f32);
    for s in [inward(bed), -inward(bed)] {
        let rug = Piece {
            item: Item::Rug,
            at: bed + Vec2::new(s * (BED_WIDTH / 2. + 1.05), 0.1),
            front: Vec2::Y,
        };
        if fit.clear(rug.footprint()) {
            fit.pieces.push(rug);
            break;
        }
    }
}

/// Spots against the back wall and the back half of the side walls, the
/// middle of each wall first, for a piece standing `off` from the wall.
fn wall_spots(size: Vec2, off: f32, half: f32) -> Vec<(Vec2, Vec2)> {
    let (x, z) = (size.x / 2., size.y / 2.);
    let mut spots = Vec::new();
    if let Some(screen) = hut(size) {
        // Against the partition across the doorway from the stove, then
        // the side walls of the front room, from the door back.
        spots.push((Vec2::new(-x + 1.74, screen + off), Vec2::Y));
        let mut along = z - half - 0.5;
        while along >= screen + half + 0.4 {
            spots.push((Vec2::new(x - off, along), Vec2::NEG_X));
            spots.push((Vec2::new(-x + off, along), Vec2::X));
            along -= 0.2;
        }
        return spots;
    }
    // A cottage has less wall to choose from: look closer, and along the
    // whole of each side wall.
    let (pace, side) = if cottage(size) { (0.2, 2. * z - 2. * half - 1.) } else { (0.8, z - half - 0.6) };
    let steps = |span: f32| (0..=(span.max(0.) / pace) as i32).map(move |k| k as f32 * pace);
    for d in steps(x - half - 0.4) {
        for s in [1., -1.] {
            spots.push((Vec2::new(s * d, -z + off), Vec2::Y));
        }
    }
    for d in steps(side) {
        spots.push((Vec2::new(x - off, -z + half + 0.4 + d), Vec2::NEG_X));
        spots.push((Vec2::new(-x + off, -z + half + 0.4 + d), Vec2::X));
    }
    spots
}

/// What a home has beyond beds, stove and table when the floor allows it:
/// a chest of drawers against a wall, and a settle with a rug before it.
/// Each needs open floor in front, so a small home stays as it was.
fn sitting_corner(fit: &mut Fit, size: Vec2) {
    for (item, off, half, reach) in [
        (
            Item::HomeSettle,
            0.75,
            HOME_SETTLE_LENGTH / 2. + 0.05,
            if cottage(size) { 1.7 } else { 2.1 },
        ),
        (Item::Dresser, 0.66, 0.9, 1.2),
    ] {
        for (at, front) in wall_spots(size, off, half) {
            let piece = Piece { item, at, front };
            let foot = piece.footprint();
            let across = Vec2::new(front.y, -front.x).abs();
            // The piece itself, a little air either side, and floor to
            // stand or sit at in front of it.
            let room = Rect::from_center_size(
                at + front * reach / 2.,
                across * (half * 2. + 0.5) + front.abs() * reach,
            )
            .union(foot);
            if !fit.clear(room) {
                continue;
            }
            fit.taken.push(room);
            fit.pieces.push(piece);
            if item == Item::HomeSettle {
                fit.pieces.push(Piece {
                    item: Item::Rug,
                    at: at + front * 1.3,
                    front: Vec2::new(front.y, -front.x),
                });
            }
            break;
        }
    }
}

/// Height a home's inner partitions are drawn to. They are cut down, as a
/// doll's house is, so beds and people behind them stay in view.
pub const HOME_WALL: f32 = 1.25;
/// Width of the bedroom doorway between its posts.
pub const BEDROOM_DOOR: f32 = 1.3;

/// The bedroom of a cottage: the back of the house behind a boarded
/// partition, entered by a doorway in the middle of the house, where
/// `sim_core`'s walk to the beds crosses (`Content::build_beds`: in from the
/// door, down the middle to the aisle at the beds' feet).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bedroom {
    /// Where the partition runs across the house, in room depth.
    pub front: f32,
    /// Where its return to the back wall stands, closing the bedroom off
    /// from the kitchen; `None` where the beds reach too near the stove.
    pub side: Option<f32>,
    /// In a hut the partition runs from wall to wall.
    pub across: bool,
}

pub fn bedroom(size: Vec2, beds: &[[f64; 2]]) -> Option<Bedroom> {
    if !cottage(size) || beds.is_empty() {
        return None;
    }
    if let Some(front) = hut(size) {
        return Some(Bedroom { front, side: None, across: true });
    }
    // Every bed's foot stays behind the aisle the sleepers walk.
    if beds.iter().any(|b| b[1] as f32 + 1.3 > -0.5) {
        return None;
    }
    let last = beds.iter().map(|b| b[0] as f32).fold(f32::MIN, f32::max);
    let stove = sim_core::Room::stove_anchor(size.x.into(), size.y.into())[0] as f32;
    // The return wall stands clear of the last bed by a bedside table's
    // width where it can, and always short of the chairs 1.8 m left of the
    // stove; a full house leaves it a hand's breadth between the two.
    let nearest = (last + 0.77).max(0.83);
    let farthest = stove - 2.3;
    let side = (last + 1.35).max(0.95).min(farthest);
    Some(Bedroom {
        front: -0.15,
        side: (side >= nearest).then_some(side),
        across: false,
    })
}

impl Bedroom {
    fn pieces(&self, size: Vec2) -> Vec<(Item, Vec2, Vec2)> {
        // Just short of the inner face of the outer walls.
        let (x, z) = (size.x / 2. - 0.28, size.y / 2. - 0.28);
        // Each post stands outside the opening; the boards start past it.
        let post = BEDROOM_DOOR / 2. + 0.07;
        let jamb = post + 0.07;
        let mut set = vec![
            (
                Item::HomeWall(x - jamb),
                Vec2::new((-x - jamb) / 2., self.front),
                Vec2::Y,
            ),
            (Item::Post, Vec2::new(-post, self.front), Vec2::Y),
            (Item::Post, Vec2::new(post, self.front), Vec2::Y),
        ];
        if self.across {
            set.push((
                Item::HomeWall(x - jamb),
                Vec2::new((x + jamb) / 2., self.front),
                Vec2::Y,
            ));
        }
        if let Some(side) = self.side {
            set.push((
                Item::HomeWall(side + 0.08 - jamb),
                Vec2::new((side + 0.08 + jamb) / 2., self.front),
                Vec2::Y,
            ));
            set.push((
                Item::HomeWall(self.front - 0.04 + z),
                Vec2::new(side + 0.04, (self.front - 0.04 - z) / 2.),
                Vec2::X,
            ));
        }
        set
    }
}

/// Where the split wood is stacked: on the floor left of the stove, cut
/// ends out, unless a bed stands there in a narrow home; then in front of
/// the stove's right side, by the wall.
pub fn wood_stack(size: Vec2, beds: &[[f64; 2]]) -> Vec2 {
    if hut(size).is_some() {
        // Inside the door, in the front corner on the table's side.
        return Vec2::new(-size.x / 2. + 1., size.y / 2. - 0.85);
    }
    let (x, z) = (size.x / 2., size.y / 2.);
    let clear = |p: Vec2| {
        beds.iter().all(|&[bx, bz]| {
            (p.x - bx as f32).abs() > 1.0 + 0.5 || (p.y - bz as f32).abs() > 1.75 + 0.3
        })
    };
    let by_wall = Vec2::new(x - 0.6, -z + 2.85);
    [Vec2::new(x - 3.2, -z + 0.55), by_wall]
        .into_iter()
        .find(|&p| clear(p))
        .unwrap_or(by_wall)
}

/// Places for a home's fridge, best first: on the back wall of the kitchen
/// beside the bedroom partition, then on the front wall right of the door,
/// then in the front corner of the left wall, then along the right wall in
/// front of the stove.
fn kitchen_spots(
    size: Vec2,
    beds: &[[f64; 2]],
    door_x: f32,
    plan: Option<&Bedroom>,
) -> Vec<(Vec2, Vec2)> {
    let (x, z) = (size.x / 2., size.y / 2.);
    if let Some(screen) = hut(size) {
        // On the right wall past the stove's seats, then further toward
        // the door, then on the left wall by the door.
        let mut spots = Vec::new();
        let mut along = screen + 4.55;
        while along <= z - 0.8 {
            spots.push((Vec2::new(x - 0.74, along), Vec2::NEG_X));
            along += 0.2;
        }
        spots.push((Vec2::new(-x + 0.74, z - 0.8), Vec2::X));
        return spots;
    }
    let [stove_x, stove_z] = sim_core::Room::stove_anchor(size.x.into(), size.y.into());
    let (stove_x, stove_z) = (stove_x as f32, stove_z as f32);
    let last = beds.iter().map(|b| b[0] as f32).fold(-x, f32::max);
    let from = plan
        .and_then(|p| p.side)
        .map_or(last + 1.45, |side| side + 0.6);
    let mut spots = Vec::new();
    let mut at = from;
    while at <= stove_x - 1.3 {
        spots.push((Vec2::new(at, -z + 0.74), Vec2::Y));
        at += 0.15;
    }
    // Inside the door on its right, facing into the room, a straight walk
    // from the stove.
    let mut at = door_x + 2.;
    while at <= x - 0.8 {
        spots.push((Vec2::new(at, z - 0.74), Vec2::NEG_Y));
        at += 0.15;
    }
    // The right wall in front of the stove is the settle's in a small home,
    // so the front corner of the left wall comes before it.
    let mut along = z - 0.8;
    while along >= 0.5 {
        spots.push((Vec2::new(-x + 0.74, along), Vec2::X));
        along -= 0.2;
    }
    let mut along = stove_z + 1.5;
    while along <= z - 0.8 {
        spots.push((Vec2::new(x - 0.74, along), Vec2::NEG_X));
        along += 0.2;
    }
    spots
}

/// Stand the fridge at the first spot where it and the floor its door
/// opens over are free.
fn place_fridge(fit: &mut Fit, spots: &[(Vec2, Vec2)]) {
    for &(at, front) in spots {
        let piece = Piece {
            item: Item::Fridge,
            at,
            front,
        };
        let across = Vec2::new(front.y, -front.x).abs();
        let open = Rect::from_center_size(at + front * 0.8, across * 0.96 + front.abs() * 0.7)
            .union(piece.footprint());
        if fit.clear(open) {
            fit.taken.push(open);
            fit.pieces.push(piece);
            return;
        }
    }
}

/// Where a room's fridge stands and the way its door faces, in the room's
/// frame; `None` for a room without one. Remembered per room.
pub fn fridge_spot(d: &Content, room: usize) -> Option<(Vec2, Vec2)> {
    type Key = (usize, u64, u64, usize, u64);
    thread_local! {
        static KNOWN: std::cell::RefCell<std::collections::HashMap<Key, Option<(Vec2, Vec2)>>> =
            Default::default();
    }
    let r = &d.rooms[room];
    let first = r.beds.first().map_or(0, |b| b[0].to_bits() ^ b[1].to_bits());
    let key = (
        room,
        r.width.to_bits(),
        r.depth.to_bits(),
        r.beds.len(),
        first,
    );
    KNOWN.with_borrow_mut(|known| {
        *known.entry(key).or_insert_with(|| {
            layout(kind(d, room), Vec2::new(r.width as f32, r.depth as f32))
                .into_iter()
                .find(|p| p.item == Item::Fridge)
                .map(|p| (p.at, p.front))
        })
    })
}

/// How far in front of the fridge or the stove its user stands.
pub const APPLIANCE_STAND: f32 = 0.95;

/// The cook's walk from the fridge to the stove in a home: the way the
/// fridge's door faces, and the corners of the walk from where they stand
/// at the fridge to where they stand at the stove. `None` where there is no
/// fridge, or where the furniture leaves no simple way between the two.
pub fn fridge_trip(d: &Content, room: usize) -> Option<(Vec2, [Vec2; 4])> {
    type Key = (usize, u64, u64, usize, u64);
    type Trip = Option<(Vec2, [Vec2; 4])>;
    thread_local! {
        static KNOWN: std::cell::RefCell<std::collections::HashMap<Key, Trip>> =
            Default::default();
    }
    let r = &d.rooms[room];
    let first = r.beds.first().map_or(0, |b| b[0].to_bits() ^ b[1].to_bits());
    let key = (
        room,
        r.width.to_bits(),
        r.depth.to_bits(),
        r.beds.len(),
        first,
    );
    KNOWN.with_borrow_mut(|known| {
        *known.entry(key).or_insert_with(|| {
            let Kind::Home(beds, door_x) = kind(d, room) else {
                return None;
            };
            let size = Vec2::new(r.width as f32, r.depth as f32);
            let pieces = layout(Kind::Home(beds, door_x), size);
            let fridge = pieces.iter().find(|p| p.item == Item::Fridge)?;
            let [x, z] = sim_core::Room::stove_anchor(r.width, r.depth);
            let from = fridge.at + fridge.front * APPLIANCE_STAND;
            let to = Vec2::new(x as f32, z as f32 + APPLIANCE_STAND);
            let solid: Vec<Rect> = pieces
                .iter()
                .filter(|p| p.item != Item::Rug)
                .map(|p| p.footprint())
                .collect();
            let open = |a: Vec2, b: Vec2| {
                (0..=24).all(|step| {
                    let body =
                        Rect::from_center_size(a.lerp(b, step as f32 / 24.), Vec2::splat(0.5));
                    solid.iter().all(|o| body.intersect(*o).is_empty())
                })
            };
            // Straight across; or round to the stove's front, clear of the
            // two chairs on its left; or between those chairs, the way in
            // from a fridge on the kitchen's back wall.
            let front = Vec2::new(to.x, to.y + 1.75);
            let gap = to.y - 0.205;
            [
                [from, from, to, to],
                [from, front, to, to],
                [from, Vec2::new(from.x, front.y), front, to],
                [from, Vec2::new(from.x, gap), Vec2::new(to.x - 0.6, gap), to],
            ]
            .into_iter()
            .find(|way| way.windows(2).all(|leg| open(leg[0], leg[1])))
            .map(|way| (fridge.front, way))
        })
    })
}

/// What a home has standing on its floor that the older standing places do
/// not know of: the bedroom partition, its posts and the fridge. Centres
/// and half sizes in the room's frame.
pub fn home_obstacles(d: &Content, room: usize) -> Vec<(Vec2, Vec2)> {
    let r = &d.rooms[room];
    let Kind::Home(beds, door_x) = kind(d, room) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for piece in layout(Kind::Home(beds, door_x), Vec2::new(r.width as f32, r.depth as f32)) {
        if matches!(piece.item, Item::Fridge | Item::HomeWall(_) | Item::Post) {
            let foot = piece.footprint();
            found.push((foot.center(), foot.half_size()));
        }
    }
    found
}

/// Everything that stands on a home's or a bedroom's floor, with the height
/// each piece reaches, so `belongings` can put a household's own things only
/// where there is floor and wall left for them. Rugs are flat and left out.
pub fn home_solids(d: &Content, room: usize) -> Vec<(Rect, f32)> {
    if !matches!(kind(d, room), Kind::Home(..) | Kind::Annex(_)) {
        return Vec::new();
    }
    solids(d, room)
}

/// The same for any furnished room: what stands on its floor and how high,
/// in the room's frame. A lens asks this to know what it cannot see through.
pub fn solids(d: &Content, room: usize) -> Vec<(Rect, f32)> {
    let r = &d.rooms[room];
    let size = Vec2::new(r.width as f32, r.depth as f32);
    let kind = kind(d, room);
    let home = match kind {
        Kind::Home(beds, _) => Some(beds),
        _ => None,
    };
    let mut found: Vec<(Rect, f32)> = layout(kind, size)
        .into_iter()
        .filter(|p| p.item != Item::Rug)
        .map(|p| {
            let mut top = 0f32;
            p.blocks(|_, at, size| top = top.max(at.y + size.y / 2.));
            // The authored stove's flue goes on up to the ceiling.
            if p.item == Item::Stove {
                top = 4.;
            }
            (p.footprint(), top)
        })
        .collect();
    if let Kind::Workshop(door_x, forge) = kind {
        found.extend(
            crate::workshop_floor::props(size, door_x, forge)
                .iter()
                .filter(|p| p.lift == 0.)
                .map(|p| (p.footprint(), p.top)),
        );
    }
    if let Some(beds) = home {
        for wall_z in left_wall(size) {
            found.push((
                Rect::from_center_size(Vec2::new(-size.x / 2. + 0.9, wall_z), Vec2::new(1.8, 1.9)),
                2.2,
            ));
        }
        found.push((Rect::from_center_size(wood_stack(size, beds), Vec2::new(1.4, 1.2)), 0.9));
    }
    found
}

/// Where a home's settle stands and the way it faces, in the room's frame;
/// `None` for a home too small to have one. Remembered per room, since
/// resting residents ask every frame.
pub fn home_settle(d: &Content, room: usize) -> Option<(Vec2, Vec2)> {
    type Key = (usize, u64, u64, usize, u64);
    thread_local! {
        static KNOWN: std::cell::RefCell<std::collections::HashMap<Key, Option<(Vec2, Vec2)>>> =
            Default::default();
    }
    let r = &d.rooms[room];
    let first = r.beds.first().map_or(0, |b| b[0].to_bits() ^ b[1].to_bits());
    let key = (
        room,
        r.width.to_bits(),
        r.depth.to_bits(),
        r.beds.len(),
        first,
    );
    KNOWN.with_borrow_mut(|known| {
        *known.entry(key).or_insert_with(|| {
            let Kind::Home(beds, door_x) = kind(d, room) else {
                return None;
            };
            layout(Kind::Home(beds, door_x), Vec2::new(r.width as f32, r.depth as f32))
                .into_iter()
                .find(|p| p.item == Item::HomeSettle)
                .map(|p| (p.at, p.front))
        })
    })
}

pub fn layout(kind: Kind, size: Vec2) -> Vec<Piece> {
    use Item::*;
    let mut pieces = Vec::new();
    let mut put = |item, at, front| pieces.push(Piece { item, at, front });
    let (x, z) = (size.x / 2., size.y / 2.);
    match kind {
        Kind::Home(beds, door_x) => {
            for &[bx, bz] in beds {
                put(Bed, Vec2::new(bx as f32, bz as f32), Vec2::Y);
            }
            let [stove_x, stove_z] = sim_core::Room::stove_anchor(size.x.into(), size.y.into());
            put(Stove, Vec2::new(stove_x as f32, stove_z as f32), Vec2::Y);
            for [x, z] in sim_core::Room::stove_seats(size.x.into(), size.y.into()) {
                let offset = Vec2::new(x as f32, z as f32);
                put(
                    Stool,
                    Vec2::new(stove_x as f32, stove_z as f32) + offset,
                    offset.normalize(),
                );
            }
            let (shelf, front) = home_shelf(size);
            put(HomeShelf, shelf, front);
            let table = home_table(size);
            put(Table(HOME_TABLE), table, Vec2::Y);
            for (dx, dz) in STOOLS {
                let offset = Vec2::new(dx, dz);
                put(Stool, table + offset, offset.normalize());
            }
            // Bedside tables and a rug, clear of everything above and of
            // the wash stand and linen line on the left wall.
            let mut fit = Fit::new(size, Rect::EMPTY);
            fit.taken = pieces.iter().map(|p| p.footprint()).collect();
            for wall_z in left_wall(size) {
                fit.taken.push(Rect::from_center_size(
                    Vec2::new(-x + 0.9, wall_z),
                    Vec2::new(1.8, if cottage(size) { 1.7 } else { 2.4 }),
                ));
            }
            // The wood stacked on the back wall keeps its floor. Where a
            // bed has sent it to the right wall it shares that wall with
            // the settle, as it always has.
            let wood = wood_stack(size, beds);
            if wood.y < -z + 1. {
                fit.taken.push(Rect::from_center_size(wood, Vec2::new(1.3, 1.1)));
            }
            let plan = bedroom(size, beds);
            if let Some(plan) = &plan {
                for (item, at, front) in plan.pieces(size) {
                    fit.put(item, at, front);
                }
            }
            nightstands(&mut fit, beds);
            place_fridge(&mut fit, &kitchen_spots(size, beds, door_x, plan.as_ref()));
            sitting_corner(&mut fit, size);
            bedside_rug(&mut fit, beds);
            pieces.extend(fit.pieces);
        }
        Kind::Annex(beds) => {
            let mut fit = Fit::new(size, Rect::EMPTY);
            for &[bx, bz] in beds {
                fit.put(Bed, Vec2::new(bx as f32, bz as f32), Vec2::Y);
            }
            // The back wall, unless the beds' heads are against it (the
            // simulation keeps every bed's foot behind the door approach).
            // A side-wall shelf stays in the back of the room, by the beds.
            let back = Vec2::new(0., -z + 0.85);
            let side = -z + 2.48;
            if !fit.first_fit(
                Shelf,
                &[
                    (back, Vec2::Y),
                    (Vec2::new(x - 1.05, side), Vec2::NEG_X),
                    (Vec2::new(-x + 1.05, side), Vec2::X),
                ],
            ) {
                fit.put(Shelf, back, Vec2::Y);
            }
            // A bedroom is more than beds and a shelf: a table with a lamp
            // by each head, on the side towards the middle of the room
            // when it is free, and a chest of drawers against a wall in
            // the back half, away from the door.
            nightstands(&mut fit, beds);
            let mut walls = Vec::new();
            for along in [side, side + 2.2, -z * 0.1] {
                walls.push((Vec2::new(x - 0.66, along), Vec2::NEG_X));
                walls.push((Vec2::new(-x + 0.66, along), Vec2::X));
            }
            walls.push((Vec2::new(x * 0.5, -z + 0.66), Vec2::Y));
            walls.push((Vec2::new(-x * 0.5, -z + 0.66), Vec2::Y));
            fit.first_fit(Dresser, &walls);
            bedside_rug(&mut fit, beds);
            return fit.pieces;
        }
        Kind::Cafe {
            tables,
            capacity,
            game_table,
            beer_hall,
            island_hall,
            cold,
            door_x,
            entry,
        } => {
            let mut fit = Fit::new(size, entry);
            if game_table {
                fit.put(GameTable, GAME_TABLE, Vec2::Y);
                for sign in [-1., 1.] {
                    fit.put(
                        Chair,
                        GAME_TABLE + Vec2::X * sign * GAME_SEAT_OFFSET,
                        Vec2::X * sign,
                    );
                }
            }
            if beer_hall {
                fit.put(DiceTable, DICE_TABLE, Vec2::Y);
                for side in [Vec2::NEG_X, Vec2::X, Vec2::Y, Vec2::NEG_Y] {
                    fit.put(Chair, DICE_TABLE + side * DICE_SEAT_OFFSET, side);
                }
            }
            let counter = counter_at(size);
            fit.put(Counter, counter, Vec2::Y);
            if !beer_hall {
                fit.put(Range, range_at(size, door_x), Vec2::NEG_Y);
            }

            // Keep the simulation's 1.7 m spacing. A six-place group
            // splits into a table for four and a separate table for two.
            let mut seated = Vec::new();
            for &table in tables {
                let [x, z] = table.map(|coordinate| coordinate as f32);
                let mut seat = |item, at, front| seated.push(Piece { item, at, front });
                if beer_hall {
                    seat(Table(5.1), Vec2::new(x, z), Vec2::Y);
                } else {
                    seat(Table(2.92), Vec2::new(x - 0.85, z), Vec2::Y);
                    seat(Table(1.38), Vec2::new(x + 1.7, z), Vec2::Y);
                }
                for slot in 0..6 {
                    let ([x, z], back) = Object::chair_at(table, slot);
                    seat(Chair, Vec2::new(x as f32, z as f32), Vec2::Y * back as f32);
                }
            }
            // The shelves keep clear of the simulation's tables too.
            fit.taken.extend(seated.iter().map(|p| p.footprint()));
            let right_shelf_x = if beer_hall {
                // The beer hall is narrower than the Reach café.
                x - 2.5
            } else {
                counter.x + 4.65
            };
            // The halls' shelves stand on the front wall either side of the
            // door. A small kitchen's range takes that wall, so its right
            // shelf moves to the corner or along the right wall.
            fit.first_fit(
                Shelf,
                &[
                    (Vec2::new(right_shelf_x, z - 1.), Vec2::NEG_Y),
                    (Vec2::new(x - 2.5, z - 1.), Vec2::NEG_Y),
                    (Vec2::new(x - 1.05, -z * 0.35), Vec2::NEG_X),
                    (Vec2::new(x - 1.05, 0.), Vec2::NEG_X),
                ],
            );
            fit.first_fit(
                Shelf,
                &[
                    (Vec2::new(-x * 0.55, z - 1.), Vec2::NEG_Y),
                    (Vec2::new(-x + 1.05, z * 0.35 - 1.), Vec2::X),
                    (Vec2::new(-x + 1.05, 0.), Vec2::X),
                ],
            );
            fit.pieces.extend(seated);
            if cold {
                // The cold store stands in the kitchen end of the room, as
                // near the range as the tables and shelves allow.
                let range = range_at(size, door_x);
                // The side wall the range is nearer, outward from the range;
                // then the back wall; then the far side wall.
                let side = if range.x < 0. { -1. } else { 1. };
                let along_wall = |side: f32| {
                    let mut spots: Vec<(Vec2, Vec2)> = (0..((2. * z - 2.) / 0.4) as i32)
                        .map(|k| {
                            (Vec2::new(side * (x - 0.74), -z + 1. + k as f32 * 0.4), Vec2::X * -side)
                        })
                        .collect();
                    spots.sort_by(|a, b| {
                        (a.0.y - range.y).abs().total_cmp(&(b.0.y - range.y).abs())
                    });
                    spots
                };
                let mut spots = along_wall(side);
                for k in 0..((2. * x) / 0.5) as i32 {
                    for s in [1., -1.] {
                        let at = range.x + s * k as f32 * 0.5;
                        if at.abs() < x - 0.8 {
                            spots.push((Vec2::new(at, -z + 0.74), Vec2::Y));
                        }
                    }
                }
                spots.extend(along_wall(-side));
                place_fridge(&mut fit, &spots);
            }

            if island_hall {
                // Keep the centre aisle and the approach to the dining tables open.
                for [x, z] in sim_core::HALL_CHAIRS {
                    fit.put(Chair, Vec2::new(x, z), Vec2::NEG_X);
                }
                return fit.pieces;
            }

            let mut seats = tables.len() * 6;
            for row in [-z + 2.35, -4., 1., 6.] {
                for col in [-x + 3.6, -6., 6., x - 3.6] {
                    if seats >= capacity {
                        break;
                    }
                    let front = row == counter.y;
                    if (front && col > 0.)
                        || tables.iter().any(|&[a, b]| {
                            (a as f32 - col).abs() < 5. && (b as f32 - row).abs() < 4.
                        })
                    {
                        continue;
                    }
                    let outer = col.abs() > 6.;
                    let six = front && outer;
                    let facing = if outer && !front { Vec2::X } else { Vec2::Y };
                    if fit.try_all(&table_group(Vec2::new(col, row), six, facing)) {
                        seats += if six { 6 } else { 4 };
                    }
                }
            }
            // A kitchen smaller than the halls cannot use all of their
            // places: seat the rest of its capacity in tables for four
            // wherever they fit, leaving the counter line free.
            let line = Rect::new(
                counter_queue_x(size) - 0.7,
                counter.y - 2.3 - 1.6 * (sim_core::COUNTER_QUEUE_PLACES - 1) as f32 - 0.5,
                counter_queue_x(size) + 0.7,
                counter.y,
            );
            fit.taken.push(line);
            let mut row = -z;
            while seats < capacity && row < z {
                let mut col = -x;
                while seats < capacity && col < x {
                    let p = Vec2::new(col, row);
                    if [Vec2::Y, Vec2::X]
                        .into_iter()
                        .any(|facing| fit.try_all(&table_group(p, false, facing)))
                    {
                        seats += 4;
                    }
                    col += 0.5;
                }
                row += 0.5;
            }
            return fit.pieces;
        }
        Kind::Store { tables, entry } => {
            let mut fit = Fit::new(size, entry);
            let plan = store_plan(size);
            fit.put(Counter, counter_at(size), Vec2::Y);
            // The lunch corner is the service's own tables, so the sim's
            // diners sit on chairs that are really there.
            for &table in tables {
                let [tx, tz] = table.map(|coordinate| coordinate as f32);
                fit.put(Table(2.92), Vec2::new(tx - 0.85, tz), Vec2::Y);
                fit.put(Table(1.38), Vec2::new(tx + 1.7, tz), Vec2::Y);
                for slot in 0..6 {
                    let ([cx, cz], back) = Object::chair_at(table, slot);
                    fit.put(
                        Chair,
                        Vec2::new(cx as f32, cz as f32),
                        Vec2::Y * back as f32,
                    );
                }
            }
            for (at, front) in plan.bays {
                fit.put(StoreShelf, at, front);
            }
            // Leave the wall's thickness at each end.
            let (left, right) = (-x + 0.3, x - 0.3);
            let (from, to) = plan.doorway;
            // Stop each section a hair short of the doorway so rounding in
            // the placed footprint never pushes a wall into the opening.
            const JAMB: f32 = 0.02;
            for (a, b) in [(left, from - JAMB), (to + JAMB, right)] {
                fit.put(
                    Partition(b - a),
                    Vec2::new((a + b) / 2., plan.partition_z),
                    Vec2::Y,
                );
            }
            fit.put(Pallet, plan.pallet, Vec2::Y);
            fit.put(Desk, plan.desk, Vec2::NEG_Y);
            return fit.pieces;
        }
        Kind::Clinic => {
            put(Table(1.7), CLINIC_DESK, Vec2::Y);
            for slot in 0..sim_core::CLINIC_WAITING_PLACES {
                put(Chair, clinic_chair(slot), Vec2::NEG_X);
            }
            put(Shelf, Vec2::new(13., -6.), Vec2::NEG_X);
            for i in 0..BENCHES {
                put(Bench, Vec2::new(bench_x(i), -size.y * 0.38), Vec2::Y);
            }
        }
        Kind::WashHouse => {
            put(Copper, Vec2::new(x - 2.4, -z + 2.), Vec2::Y);
            for tub in wash_tubs(size) {
                put(Tub, tub, Vec2::Y);
            }
            put(Settle, wash_bench(size), Vec2::NEG_Y);
            put(Shelf, Vec2::new(x - 1.05, z * 0.35), Vec2::NEG_X);
        }
        Kind::Inspection => {
            put(Bench, Vec2::new(0., -z + 1.25), Vec2::Y);
        }
        Kind::WeatherStation => {
            let plan = weather_plan(size);
            put(Console, plan.console, Vec2::Y);
            put(Desk, plan.log_desk, Vec2::X);
            put(ChartBoard, Vec2::new(-x + 0.32, plan.log_desk.y), Vec2::X);
            // Leave the wall's thickness at each end of the partition.
            let (back, front) = (-z + 0.3, z - 0.3);
            let (from, to) = plan.doorway;
            for (a, b) in [(back, from - 0.02), (to + 0.02, front)] {
                put(
                    Partition(b - a),
                    Vec2::new(plan.partition_x, (a + b) / 2.),
                    Vec2::X,
                );
            }
            put(InstrumentBench, plan.bench, Vec2::Y);
            put(Shelf, plan.shelf, Vec2::NEG_X);
            put(Crate, Vec2::new(plan.partition_x + 1.2, z - 1.2), Vec2::Y);
        }
        Kind::Smokehouse => {
            put(IntakeRack, SMOKE_PREP + Vec2::Y * 2.7, Vec2::NEG_Y);
            put(Bench, SMOKE_PREP - Vec2::Y * 1.6, Vec2::Y);
            put(Smoker, smoker_spot(size), Vec2::X);
            put(StoreShelf, SMOKE_DISPATCH - Vec2::Y * 1.6, Vec2::Y);
        }
        Kind::School => {}
        Kind::Public | Kind::Repair | Kind::Workshop(..) => {
            // Small inspection rooms only have space for a single bench.
            if x < 10. {
                let bench = if matches!(kind, Kind::Repair) {
                    RepairBench
                } else {
                    Bench
                };
                put(bench, Vec2::new(0., -z + 1.5), Vec2::Y);
            } else {
                // A repair shop's benches are not all alike: every other
                // one has the tool rail and the vise.
                let shop = matches!(kind, Kind::Workshop(..));
                for i in 0..BENCHES {
                    let bench = if shop && i % 2 == 0 { RepairBench } else { Bench };
                    put(bench, Vec2::new(bench_x(i), -size.y * 0.38), Vec2::Y);
                }
                put(Shelf, Vec2::new(x - 1.05, -z * 0.35), Vec2::NEG_X);
                // The shop's right wall belongs to its lathe and drill.
                if !shop {
                    for i in 0..4 {
                        put(Crate, Vec2::new(x - 1.3, 0.5 + i as f32 * 1.65), Vec2::Y);
                    }
                }
            }
        }
    }
    pieces
}

impl Piece {
    /// The floor area the piece's blocks cover, in room coordinates.
    pub(crate) fn footprint(self) -> Rect {
        let mut rect = Rect::from_center_size(self.at, Vec2::ZERO);
        self.blocks(|_, p, size| {
            rect = rect.union(Rect::from_center_size(p.xz(), size.xz()));
        });
        rect
    }

    /// The authored appliances share the placeholder footprint and face +Z.
    /// Keep layout here so a mesh swap cannot move the kitchen station.
    pub fn appliance_scene(self) -> Option<(&'static str, Transform)> {
        let path = match self.item {
            Item::Stove => "models/tango/stove.glb#Scene0",
            Item::Range => "models/tango/range.glb#Scene0",
            _ => return None,
        };
        let rotation = Quat::from_rotation_y(self.front.x.atan2(self.front.y));
        let scale = if self.item == Item::Stove { HOME_STOVE_SCALE } else { 1. };
        Some((
            path,
            Transform::from_xyz(self.at.x, 0., self.at.y)
                .with_rotation(rotation)
                .with_scale(Vec3::splat(scale)),
        ))
    }

    /// The authored fridge on the stand-in's footprint, door toward the
    /// piece's front. The caller shows it only where there is a cold store.
    pub fn fridge_scene(self) -> Option<(&'static str, Transform)> {
        (self.item == Item::Fridge).then(|| {
            (
                FRIDGE_MODEL,
                Transform::from_xyz(self.at.x, 0., self.at.y)
                    .with_rotation(Quat::from_rotation_y(self.front.x.atan2(self.front.y))),
            )
        })
    }

    /// The length of pipe that carries the scaled-down home stove's flue on
    /// up to the ceiling: colour, centre and size in room coordinates.
    pub fn flue_rise(self) -> Option<(u32, Vec3, Vec3)> {
        if self.item != Item::Stove {
            return None;
        }
        let s = HOME_STOVE_SCALE;
        let right = Vec2::new(self.front.y, -self.front.x);
        let at = self.at + right * (-1.8 * 0.32 * s) + self.front * (-0.43 * s);
        let from = STOVE_FLUE_TOP * s - 0.05;
        Some((
            0x394146,
            Vec3::new(at.x, (from + STOVE_FLUE_TOP) / 2., at.y),
            Vec3::new(0.32 * s, STOVE_FLUE_TOP - from, 0.32 * s),
        ))
    }

    /// The co-op shop shelf uses the same footprint and +Z front as its placeholder.
    pub fn shop_shelf_scene(self, room_key: &str) -> Option<(&'static str, Transform)> {
        if room_key != "reach-co-op-shop"
            || self.item != Item::Shelf
            || self.at.x != HALL_COUNTER.x + 4.65
        {
            return None;
        }
        Some((
            "models/tango/shelf.glb#Scene0",
            Transform::from_xyz(self.at.x, 0., self.at.y)
                .with_rotation(Quat::from_rotation_y(self.front.x.atan2(self.front.y))),
        ))
    }

    pub fn smokehouse_rack_scene(self) -> Option<(&'static str, Transform)> {
        (self.item == Item::IntakeRack).then(|| {
            (
                "models/tango/tools/drying_rack.glb#Scene0",
                Transform::from_xyz(self.at.x, 0., self.at.y)
                    .with_rotation(Quat::from_rotation_y(std::f32::consts::PI)),
            )
        })
    }

    /// The authored smoking cabinet, scaled, its door and stoke hole facing
    /// the piece's front. `blocks` keeps a stand-in of the same footprint.
    pub fn smoker_scene(self) -> Option<(&'static str, Transform)> {
        (self.item == Item::Smoker).then(|| {
            (
                SMOKER_MODEL,
                Transform::from_xyz(self.at.x, 0., self.at.y)
                    .with_rotation(Quat::from_rotation_y(self.front.x.atan2(self.front.y)))
                    .with_scale(Vec3::splat(SMOKER_SCALE)),
            )
        })
    }

    /// The authored recording console, scaled, its gauges facing the
    /// piece's front. `blocks` keeps a stand-in of the same footprint.
    pub fn console_scene(self) -> Option<(&'static str, Transform)> {
        (self.item == Item::Console).then(|| {
            (
                CONSOLE_MODEL,
                Transform::from_xyz(self.at.x, 0., self.at.y)
                    .with_rotation(Quat::from_rotation_y(self.front.x.atan2(self.front.y)))
                    .with_scale(Vec3::splat(CONSOLE_SCALE)),
            )
        })
    }

    /// The authored wash-house tub and waiting settle, at scale 1 on the
    /// stand-in's footprint, fronts toward the piece's front
    /// (wash_house/README.md). `blocks` keeps the stand-in for footprints.
    pub fn wash_house_scene(self) -> Option<(&'static str, Transform)> {
        let (path, length) = match self.item {
            Item::Tub => (TUB_MODEL, 1.),
            Item::Settle => (SETTLE_MODEL, 1.),
            Item::HomeSettle => (SETTLE_MODEL, HOME_SETTLE_LENGTH / SETTLE_LENGTH),
            _ => return None,
        };
        Some((
            path,
            Transform::from_xyz(self.at.x, 0., self.at.y)
                .with_rotation(Quat::from_rotation_y(self.front.x.atan2(self.front.y)))
                .with_scale(Vec3::new(length, 1., 1.)),
        ))
    }

    /// Mount the authored vise on the iron foot with its screw toward the aisle.
    pub fn repair_vise_scene(self) -> Option<(&'static str, Transform)> {
        if self.item != Item::RepairBench {
            return None;
        }
        let right = Vec2::new(self.front.y, -self.front.x);
        let mount = self.at + right * 0.7;
        Some((
            "models/tango/workshop/bench_vise.glb#Scene0",
            Transform::from_xyz(mount.x, 1.4, mount.y)
                .with_rotation(Quat::from_rotation_y(self.front.x.atan2(self.front.y))),
        ))
    }

    /// Emit the actual cuboids for both drawing and footprint checks.
    pub fn blocks(self, mut emit: impl FnMut(u32, Vec3, Vec3)) {
        use Item::*;
        let f = self.front;
        let right = Vec2::new(f.y, -f.x);
        let mut block = |c, x: f32, y, z: f32, w: f32, h, l: f32| {
            let at = self.at + right * x + f * z;
            let size = right.abs() * w + f.abs() * l;
            emit(c, Vec3::new(at.x, y, at.y), Vec3::new(size.x, h, size.y));
        };
        let oak = 0x74503d;
        let teal = 0x527975;
        let iron = 0x394146;
        match self.item {
            Bed => {
                // Sized to the islanders (1.7 to 2.1 m tall): 1.5 m wide
                // and 2.9 m long from the headboard, which stays where the
                // simulation's bed spot puts it, to `BED_FOOT`.
                let (w, len) = (BED_WIDTH, BED_FOOT + 1.75);
                let mid = BED_FOOT - len / 2.;
                block(oak, 0., 0.26, mid, w, 0.52, len);
                block(0xe8decb, 0., 0.59, mid, w - 0.06, 0.22, len - 0.1);
                let quilt = if self.at.x < 0. { 0x956055 } else { teal };
                let fold = -0.775;
                let cover = BED_FOOT - 0.075 - fold;
                block(quilt, 0., 0.73, fold + cover / 2., w - 0.04, 0.12, cover);
                block(0x96b1a2, 0., 0.8, -0.65, w - 0.04, 0.06, 0.26);
                block(CREAM, 0., 0.81, -1.13, 1.05, 0.22, 0.65);
                block(oak, 0., 0.72, -1.72, w, 1.44, 0.12);
            }
            Stove | Range => {
                let w = if self.item == Stove { 1.8 } else { 3.8 };
                // The home stove is drawn smaller than the canteen range.
                let s = if self.item == Stove { HOME_STOVE_SCALE } else { 1. };
                let mut block = |c, x: f32, y: f32, z: f32, w: f32, h: f32, l: f32| {
                    block(c, x * s, y * s, z * s, w * s, h * s, l * s)
                };
                block(SLATE, 0., 0.07, 0., w + 0.38, 0.14, 1.86);
                block(iron, 0., 0.72, 0., w, 1.18, 1.36);
                block(0x657076, 0., 1.35, 0., w + 0.16, 0.12, 1.5);
                block(iron, -w * 0.32, 2.43, -0.43, 0.32, 2.1, 0.32);
                block(0x252c30, 0., 0.71, 0.7, w * 0.74, 0.77, 0.08);
                block(0xbf9462, 0., 0.98, 0.79, w * 0.44, 0.08, 0.12);
                for s in [-1., 1.] {
                    block(iron, s * w * 0.25, 1.44, 0.14, 0.62, 0.06, 0.62);
                }
                block(0x9ba39e, w * 0.25, 1.65, 0.14, 0.57, 0.38, 0.57);
                block(iron, w * 0.25, 1.88, 0.14, 0.64, 0.08, 0.64);
                block(oak, w * 0.25, 1.96, 0.14, 0.18, 0.09, 0.18);
            }
            Shelf => {
                // Open shelves let the jars show through when a wall is cut away.
                for s in [-1., 1.] {
                    block(WOOD, s * 1.95, 1.3, 0., 0.12, 2.6, 0.92);
                }
                for (row, y) in [0.2, 1.0, 1.8, 2.6].into_iter().enumerate() {
                    block(WOOD, 0., y, 0., 4., 0.1, 0.95);
                    if row == 3 {
                        break;
                    }
                    for i in 0..5 {
                        let c = [teal, CREAM, 0xb67d52, SLATE, 0xc4ac7c][(row * 2 + i) % 5];
                        let x = (i as f32 - 2.) * 0.74;
                        let h = 0.32 + ((i + row) % 3) as f32 * 0.11;
                        block(c, x, y + 0.05 + h / 2., 0.05, 0.49, h, 0.58);
                        block(oak, x, y + 0.09 + h, 0.05, 0.52, 0.08, 0.6);
                    }
                }
            }
            HomeShelf => {
                let w = HOME_SHELF_WIDTH;
                let top = HOME_SHELF_TOP;
                for s in [-1., 1.] {
                    block(WOOD, s * (w / 2. - 0.05), top / 2., 0., 0.1, top, 0.62);
                }
                for (row, y) in [0.2, 0.75, 1.3, top - 0.05].into_iter().enumerate() {
                    block(WOOD, 0., y, 0., w, 0.1, 0.65);
                    if row == 3 {
                        break;
                    }
                    for i in 0..5 {
                        let c = [teal, CREAM, 0xb67d52, SLATE, 0xc4ac7c][(row * 2 + i) % 5];
                        let x = (i as f32 - 2.) * 0.46;
                        let h = 0.22 + ((i + row) % 3) as f32 * 0.08;
                        block(c, x, y + 0.05 + h / 2., 0.03, 0.3, h, 0.36);
                        block(oak, x, y + 0.08 + h, 0.03, 0.32, 0.06, 0.38);
                    }
                }
            }
            DiceTable => {
                for x in [-0.4, 0.4] {
                    for z in [-0.4, 0.4] {
                        block(oak, x, 0.41, z, 0.09, 0.82, 0.09);
                    }
                }
                block(WOOD, 0., 0.88, 0., 1.05, 0.14, 1.05);
                block(0x2f5a4c, 0., 0.96, 0., 0.8, 0.02, 0.8);
                // A leather cup at each place.
                for (x, z) in [(-0.3, 0.), (0.3, 0.), (0., 0.3), (0., -0.3)] {
                    block(0x5c3e2c, x, 1.03, z, 0.1, 0.12, 0.1);
                }
            }
            GameTable => {
                for x in [-0.42, 0.42] {
                    for z in [-0.28, 0.28] {
                        block(oak, x, 0.41, z, 0.09, 0.82, 0.09);
                    }
                }
                block(WOOD, 0., 0.88, 0., 1.05, 0.14, 0.8);
                block(0x37434a, 0., 0.96, 0., 0.65, 0.02, 0.65);
                for offset in [-0.1, 0.1] {
                    block(0xc4aa83, offset, 0.979, 0., 0.012, 0.008, 0.62);
                    block(0xc4aa83, 0., 0.979, offset, 0.62, 0.008, 0.012);
                }
            }
            Table(w) => {
                for sx in [-1., 1.] {
                    for sz in [-1., 1.] {
                        block(oak, sx * (w / 2. - 0.21), 0.41, sz * 0.48, 0.15, 0.82, 0.15);
                    }
                }
                block(WOOD, 0., DINING_TOP - 0.07, 0., w, 0.14, 1.44);
                let cloth = if self.front == Vec2::X {
                    0x956055
                } else {
                    0xbda383
                };
                block(cloth, 0., 0.965, 0., 0.52, 0.03, 1.46);
                block(CREAM, 0., 1.08, 0., 0.26, 0.2, 0.26);
                block(0x718574, 0., 1.29, 0., 0.18, 0.23, 0.18);
                if w > 2. && self.at.x < 0. {
                    block(CREAM, -0.78, 1.08, 0.24, 0.22, 0.26, 0.22);
                    block(oak, -0.78, 1.215, 0.24, 0.17, 0.015, 0.17);
                }
            }
            Chair => {
                // An everyday seat has no back: a tail needs the room. Two
                // plank ends, a stretcher, and a cushion worn pale in the
                // middle.
                for s in [-1., 1.] {
                    block(oak, s * 0.31, 0.23, 0., 0.09, 0.46, 0.66);
                }
                block(oak, 0., 0.2, 0., 0.62, 0.07, 0.09);
                block(oak, 0., 0.475, 0., 0.78, 0.05, 0.74);
                block(teal, 0., CHAIR_CUSHION - 0.04, 0., 0.8, 0.08, 0.78);
                block(0x6f9690, 0., CHAIR_CUSHION - 0.035, 0., 0.5, 0.082, 0.5);
            }
            Stool => {
                // Four splayed legs under a thick round-cornered seat pad.
                for sx in [-1., 1.] {
                    for sz in [-1., 1.] {
                        block(oak, sx * 0.27, 0.22, sz * 0.27, 0.09, 0.44, 0.09);
                    }
                    block(oak, sx * 0.27, 0.16, 0., 0.05, 0.05, 0.5);
                }
                block(oak, 0., 0.47, 0., 0.74, 0.07, 0.74);
                block(teal, 0., CHAIR_CUSHION - 0.04, 0., 0.66, 0.08, 0.66);
                block(0x96b1a2, 0., CHAIR_CUSHION - 0.035, 0., 0.5, 0.082, 0.5);
            }
            Counter => {
                block(oak, 0., 0.56, 0., 8.8, 1.12, 1.35);
                for i in -2..=2 {
                    block(teal, i as f32 * 1.72, 0.61, -0.69, 1.59, 0.85, 0.07);
                }
                let top_thickness = 0.14;
                block(
                    0xc19467,
                    0.,
                    COUNTER_TOP - top_thickness / 2.,
                    0.,
                    9.,
                    top_thickness,
                    1.52,
                );
            }
            Bench | RepairBench => {
                block(oak, 0., 0.5, 0., 2.6, 1., 1.4);
                block(0x71818a, 0., 1.1, 0., 2.7, 0.2, 1.5);
                block(teal, -0.6, 1.45, -0.1, 0.5, 0.5, 0.5);
                block(iron, 0.7, 1.3, 0., 0.7, 0.2, 0.4);
                if self.item == RepairBench {
                    // Rear rail with a mallet, file and small peening hammer.
                    let ash = 0xe1ae69;
                    let oxide = 0xa34f36;
                    for x in [-1.17, 0.15] {
                        block(oak, x, 1.74, -0.62, 0.12, 1.08, 0.14);
                    }
                    block(iron, -0.51, 2.12, -0.49, 1.54, 0.18, 0.12);
                    for (x, c, w, h) in [(-0.96, ash, 0.46, 0.26), (-0.06, iron, 0.38, 0.16)] {
                        block(oak, x, 2.07, -0.36, 0.1, 0.54, 0.14);
                        block(c, x, 2.34 + h / 2., -0.36, w, h, 0.2);
                    }
                    block(0xabb3ab, -0.49, 2.27, -0.38, 0.13, 0.62, 0.1);
                    block(oxide, -0.49, 1.83, -0.38, 0.17, 0.26, 0.14);

                    // A paddle blade held edge-on with a pale inset repair strip.
                    block(ash, 0.7, 2.03, 0., 0.42, 0.82, 0.14);
                    block(CREAM, 0.96, 2.03, 0., 0.1, 0.82, 0.14);
                    block(ash, 0.75, 2.62, 0., 0.16, 0.36, 0.14);
                }
            }
            Copper => {
                // A brick firebox under a copper drum, its flue to the roof.
                let copper = 0xb06a3c;
                block(0x8e4a3a, 0., 0.5, 0., 2.4, 1., 2.4);
                block(0x252c30, 0., 0.45, 1.21, 0.9, 0.6, 0.06);
                block(copper, 0., 1.45, 0., 2.0, 0.9, 2.0);
                block(0xc98a55, 0., 1.94, 0., 2.1, 0.1, 2.1);
                block(oak, 0., 2.02, 0., 1.6, 0.06, 1.6);
                block(iron, 0.6, 3.4, -0.6, 0.4, 2.8, 0.4);
                block(copper, -1.25, 1.1, 0.5, 0.5, 0.12, 0.12);
            }
            Tub => {
                // Footprint of `TUB_MODEL`, drawn only if the model cannot load.
                let hoop = 0x4b4f50;
                block(oak, 0., 0.06, 0., 2.6, 0.12, 1.7);
                for s in [-1., 1.] {
                    block(oak, s * 1.25, 0.5, 0., 0.12, 1., 1.7);
                    block(oak, 0., 0.5, s * 0.8, 2.6, 1., 0.12);
                    block(hoop, 0., 0.3, s * 0.84, 2.6, 0.08, 0.02);
                    block(hoop, 0., 0.75, s * 0.84, 2.6, 0.08, 0.02);
                }
                block(0x8fb7b4, 0., 0.78, 0., 2.36, 0.04, 1.46);
            }
            Settle | HomeSettle => {
                let k = if self.item == HomeSettle {
                    HOME_SETTLE_LENGTH / SETTLE_LENGTH
                } else {
                    1.
                };
                block(oak, 0., 0.45, 0., SETTLE_LENGTH * k, 0.12, 0.8);
                for s in [-1., 1.] {
                    block(oak, s * 1.55 * k, 0.22, 0., 0.14, 0.44, 0.7);
                }
                block(oak, 0., 0.95, -0.36, SETTLE_LENGTH * k, 0.9, 0.1);
                block(CREAM, -1.0 * k, 0.56, 0.05, 0.7 * k, 0.1, 0.5);
            }
            IntakeRack => {}
            Smoker => {
                // Stand-in for the model, measured from its anchors: stone
                // base, boarded body, tarred roof and the door swung open.
                let s = SMOKER_SCALE;
                let mut part = |c, x: f32, y: f32, z: f32, w: f32, h: f32, l: f32| {
                    block(c, x * s, y * s, z * s, w * s, h * s, l * s);
                };
                part(0x77736b, 0.06, 0.15, -0.513, 1.4, 0.3, 1.1);
                part(0x8a7a66, 0.06, 1.3, -0.513, 1.3, 2.0, 1.0);
                part(0x2f2a26, 0.06, 2.4, -0.513, 1.5, 0.2, 1.27);
                part(oak, -0.68, 1.19, 0.59, 0.28, 1.24, 1.12);
            }
            Nightstand => {
                block(oak, 0., 0.36, 0., 0.62, 0.72, 0.56);
                block(WOOD, 0., 0.75, 0., 0.68, 0.06, 0.62);
                block(0xbf9462, 0., 0.5, 0.285, 0.16, 0.05, 0.03);
                // An oil lamp: brass foot, glass, shade.
                block(0xbf9462, 0.1, 0.83, -0.05, 0.2, 0.1, 0.2);
                block(0xf2dfa8, 0.1, 0.98, -0.05, 0.13, 0.2, 0.13);
                block(CREAM, 0.1, 1.12, -0.05, 0.3, 0.14, 0.3);
                // A book left face down.
                block(teal, -0.17, 0.8, 0.1, 0.22, 0.04, 0.3);
            }
            Dresser => {
                block(oak, 0., 0.56, 0., 1.7, 1.0, 0.6);
                block(WOOD, 0., 1.09, 0., 1.78, 0.06, 0.66);
                for s in [-1., 1.] {
                    block(oak, s * 0.78, 0.03, 0., 0.1, 0.06, 0.56);
                }
                for y in [0.28, 0.58, 0.88] {
                    block(WOOD, 0., y, 0.305, 1.56, 0.24, 0.02);
                    for s in [-1., 1.] {
                        block(0xbf9462, s * 0.4, y, 0.325, 0.14, 0.04, 0.03);
                    }
                }
                // On top: a folded blanket, a wash jug and a framed picture.
                block(0x956055, -0.5, 1.18, 0., 0.5, 0.12, 0.42);
                block(0x96b1a2, -0.5, 1.26, 0., 0.46, 0.05, 0.38);
                block(CREAM, 0.25, 1.24, 0.02, 0.18, 0.24, 0.18);
                block(oak, 0.62, 1.28, -0.2, 0.3, 0.34, 0.04);
                block(0xc4ac7c, 0.62, 1.28, -0.175, 0.22, 0.26, 0.02);
            }
            Fridge => {
                // A larder cupboard with screened doors, for a home whose
                // food keeps without power. The plinth is the footprint the
                // authored fridge shares.
                block(oak, 0., 0.04, 0., 0.96, 0.08, 0.9);
                block(WOOD, 0., 0.93, 0.02, 0.9, 1.7, 0.74);
                block(oak, 0., 1.81, 0.02, 0.96, 0.07, 0.8);
                for s in [-1., 1.] {
                    block(0x8f9a93, s * 0.215, 1.22, 0.395, 0.36, 0.92, 0.02);
                    block(oak, s * 0.215, 0.42, 0.395, 0.36, 0.5, 0.02);
                    block(0xbf9462, s * 0.05, 1.05, 0.415, 0.03, 0.12, 0.03);
                }
                // A crock and a tin kept on top.
                block(CREAM, -0.2, 1.96, 0., 0.26, 0.24, 0.26);
                block(teal, 0.22, 1.92, 0.05, 0.3, 0.14, 0.22);
            }
            HomeWall(len) => {
                block(0xd9ccb2, 0., HOME_WALL / 2., 0., len, HOME_WALL, 0.08);
                block(oak, 0., 0.09, 0., len, 0.18, 0.08);
                block(0x5e4434, 0., HOME_WALL + 0.02, 0., len, 0.04, 0.08);
            }
            Post => {
                block(oak, 0., 1.25, 0., 0.14, 2.5, 0.08);
            }
            Rug => {
                let (field, band) = if self.at.x < 0. {
                    (teal, 0xc4ac7c)
                } else {
                    (0x956055, 0xe8decb)
                };
                block(band, 0., 0.012, 0., 1.5, 0.024, 2.3);
                block(field, 0., 0.02, 0., 1.26, 0.03, 2.06);
                block(band, 0., 0.026, 0., 1.26, 0.03, 0.16);
                for s in [-1., 1.] {
                    block(band, 0., 0.026, s * 0.7, 1.26, 0.03, 0.08);
                }
            }
            Crate => {
                block(WOOD, 0., 0.55, 0., 1.15, 1.1, 1.15);
                block(oak, 0., 1.1, 0., 1.19, 0.1, 1.19);
            }
            StoreShelf => {
                for s in [-1., 1.] {
                    block(WOOD, s * 1.95, 1.3, 0., 0.12, 2.6, 0.92);
                }
                // A back board, so two bays back to back read as one gondola.
                block(oak, 0., 1.3, -0.44, 3.8, 2.5, 0.04);
                for top in STORE_BOARDS {
                    block(WOOD, 0., top - 0.05, 0., 4., 0.1, 0.95);
                }
                block(WOOD, 0., 2.6, 0., 4., 0.1, 0.95);
            }
            Partition(len) => {
                block(CREAM, 0., 1.2, 0., len, 2.4, 0.16);
                block(oak, 0., 0.08, 0., len, 0.16, 0.2);
                block(oak, 0., 2.42, 0., len, 0.08, 0.2);
            }
            Pallet => {
                for x in [-0.7, 0., 0.7] {
                    block(oak, x, 0.05, 0., 0.14, 0.1, 1.2);
                }
                for z in [-0.5, -0.17, 0.17, 0.5] {
                    block(WOOD, 0., 0.13, z, 1.6, 0.06, 0.24);
                }
            }
            Console => {
                // Measured from the model's anchors: desk body, gauge hood
                // and the instrument screen on the right-hand end.
                let s = CONSOLE_SCALE;
                block(oak, 0., 0.415 * s, 0., 1.6 * s, 0.83 * s, 0.73 * s);
                block(
                    0x5b5f5e,
                    -0.28 * s,
                    1.35 * s,
                    -0.25 * s,
                    1.0 * s,
                    0.9 * s,
                    0.2 * s,
                );
                block(
                    CREAM,
                    0.52 * s,
                    1.31 * s,
                    -0.1 * s,
                    0.44 * s,
                    0.6 * s,
                    0.42 * s,
                );
            }
            ChartBoard => {
                // A pinned-up synoptic chart and the posted readings sheet,
                // flat against the wall above the log desk.
                block(oak, 0., 2.05, 0., 2.6, 1.3, 0.06);
                block(0xe8e2cf, -0.15, 2.08, 0.04, 1.4, 1.05, 0.02);
                for k in 0..4 {
                    let y = 1.78 + k as f32 * 0.18;
                    block(0x5c7f9a, -0.15, y, 0.055, 1.2, 0.025, 0.01);
                }
                block(CREAM, 0.85, 2.05, 0.04, 0.6, 0.85, 0.02);
                block(0xa8322c, 0.85, 2.36, 0.055, 0.5, 0.06, 0.01);
            }
            InstrumentBench => {
                block(oak, 0., 0.5, 0., 2.6, 1., 1.4);
                block(0x71818a, 0., 1.1, 0., 2.7, 0.2, 1.5);
                // A barometer out of its case, brass rim up.
                let brass = 0xb08d4a;
                block(brass, -0.6, 1.25, 0., 0.56, 0.1, 0.56);
                block(CREAM, -0.6, 1.31, 0., 0.44, 0.02, 0.44);
                // A spare cup anemometer head on its spindle.
                block(iron, 0.65, 1.45, -0.1, 0.06, 0.5, 0.06);
                block(iron, 0.65, 1.68, -0.1, 0.7, 0.04, 0.04);
                block(iron, 0.65, 1.68, -0.1, 0.04, 0.04, 0.7);
                for (dx, dz) in [(0.35, 0.), (-0.35, 0.), (0., 0.35), (0., -0.35)] {
                    block(CREAM, 0.65 + dx, 1.68, -0.1 + dz, 0.12, 0.12, 0.12);
                }
                // A tool roll laid open along the front edge.
                block(0x8a6a48, 0.1, 1.22, 0.5, 1.0, 0.03, 0.3);
            }
            Desk => {
                for sx in [-1., 1.] {
                    for sz in [-1., 1.] {
                        block(oak, sx * 0.8, 0.5, sz * 0.38, 0.1, 1., 0.1);
                    }
                }
                block(WOOD, 0., 1.04, 0., 1.8, 0.08, 0.9);
                // The open ledger toward the keeper, with its ink pot.
                block(0x3f4a52, -0.15, 1.1, 0.12, 0.62, 0.03, 0.42);
                block(CREAM, -0.15, 1.12, 0.12, 0.56, 0.02, 0.38);
                block(iron, 0.55, 1.13, -0.1, 0.1, 0.1, 0.1);
            }
        }
    }
}

#[cfg(test)]
mod cottage_tests {
    use super::*;

    /// Every single-room home: its furniture stands inside the walls,
    /// nothing stands in anything else, the walk in from the door and the
    /// way to each bed are open, and there is a settle to talk on.
    #[test]
    fn a_cottage_holds_a_household_with_room_to_walk() {
        let sim = sim_core::Sim::new(42, sim_core::EVERYONE);
        let d = &sim.state().data;
        let (mut seen, mut walled, mut trips) = (0, 0, 0);
        for (j, r) in d.rooms.iter().enumerate() {
            let size = Vec2::new(r.width as f32, r.depth as f32);
            let Kind::Home(beds, door_x) = kind(d, j) else { continue };
            if !cottage(size) || beds.is_empty() {
                continue;
            }
            seen += 1;
            let pieces = layout(Kind::Home(beds, door_x), size);
            let inside = Rect::from_center_size(Vec2::ZERO, size - Vec2::splat(0.54));
            let mut solid: Vec<(String, Rect)> = pieces
                .iter()
                .filter(|p| p.item != Item::Rug)
                .map(|p| (format!("{:?}", p.item), p.footprint()))
                .collect();
            for f in &home_fixtures(size, r.door_x as f32)[..2] {
                let at = f.pose.translation.xz();
                solid.push((
                    f.model.into(),
                    Rect::from_center_size(at + Vec2::X * 0.2, Vec2::new(1.0, 1.6)),
                ));
            }
            for (k, (name, rect)) in solid.iter().enumerate() {
                assert!(
                    inside.contains(rect.min) && inside.contains(rect.max),
                    "{}: {name} at {rect:?} leaves a room of {size}",
                    r.key
                );
                for (other, o) in &solid[..k] {
                    let both = rect.intersect(*o);
                    assert!(
                        both.is_empty() || both.width().min(both.height()) < 0.06,
                        "{}: {name} at {rect:?} stands in {other} at {o:?}",
                        r.key
                    );
                }
            }
            // A walker is 0.5 m wide. In from the door to the middle of the
            // floor, and from there to the foot of every bed.
            let door = Vec2::new(r.door_x as f32, size.y / 2.);
            let inner = Vec2::new(door.x, size.y / 2. - 3.);
            let mut ways = vec![(door, inner), (inner, Vec2::ZERO)];
            for &[bx, bz] in beds {
                let foot = Vec2::new(bx as f32, bz as f32 + 1.3);
                if let Some(screen) = hut(size) {
                    // Through the partition's doorway and along the feet
                    // of the bed's own row.
                    let row = bz as f32 + 1.5;
                    let through = Vec2::new(0., screen);
                    ways.push((Vec2::ZERO, through));
                    ways.push((through, Vec2::new(0., row)));
                    ways.push((Vec2::new(0., row), Vec2::new(foot.x, row)));
                    assert!(foot.y < screen, "{}: a bed in the front room", r.key);
                    continue;
                }
                // The aisle `sim_core` walks (`Content::build_beds`).
                ways.push((Vec2::ZERO, Vec2::new(0., -0.45)));
                ways.push((Vec2::new(0., -0.45), Vec2::new(foot.x, -0.45)));
                assert!(foot.y < -0.45, "{}: the bed's foot is in the aisle", r.key);
            }
            for (a, b) in ways {
                for step in 0..=20 {
                    let p = a.lerp(b, step as f32 / 20.);
                    let body = Rect::from_center_size(p, Vec2::splat(0.5));
                    for (name, o) in &solid {
                        assert!(
                            body.intersect(*o).is_empty(),
                            "{}: walking {a} to {b} meets {name} at {o:?}",
                            r.key
                        );
                    }
                }
            }
            assert!(
                pieces.iter().any(|p| p.item == Item::HomeSettle),
                "{}: no settle in a room of {size}: {:?}",
                r.key,
                solid
            );
            assert!(
                pieces.iter().any(|p| p.item == Item::Fridge),
                "{}: no wall for a fridge in a room of {size}",
                r.key
            );
            // The beds are behind the partition and nothing else is.
            let plan = bedroom(size, beds).unwrap_or_else(|| panic!("{}: no bedroom", r.key));
            walled += usize::from(plan.side.is_some());
            trips += usize::from(fridge_trip(d, j).is_some());
            if sim.has_cold_store(j) {
                assert!(fridge_spot(d, j).is_some(), "{}: cold store without a fridge", r.key);
            }
            for p in &pieces {
                let behind = p.at.y < plan.front
                    && plan.side.is_none_or(|side| p.at.x < side);
                match p.item {
                    Item::Bed | Item::Nightstand => {
                        assert!(behind, "{}: {:?} outside the bedroom", r.key, p.item)
                    }
                    Item::Table(_) | Item::HomeShelf => {
                        assert!(!behind, "{}: {:?} in the bedroom", r.key, p.item)
                    }
                    // Without a return wall the stove shares the back of
                    // the house with the beds.
                    Item::Stove | Item::Fridge if plan.side.is_some() => {
                        assert!(!behind, "{}: {:?} in the bedroom", r.key, p.item)
                    }
                    _ => {}
                }
            }
        }
        assert!(seen > 30, "{seen} cottages");
        assert!(walled * 2 > seen, "{walled} of {seen} bedrooms are closed off");
        // In most homes the cook can walk straight from fridge to stove.
        assert!(trips * 2 > seen, "{trips} of {seen} fridges are a clear walk from the stove");
        // The café's cold store is indoors too.
        let cafe = d
            .rooms
            .iter()
            .position(|r| r.key == sim_core::power::CAFE)
            .expect("the café");
        assert!(fridge_spot(d, cafe).is_some(), "no fridge in the café");
    }
}

#[cfg(test)]
mod dice_table_tests {
    use super::*;

    /// The Beer Hall's dice table and its four chairs stand inside the
    /// walls, off the doorway, and touch nothing else in the room.
    #[test]
    fn the_dice_table_stands_clear() {
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let d = &sim.state().data;
        let room = d.rooms.iter().position(|r| r.key == sim_core::BEER_HALL).unwrap();
        let r = &d.rooms[room];
        let size = Vec2::new(r.width as f32, r.depth as f32);
        let pieces = layout(kind(d, room), size);
        let table = pieces.iter().position(|p| p.item == Item::DiceTable).expect("a dice table");
        let set: Vec<usize> = (table..table + 5).collect();
        assert!(set[1..].iter().all(|&k| pieces[k].item == Item::Chair));
        let inside = Rect::from_center_size(Vec2::ZERO, size - Vec2::splat(0.54));
        let entry = entry_clearance(d, room);
        for &k in &set {
            let rect = pieces[k].footprint();
            assert!(inside.contains(rect.min) && inside.contains(rect.max), "{rect:?}");
            assert!(rect.intersect(entry).is_empty(), "{rect:?} in the doorway {entry:?}");
            for (j, other) in pieces.iter().enumerate() {
                if !set.contains(&j) {
                    let o = other.footprint();
                    assert!(rect.intersect(o).is_empty(), "{:?} at {:?} meets {:?} at {:?}", pieces[k].item, rect, other.item, o);
                }
            }
        }
        // The supper tables' chairs, where the simulation seats diners.
        let service = d.objects.iter().find(|o| o.room == room).unwrap();
        for &table in &service.tables {
            for slot in 0..6 {
                let ([x, z], _) = sim_core::Object::chair_at(table, slot);
                let seat = Vec2::new(x as f32, z as f32);
                assert!(seat.distance(DICE_TABLE) > 2.5, "{seat:?}");
            }
        }
    }
}

/// How far in from its chair's middle someone sits to work at a table: on
/// the front of the cushion, so the hands are over the boards.
pub const DRAWN_IN: f32 = 0.42;

/// The seats at a dining room's tables that no meal is served to: where
/// each sitter is, and the way they face. The service sets its diners at its
/// own tables, so the rest of the room's capacity is furniture nobody has
/// been given, and people who come to make something sit down at it.
/// One seat at every table comes before a second at any, so three people
/// do not crowd one table in an empty room.
pub fn spare_seats(d: &Content, room: usize) -> std::sync::Arc<Vec<(Vec2, Vec2)>> {
    use std::sync::{Arc, Mutex};
    type Known = std::collections::HashMap<(usize, usize), Arc<Vec<(Vec2, Vec2)>>>;
    static KNOWN: Mutex<Option<Known>> = Mutex::new(None);
    let key = (room, d.rooms.len());
    if let Ok(known) = KNOWN.lock()
        && let Some(seats) = known.as_ref().and_then(|known| known.get(&key))
    {
        return seats.clone();
    }
    let r = &d.rooms[room];
    let size = Vec2::new(r.width as f32, r.depth as f32);
    let mut tables: Vec<Vec<(Vec2, Vec2)>> = Vec::new();
    if let Kind::Cafe { tables: served, island_hall: false, game_table, beer_hall, .. } = kind(d, room) {
        let served: Vec<Vec2> = served
            .iter()
            .flat_map(|&table| (0..6).map(move |slot| Object::chair_at(table, slot).0))
            .map(|[x, z]| Vec2::new(x as f32, z as f32))
            .collect();
        for piece in layout(kind(d, room), size) {
            match piece.item {
                Item::Table(_) => tables.push(Vec::new()),
                Item::Chair
                    if served.iter().all(|at| at.distance(piece.at) > 0.3)
                        && !(game_table && piece.at.distance(GAME_TABLE) < 2.5)
                        && !(beer_hall && piece.at.distance(DICE_TABLE) < 2.5) =>
                {
                    if let Some(table) = tables.last_mut() {
                        table.push((piece.at - piece.front * DRAWN_IN, -piece.front));
                    }
                }
                _ => {}
            }
        }
    }
    let most = tables.iter().map(Vec::len).max().unwrap_or(0);
    // Across the table from the first comer before beside them.
    let turn = |k: usize, n: usize| if n == 4 { [0, 3, 1, 2][k] } else { k };
    let seats: Vec<_> = (0..most)
        .flat_map(|k| {
            tables
                .iter()
                .filter(move |table| k < table.len())
                .map(move |table| table[turn(k, table.len())])
        })
        .collect();
    let seats = Arc::new(seats);
    if let Ok(mut known) = KNOWN.lock() {
        known.get_or_insert_with(Known::new).insert(key, seats.clone());
    }
    seats
}

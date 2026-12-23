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
    Home(&'a [[f64; 2]]),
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
    Inspection,
    Repair,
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
            door_x: r.door_x as f32,
            entry: entry_clearance(d, j),
        }
    } else if sim_core::inn::is_guest_room(r) || r.private && d.household_room(j) != j {
        Kind::Annex(&r.beds)
    } else if r.private || !r.beds.is_empty() {
        Kind::Home(&r.beds)
    } else if r.key == "reach-prep-room" {
        Kind::Inspection
    } else if r.key == "reach-repair-room" {
        Kind::Repair
    } else if r.key == "reach-clinic" {
        Kind::Clinic
    } else if r.key == "kitt-wash-house" {
        Kind::WashHouse
    } else if r.key == SMOKEHOUSE {
        Kind::Smokehouse
    } else if r.key == WEATHER_HUT {
        Kind::WeatherStation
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
    Table(f32),
    GameTable,
    Chair,
    Counter,
    Bench,
    RepairBench,
    Crate,
    Copper,
    Tub,
    Settle,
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
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    item: Item,
    at: Vec2,
    // Local +Z points out of the oven, or towards the chair back.
    front: Vec2,
}

pub fn home_table(size: Vec2) -> Vec2 {
    Vec2::new(-size.x * 0.12, size.y / 2. - 5.)
}

/// The household cupboard shelf on a home's right-hand wall: where it
/// stands and the way its open front faces. Straightening the cupboard is
/// done standing at it (`activity::station`).
pub fn home_shelf(size: Vec2) -> (Vec2, Vec2) {
    (Vec2::new(size.x / 2. - 1.05, 1.5), Vec2::NEG_X)
}

pub struct HomeFixture {
    pub model: &'static str,
    pub pose: Transform,
    pub chore: Option<&'static str>,
}

pub fn home_fixtures(size: Vec2, door_x: f32) -> [HomeFixture; 3] {
    let left_wall = -size.x / 2. + 0.6;
    let inward = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    [
        HomeFixture {
            model: "models/tango/home/wash_stand.glb#Scene0",
            pose: Transform::from_xyz(left_wall, 0., 1.2).with_rotation(inward),
            chore: Some("wash-up"),
        },
        HomeFixture {
            model: "models/tango/home/linen_line.glb#Scene0",
            pose: Transform::from_xyz(left_wall, 0., -2.).with_rotation(inward),
            chore: Some("wash-linen"),
        },
        HomeFixture {
            model: "models/tango/home/peg_rail.glb#Scene0",
            pose: Transform::from_xyz(door_x + 2.65, 0., size.y / 2. - 0.35)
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

pub fn layout(kind: Kind, size: Vec2) -> Vec<Piece> {
    use Item::*;
    let mut pieces = Vec::new();
    let mut put = |item, at, front| pieces.push(Piece { item, at, front });
    let (x, z) = (size.x / 2., size.y / 2.);
    match kind {
        Kind::Home(beds) => {
            for &[bx, bz] in beds {
                put(Bed, Vec2::new(bx as f32, bz as f32), Vec2::Y);
            }
            let [stove_x, stove_z] = sim_core::Room::stove_anchor(size.x.into(), size.y.into());
            put(Stove, Vec2::new(stove_x as f32, stove_z as f32), Vec2::Y);
            for [x, z] in sim_core::thermal::STOVE_SEATS {
                let offset = Vec2::new(x as f32, z as f32);
                put(
                    Chair,
                    Vec2::new(stove_x as f32, stove_z as f32) + offset,
                    offset.normalize(),
                );
            }
            let (shelf, front) = home_shelf(size);
            put(Shelf, shelf, front);
            let table = home_table(size);
            put(Table(3.2), table, Vec2::Y);
            for (dx, dz) in STOOLS {
                let offset = Vec2::new(dx, dz);
                put(Chair, table + offset, offset.normalize());
            }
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
            return fit.pieces;
        }
        Kind::Cafe {
            tables,
            capacity,
            game_table,
            beer_hall,
            island_hall,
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
        Kind::Public | Kind::Repair => {
            // Small inspection rooms only have space for a single bench.
            if x < 10. {
                let bench = if matches!(kind, Kind::Repair) {
                    RepairBench
                } else {
                    Bench
                };
                put(bench, Vec2::new(0., -z + 1.5), Vec2::Y);
            } else {
                for i in 0..BENCHES {
                    put(Bench, Vec2::new(bench_x(i), -size.y * 0.38), Vec2::Y);
                }
                put(Shelf, Vec2::new(x - 1.05, -z * 0.35), Vec2::NEG_X);
                for i in 0..4 {
                    put(Crate, Vec2::new(x - 1.3, 0.5 + i as f32 * 1.65), Vec2::Y);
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
        Some((
            path,
            Transform::from_xyz(self.at.x, 0., self.at.y).with_rotation(rotation),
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
        let path = match self.item {
            Item::Tub => TUB_MODEL,
            Item::Settle => SETTLE_MODEL,
            _ => return None,
        };
        Some((
            path,
            Transform::from_xyz(self.at.x, 0., self.at.y)
                .with_rotation(Quat::from_rotation_y(self.front.x.atan2(self.front.y))),
        ))
    }

    /// Local position of the clear front of a workbench.
    pub fn worktop(self) -> Option<Vec3> {
        matches!(self.item, Item::Bench | Item::RepairBench).then(|| {
            let front_edge = self.at + self.front * 0.45;
            Vec3::new(front_edge.x, crate::interior::FLOOR + 1.2, front_edge.y)
        })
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
                block(oak, 0., 0.26, 0., 2., 0.52, 3.5);
                block(0xe8decb, 0., 0.59, 0., 1.94, 0.22, 3.4);
                let quilt = if self.at.x < 0. { 0x956055 } else { teal };
                block(quilt, 0., 0.73, 0.45, 1.96, 0.12, 2.45);
                block(0x96b1a2, 0., 0.8, -0.65, 1.96, 0.06, 0.26);
                block(CREAM, 0., 0.81, -1.13, 1.45, 0.22, 0.65);
                block(oak, 0., 0.72, -1.72, 2., 1.44, 0.12);
            }
            Stove | Range => {
                let w = if self.item == Stove { 1.8 } else { 3.8 };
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
                for s in [-1., 1.] {
                    block(oak, s * 0.29, 0.23, 0., 0.11, 0.46, 0.63);
                    block(oak, s * 0.29, 0.81, 0.35, 0.1, 0.67, 0.1);
                }
                block(teal, 0., CHAIR_CUSHION - 0.065, 0., 0.8, 0.13, 0.8);
                block(teal, 0., 1.06, 0.35, 0.8, 0.22, 0.12);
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
            Settle => {
                block(oak, 0., 0.45, 0., 3.4, 0.12, 0.8);
                for s in [-1., 1.] {
                    block(oak, s * 1.55, 0.22, 0., 0.14, 0.44, 0.7);
                }
                block(oak, 0., 0.95, -0.36, 3.4, 0.9, 0.1);
                block(CREAM, -1.0, 0.56, 0.05, 0.7, 0.1, 0.5);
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
mod tests {
    use super::{Item::*, *};
    use crate::interior::door_width;
    use std::sync::OnceLock;

    fn village() -> &'static Content {
        static DATA: OnceLock<Content> = OnceLock::new();
        DATA.get_or_init(|| {
            sim_core::Sim::new(42, sim_core::VILLAGE)
                .state()
                .data
                .clone()
        })
    }

    fn rooms() -> impl Iterator<Item = (usize, Kind<'static>, Vec2)> {
        let d = village();
        d.rooms
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.outdoor && r.building != "outside")
            .map(|(j, r)| (j, kind(d, j), Vec2::new(r.width as f32, r.depth as f32)))
    }

    fn footprint(piece: Piece) -> Rect {
        piece.blocks(|_, _, size| assert!(size.cmpgt(Vec3::ZERO).all()));
        piece.footprint()
    }

    #[test]
    fn reach_repair_bench_mounts_authored_vise() {
        let data = village();
        let room = data
            .rooms
            .iter()
            .position(|room| room.key == "reach-repair-room")
            .unwrap();
        let size = Vec2::new(data.rooms[room].width as f32, data.rooms[room].depth as f32);
        let bench = layout(kind(data, room), size)
            .into_iter()
            .find(|piece| piece.item == RepairBench)
            .unwrap();
        let (path, mount) = bench.repair_vise_scene().unwrap();

        assert_eq!(path, "models/tango/workshop/bench_vise.glb#Scene0");
        assert_eq!(
            mount.translation,
            Vec3::new(bench.at.x + 0.7, 1.4, bench.at.y)
        );
        assert_eq!(mount.rotation, Quat::IDENTITY);
        assert_eq!(mount.scale, Vec3::ONE);
    }

    #[test]
    fn smokehouse_stands_authored_smoker_against_left_wall() {
        let d = village();
        let j = d.rooms.iter().position(|r| r.key == SMOKEHOUSE).unwrap();
        assert!(matches!(kind(d, j), Kind::Smokehouse));
        let r = &d.rooms[j];
        let size = Vec2::new(r.width as f32, r.depth as f32);
        let pieces = layout(kind(d, j), size);
        assert_eq!(pieces.iter().filter(|p| p.item == Smoker).count(), 1);
        assert!(pieces.iter().any(|p| p.item == Bench));
        let smoker = pieces.into_iter().find(|p| p.item == Smoker).unwrap();
        let (path, pose) = smoker.smoker_scene().unwrap();
        assert_eq!(path, SMOKER_MODEL);
        // The loading door and stoke hole face into the room (+X).
        assert!((pose.rotation * Vec3::Z).abs_diff_eq(Vec3::X, 1e-4));
        // The real model, posed, stays inside the walls and clear of the door.
        let glb = crate::tango_models::read("smokehouse/smoking_cabinet.glb");
        assert_eq!(glb.min[1], 0.);
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        for x in [glb.min[0], glb.max[0]] {
            for z in [glb.min[2], glb.max[2]] {
                let p = pose.transform_point(Vec3::new(x, glb.max[1], z));
                min = min.min(p);
                max = max.max(p);
            }
        }
        let half = size / 2. - 0.27;
        assert!(min.x > -half.x && max.x < half.x, "{min} {max}");
        assert!(min.z > -half.y && max.z < half.y - 3., "{min} {max}");
        // Within the props page's 1.5x allowance, and taller than a resident.
        assert!(SMOKER_SCALE <= 1.5 && max.y > 2.6);
    }

    #[test]
    fn weather_hut_splits_observation_room_from_instrument_bay() {
        let d = village();
        let j = d.rooms.iter().position(|r| r.key == WEATHER_HUT).unwrap();
        assert!(matches!(kind(d, j), Kind::WeatherStation));
        let r = &d.rooms[j];
        let size = Vec2::new(r.width as f32, r.depth as f32);
        let plan = weather_plan(size);
        let pieces = layout(kind(d, j), size);
        // The generic workroom benches are gone.
        assert!(!pieces.iter().any(|p| p.item == Bench));
        let console = pieces.iter().find(|p| p.item == Console).unwrap();
        let (path, pose) = console.console_scene().unwrap();
        assert_eq!(path, CONSOLE_MODEL);
        assert!((pose.rotation * Vec3::Z).abs_diff_eq(Vec3::Z, 1e-4));
        // The real model's back is against the back wall, inside it.
        let glb = crate::tango_models::read("weather/weather_recording_console.glb");
        let back = pose.transform_point(Vec3::new(0., 0., glb.min[2])).z;
        assert!(
            back > -size.y / 2. + 0.27 && back < -size.y / 2. + 0.4,
            "{back}"
        );
        assert!(CONSOLE_SCALE <= 1.5);
        // Console, log desk and chart are in the observation room; the
        // service bench and spares are on the bay's side of the partition.
        for item in [Console, Desk, ChartBoard] {
            let p = pieces.iter().find(|p| p.item == item).unwrap();
            assert!(p.footprint().max.x < plan.partition_x, "{item:?}");
        }
        for item in [InstrumentBench, Shelf] {
            let p = pieces.iter().find(|p| p.item == item).unwrap();
            assert!(p.footprint().min.x > plan.partition_x, "{item:?}");
        }
        assert_eq!(
            pieces
                .iter()
                .filter(|p| matches!(p.item, Partition(_)))
                .count(),
            2
        );
        // Every stand is on open floor in its own part of the hut.
        let taken: Vec<_> = pieces.iter().map(|p| p.footprint()).collect();
        for (at, inside_bay) in [
            (WeatherStand::Console, false),
            (WeatherStand::LogDesk, false),
            (WeatherStand::Bench, true),
        ] {
            let (p, _) = weather_stand(size, at);
            assert_eq!(p.x > plan.partition_x, inside_bay);
            assert!(taken.iter().all(|t| !t.contains(p)), "{p}");
        }
    }

    #[test]
    fn interior_pieces_clear_walls_doors_stairs_and_each_other() {
        for (j, kind, size) in rooms() {
            let d = village();
            let r = &d.rooms[j];
            let inside = Rect::from_center_size(Vec2::ZERO, size - Vec2::splat(0.54));
            let clear = entry_clearance(d, j);
            let pieces = layout(kind, size);
            let bounds: Vec<_> = pieces.iter().copied().map(footprint).collect();
            for (i, &rect) in bounds.iter().enumerate() {
                let p = pieces[i];
                assert!(
                    inside.contains(rect.min) && inside.contains(rect.max),
                    "{} {p:?} {rect:?}",
                    r.key
                );
                assert!(
                    rect.intersect(clear).is_empty(),
                    "{} {p:?} blocks entry",
                    r.key
                );
                for k in 0..i {
                    assert!(
                        rect.intersect(bounds[k]).is_empty(),
                        "{} {p:?} overlaps {:?}",
                        r.key,
                        pieces[k]
                    );
                }
            }
        }
    }

    #[test]
    fn interior_home_has_stove_table_chairs_shelf_and_all_beds() {
        let d = village();
        let mut homes = 0;
        let mut annexes = 0;
        let mut guest_rooms = 0;
        for (j, kind, size) in rooms() {
            let r = &d.rooms[j];
            if r.beds.is_empty() && !r.private {
                continue;
            }
            let pieces = layout(kind, size);
            let has = |item| pieces.iter().any(|p| p.item == item);
            assert!(has(Shelf), "{} has no shelf", r.key);
            let beds: Vec<_> = pieces
                .iter()
                .filter(|p| p.item == Bed)
                .map(|p| p.at)
                .collect();
            assert_eq!(
                beds,
                r.beds
                    .iter()
                    .map(|&[x, z]| Vec2::new(x as f32, z as f32))
                    .collect::<Vec<_>>()
            );
            let has_table = pieces.iter().any(|p| matches!(p.item, Table(_)));
            if sim_core::inn::is_guest_room(r) {
                guest_rooms += 1;
                assert!(!has(Stove) && !has_table && !has(Chair), "{}", r.key);
                continue;
            }
            if r.private && d.household_room(j) != j {
                annexes += 1;
                assert!(!has(Stove) && !has_table && !has(Chair), "{}", r.key);
                let hall = &d.rooms[d.household_room(j)];
                assert!(hall.private && !hall.outdoor && hall.building != "outside");
                continue;
            }
            homes += 1;
            assert!(has(Stove) && has_table, "{}", r.key);
            for (sx, sz) in STOOLS {
                assert!(
                    pieces
                        .iter()
                        .any(|p| p.item == Chair && p.at == home_table(size) + Vec2::new(sx, sz))
                );
            }
        }
        assert!(homes > 0 && annexes > 0 && guest_rooms > 0);
    }

    #[test]
    fn interior_cafe_range_behind_counter_and_seats_for_full_room() {
        let d = village();
        assert!(!d.objects.is_empty());
        for service in &d.objects {
            let j = service.room;
            let r = &d.rooms[j];
            let pieces = layout(kind(d, j), Vec2::new(r.width as f32, r.depth as f32));
            let find = |item| pieces.iter().find(|p| p.item == item).unwrap().at;
            let counter = find(Counter);
            let seats: Vec<_> = pieces.iter().filter(|p| p.item == Chair).collect();
            if is_retail_store(&r.key) {
                // A store seats only its lunch corner; its shelves hold stock.
                assert!(!pieces.iter().any(|p| matches!(p.item, Range | Shelf)));
                assert!(pieces.iter().any(|p| p.item == StoreShelf));
                assert_eq!(seats.len(), service.tables.len() * 6, "{}", r.key);
            } else {
                if r.key == sim_core::BEER_HALL {
                    assert!(!pieces.iter().any(|p| p.item == Range));
                } else {
                    assert!(find(Range).y > counter.y);
                }
                assert!(pieces.iter().any(|p| p.item == Shelf));
                if r.key == sim_core::ISLAND_HALL {
                    assert_eq!(
                        seats.len(),
                        service.tables.len() * 6 + sim_core::HALL_CHAIRS.len()
                    );
                    for [x, z] in sim_core::HALL_CHAIRS {
                        assert!(seats.iter().any(|p| p.at == Vec2::new(x, z)));
                    }
                } else {
                    assert!(
                        seats.len() >= r.capacity,
                        "{} has {} of {} seats",
                        r.key,
                        seats.len(),
                        r.capacity
                    );
                }
            }
            for k in 0..service.slots {
                let [x, z] = service.chair(k).unwrap();
                let chair = seats
                    .iter()
                    .find(|p| p.at == Vec2::new(x as f32, z as f32))
                    .unwrap();
                let room_rotation = Quat::from_rotation_y(d.yaw(j) as f32);
                let center = crate::center(r);
                let (point, heading, walking) = d.dining_pose(j, k, 0.5).unwrap();
                assert!(!walking);
                let chair_center = center + room_rotation * Vec3::new(chair.at.x, 0., chair.at.y);
                assert!(chair_center.abs_diff_eq(crate::world(point), 0.001));
                let back = room_rotation * Vec3::new(chair.front.x, 0., chair.front.y);
                let forward = Vec3::new(heading.cos() as f32, 0., heading.sin() as f32);
                assert!(forward.abs_diff_eq(-back, 0.001));
            }
        }
    }

    /// The Island store is laid out as a shop: a lunch corner at the dining
    /// service's own tables, shelving off every walk the sim gives its
    /// diners and its counter line, and a stockroom whose doorway is open.
    #[test]
    fn island_store_is_a_shop_with_a_lunch_corner_aisles_and_a_stockroom() {
        let d = village();
        let j = d.rooms.iter().position(|r| r.key == "kitt-store").unwrap();
        assert!(matches!(kind(d, j), Kind::Store { .. }));
        let r = &d.rooms[j];
        let size = Vec2::new(r.width as f32, r.depth as f32);
        let plan = store_plan(size);
        let pieces = layout(kind(d, j), size);
        let service = d.objects.iter().find(|o| o.room == j).unwrap();
        assert!(service.tables.len() * 6 <= 12, "a corner, not a café");
        assert_eq!(pieces.iter().filter(|p| p.item == StoreShelf).count(), 4);
        // The centre line diners walk in by, down to the farthest table row.
        let far = (0..service.slots)
            .map(|k| {
                let ([_, z], back) = Object::chair_at(service.tables[k / 6], k);
                (z + back * 1.1) as f32
            })
            .fold(f32::INFINITY, f32::min);
        let mut walks = vec![Rect::new(-0.4, far - 0.3, 0.4, size.y / 2.)];
        for k in 0..service.slots {
            let ([x, z], back) = Object::chair_at(service.tables[k / 6], k);
            let aisle = (z + back * 1.1) as f32;
            walks.push(Rect::new(
                (x as f32).min(0.),
                aisle - 0.3,
                (x as f32).max(0.),
                aisle + 0.3,
            ));
        }
        // The customers' line at the counter.
        let counter = counter_at(size);
        let qx = counter_queue_x(size);
        walks.push(Rect::new(
            qx - 0.5,
            counter.y - 2.3 - 1.6 * (sim_core::COUNTER_QUEUE_PLACES - 1) as f32,
            qx + 0.5,
            counter.y - 1.,
        ));
        // The stockroom doorway and the aisle between the gondolas it opens on.
        let (from, to) = plan.doorway;
        walks.push(Rect::new(
            from,
            plan.partition_z - 0.5,
            to,
            plan.partition_z + 0.5,
        ));
        let gondolas = (plan.bays[1].0.x + 0.475, plan.bays[2].0.x - 0.475);
        assert!(gondolas.1 - gondolas.0 >= 2., "aisle {gondolas:?}");
        for p in &pieces {
            for walk in &walks {
                assert!(
                    p.footprint().intersect(*walk).is_empty(),
                    "{p:?} blocks {walk:?}"
                );
            }
        }
        assert!(plan.pallet.y + 0.6 < plan.partition_z && plan.desk.y + 0.45 < plan.partition_z);
        assert!(
            (from..to).contains(&plan.pallet.x),
            "freight carried straight in"
        );
    }

    #[test]
    fn interior_same_room_same_list() {
        for (_, kind, size) in rooms() {
            assert_eq!(layout(kind, size), layout(kind, size));
        }
    }

    #[test]
    fn interior_windows_fit_the_wall_and_clear_the_door() {
        for (j, _, size) in rooms() {
            for (i, wall) in crate::interior::walls(village(), j).iter().enumerate() {
                let len = size[i % 2];
                let panes = wall.windows();
                assert!(len <= 12. || panes.len() >= 2);
                for (x, w) in panes {
                    assert!(w > 0.3 && w <= len / 3. && x.abs() + w / 2. < len / 2.);
                    if i == 0 && village().door(j).is_some() {
                        assert!(
                            (x - village().rooms[j].door_x as f32).abs()
                                > (w + door_width(village(), j)) / 2.
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn authored_appliances_keep_the_existing_kitchen_anchors() {
    let home = layout(Kind::Home(&[]), Vec2::new(16., 12.));
    let cafe = layout(
        Kind::Cafe {
            tables: &[],
            capacity: 24,
            game_table: false,
            beer_hall: false,
            island_hall: false,
            // A centred front door gets the same doorway clearance that
            // `entry_clearance` gives a real café.
            door_x: 0.,
            entry: doorway_clearance(0., 20., 2.),
        },
        Vec2::new(32., 20.),
    );
    for (pieces, item, filename) in [
        (home, Item::Stove, "stove.glb"),
        (cafe, Item::Range, "range.glb"),
    ] {
        let models: Vec<_> = pieces
            .iter()
            .copied()
            .filter_map(Piece::appliance_scene)
            .collect();
        assert_eq!(models.len(), 1);
        let piece = pieces.iter().find(|p| p.item == item).unwrap();
        let (path, model) = &models[0];
        assert_eq!(
            path.strip_prefix("models/tango/").unwrap(),
            format!("{filename}#Scene0")
        );
        assert_eq!(model.translation, Vec3::new(piece.at.x, 0., piece.at.y));
        assert!(
            (model.rotation * Vec3::Z)
                .abs_diff_eq(Vec3::new(piece.front.x, 0., piece.front.y), 0.0001)
        );
        let glb = crate::tango_models::read(filename);
        assert_eq!(glb.min[1], 0.);
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        piece.blocks(|_, at, size| {
            min = min.min(at - size * 0.5);
            max = max.max(at + size * 0.5);
        });
        let authored = Vec3::from_array(glb.max) - Vec3::from_array(glb.min);
        let fitted = (model.rotation * authored).abs();
        assert!(
            fitted.abs_diff_eq(max - min, 0.02),
            "{filename} does not fit the old footprint"
        );
    }
}

#[test]
fn wash_house_models_sit_on_the_stand_in_footprints() {
    let pieces = layout(Kind::WashHouse, Vec2::new(16., 12.));
    let mut found = 0;
    for piece in pieces {
        let Some((path, model)) = piece.wash_house_scene() else {
            continue;
        };
        found += 1;
        let file = path
            .strip_prefix("models/tango/")
            .and_then(|p| p.strip_suffix("#Scene0"))
            .unwrap();
        let glb = crate::tango_models::read(file);
        assert!(glb.min[1].abs() < 0.01, "{file} must stand on the floor");
        assert_eq!(model.translation, Vec3::new(piece.at.x, 0., piece.at.y));
        assert!(
            (model.rotation * Vec3::Z)
                .abs_diff_eq(Vec3::new(piece.front.x, 0., piece.front.y), 0.0001),
            "{file} must face the piece's front"
        );
        let foot = piece.footprint();
        let authored = Vec3::from_array(glb.max) - Vec3::from_array(glb.min);
        let fitted = (model.rotation * authored).abs();
        assert!(
            (fitted.x - foot.width()).abs() < 0.05 && (fitted.z - foot.height()).abs() < 0.05,
            "{file} does not fit the stand-in footprint {foot:?}: {fitted}"
        );
    }
    assert_eq!(found, 3, "two tubs and one settle");
}

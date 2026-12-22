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
    /// one shelf on its back wall.
    Annex(&'a [[f64; 2]]),
    Cafe {
        tables: &'a [[f64; 2]],
        game_table: bool,
        beer_hall: bool,
        capacity: usize,
    },
    Public,
    Repair,
    Clinic,
    /// Kittiwake's wash house: the copper, two tubs and the waiting bench.
    WashHouse,
    /// Kittiwake's smokehouse: the work benches, shelf and crates of a public
    /// workroom, plus the smoking cabinet against its left wall.
    Smokehouse,
}

pub fn kind(d: &Content, j: usize) -> Kind<'_> {
    let r = &d.rooms[j];
    if let Some(service) = d.objects.iter().find(|o| o.room == j) {
        Kind::Cafe {
            tables: &service.tables,
            game_table: r.key == sim_core::table_game::VENUE,
            beer_hall: r.key == sim_core::BEER_HALL,
            capacity: r.capacity,
        }
    } else if sim_core::inn::is_guest_room(r) || r.private && d.household_room(j) != j {
        Kind::Annex(&r.beds)
    } else if r.private || !r.beds.is_empty() {
        Kind::Home(&r.beds)
    } else if r.key == "reach-repair-room" {
        Kind::Repair
    } else if r.key == "reach-clinic" {
        Kind::Clinic
    } else if r.key == "kitt-wash-house" {
        Kind::WashHouse
    } else if r.key == SMOKEHOUSE {
        Kind::Smokehouse
    } else {
        Kind::Public
    }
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

// The counter is also the origin for goods::build and activity::station.
pub const CHAIR_CUSHION: f32 = 0.575;

pub const GAME_TABLE: Vec2 = Vec2::new(12.4, 8.);
pub const GAME_SEAT_OFFSET: f32 = 2.2;

pub const COUNTER: Vec2 = Vec2::new(8., 6.);
pub const COUNTER_TOP: f32 = 1.25;
pub const COUNTER_QUEUE_X: f32 = COUNTER.x + 2.;
pub const DINING_TOP: f32 = 0.95;

pub const CLINIC_DESK: Vec2 = Vec2::new(6., -2.);

pub fn clinic_chair(slot: usize) -> Vec2 {
    Vec2::new(-8., 1. + slot as f32 * 4.)
}

/// The wash-house tubs, in the room's frame; bathers sit in them in order.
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

/// The waiting bench by the wash-house door.
pub fn wash_bench(size: Vec2) -> Vec2 {
    Vec2::new(-size.x * 0.3, size.y / 2. - 1.4)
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
            put(Stove, Vec2::new(x - 1.55, -z + 1.38), Vec2::Y);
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
            for &[bx, bz] in beds {
                put(Bed, Vec2::new(bx as f32, bz as f32), Vec2::Y);
            }
            put(Shelf, Vec2::new(0., -z + 0.85), Vec2::Y);
        }
        Kind::Cafe {
            tables,
            capacity,
            game_table,
            beer_hall,
        } => {
            if game_table {
                put(GameTable, GAME_TABLE, Vec2::Y);
                for sign in [-1., 1.] {
                    put(
                        Chair,
                        GAME_TABLE + Vec2::X * sign * GAME_SEAT_OFFSET,
                        Vec2::X * sign,
                    );
                }
            }
            put(Counter, COUNTER, Vec2::Y);
            if !beer_hall {
                put(Range, Vec2::new(COUNTER.x, z - 1.35), Vec2::NEG_Y);
            }
            let right_shelf_x = if beer_hall {
                // The beer hall is narrower than the Reach café.
                x - 2.5
            } else {
                COUNTER.x + 4.65
            };
            put(Shelf, Vec2::new(right_shelf_x, z - 1.), Vec2::NEG_Y);
            put(Shelf, Vec2::new(-x * 0.55, z - 1.), Vec2::NEG_Y);

            // Keep the simulation's 1.7 m spacing. A six-place group
            // splits into a table for four and a separate table for two.
            for &table in tables {
                let [x, z] = table.map(|coordinate| coordinate as f32);
                if beer_hall {
                    put(Table(5.1), Vec2::new(x, z), Vec2::Y);
                } else {
                    put(Table(2.92), Vec2::new(x - 0.85, z), Vec2::Y);
                    put(Table(1.38), Vec2::new(x + 1.7, z), Vec2::Y);
                }
                for slot in 0..6 {
                    let ([x, z], back) = Object::chair_at(table, slot);
                    put(Chair, Vec2::new(x as f32, z as f32), Vec2::Y * back as f32);
                }
            }
            let mut group = |p: Vec2, six: bool, facing: Vec2| {
                let across = Vec2::new(facing.y, -facing.x);
                let four = if six { p - across * 0.85 } else { p };
                put(Table(2.92), four, facing);
                if six {
                    put(Table(1.38), p + across * 1.7, facing);
                }
                for slot in 0..6 {
                    if !six && slot % 3 == 2 {
                        continue;
                    }
                    let ([x, z], back) = Object::chair_at([0., 0.], slot);
                    let x = x as f32 + if six { 0. } else { 0.85 };
                    put(
                        Chair,
                        p + across * x + facing * z as f32,
                        facing * back as f32,
                    );
                }
            };
            let mut seats = tables.len() * 6;
            for row in [-z + 2.35, -4., 1., 6.] {
                for col in [-x + 3.6, -6., 6., x - 3.6] {
                    if seats >= capacity {
                        break;
                    }
                    let front = row == COUNTER.y;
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
                    group(Vec2::new(col, row), six, facing);
                    seats += if six { 6 } else { 4 };
                }
            }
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
        Kind::Public | Kind::Repair | Kind::Smokehouse => {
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
            if matches!(kind, Kind::Smokehouse) {
                put(Smoker, smoker_spot(size), Vec2::X);
            }
        }
    }
    pieces
}

impl Piece {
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
            || self.at.x != COUNTER.x + 4.65
        {
            return None;
        }
        Some((
            "models/tango/shelf.glb#Scene0",
            Transform::from_xyz(self.at.x, 0., self.at.y)
                .with_rotation(Quat::from_rotation_y(self.front.x.atan2(self.front.y))),
        ))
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
                for x in [-1.48, 1.48] {
                    for z in [-0.92, 0.92] {
                        block(oak, x, 0.41, z, 0.18, 0.82, 0.18);
                    }
                }
                block(WOOD, 0., 0.88, 0., 3.45, 0.14, 2.24);
                block(0x37434a, 0., 1.01, 0., 1.95, 0.12, 1.95);
                for offset in [-0.305, 0.305] {
                    block(0xc4aa83, offset, 1.074, 0., 0.035, 0.017, 1.83);
                    block(0xc4aa83, 0., 1.074, offset, 1.83, 0.017, 0.035);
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
                // A coopered tub: staves round a pale water line.
                let hoop = 0x4b4f50;
                block(oak, 0., 0.06, 0., 2.6, 0.12, 1.7);
                for s in [-1., 1.] {
                    block(oak, s * 1.25, 0.5, 0., 0.12, 1., 1.7);
                    block(oak, 0., 0.5, s * 0.8, 2.6, 1., 0.12);
                    block(hoop, 0., 0.3, s * 0.87, 2.62, 0.08, 0.02);
                    block(hoop, 0., 0.75, s * 0.87, 2.62, 0.08, 0.02);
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
        let mut rect = Rect::from_center_size(piece.at, Vec2::ZERO);
        piece.blocks(|_, p, size| {
            assert!(size.cmpgt(Vec3::ZERO).all());
            rect = rect.union(Rect::from_center_size(p.xz(), size.xz()));
        });
        rect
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
    fn interior_pieces_clear_walls_doors_stairs_and_each_other() {
        for (j, kind, size) in rooms() {
            let d = village();
            let r = &d.rooms[j];
            let inside = Rect::from_center_size(Vec2::ZERO, size - Vec2::splat(0.54));
            let gap = door_width(d, j);
            let clear = if gap > 0. {
                Rect::from_center_size(
                    Vec2::new(r.door_x as f32, size.y / 2. - 1.5),
                    Vec2::new(gap, 3.),
                )
            } else if crate::interior::open_station(d, j) {
                // An open bench station has no walls or door: its worker steps
                // up from the open front, which must stay as clear as a door.
                Rect::from_center_size(Vec2::new(0., size.y / 2. - 1.5), Vec2::new(3., 3.))
            } else {
                Rect::from_center_size(Vec2::ZERO, Vec2::new(2.4, 8.))
            };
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
            if r.key == sim_core::BEER_HALL {
                assert!(!pieces.iter().any(|p| p.item == Range));
            } else {
                assert!(find(Range).y > counter.y);
            }
            assert!(pieces.iter().any(|p| p.item == Shelf));
            let seats: Vec<_> = pieces.iter().filter(|p| p.item == Chair).collect();
            assert!(
                seats.len() >= r.capacity,
                "{} has {} of {} seats",
                r.key,
                seats.len(),
                r.capacity
            );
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

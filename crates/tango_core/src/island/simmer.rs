// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Simmer: hot water that comes out of the hill above Loft Row, and a stone
//! bath to put your feet in that somebody built lower down, where it is level.
//! A wooden flume brings the one to the other. Boards have gone out of the floor
//! of it, so the water falls through the first hole and the bath is dry
//! (`works.rs`). What happens when it is not is in `simmer.rs`.

use super::SEAT;
use crate::cargo::ItemKind;
use crate::people::Put;
use crate::world::{Look, Obstacle, Place, RoadPlan, Surface, World};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::TAU;

pub const SIMMER: &str = "The Simmer";
/// The middle of the bath, and where the water comes out of the hill.
pub const BATH: Vec2 = Vec2::new(2717.0, 2297.0);
pub const EYE: Vec2 = Vec2::new(2724.7, 2289.0);

/// The ring of stones: from the middle to the inside and the outside of it, and
/// how high the top is over the yard, m.
pub const INSIDE: f32 = 1.3;
pub const OUTSIDE: f32 = 1.62;
pub const RIM: f32 = 0.42;
/// How deep it is when it is full, m.
pub const DEEP: f32 = 0.31;
/// The ring is so many stones. The water comes in over the first of them.
pub const STONES: usize = 9;
/// Where somebody stands to get in, from the middle, m.
const STANDS: f32 = 2.1;

/// From the middle of one board of the floor to the next, m, and how far
/// each side of the flume is from the middle of it.
pub const PITCH: f32 = 1.32;
pub const SIDE: f32 = 0.17;
/// How high the floor is off the ground where it starts, m.
const UP: f32 = 0.16;
/// How far over the rim it lets go of the water, m.
const DROP: f32 = 0.13;
/// The boards that are gone, counted down from the spring.
const GONE: [usize; 4] = [1, 3, 4, 6];

pub(super) fn roads() -> Vec<RoadPlan> {
    vec![
        RoadPlan { name: "Simmer Yard", kind: Surface::Gravel, half_width: 4.4, max_grade: 0.02, through: vec![(2713.0, 2298.0), BATH.into(), (2721.0, 2297.5)] },
        // Up off the Saddle Road.
        RoadPlan { name: "Simmer Lane", kind: Surface::Dirt, half_width: 1.3, max_grade: 0.22, through: vec![(2748.0, 2312.5), (2738.0, 2309.0), (2729.0, 2302.5), (2721.0, 2297.5)] },
    ]
}

pub(super) fn places() -> Vec<Place> {
    vec![Place { name: SIMMER, pos: BATH, radius: 7.0 }]
}

/// A lamp for the evenings, and a bench for whoever is waiting.
pub(super) fn things() -> Vec<(Look, Vec2, Vec3, f32, u8)> {
    let lamp = BATH + Vec2::new(-3.9, -4.3);
    let over = BATH - lamp;
    let seat = BATH + Vec2::new(-1.6, -3.5);
    let view = Vec2::new(2660.0, 2560.0) - seat;
    vec![
        (Look::StreetLamp, lamp, Vec3::new(0.08, 2.0, 0.08), over.x.atan2(over.y), 0),
        (Look::Bench, seat, Vec3::new(1.05, 0.5 * SEAT, 0.21), view.x.atan2(view.y), 1),
    ]
}

/// The flume, on the level of its floor.
#[derive(Clone, Copy, Debug)]
pub struct Flume {
    pub from: Vec3,
    to: Vec3,
    pub long: f32,
}

impl Flume {
    pub fn of(world: &World) -> Option<Flume> {
        world.place_named(SIMMER)?;
        let out = (EYE - BATH).normalize();
        let low = BATH + out * (INSIDE + 0.05);
        let from = EYE.extend(world.height(EYE.x, EYE.y) + UP).xzy();
        let to = low.extend(world.height(BATH.x, BATH.y) + RIM + DROP).xzy();
        Some(Flume { from, to, long: from.distance(to) })
    }

    pub fn way(&self) -> Vec3 {
        (self.to - self.from) / self.long
    }

    /// How a board lies in it, long way down the hill.
    pub fn lie(&self) -> Quat {
        let d = self.way();
        Quat::from_rotation_y(d.x.atan2(d.z)) * Quat::from_rotation_x(-d.y.asin())
    }

    /// So far down it, to one side and up from the floor.
    pub fn at(&self, along: f32, side: f32, up: f32) -> Vec3 {
        self.from + self.way() * along + self.lie() * Vec3::new(side, up, 0.0)
    }

    pub fn boards(&self) -> usize {
        (self.long / PITCH) as usize
    }

    /// How far down the middle of a board is. They end where the flume does.
    pub fn board(&self, k: usize) -> f32 {
        self.long - (self.boards() - k) as f32 * PITCH + PITCH * 0.5
    }

    pub fn gone(k: usize) -> bool {
        GONE.contains(&k)
    }

    /// Where the hole left by each of the missing ones starts.
    pub fn holes(&self) -> [f32; GONE.len()] {
        GONE.map(|k| self.board(k) - PITCH * 0.5)
    }
}

/// Where boards go to mend it, from the top down.
pub fn gaps(world: &World) -> Vec<Put> {
    let half = ItemKind::Plank.build().0.y;
    let Some(flume) = Flume::of(world) else { return Vec::new() };
    let put = |k: usize| {
        let at = flume.at(flume.board(k), 0.0, -half);
        Put { at, stand: at.xz(), lie: flume.lie(), fix: 0.0 }
    };
    GONE.into_iter().map(put).collect()
}

/// Out from the middle of the bath towards a stone of the ring.
fn out(stone: usize) -> Vec2 {
    Vec2::from_angle((EYE - BATH).to_angle() + stone as f32 / STONES as f32 * TAU)
}

/// How many can sit round it: one to a stone, but not under the spout.
pub const SEATS: usize = STONES - 1;

/// Where to stand for a seat, and where on the rim that is.
pub fn seat(k: usize) -> (Vec2, Vec2) {
    let out = out(k + 1);
    (BATH + out * STANDS, BATH + out * (INSIDE + OUTSIDE) * 0.5)
}

/// Everything here that is solid and is not a road.
pub(super) fn built(world: &World) -> Vec<Obstacle> {
    let Some(flume) = Flume::of(world) else { return Vec::new() };
    let mut all = Vec::new();
    let floor = world.height(BATH.x, BATH.y);
    for k in 0..STONES {
        let out = out(k);
        let at = BATH + out * (INSIDE + OUTSIDE) * 0.5;
        // As wide as leaves no gap on the outside.
        let wide = OUTSIDE * (TAU / STONES as f32 * 0.5).tan();
        let half = Vec3::new(wide, (RIM + 0.5) * 0.5, (OUTSIDE - INSIDE) * 0.5);
        all.push(Obstacle { look: Look::Kerb, centre: at.extend(floor + RIM - half.y).xzy(), half, yaw: out.x.atan2(out.y), tint: k as u8 });
    }
    let yaw = flume.way().x.atan2(flume.way().z);
    let mut put = |centre: Vec3, half: Vec3, tint| all.push(Obstacle { look: Look::Flume, centre, half, yaw, tint });
    for k in 0..flume.boards() {
        let along = flume.board(k);
        if Flume::gone(k) {
            // Only what the board lay on.
            for side in [-1.0, 1.0] {
                put(flume.at(along, side * SIDE, -0.09), Vec3::new(0.03, 0.05, PITCH * 0.5), 1);
            }
        } else {
            put(flume.at(along, 0.0, -0.02), Vec3::new(SIDE + 0.02, 0.1, PITCH * 0.5), 0);
        }
        // A pair of legs at the head of every other board.
        if k % 2 == 0 {
            let top = flume.at(along - PITCH * 0.5, 0.0, -0.1);
            let tall = top.y - world.height(top.x, top.z) + 0.3;
            put(top - Vec3::Y * tall * 0.5, Vec3::new(SIDE + 0.03, tall * 0.5, 0.05), 2);
        }
    }
    all
}

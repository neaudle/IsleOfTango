// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Stavewick, over the pass at the head of the Long Sound. The only big
//! spruce on the islands grows in that valley, out of the wind, and the people
//! here saw it. The timber yard is on the one level bit of ground, below the
//! low street, and the houses go up the valley side behind it.
//!
//! Places in the yard are given as [`yard`] coordinates: metres to the east
//! of its middle line, and metres down it towards the sound.

use super::towns::{HIGH_STREET, LOW_STREET};
use super::{Place, PlaceKind, STAVEWICK, Spot};
use crate::people::{Act, heading_to};
use crate::world::{Look, RoadPlan, Surface};
use glam::{Vec2, Vec3};

/// Which `Look::Depot` the mill is.
pub const STAVEWICK_MILL: u8 = 3;

/// Down the yard, towards the sound, and square across it to the east.
const DOWN: Vec2 = Vec2::new(-0.283, -0.959);
const EAST: Vec2 = Vec2::new(0.959, -0.283);

pub(super) fn yard(east: f32, down: f32) -> Vec2 {
    STAVEWICK + EAST * east + DOWN * down
}

/// The turn that has a thing's front looking this way.
fn facing(d: Vec2) -> f32 {
    d.x.atan2(d.y)
}

const MILL: Vec2 = Vec2::new(-12.2, 1.0);
const BAKEHOUSE: Vec2 = Vec2::new(13.0, -2.5);
const SAW: Vec2 = Vec2::new(3.4, 7.2);

/// What the houses have to keep off: the yard's own buildings and the deck.
pub(super) fn ground() -> [(Vec2, f32); 5] {
    [(yard(MILL.x, MILL.y), 7.5), (yard(BAKEHOUSE.x, BAKEHOUSE.y), 5.0), (yard(0.0, 0.0), 8.0), (yard(1.0, 14.5), 5.0), (yard(9.5, 7.0), 4.0)]
}

/// The bakehouse has its door to the yard: centre, half its size, its turn.
pub(super) fn bakehouse() -> (Vec2, Vec2, f32) {
    (yard(BAKEHOUSE.x, BAKEHOUSE.y), Vec2::new(3.3, 2.8), facing(-EAST))
}

/// At one end or the other of the long saw, facing whoever is at the other.
pub(super) fn sawing(end: usize) -> Spot {
    let side = if end == 0 { 1.0 } else { -1.0 };
    Spot { at: yard(SAW.x, SAW.y) + EAST * side * SAW_REACH, face: heading_to(-EAST * side), act: Act::Saw }
}

/// How far from the middle of the log each of them stands, m.
pub const SAW_REACH: f32 = 1.2;

/// A spot in the yard to stand and do something, looking at another.
pub(super) fn at(from: (f32, f32), to: (f32, f32), act: Act) -> Spot {
    let (from, to) = (yard(from.0, from.1), yard(to.0, to.1));
    Spot { at: from, face: heading_to(to - from), act }
}

pub(super) fn roads() -> Vec<RoadPlan> {
    vec![
        // Off the Sound Road where it comes down the valley, along the foot
        // of the slope, round a hairpin and back up to it by the houses above.
        RoadPlan {
            name: LOW_STREET,
            kind: Surface::Gravel,
            half_width: 1.8,
            max_grade: 0.13,
            through: vec![(1772.0, 1912.0), (1750.0, 1922.0), (1728.0, 1934.0), (1704.0, 1943.0), (1680.0, 1949.0), (1658.0, 1955.0), (1643.0, 1964.0)],
        },
        RoadPlan {
            name: HIGH_STREET,
            kind: Surface::Gravel,
            half_width: 1.7,
            max_grade: 0.16,
            through: vec![(1643.0, 1964.0), (1637.0, 1975.0), (1645.0, 1986.0), (1664.0, 1991.0), (1690.0, 1996.0), (1718.0, 2002.0), (1746.0, 2006.0), (1772.0, 2003.0), (1796.0, 1994.0), (1812.0, 1985.0)],
        },
        RoadPlan {
            name: "Stave Yard",
            kind: Surface::Gravel,
            half_width: 6.5,
            max_grade: 0.05,
            through: vec![(yard(0.0, -8.5)).into(), yard(0.0, 0.0).into(), yard(0.0, 6.0).into()],
        },
    ]
}

pub(super) fn place() -> Place {
    Place {
        name: "Stavewick",
        kind: PlaceKind::Village,
        pos: yard(0.0, 0.0),
        radius: 12.0,
        note: "Bright gables one above another up the side of the valley, and a timber yard at the bottom that smells of resin. No wind gets in here, so the spruce grows tall enough to saw. Everything they make goes out over the pass and everything they eat comes in by it.",
        charger: true,
    }
}

/// What stands in the yard: what, where, half its size, its turn and its tint.
pub(super) fn things() -> Vec<(Look, Vec2, Vec3, f32, u8)> {
    let post = Vec3::new(0.22, 0.6, 0.22);
    vec![
        (Look::Depot, yard(MILL.x, MILL.y), Vec3::new(4.2, 2.0, 5.2), facing(EAST), STAVEWICK_MILL),
        (Look::Sawhorse, yard(SAW.x, SAW.y), Vec3::new(0.3, 0.42, 1.7), facing(DOWN), 0),
        (Look::Logs, yard(1.0, 14.5), Vec3::new(3.0, 0.75, 1.2), facing(-DOWN), 0),
        (Look::Logs, yard(9.6, 8.2), Vec3::new(2.4, 0.5, 0.9), facing(EAST), 1),
        (Look::Charger, yard(-7.3, -6.0), post, facing(EAST), 0),
        (Look::Store, yard(BIN.0, BIN.1), Vec3::new(0.35, 0.35, 0.6), facing(-EAST), super::FLOUR_RUN as u8),
    ]
}

/// The flour bin, by the bakehouse door.
pub(super) const BIN: (f32, f32) = (9.5, 0.2);
/// Where the planks wait for whoever is going over the pass.
pub(super) const PLANKS: (f32, f32) = (-5.2, 5.4);

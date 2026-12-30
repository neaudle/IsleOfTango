// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Buildings to drive into. A hall is half a tin barrel on a level slab: two
//! end walls, one with a doorway in it, and a roof that comes down to the
//! ground on either side. Wheels, feet and loose things stand on the slab and
//! run into its walls like any others. The roof hangs over all of them, so it
//! is a `Look::Vault`, which has an underneath (`World::solids_near`).
//!
//! To put up another, give `island::halls` a doorway and which way it looks.
//! Every one has the same rack for the driver's own parts (`game/shelves.rs`).

use super::{Look, Obstacle, World};
use crate::noise::{mix, smoothstep};
use glam::{Vec2, Vec3, Vec3Swizzles};

/// Half the width of the doorway and how high it is, m.
pub const DOOR: Vec2 = Vec2::new(1.7, 2.9);
/// How far the slab slopes down outside the door, m.
pub const SILL: f32 = 1.0;
/// How thick its walls are, m.
pub const THICK: f32 = 0.3;
/// A drain is left round the outside, this wide and this deep, m.
const DRAIN: Vec2 = Vec2::new(0.7, 0.25);
/// How steeply the hill is cut back beyond that: gently enough to drive down
/// by accident, and then steeper, to come out at the top of it.
const BANK: f32 = 0.5;
const REACH: f32 = 12.0;
/// Each step of the parts rack: how far its middle is in from the foot of the
/// roof, half how deep it is and how high, m.
const RACK: [(f32, f32, f32); 2] = [(1.48, 0.22, 0.3), (0.96, 0.3, 0.62)];
/// Where along the hall the rack is, and half how long.
const RACK_AT: f32 = 2.95;
pub const RACK_LONG: f32 = 1.9;

#[derive(Clone, Copy, Debug)]
pub struct Hall {
    pub centre: Vec2,
    /// Half its width, which is also how high the roof is, and half its length.
    pub half: Vec2,
    /// The door is on local +z.
    pub yaw: f32,
    pub floor: f32,
    /// The most notches either way the welder's bed takes a frame to.
    pub most: i8,
    /// What its `Look::Depot` is tinted, which tells one from another.
    pub tint: u8,
    /// How high the ground is at either end of the foot of the sill.
    foot: [f32; 2],
}

impl Hall {
    /// Stand one with the middle of its doorway here, looking along `yaw`.
    pub fn new(world: &World, door: Vec2, yaw: f32, half: Vec2) -> Hall {
        let (s, c) = yaw.sin_cos();
        let mut hall = Hall { centre: door - Vec2::new(s, c) * half.y, half, yaw, floor: 0.0, most: 3, tint: 0, foot: [0.0; 2] };
        let ground = |x: f32, z: f32| {
            let p = hall.out(Vec2::new(x, half.y + z));
            world.untrodden(p.x, p.y)
        };
        let foot = [-DOOR.x, DOOR.x].map(|x| ground(x, SILL));
        let high = (-4..=4).flat_map(|k| [0.0, 0.5, SILL].map(|z| ground(k as f32 * 0.25 * DOOR.x, z))).fold(f32::MIN, f32::max);
        (hall.foot, hall.floor) = (foot, high + 0.05);
        hall
    }

    /// The same for heavy work: its bed takes a frame of any size.
    pub fn heavy(self, tint: u8) -> Hall {
        Hall { most: crate::frame::Cut::MOST, tint, ..self }
    }

    /// The two steps of the rack along its right wall, the low one in front:
    /// the middle, up from the floor in the hall's own frame, and half the size.
    pub fn rack(&self) -> [(Vec3, Vec3); 2] {
        RACK.map(|(off, deep, tall)| (Vec3::new(self.half.x - off, tall * 0.5, RACK_AT), Vec3::new(deep, tall * 0.5, RACK_LONG)))
    }

    /// From the hall's own frame to the world.
    pub fn out(&self, p: Vec2) -> Vec2 {
        let (s, c) = self.yaw.sin_cos();
        self.centre + Vec2::new(c * p.x + s * p.y, -s * p.x + c * p.y)
    }

    pub fn local(&self, p: Vec2) -> Vec2 {
        let (s, c) = self.yaw.sin_cos();
        let d = p - self.centre;
        Vec2::new(c * d.x - s * d.y, s * d.x + c * d.y)
    }

    /// The middle of the doorway.
    pub fn door(&self) -> Vec2 {
        self.out(Vec2::new(0.0, self.half.y))
    }

    /// Under its roof.
    pub fn covers(&self, p: Vec2) -> bool {
        self.local(p).abs().cmple(self.half).all()
    }

    /// The slab here, or the sill that slopes down from it.
    pub(super) fn slab(&self, p: Vec2) -> Option<f32> {
        let q = self.local(p);
        let past = q.y - self.half.y;
        if past <= 0.0 {
            return self.covers(p).then_some(self.floor);
        }
        (past <= SILL && q.x.abs() <= DOOR.x + 0.15).then(|| {
            let foot = mix(self.foot[0], self.foot[1], (q.x / DOOR.x * 0.5 + 0.5).clamp(0.0, 1.0));
            mix(self.floor, foot, past / SILL)
        })
    }

    /// The highest the ground is left standing here.
    pub(super) fn ceiling(&self, p: Vec2) -> f32 {
        let q = self.local(p);
        // The yard side is kept flush, and the drain runs out before it.
        let drain = 1.0 - smoothstep(self.half.y - 2.0, self.half.y, q.y);
        let past = (q.abs() - self.half - DRAIN.x * drain).max(Vec2::ZERO).length();
        if past > REACH { f32::MAX } else { self.floor - mix(0.03, DRAIN.y, drain) + BANK * past + 0.12 * (past - 3.0).max(0.0).powi(2) }
    }

    /// Everything solid about it, and one `Look::Depot` that is the building
    /// as a whole: what it is called, and what the map draws.
    pub fn boxes(&self) -> Vec<Obstacle> {
        let (wide, long) = (self.half.x, self.half.y);
        // From the hall's own floor: the middle, and half the size.
        let put = |look, at: Vec3, half: Vec3, tint| {
            let p = self.out(at.xz());
            Obstacle { look, centre: Vec3::new(p.x, self.floor + at.y, p.y), half, yaw: self.yaw, tint }
        };
        let wall = |x: f32, z: f32, hx: f32, hz: f32, top: f32| put(Look::Wall, Vec3::new(x, (top - 1.2) * 0.5, z), Vec3::new(hx, (top + 1.2) * 0.5, hz), 0);
        let t = THICK * 0.5;
        // How high the roof is, this far out, and the steps that stand in for it.
        let at = |share: f32| wide * share;
        let mut all = vec![
            put(Look::Depot, Vec3::new(0.0, wide * 0.5, 0.0), Vec3::new(wide, wide * 0.5, long), self.tint),
            wall(-(wide - t), 0.0, t, long, at(0.41)),
            wall(wide - t, 0.0, t, long, at(0.41)),
            wall(0.0, -(long - t), wide, t, at(0.8)),
            put(Look::Vault, Vec3::new(0.0, (DOOR.y + wide) * 0.5, long - t), Vec3::new(DOOR.x, (wide - DOOR.y) * 0.5, t), 0),
            put(Look::Vault, Vec3::new(0.0, at(0.925), 0.0), Vec3::new(at(0.53), at(0.075), long), 0),
        ];
        for (k, (at, half)) in self.rack().into_iter().enumerate() {
            all.push(put(Look::Shelf, at, half, k as u8));
        }
        for side in [-1.0, 1.0] {
            let jamb = (wide - DOOR.x) * 0.5;
            all.push(wall(side * (DOOR.x + jamb), long - t, jamb, t, at(0.7)));
            all.push(put(Look::Vault, Vec3::new(side * at(0.85), at(0.53), 0.0), Vec3::new(at(0.09), at(0.12), long), 0));
            all.push(put(Look::Vault, Vec3::new(side * at(0.65), at(0.75), 0.0), Vec3::new(at(0.12), at(0.1), long), 0));
        }
        all
    }
}

impl World {
    /// The hall this spot is in, if it is indoors.
    pub fn hall_at(&self, p: Vec2) -> Option<&Hall> {
        self.plots.halls.iter().find(|h| h.covers(p))
    }
}

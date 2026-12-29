// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The driver's own parts, put by. Every workshop has the same rack
//! (`world/halls.rs`), and each part has its own place on it. What the
//! spanners take off in a workshop goes there, and it goes ahead of the
//! rover to whichever workshop that is nearer, so what was left at one is on
//! the rack at the other. On the rack it is a loose thing like any other: a
//! claw can lift it off, and from then on it is only where it is put.
//!
//! Parts for sale are never on the rack. Those stand on the counter.

use super::Game;
use super::bench::rank;
use crate::cargo::Item;
use crate::kit::Fitting;
use crate::world::halls::Hall;
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::FRAC_PI_2;

/// Room between one part and the next, m.
const GAP: f32 = 0.07;
/// Further than this from its place, somebody has had it off the rack, m.
const ASTRAY: f32 = 0.4;

/// Every part's own place: which thing, which step of the rack, and how far
/// along from the middle. It does not depend on what else is there.
pub fn places(items: &[Item]) -> Vec<(usize, usize, f32)> {
    let mut parts: Vec<_> = items.iter().enumerate().filter_map(|(i, it)| Some((rank(Fitting::of(it.kind)?), it.tag, i))).filter(|p| !p.1.is_empty()).collect();
    parts.sort();
    let mut used = [0.0f32; 2];
    let mut all: Vec<_> = parts
        .into_iter()
        .map(|(_, _, i)| {
            let step = usize::from(used[1] < used[0]);
            let wide = items[i].half.x * 2.0 + GAP;
            used[step] += wide;
            (i, step, used[step] - wide * 0.5)
        })
        .collect();
    for (_, step, along) in &mut all {
        *along -= used[*step] * 0.5;
    }
    all
}

/// Standing in its place on the rack in this hall, facing the bay.
fn place(hall: &Hall, items: &[Item], i: usize) -> Option<(Vec3, Quat)> {
    let (_, step, along) = places(items).into_iter().find(|p| p.0 == i)?;
    let (at, half) = hall.rack()[step];
    let p = hall.out(Vec2::new(at.x, at.z + along));
    Some((Vec3::new(p.x, hall.floor + at.y + half.y + items[i].half.y + 0.002, p.y), Quat::from_rotation_y(hall.yaw + FRAC_PI_2)))
}

impl Game {
    /// Whether this is one of the driver's own parts, put by on the rack.
    pub fn on_shelf(&self, i: usize) -> bool {
        self.stores.shelved.iter().any(|t| t == self.items[i].tag)
    }

    /// Put a loose part by, if the rover is in a workshop: on the rack, or
    /// back on the counter if it is not paid for. False anywhere else.
    pub(super) fn shelve(&mut self, i: usize) -> bool {
        let Some(hall) = self.world.hall_at(self.rover.pos.xz()).copied() else { return false };
        if self.owing(i).is_some() {
            let here = hall.covers(self.items[i].home.0.xz());
            if here {
                self.items[i].send_home();
            }
            return here;
        }
        let Some((pos, rot)) = place(&hall, &self.items, i) else { return false };
        self.items[i].carried = false;
        self.items[i].stand(pos, rot);
        if !self.on_shelf(i) {
            self.stores.shelved.push(self.items[i].tag.to_string());
        }
        true
    }

    pub(super) fn unshelve(&mut self, i: usize) {
        let tag = self.items[i].tag;
        self.stores.shelved.retain(|t| t != tag);
    }

    /// Once a second: what has been lifted off the rack is no longer on it,
    /// and the rest is wherever the rover would find it.
    pub(super) fn mind_shelves(&mut self) {
        let here = self.rover.pos.xz();
        let world = self.world.clone();
        let halls = &world.plots.halls;
        let Some(near) = halls.iter().min_by(|a, b| a.centre.distance(here).total_cmp(&b.centre.distance(here))) else { return };
        for tag in self.stores.shelved.clone() {
            let loose = |i: &usize| !self.items[*i].carried && self.arm.held.is_none_or(|h| h.item != *i);
            let at = |i: usize| {
                let on = |h: &&Hall| place(h, &self.items, i).is_some_and(|(p, _)| p.distance(self.items[i].pos) < ASTRAY);
                Some((i, halls.iter().find(on)?))
            };
            match self.items.iter().position(|it| it.tag == tag).filter(loose).and_then(at) {
                None => self.stores.shelved.retain(|t| *t != tag),
                Some((i, hall)) if hall.centre != near.centre => {
                    if let Some((pos, rot)) = place(near, &self.items, i) {
                        self.items[i].stand(pos, rot);
                    }
                }
                Some(_) => {}
            }
        }
    }
}

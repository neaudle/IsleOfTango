// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Things that can be put right with what is brought to them. A work is a list
//! of places and the kind of thing that goes in them. What is put there is the
//! very same item from then on, so there is nothing else to remember about it.
//!
//! One is the bridge at the Gut (`island/nab.rs`). Let go of on the deck near a
//! free place, a board slides along into it. And every street lamp is one, for
//! a cell (`lamps.rs`).
//!
//! For another one add it to `all`.

use crate::cargo::{Item, ItemKind};
use crate::game::Game;
use crate::people::Put;
use crate::rover::STEP;
use crate::world::World;
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};

/// How far off a work can be and still be what something was brought for, m.
const NEARBY: f32 = 30.0;
/// How far off its place a loose one still slides home from: along the deck,
/// upwards and across, m, and how fast it goes, m/s and share of a turn.
const SLIDES_IN: Vec3 = Vec3::new(1.9, 0.55, 0.6);
const SLIDES: f32 = 2.4;
/// The same for a cell let go of by a lamp, which is guided in from any side.
const GUIDED: Vec3 = Vec3::new(0.5, 0.7, 0.5);
/// How near Chompy's shoulder a place has to be to be what a cell is for, m.
const AT_HAND: f32 = 1.35;
/// How often the island looks to what there is to do, s.
const BEAT: f32 = 0.1;

pub struct Work {
    pub centre: Vec2,
    /// What goes in its places.
    pub wants: ItemKind,
    pub places: Vec<Put>,
}

/// Everything there is to put right on this island.
pub fn all(world: &World) -> Vec<Work> {
    let gap = crate::island::nab::gap(world);
    let bridge = gap.get(gap.len() / 2).map(|middle| Work { centre: middle.at.xz(), wants: ItemKind::Plank, places: gap.clone() });
    bridge.into_iter().chain(crate::lamps::all(world)).collect()
}

impl Work {
    /// The board, or whatever it wants, that is up in this place.
    pub fn board(&self, place: usize, items: &[Item]) -> Option<usize> {
        let put = &self.places[place];
        // Nearly everything is somewhere else altogether, and this is asked a great deal.
        items.iter().position(|it| (it.pos.x - put.at.x).abs() < 0.01 && it.kind == self.wants && it.carried && it.pos.distance(put.at) < 0.01)
    }

    /// How many are up.
    pub fn up(&self, items: &[Item]) -> usize {
        (0..self.places.len()).filter(|&k| self.board(k, items).is_some()).count()
    }
}

impl Game {
    /// Where one of these would go from here if it only has to be put there: the
    /// nearest free place to a point.
    pub fn free_place(&self, kind: ItemKind, near: Vec3) -> Option<Put> {
        let open = self.works.iter().filter(|w| w.wants == kind && w.centre.distance(near.xz()) < NEARBY);
        open.flat_map(|w| (0..w.places.len()).filter(|&k| w.board(k, &self.items).is_none()).map(|k| w.places[k]))
            .min_by(|a, b| a.at.distance(near).total_cmp(&b.at.distance(near)))
    }

    /// The free place that something in the claw is most likely for: anywhere
    /// about a bridge for a board, and right beside a lamp for a cell.
    pub fn place_near(&self, kind: ItemKind) -> Option<Put> {
        let shoulder = self.rover.pos + self.rover.rot * self.arm.spec.base;
        self.free_place(kind, shoulder).filter(|put| kind != ItemKind::Cell || put.at.distance(shoulder) < AT_HAND)
    }

    /// A board let go of over the bearers slides along them into the next free
    /// place. One on the rover is only passing.
    fn settle_boards(&mut self) {
        for i in 0..self.items.len() {
            let it = &self.items[i];
            let cell = it.kind == ItemKind::Cell;
            if !(cell || it.kind == ItemKind::Plank) || it.carried || it.asleep && cell || it.vel.length() > 2.5 || self.aboard(i) {
                continue;
            }
            // Too far off any place at all, before asking which of them are free.
            if !self.works.iter().any(|w| w.wants == it.kind && w.places.iter().any(|p| p.at.distance_squared(it.pos) < SLIDES_IN.length_squared())) {
                continue;
            }
            let Some(put) = self.free_place(it.kind, it.pos) else { continue };
            // Either end first, and either way up.
            let (long, flat) = ((it.rot * Vec3::Z).dot(put.lie * Vec3::Z).abs(), (it.rot * Vec3::Y).y.abs());
            let off = put.lie.inverse() * (it.pos - put.at);
            let fits = if cell { off.abs().cmplt(GUIDED).all() } else { off.abs().cmplt(SLIDES_IN).all() && off.y >= -0.2 && long >= 0.8 && flat >= 0.8 };
            if !fits {
                continue;
            }
            let (pos, rot) = (it.pos, it.rot);
            let left = pos.distance(put.at);
            // Not through the rover.
            let along = (self.rover.pos - pos).dot((put.at - pos) / left.max(0.01));
            if !cell && (0.0..left).contains(&along) {
                continue;
            }
            let step = SLIDES * STEP;
            if left <= step {
                self.good_turn(i);
                self.items[i].stand(put.at, put.lie);
                self.items[i].carried = true;
            } else {
                // Whichever way round it is held, it keeps to that.
                let ways = [Quat::IDENTITY, Quat::from_rotation_y(std::f32::consts::PI), Quat::from_rotation_z(std::f32::consts::PI), Quat::from_rotation_x(std::f32::consts::PI)];
                let lie = ways.map(|w| put.lie * w).into_iter().max_by(|a, b| a.dot(rot).abs().total_cmp(&b.dot(rot).abs())).unwrap_or(put.lie);
                self.items[i].stand(pos + (put.at - pos) * (step / left), rot.slerp(if lie.dot(rot) < 0.0 { -lie } else { lie }, step / left));
            }
        }
    }

    /// Tell the ground which planks of the bridge there are.
    pub(crate) fn see_what_is_laid(&self) {
        let Some(bridge) = self.works.iter().find(|w| w.wants == ItemKind::Plank) else { return };
        let places = (0..bridge.places.len()).filter(|&k| bridge.board(k, &self.items).is_some());
        self.world.set_laid(places.fold(0, |all, k| all | 1 << k));
    }

    /// What there is to put up, and who has what to see to. Ten times a second will do.
    pub(crate) fn step_works(&mut self) {
        self.settle_boards();
        self.works_timer -= STEP;
        if self.works_timer > 0.0 {
            return;
        }
        self.works_timer = BEAT;
        self.chores.clear();
        self.step_fences(BEAT);
        self.see_what_is_laid();
        self.see_lamps();
        // One that is up nowhere was let go of half way there.
        let nailed = self.fences.nailed(self.items.len());
        for i in 0..self.items.len() {
            let it = &self.items[i];
            let loose = matches!(it.kind, ItemKind::Plank | ItemKind::Cell) && it.carried && !it.fitted && !nailed[i] && !self.flotsam.has(i) && !self.people.iter().any(|p| p.carrying == Some(i));
            if loose && !self.works.iter().any(|w| (0..w.places.len()).any(|k| w.board(k, &self.items) == Some(i))) {
                self.items[i].carried = false;
                self.items[i].wake();
            }
        }
        self.step_flotsam();
        self.fetch_ball(BEAT);
        let minute = self.minute_of_day();
        self.step_gleaning(minute, BEAT);
        self.step_woodpiles(minute, BEAT);
        self.step_garden(BEAT);
    }
}

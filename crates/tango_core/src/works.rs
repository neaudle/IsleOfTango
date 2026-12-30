// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Things the village is building. A work is a list of places for boards, in
//! the order they go up. Whatever board comes near enough is nailed up by
//! somebody who is out and about there anyway, in the next free place, however it got there, and it
//! is the very same board from then on: what is built is made of what was
//! brought, so there is nothing else to remember about it.
//!
//! The first is a roof over the benches at the evening fire. Each board keeps
//! the rain off what is under it, and people stay out for that.
//!
//! The second is the bridge at the Gut (`island/nab.rs`). Its boards want no
//! nails (`Put::fix`), so Chompy can lay them. Let go of on the deck near a free place, one slides
//! along into it.
//!
//! And every street lamp is one, for a cell (`lamps.rs`).
//!
//! For another one add it to `all`, with its posts and beams in `frame`.

use crate::cargo::{Item, ItemKind};
use crate::errand::Errand;
use crate::game::Game;
use crate::people::{Doing, Put};
use crate::rover::STEP;
use crate::world::{Look, Obstacle, World};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::FRAC_PI_2;

/// Boards to a bench, and from the middle of one to the next, m.
const ROW: usize = 7;
const PITCH: f32 = 0.3;
/// The two beams they lie on: how far in front of the middle of the bench,
/// and how high the top of it is. The rain runs off behind.
const FRONT: Vec2 = Vec2::new(0.75, 2.55);
const BACK: Vec2 = Vec2::new(-0.45, 2.2);
/// Where somebody stands to put one up: behind the bench, m.
const BEHIND: f32 = -1.05;
/// Half the thickness of a post or a beam, and how far out the posts are, m.
const TIMBER: f32 = 0.05;
const POSTS: f32 = 1.12;
/// How near a board has to be to the work, and somebody to the board, before
/// they see to it, m.
const NEARBY: f32 = 30.0;
/// How far off its place a loose one still slides home from: along the deck,
/// upwards and across, m, and how fast it goes, m/s and share of a turn.
const SLIDES_IN: Vec3 = Vec3::new(1.9, 0.55, 0.6);
const SLIDES: f32 = 2.4;
/// The same for a cell let go of by a lamp, which is guided in from any side.
const GUIDED: Vec3 = Vec3::new(0.5, 0.7, 0.5);
/// How near Chompy's shoulder a place has to be to be what a cell is for, m.
const AT_HAND: f32 = 1.35;
/// How long it takes to nail one down, s.
const NAILS: f32 = 2.6;

pub struct Work {
    pub centre: Vec2,
    /// What goes in its places.
    pub wants: ItemKind,
    pub places: Vec<Put>,
}

/// The benches at the fire: the middle of each, on the level of the barrel's
/// foot, and which way it faces.
fn benches(fire: &Obstacle) -> [(Vec3, f32); 2] {
    let foot = fire.centre + Vec3::Y * (fire.half.y - 0.8);
    let bench = |local: Vec3, turn: f32| (foot + fire.dir_to_world(local), fire.yaw + turn);
    [bench(Vec3::Z * -crate::island::HEARTH, 0.0), bench(Vec3::X * -crate::island::HEARTH, FRAC_PI_2)]
}

/// The posts and beams of the roof over the fire, which is as far as the
/// timber went.
pub fn frame(fire: &Obstacle) -> Vec<Obstacle> {
    let mut all: Vec<Obstacle> = Vec::new();
    for (n, (at, yaw)) in benches(fire).into_iter().enumerate() {
        let turn = Quat::from_rotation_y(yaw);
        let mut put = |look, local: Vec3, half: Vec3| {
            let tint = all.len() as u8;
            all.push(Obstacle { look, centre: at + turn * local, half, yaw, tint });
        };
        for beam in [FRONT, BACK] {
            let top = beam.y - TIMBER * 2.0;
            for side in [-1.0, 1.0] {
                // The two roofs share the post in the corner between them.
                if n == 1 && beam == FRONT && side > 0.0 {
                    continue;
                }
                put(Look::Upright, Vec3::new(side * POSTS, (top - 0.5) * 0.5, beam.x), Vec3::new(TIMBER, (top + 0.5) * 0.5, TIMBER));
            }
            put(Look::Beam, Vec3::new(0.0, beam.y - TIMBER, beam.x), Vec3::new(POSTS + 0.12, TIMBER, TIMBER));
        }
    }
    all
}

/// Everything there is to build on this island.
pub fn all(world: &World) -> Vec<Work> {
    let gap = crate::island::nab::gap(world);
    let bridge = gap.get(gap.len() / 2).map(|middle| Work { centre: middle.at.xz(), wants: ItemKind::Plank, places: gap.clone() });
    let Some(fire) = world.obstacles.iter().find(|o| o.look == Look::Brazier) else { return bridge.into_iter().chain(crate::lamps::all(world)).collect() };
    let thick = ItemKind::Plank.build().0.y;
    let fall = ((FRONT.y - BACK.y) / (FRONT.x - BACK.x)).atan();
    let middle = (FRONT + BACK) * 0.5;
    let places = benches(fire).into_iter().flat_map(|(at, yaw)| {
        let turn = Quat::from_rotation_y(yaw);
        (0..ROW).map(move |k| {
            let x = (k as f32 - (ROW - 1) as f32 * 0.5) * PITCH;
            Put {
                at: at + turn * Vec3::new(x, middle.y + thick / fall.cos(), middle.x),
                stand: (at + turn * Vec3::new(x, 0.0, BEHIND)).xz(),
                lie: turn * Quat::from_rotation_x(-fall),
                fix: NAILS,
            }
        })
    });
    [Work { centre: fire.centre.xz(), wants: ItemKind::Plank, places: places.collect() }].into_iter().chain(bridge).chain(crate::lamps::all(world)).collect()
}

impl Work {
    /// Whether its boards need nailing, and so somebody's hands. Otherwise they
    /// only have to be laid.
    pub fn nailed(&self) -> bool {
        self.places.first().is_some_and(|put| put.fix > 0.0)
    }

    /// Whether Chompy can put one of these in by himself.
    fn takes(&self, kind: ItemKind) -> bool {
        self.wants == kind && !self.nailed()
    }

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

    /// Whether there is a board over this spot.
    pub fn covers(&self, at: Vec2, items: &[Item]) -> bool {
        let half = ItemKind::Plank.build().0;
        self.wants == ItemKind::Plank
            && at.distance(self.centre) < 6.0
            && (0..self.places.len()).any(|k| {
                let put = &self.places[k];
                let q = put.lie.inverse() * (Vec3::new(at.x, put.at.y, at.y) - put.at);
                q.x.abs() < half.x + 0.02 && q.z.abs() < half.z && self.board(k, items).is_some()
            })
    }
}

impl Game {
    /// Whether what the village has built keeps the rain off here.
    pub fn roofed(&self, at: Vec2) -> bool {
        self.works.iter().any(|w| w.covers(at, &self.items))
    }

    /// Where one of these would go from here if it only has to be put there: the
    /// nearest free place to a point.
    pub fn free_place(&self, kind: ItemKind, near: Vec3) -> Option<Put> {
        let open = self.works.iter().filter(|w| w.takes(kind) && w.centre.distance(near.xz()) < NEARBY);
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
            if !self.works.iter().any(|w| w.takes(it.kind) && w.places.iter().any(|p| p.at.distance_squared(it.pos) < SLIDES_IN.length_squared())) {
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
        let Some(bridge) = self.works.iter().find(|w| w.wants == ItemKind::Plank && !w.nailed()) else { return };
        let places = (0..bridge.places.len()).filter(|&k| bridge.board(k, &self.items).is_some());
        self.world.set_laid(places.fold(0, |all, k| all | 1 << k));
    }

    /// What there is to put up, and who might. Ten times a second will do.
    pub(crate) fn step_works(&mut self) {
        self.settle_boards();
        self.works_timer -= STEP;
        if self.works_timer > 0.0 {
            return;
        }
        self.works_timer = crate::hearth::BEAT;
        self.chores.clear();
        self.step_fences(crate::hearth::BEAT);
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
        self.fetch_ball(crate::hearth::BEAT);
        self.nail_up();
        self.step_hearth(crate::hearth::BEAT);
        self.step_garden(crate::hearth::BEAT);
    }

    /// Who puts up which board, and where.
    fn nail_up(&mut self) {
        let mut errands = std::mem::take(&mut self.building);
        let held = |i: usize| self.people.iter().any(|p| p.carrying == Some(i));
        let still = self.rover.vel.length() < 0.35;
        errands.keep(&self.people, &self.items, crate::hearth::BEAT, |e| self.aboard(e.item) && !still);
        self.building = errands;
        if self.light() <= crate::game::DUSK {
            self.building.try_again();
        }
        let mut found = Vec::new();
        for work in self.works.iter().filter(|w| w.nailed()) {
            let spoken = |put: &Put| self.building.all.iter().any(|e| e.to == *put);
            // One being nailed is not up until it has been let go of.
            let Some(k) = (0..work.places.len()).find(|&k| work.board(k, &self.items).is_none_or(held) && !spoken(&work.places[k])) else { continue };
            let gap = |i: &usize| self.items[*i].pos.xz().distance(work.centre);
            let lies = |i: &usize| {
                let it = &self.items[*i];
                it.kind == work.wants && !it.carried && it.vel.length() < 0.35 && gap(i) < NEARBY && (still || !self.aboard(*i)) && !self.building.spoken(*i) && !self.fences.claims(it.pos)
            };
            let Some(item) = (0..self.items.len()).filter(lies).min_by(|a, b| gap(a).total_cmp(&gap(b))) else { continue };
            // Nobody is called out of the house for it.
            let at = self.items[item].pos.xz();
            let off = |i: &usize| self.people[*i].at().distance(at);
            let spare = |i: &usize| {
                let p = &self.people[*i];
                let free = matches!(p.doing, Doing::Walking | Doing::At(_)) && p.talk.is_none() && p.carrying.is_none() && p.basket.is_none();
                free && !p.young && !p.sheltering && off(i) < NEARBY && !self.engaged(*i)
            };
            if let Some(who) = (0..self.people.len()).filter(spare).min_by(|a, b| off(a).total_cmp(&off(b))) {
                found.push(Errand::new(who, item, work.places[k], true));
            }
        }
        self.building.all.extend(found);
        self.chores.extend(self.building.all.iter().map(Errand::chore));
    }
}

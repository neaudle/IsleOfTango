// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Things the village is building. A work is a list of places for boards, in
//! the order they go up, and somebody whose job it is. Whatever board comes
//! near enough goes up in the next free place, however it got there, and it
//! is the very same board from then on: what is built is made of what was
//! brought, so there is nothing else to remember about it.
//!
//! The first is a roof over the benches at the evening fire. Each board keeps
//! the rain off what is under it, and people stay out for that.
//!
//! For another one add it to `all`, with its posts and beams in `frame`.

use crate::cargo::{Item, ItemKind};
use crate::game::Game;
use crate::people::{Chore, Put};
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
/// How near a board has to be before anybody goes for it, m.
const NEARBY: f32 = 30.0;
/// How long it takes to nail one down, s.
const NAILS: f32 = 2.6;

pub struct Work {
    /// Whose job it is.
    pub by: &'static str,
    pub centre: Vec2,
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
    let Some(fire) = world.obstacles.iter().find(|o| o.look == Look::Brazier) else { return Vec::new() };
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
    vec![Work { by: "Maro", centre: fire.centre.xz(), places: places.collect() }]
}

impl Work {
    /// The board that is up in this place.
    pub fn board(&self, place: usize, items: &[Item]) -> Option<usize> {
        let put = &self.places[place];
        items.iter().position(|it| it.kind == ItemKind::Plank && it.carried && it.pos.distance(put.at) < 0.01)
    }

    /// How many are up.
    pub fn up(&self, items: &[Item]) -> usize {
        (0..self.places.len()).filter(|&k| self.board(k, items).is_some()).count()
    }

    /// Whether there is a board over this spot.
    pub fn covers(&self, at: Vec2, items: &[Item]) -> bool {
        let half = ItemKind::Plank.build().0;
        at.distance(self.centre) < 6.0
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

    /// What there is to put up, and who might. Ten times a second will do.
    pub(crate) fn step_works(&mut self) {
        self.works_timer -= STEP;
        if self.works_timer > 0.0 {
            return;
        }
        self.works_timer = crate::hearth::BEAT;
        self.chores.clear();
        // By day the builder comes out for a board that has turned up.
        let day = self.light() > crate::game::DUSK;
        for work in &self.works {
            // One being nailed is not up until it has been let go of.
            let held = |i: usize| self.people.iter().any(|p| p.carrying == Some(i));
            let next = (0..work.places.len()).find(|&k| work.board(k, &self.items).is_none_or(held));
            let who = self.people.iter().position(|p| p.name == work.by);
            for i in 0..self.items.len() {
                let it = &self.items[i];
                if it.kind != ItemKind::Plank {
                    continue;
                }
                if it.carried && !self.people.iter().any(|p| p.carrying == Some(i)) {
                    // It is up, or whoever had it let go of it half way there.
                    if !(0..work.places.len()).any(|k| work.board(k, &self.items) == Some(i)) {
                        self.items[i].carried = false;
                        self.items[i].wake();
                    }
                    continue;
                }
                let (Some(who), Some(k)) = (who, next) else { continue };
                if it.pos.xz().distance(work.centre) < NEARBY {
                    self.chores.push(Chore { who, item: i, to: work.places[k], far: day });
                }
            }
        }
        self.step_hearth(crate::hearth::BEAT);
    }
}

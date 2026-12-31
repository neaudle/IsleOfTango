// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Things that can be put right with what is brought to them. A work is a list
//! of places and the kind of thing that goes in them. What is put there is the
//! very same item from then on, so there is nothing else to remember about it.
//!
//! There is the bridge at the Gut (`island/nab.rs`), the flume to the Simmer
//! (`island/simmer.rs`) and the seat of the swing (`island/swing.rs`). Let go of near a free place, a board slides into it.
//!
//! The current works are listed in `all`.

use crate::cargo::{Item, ItemKind};
use crate::game::Game;
use crate::island::swing::Hung;
use crate::people::Put;
use crate::rover::STEP;
use crate::world::World;
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};

/// How far off a work can be and still be what something was brought for, m.
const NEARBY: f32 = 30.0;
/// How fast a loose one slides home, m/s and share of a turn.
const SLIDES: f32 = 2.4;
/// How long Chompy tries to get one right into its place, s.
const TRIES: f32 = 1.6;
/// How often the island looks to what there is to do, s.
pub(crate) const BEAT: f32 = 0.1;

/// What a work is part of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]

pub enum What {
    Bridge,
    Flume,
    Swing,
}

/// How far off its place a loose one still slides home from.
#[derive(Clone, Copy)]
struct Slides {
    /// To the side of it, upwards and along it, and how far below it, m.
    off: Vec3,
    low: f32,
    /// How nearly it has to lie the right way round, and level, as cosines.
    square: f32,
    flat: f32,
    /// This near its place, with the rover stood still, it is meant for it even
    /// if there is some of the rover under it as well, m.
    meant: f32,
}

pub struct Work {
    pub what: What,
    pub centre: Vec2,
    slides: Slides,
    /// What goes in its places.
    pub wants: ItemKind,
    pub places: Vec<Put>,
    /// What goes in there hangs from this, and may be anywhere on the end of it.
    pub hangs: Option<Hung>,
}

/// Everything there is to put right on this island.
pub fn all(world: &World) -> Vec<Work> {
    let made = |what, slides, places: Vec<Put>| {
        let centre = places.get(places.len() / 2)?.at.xz();
        Some(Work { what, centre, slides, wants: ItemKind::Plank, places, hangs: (what == What::Swing).then(|| Hung::of(world)).flatten() })
    };
    [
        // Along the deck, which is no distance for a board across the bearers.
        made(What::Bridge, Slides { off: Vec3::new(1.9, 0.55, 0.6), low: 0.2, square: 0.8, flat: 0.8, meant: 0.0 }, crate::island::nab::gap(world)),
        // It drops between the sides whichever way it is held over them, and one
        // that went half through is still in there. On the ground it is not.
        made(What::Flume, Slides { off: Vec3::new(0.7, 0.5, 0.9), low: 0.42, square: 0.0, flat: 0.3, meant: 0.35 }, crate::island::simmer::gaps(world)),
        // Any way round over the loops, and they take hold of it.
        made(What::Swing, Slides { off: Vec3::new(0.7, 0.5, 0.9), low: 0.4, square: 0.0, flat: 0.3, meant: 0.35 }, crate::island::swing::gap(world)),
    ]
    .into_iter()
    .flatten()
    .collect()
}

impl Work {
    /// The board, or whatever it wants, that is up in this place.
    pub fn board(&self, place: usize, items: &[Item]) -> Option<usize> {
        if let Some(h) = &self.hangs {
            return items.iter().position(|it| it.carried && it.kind == self.wants && h.holds(it.pos));
        }
        let put = &self.places[place];
        // Nearly everything is somewhere else altogether, and this is asked a great deal.
        items.iter().position(|it| (it.pos.x - put.at.x).abs() < 0.01 && it.kind == self.wants && it.carried && it.pos.distance(put.at) < 0.01)
    }

    /// Whether something here would be up in one of them.
    pub fn takes(&self, at: Vec3) -> bool {
        self.hangs.is_some_and(|h| h.holds(at)) || self.places.iter().any(|p| p.at.distance(at) < 0.01)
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

    /// The same, with how far off it a loose one slides home from.
    fn open_place(&self, kind: ItemKind, near: Vec3) -> Option<(Put, Slides)> {
        let put = self.free_place(kind, near)?;
        let work = self.works.iter().find(|w| w.places.contains(&put))?;
        Some((put, work.slides))
    }

    /// The free place that something in the claw is most likely for.
    pub fn place_near(&self, kind: ItemKind) -> Option<Put> {
        self.free_place(kind, self.rover.pos + self.rover.rot * self.arm.spec.base)
    }

    /// Where this would slide to if nothing had hold of it.
    fn slides_to(&self, i: usize) -> Option<Put> {
        let it = &self.items[i];
        if it.kind != ItemKind::Plank || it.carried || it.vel.length() > 2.5 {
            return None;
        }
        // Too far off any place at all, before asking which of them are free.
        if !self.works.iter().any(|w| w.wants == it.kind && w.places.iter().any(|p| p.at.distance_squared(it.pos) < w.slides.off.length_squared())) {
            return None;
        }
        let (put, slides) = self.open_place(it.kind, it.pos)?;
        // One on the rover is only passing.
        let stopped = self.rover.vel.length() < 0.3 && it.pos.xz().distance(put.stand) < slides.meant;
        if !stopped && self.aboard(i) {
            return None;
        }
        // Either end first, and either way up.
        let (long, flat) = ((it.rot * Vec3::Z).dot(put.lie * Vec3::Z).abs(), (it.rot * Vec3::Y).y.abs());
        let off = put.lie.inverse() * (it.pos - put.at);
        (off.abs().cmplt(slides.off).all() && off.y >= -slides.low && long >= slides.square && flat >= slides.flat).then_some(put)
    }

    /// Chompy has got a board as near to its place as it is going to, and it will
    /// go the rest of the way by itself.
    pub(crate) fn near_enough(&self) -> bool {
        let trying = matches!(self.arm.chompy.task, crate::chompy::Task::Lay(_)) && self.arm.chompy.since > TRIES;
        trying && self.arm.held.is_some_and(|h| self.slides_to(h.item).is_some())
    }

    /// A board let go of over the bearers slides along them into the next free
    /// place.
    fn settle_boards(&mut self) {
        for i in 0..self.items.len() {
            if self.arm.held.is_some_and(|h| h.item == i) {
                continue;
            }
            let Some(put) = self.slides_to(i) else { continue };
            let (pos, rot) = (self.items[i].pos, self.items[i].rot);
            let left = pos.distance(put.at);
            // Not through the rover.
            let along = (self.rover.pos - pos).dot((put.at - pos) / left.max(0.01));
            if (0.0..left).contains(&along) {
                continue;
            }
            let step = SLIDES * STEP;
            if left <= step {
                self.items[i].brought |= self.items[i].favour > 0.0;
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

    /// Whether this is up in its place in one of them.
    pub(crate) fn in_a_work(&self, item: usize) -> bool {
        self.works.iter().any(|w| (0..w.places.len()).any(|k| w.board(k, &self.items) == Some(item)))
    }

    /// Tell the ground which planks of the bridge there are.
    pub(crate) fn see_what_is_laid(&self) {
        let Some(bridge) = self.works.iter().find(|w| w.what == What::Bridge) else { return };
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
        self.see_what_is_laid();
        self.see_lamps();
        self.step_siding(BEAT);
        let minute = self.minute_of_day();
        self.step_boatyard(minute, BEAT);
        self.step_makings(minute, BEAT);
        // One that is up nowhere was let go of half way there.
        for i in 0..self.items.len() {
            let it = &self.items[i];
            let loose = matches!(it.kind, ItemKind::Plank | ItemKind::Timber) && it.carried && it.pos != crate::cargo::ADRIFT && !self.people.iter().any(|p| p.carrying == Some(i));
            if loose && !self.in_a_work(i) && !self.siding.has(i) && !self.boats.has(i) && !self.makings.has(i) {
                self.items[i].carried = false;
                self.items[i].wake();
            }
        }
        self.fetch_ball(BEAT);
        self.step_supper(BEAT);
        self.step_berries(minute, BEAT);
        self.step_simmer(minute, BEAT);
        self.mind_the_swing(minute, BEAT);
        self.step_calls(minute, BEAT);
        self.step_asking(BEAT);
        self.step_outings(minute, BEAT);
        self.step_pasts();
    }
}

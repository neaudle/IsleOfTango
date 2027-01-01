// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Holding something up to somebody to see what they make of it. A rover that stops by them, or by
//! their door, with a thing in Chompy's mouth gets a look at it and an answer: they point to where
//! such a thing would be of use, laugh, or have no idea.
//!
//! `makes_of_it` is the only place that says what anybody thinks of a thing. The coming over and the
//! hands are the same as when somebody asks for one (`asking.rs`, `people::ask`).

use crate::asking::{HOURS, LOCAL, STANDS};
use crate::cargo::ItemKind;
use crate::chompy::Task;
use crate::game::Game;
use crate::island::{self, moor::same_shore};
use crate::people::ask::{Plea, Sense, Shown};
use glam::{Vec2, Vec3, Vec3Swizzles};

/// How near it has to be to them, or to their door, m.
const NEAR: f32 = 9.0;
/// Seconds of holding it still, at whoever the rover faces and at whoever it does not.
const FACED: f32 = 1.2;
const ANYHOW: f32 = 4.0;
/// How much of straight ahead counts as facing them, as a cosine.
const FACING: f32 = 0.4;
/// One answer, until the rover has gone this far with it, m.
const MOVED: f32 = 3.0;

/// What Chompy is holding, for how long the rover has stood there with it, and where it last got an answer.
#[derive(Clone, Copy, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct HeldUp {
    item: Option<usize>,
    still: f32,
    answered: Option<Vec3>,
}

impl Game {
    pub(crate) fn mind_what_is_held(&mut self, dt: f32) {
        let item = self.arm.held.map(|h| h.item);
        let (at, stands) = (self.rover.pos, self.rover.vel.length() < STANDS && self.arm.chompy.task == Task::Carry);
        // Not while somebody has something of their own to say.
        let stands = stands && self.asking.now.is_none();
        let up = &mut self.asking.up;
        if up.item != item {
            *up = HeldUp { item, ..Default::default() };
        }
        up.still = if stands { up.still + dt } else { 0.0 };
        up.answered = up.answered.filter(|was| was.distance(at) < MOVED);
    }

    /// Whoever is nearest to what is being held up, if they have a moment.
    pub(crate) fn somebody_is_shown(&mut self) {
        let up = self.asking.up;
        // A part for the rover is nobody else's business, and Chompy knows what to do with it.
        let theirs = |i: &usize| !self.items[*i].kind.is_part() || self.items[*i].kind.is_hat();
        let Some(item) = up.item.filter(theirs).filter(|_| up.still > FACED && up.answered.is_none()) else { return };
        if self.rover.tipped() || self.rover.swimming() {
            return;
        }
        let way = self.rover.forward().xz().normalize_or_zero();
        let by_day = HOURS.contains(&self.minute_of_day());
        let near = (0..self.people.len()).filter_map(|who| {
            let p = &self.people[who];
            let off = p.pos - self.rover.pos;
            let faced = off.xz().normalize_or_zero().dot(way) > FACING;
            let far = off.length();
            let could = far < NEAR && (faced || up.still > ANYHOW) && (by_day || p.outdoors());
            (could && self.minds_the_rover(who, far)).then_some((who, far))
        });
        let Some((who, _)) = near.min_by(|a, b| a.1.total_cmp(&b.1)) else { return };
        let (sense, goes) = self.makes_of_it(who, item);
        self.asking.up.answered = Some(self.rover.pos);
        let shown = Some(Shown { thing: self.items[item].pos, sense });
        self.goes_over(who, Plea { what: self.items[item].kind, goes, seen: None, brought: true, shown }, Some(item));
    }

    /// What this one thinks of that, and where they would take it.
    fn makes_of_it(&self, who: usize, item: usize) -> (Sense, Vec3) {
        let (it, p) = (&self.items[item], &self.people[who]);
        let ashore = |at: &Vec3| same_shore(p.at(), at.xz());
        let local = |at: &Vec3| ashore(at) && p.door.distance(at.xz()) < LOCAL;
        let ground = |at: Vec2| Vec3::new(at.x, self.world.height(at.x, at.y), at.y);
        let step = |house: usize| self.people.iter().find(|q| q.house == Some(house)).map(|q| ground(q.door) + Vec3::Y);
        let depot = Some(ground(island::START)).filter(ashore);
        let goes = match it.kind {
            ItemKind::Plank => {
                let walls = self.wants_boards().into_iter().map(|(_, at)| at);
                let boats = self.boats.all.iter().filter(|b| b.boards.iter().any(Option::is_none)).map(|b| b.pos);
                let near = walls.chain(boats).filter(local).min_by(|a, b| a.distance(p.pos).total_cmp(&b.distance(p.pos)));
                // Everybody has heard about the bridge, but a neighbour's wall comes first.
                let gaps = self.works.iter().flat_map(|w| (0..w.places.len()).filter(|&k| w.board(k, &self.items).is_none()).map(|k| w.places[k].at));
                near.or_else(|| gaps.into_iter().find(ashore))
            }
            ItemKind::Timber => self.makings.all.iter().filter(|m| !m.done() && m.plan().wants == it.kind).map(|m| m.goes(&self.world)).find(local),
            ItemKind::Engine => self.boats.all.iter().filter(|b| b.engine.is_none() && b.at_berth().over.is_some()).map(|b| b.pos).find(local),
            ItemKind::Ball => self.kickabouts.all.iter().filter(|m| m.pitch.ball == it.tag).map(|m| ground(m.pitch.centre)).find(ashore),
            ItemKind::Lamb => self.lamb_belongs().filter(ashore),
            // Up by a door that has none.
            ItemKind::GlassFloat => self.bare_hook(p.at(), LOCAL).filter(ashore),
            // Any door will do, and theirs is a door.
            ItemKind::Fish => Some(ground(p.door) + Vec3::Y),
            ItemKind::Basket => self.berries.baskets.iter().find(|b| b.item == item).and_then(|b| self.supper.kitchens.iter().find(|k| k.house == b.house)).map(|k| ground(k.door) + Vec3::Y).filter(ashore),
            ItemKind::Umbrella if it.tag == crate::canopy::TAG => depot,
            ItemKind::Umbrella => self.umbrellas.of(item).and_then(|u| step(u.house)).filter(ashore),
            // Back on the table with it.
            ItemKind::Cookpot => self.supper.feast.as_ref().map(|f| ground(f.at) + Vec3::Y).filter(local),
            kind if kind.is_hat() => return (Sense::Funny, p.pos),
            _ => None,
        };
        goes.map_or((Sense::NoIdea, p.pos), |at| (Sense::Goes, at))
    }
}

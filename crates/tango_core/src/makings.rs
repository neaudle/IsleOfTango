// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Something somebody is making out of doors, a piece at a time, for no reason but that they would
//! like there to be one (`island/plans.rs` says what and where).
//!
//! Whoever's idea it was nails on whatever turns up near it that will do, by daylight and in the
//! dry: a piece lying there, or on a machine parked beside it. What they need is too
//! heavy to carry across the island, so without somebody to bring it the thing stays as it is.
//! They ask a rover for it (`asking.rs`), and that is all the asking there is.
//!
//! One with seats is somewhere to go once it is done (`sitting.rs`).

use crate::cargo::ItemKind;
use crate::errand::{Errand, Errands};
use crate::game::Game;
use crate::island::plans::{PLANS, Plan, bit};
use crate::pasts::{Event, Hand};
use crate::people::news::{self, Deed};
use crate::works::BEAT;
use crate::world::World;
use glam::{Vec3, Vec3Swizzles};
use std::ops::Range;

/// A piece this near is for it, m.
const HERE: f32 = 13.0;
/// One on a parked machine is only theirs to take if it was brought this near, m, or if they asked for it.
const HANDED: f32 = 6.0;
/// How long it takes to nail one on, s.
const NAILS: f32 = 6.0;
/// Minutes of the day when anybody works at it, and the rain they do it in.
const DAYTIME: Range<f32> = 400.0..1260.0;
const DRY: f32 = 0.1;
/// A piece this near a rover came with it, m, and they want no lift from it for so long, island seconds.
const WITH_IT: f32 = 2.5;
const STAYS: f64 = 60.0;
/// Seconds between one look at it and the next.
const LOOK: f32 = 1.5;
/// How far off a rover gets a wave for it, m.
const THANKS: f32 = 24.0;

/// How far one of the plans has got.
#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Making {
    /// Which plan it is, by name.
    name: Box<str>,
    /// What has gone on in each place.
    pub pieces: Vec<Option<usize>>,
    /// The rover brought one of them.
    pub helped: bool,
    errands: Errands,
    look: f32,
    #[serde(skip)]
    pub plan: usize,
    #[serde(skip)]
    house: Option<usize>,
}

impl Making {
    pub fn plan(&self) -> &'static Plan {
        &PLANS[self.plan]
    }

    pub fn done(&self) -> bool {
        self.pieces.iter().all(Option::is_some)
    }

    /// Whether it was this household's idea.
    pub(crate) fn is_of(&self, house: Option<usize>) -> bool {
        self.house == house
    }

    /// Where they say it goes, whichever piece is next.
    pub(crate) fn goes(&self, world: &World) -> Vec3 {
        self.plan().place(world, Vec3::Y * 0.8)
    }
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Makings {
    pub all: Vec<Making>,
}

impl Makings {
    pub(crate) fn new(world: &World, items: &[crate::cargo::Item]) -> Makings {
        let begun = PLANS.iter().enumerate().filter_map(|(plan, p)| {
            Some(Making {
                name: p.name.into(),
                pieces: (0..p.pieces.len()).map(|k| crate::island::tagged(items, p.started.get(k)?)).collect(),
                helped: false,
                errands: Errands::default(),
                look: 0.0,
                plan,
                house: Some(p.home(world)?),
            })
        });
        Makings { all: begun.collect() }
    }

    /// What follows from the island.
    pub(crate) fn bind(&mut self, world: &World) {
        self.all.retain_mut(|m| {
            let Some(plan) = PLANS.iter().position(|p| p.name == &*m.name && p.pieces.len() == m.pieces.len()) else { return false };
            (m.plan, m.house) = (plan, PLANS[plan].home(world));
            m.house.is_some()
        });
    }

    /// What lasts of them since the game changed.
    pub(crate) fn follow(&mut self, was: Makings, to: &crate::game::save::since::Moves) {
        for old in was.all {
            let Some(m) = self.all.iter_mut().find(|m| m.name == old.name) else { continue };
            for (now, piece) in m.pieces.iter_mut().zip(old.pieces) {
                *now = piece.and_then(|i| to.item(i));
            }
            m.helped = old.helped;
        }
    }

    pub fn busy(&self, who: usize) -> bool {
        self.all.iter().any(|m| m.errands.busy(who))
    }

    /// Whether this is part of one.
    pub fn has(&self, item: usize) -> bool {
        self.all.iter().any(|m| m.pieces.contains(&Some(item)))
    }
}

impl Game {
    /// Tell the ground which pieces there are to walk into.
    pub(crate) fn see_what_is_made(&self) {
        let bits = |m: &Making| (0..m.pieces.len()).filter(|&k| m.pieces[k].is_some()).fold(0, |all, k| all | 1 << (bit(m.plan) + k));
        self.world.set_made(self.makings.all.iter().fold(0, |all, m| all | bits(m)));
    }

    /// Every piece that is on is where the plan has it.
    pub(crate) fn pin_makings(&mut self) {
        for m in &self.makings.all {
            for (k, piece) in m.pieces.iter().enumerate() {
                let Some(i) = *piece else { continue };
                let put = m.plan().put(&self.world, k, NAILS);
                self.items[i].stand(put.at, put.lie);
                self.items[i].carried = true;
            }
        }
        self.see_what_is_made();
    }

    /// Ten times a second, with the rest of what there is to do (`works.rs`).
    pub(crate) fn step_makings(&mut self, minute: f32, dt: f32) {
        for n in 0..self.makings.all.len() {
            if !self.makings.all[n].done() {
                self.get_on_with(n, minute, dt);
            }
            self.chores.extend(self.makings.all[n].errands.all.iter().map(Errand::chore));
        }
    }

    /// What is wanted for any of them, with none near enough to go and get: whose it is, and where it goes.
    pub(crate) fn makings_want(&self) -> Vec<(usize, ItemKind, Vec3)> {
        let near = |m: &Making| {
            let plan = m.plan();
            self.items.iter().enumerate().any(|(i, it)| it.kind == plan.wants && !it.carried && it.pos.xz().distance(plan.at) < HERE && !self.aboard(i))
        };
        let short = self.makings.all.iter().filter(|m| !m.done() && m.errands.all.is_empty() && !near(m));
        short.filter_map(|m| Some((m.house?, m.plan().wants, m.goes(&self.world)))).collect()
    }

    /// Whether something this one's household is making is made of these.
    pub(crate) fn makes_of(&self, who: usize, kind: ItemKind) -> bool {
        self.makings.all.iter().any(|m| m.house == self.people[who].house && m.plan().wants == kind)
    }

    /// A rover has stopped by it with a piece it still wants.
    fn next_is_here(&self, m: &Making) -> bool {
        let (plan, rover) = (m.plan(), self.rover.pos);
        let brings = || self.items.iter().any(|it| it.kind == plan.wants && !it.carried && it.pos.distance(rover) < WITH_IT);
        !m.done() && rover.xz().distance(plan.at) < HERE && brings()
    }

    /// Whether this one has that to stay for.
    pub(crate) fn has_a_piece_coming(&self, who: usize) -> bool {
        self.makings.all.iter().any(|m| m.house == self.people[who].house && self.next_is_here(m))
    }

    fn get_on_with(&mut self, n: usize, minute: f32, dt: f32) {
        let mut m = self.makings.all[n].clone();
        let plan = m.plan();
        self.see_what_is_on(&mut m);
        let still = self.rover.vel.length() < 0.35;
        let gap = |i: usize| self.items[i].pos.xz().distance(plan.at);
        let handed = if self.asking.sent_for(m.goes(&self.world)) { HERE } else { HANDED };
        m.errands.keep(&self.people, &self.items, dt, |e| self.aboard(e.item) && !(still && gap(e.item) < handed));
        // Nobody rides off on the machine that has just brought them the next one.
        if self.next_is_here(&m) {
            for p in self.people.iter_mut().filter(|p| p.house == m.house) {
                p.would_stay(self.clock + STAYS);
            }
        }
        m.look -= dt;
        if m.look <= 0.0 {
            m.look = LOOK;
            let next = m.pieces.iter().position(Option::is_none);
            if let Some(k) = next.filter(|_| m.errands.all.is_empty() && DAYTIME.contains(&minute) && self.sky_at(plan.at).rain <= DRY) {
                let lies = |i: &usize| {
                    let it = &self.items[*i];
                    it.kind == plan.wants && !it.carried && it.vel.length() < 0.35 && gap(*i) < HERE && (!self.aboard(*i) || still && gap(*i) < handed) && !m.errands.spoken(*i)
                };
                let item = (0..self.items.len()).filter(lies).min_by(|&a, &b| gap(a).total_cmp(&gap(b)));
                let who = m.house.and_then(|house| self.spare_hands(&m.errands, house, |p| p.at().distance(plan.at) < 120.0));
                if let (Some(item), Some(who)) = (item, who) {
                    m.errands.all.push(Errand::new(who, item, plan.put(&self.world, k, NAILS)));
                }
            }
        }
        self.makings.all[n] = m;
        self.see_what_is_made();
    }

    /// Anything that is where it goes, with nobody's hands on it any more, is on.
    fn see_what_is_on(&mut self, m: &mut Making) {
        for k in 0..m.pieces.len() {
            if m.pieces[k].is_some() {
                continue;
            }
            let put = m.plan().put(&self.world, k, NAILS);
            let on = |i: &usize| {
                let it = &self.items[*i];
                it.kind == m.plan().wants && it.carried && it.pos.distance(put.at) < 0.01 && !self.people.iter().any(|p| p.carrying == Some(*i))
            };
            let Some(i) = (0..self.items.len()).find(on) else { continue };
            m.pieces[k] = Some(i);
            m.helped |= std::mem::take(&mut self.items[i].brought);
            let by = m.errands.all.iter().find(|e| e.item == i).map(|e| e.who);
            m.errands.all.retain(|e| e.item != i);
            // And straight on to the next, a beat from now, when this one is off their hands.
            m.look = 1.5 * BEAT;
            if let Some(house) = m.house {
                self.at_house(house, by.map_or(Hand::Nobody, Hand::Person), Event::Made);
            }
            if let Some(who) = by.filter(|_| m.done()) {
                self.finished(m, who);
            }
        }
    }

    /// That was the last of it.
    fn finished(&mut self, m: &mut Making, who: usize) {
        let at = self.people[who].pos;
        news::told(&mut self.people, &self.world, who, Deed::Finished, at, self.clock);
        let p = &mut self.people[who];
        if m.helped && p.pos.distance(self.rover.pos) < THANKS {
            p.grateful();
        }
        p.wave = 2.4;
    }

    /// So many pieces of it on (tools and tests, not play).
    pub fn get_made(&mut self, n: usize, pieces: usize) {
        let seeing_to = std::mem::take(&mut self.makings.all[n].errands);
        self.chores.retain(|c| !seeing_to.all.iter().any(|e| e.who == c.who && e.item == c.item));
        for k in 0..pieces.min(self.makings.all[n].pieces.len()) {
            if self.makings.all[n].pieces[k].is_none() {
                let wants = self.makings.all[n].plan().wants;
                let loose = (0..self.items.len()).rev().find(|&i| self.items[i].kind == wants && !self.items[i].carried);
                self.makings.all[n].pieces[k] = loose;
                self.pin_makings();
            }
        }
    }
}

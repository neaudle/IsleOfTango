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
//! One with seats is somewhere to go once it is done. Nobody goes because of the hour, or to fill a
//! seat. They go to see what it is like, or because they have something to tell and
//! somebody might be there to hear it, or because a friend is sitting there already. When nobody
//! has anything left to say, they go home.

use crate::cargo::ItemKind;
use crate::errand::{Errand, Errands, idle};
use crate::game::Game;
use crate::hearing::hidden;
use crate::island::moor::same_shore;
use crate::island::plans::{PLANS, Plan, bit};
use crate::pasts::{Event, Hand};
use crate::people::news::{self, Deed};
use crate::people::{Act, Doing, Resident, Spot, company, heading_to};
use crate::works::BEAT;
use crate::world::World;
use glam::{Vec3, Vec3Swizzles};
use std::collections::{BTreeMap, BTreeSet};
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
/// Seconds between one look at it and the next, and between one person thinking of going and the next.
const LOOK: f32 = 1.5;
const ASK: f32 = 5.0;

/// Minutes of the day when anybody goes to sit there, and when the last of them goes home.
const HOURS: Range<f32> = 540.0..1350.0;
const LATE: f32 = 1395.0;
/// How far off it can be seen from a door that there is one, and that somebody is there, m.
const SIGHT: f32 = 110.0;
/// Nobody walks further than this to it, m, and what a metre takes, island minutes.
const AFOOT: f32 = 320.0;
const METRE: f32 = 0.42;
/// What happened longer ago than this is not worth going out to tell, island seconds.
const FRESH: f64 = 12.0 * 3600.0;
/// Not a word with a friend for this long and they would like to see them, island seconds.
const MISSES: f64 = 20.0 * 3600.0;
/// They stay at least so long and at most so long, island seconds.
const LEAST: f64 = 3000.0;
const MOST: f64 = 3.5 * 3600.0;
/// Seconds of nothing being said, in company and alone, before they get up.
const SILENCE: f32 = 25.0;
const ALONE: f32 = 150.0;
/// Having been, they do not think of it again for this long, island seconds.
const AGAIN: f64 = 7.0 * 3600.0;
/// Seconds before anybody who cannot get there gives up.
const ASTRAY: f32 = 420.0;
/// How far off a rover gets a wave for it, m.
const THANKS: f32 = 24.0;

/// Somebody sitting there, or on the way.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Sitter {
    pub who: usize,
    pub seat: usize,
    /// When they sat down.
    pub since: Option<f64>,
    /// Seconds of walking, and of nobody saying anything.
    walked: f32,
    quiet: f32,
}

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
    pub sitters: Vec<Sitter>,
    /// Who knows that it is done, who has sat there, and when they last got up.
    pub knows: BTreeSet<usize>,
    pub been: BTreeSet<usize>,
    left: BTreeMap<usize, f64>,
    errands: Errands,
    look: f32,
    ask: f32,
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

    /// Whether somebody has sat down there.
    pub fn in_use(&self) -> bool {
        self.sitters.iter().any(|s| s.since.is_some())
    }

    /// Where they say it goes, whichever piece is next.
    fn goes(&self, world: &World) -> Vec3 {
        self.plan().place(world, Vec3::Y * 0.8)
    }
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Makings {
    pub all: Vec<Making>,
}

impl Makings {
    pub(crate) fn new(world: &World) -> Makings {
        let begun = PLANS.iter().enumerate().filter_map(|(plan, p)| {
            Some(Making {
                name: p.name.into(),
                pieces: vec![None; p.pieces.len()],
                helped: false,
                sitters: Vec::new(),
                knows: BTreeSet::new(),
                been: BTreeSet::new(),
                left: BTreeMap::new(),
                errands: Errands::default(),
                look: 0.0,
                ask: 0.0,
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

    /// What lasts of them since the game changed. Nobody is sitting there.
    pub(crate) fn follow(&mut self, was: Makings, to: &crate::game::save::since::Moves) {
        let still = |who: BTreeSet<usize>| who.into_iter().filter_map(|p| to.person(p)).collect();
        for old in was.all {
            let Some(m) = self.all.iter_mut().find(|m| m.name == old.name) else { continue };
            for (now, piece) in m.pieces.iter_mut().zip(old.pieces) {
                *now = piece.and_then(|i| to.item(i));
            }
            (m.helped, m.knows, m.been) = (old.helped, still(old.knows), still(old.been));
            m.left = old.left.into_iter().filter_map(|(p, when)| Some((to.person(p)?, when))).collect();
        }
    }

    pub fn busy(&self, who: usize) -> bool {
        self.all.iter().any(|m| m.errands.busy(who) || m.sitters.iter().any(|s| s.who == who))
    }

    /// Whether this is part of one.
    pub fn has(&self, item: usize) -> bool {
        self.all.iter().any(|m| m.pieces.contains(&Some(item)))
    }
}

/// Sat down, and settled.
pub fn seated(p: &Resident) -> bool {
    p.act() == Some(Act::Table) && p.crouch > 0.9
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
            if self.makings.all[n].done() {
                self.see_to_sitters(n, minute, dt);
                let m = &mut self.makings.all[n];
                m.ask -= dt;
                if m.ask <= 0.0 && !m.plan().seats.is_empty() {
                    m.ask = ASK;
                    self.hear_of_making(n);
                    self.send_to_sit(n, minute);
                }
            } else {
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
        m.knows.insert(who);
        news::told(&mut self.people, &self.world, who, Deed::Finished, at, self.clock);
        let p = &mut self.people[who];
        if m.helped && p.pos.distance(self.rover.pos) < THANKS {
            p.grateful();
        }
        p.wave = 2.4;
    }

    /// From a window or going by, or from somebody who has sat there.
    fn hear_of_making(&mut self, n: usize) {
        let m = &mut self.makings.all[n];
        let at = m.plan().at;
        for (i, p) in self.people.iter().enumerate() {
            let sees = p.at().distance(at) < SIGHT && same_shore(p.at(), at);
            let told = || p.news.iter().any(|w| matches!(w.deed, Deed::Finished | Deed::Sat) && w.at.xz().distance(at) < 6.0);
            if !m.knows.contains(&i) && (sees || told()) {
                m.knows.insert(i);
            }
        }
    }

    fn see_to_sitters(&mut self, n: usize, minute: f32, dt: f32) {
        let mut sitters = std::mem::take(&mut self.makings.all[n].sitters);
        let there: Vec<usize> = sitters.iter().filter(|s| s.since.is_some()).map(|s| s.who).collect();
        let (helped, at) = (self.makings.all[n].helped, self.makings.all[n].plan().at);
        sitters.retain_mut(|s| {
            let p = &self.people[s.who];
            if p.body.is_some() {
                // First things first.
                return true;
            }
            let still = p.drawn.is_some_and(|d| d.act == Act::Table);
            let mut thanks = false;
            if seated(p) {
                if s.since.is_none() {
                    s.since = Some(self.clock);
                    let new = self.makings.all[n].been.insert(s.who);
                    thanks = new && helped && self.rover.pos.xz().distance(at) < THANKS;
                }
                let more = there.iter().any(|&k| k != s.who && company::more(&self.people, s.who, k, self.clock));
                s.quiet = if p.talk.is_some() || more { 0.0 } else { s.quiet + dt };
            } else if p.doing == Doing::Walking {
                s.walked += dt;
            }
            let lost = s.since.is_none() && s.walked > ASTRAY;
            let company = there.len() > 1;
            let done = s.since.is_some_and(|t| {
                let long = self.clock - t;
                let said = s.quiet > if company { SILENCE } else { ALONE };
                p.talk.is_none_or(|t| t.passing()) && (long > LEAST && said || long > MOST)
            });
            let on = still && !lost && !done && !p.sheltering && (HOURS.start..LATE).contains(&minute);
            let p = &mut self.people[s.who];
            if thanks {
                p.grateful();
            }
            if !on {
                self.makings.all[n].left.insert(s.who, self.clock);
                if still {
                    p.drawn = None;
                    if s.since.is_some() && company {
                        // To whoever is staying on.
                        p.wave = 1.6;
                    }
                }
            }
            on
        });
        self.makings.all[n].sitters = sitters;
    }

    /// How much this one would like to go and sit there now, if at all.
    fn would_sit(&self, m: &Making, who: usize, minute: f32) -> Option<f32> {
        let (p, plan) = (&self.people[who], m.plan());
        let loose = p.doing == Doing::Indoors || p.doing == Doing::Walking && p.bound_for().is_none_or(|b| b.1.is_none());
        let lately = m.left.get(&who).is_some_and(|t| self.clock - t < AGAIN);
        if !loose || !idle(p) || p.rain > DRY || self.engaged(who) || lately {
            return None;
        }
        // Children go with somebody.
        if p.young && !m.sitters.iter().any(|s| self.people[s.who].house == p.house) {
            return None;
        }
        let far = p.at().distance(plan.at);
        if far > AFOOT || !same_shore(p.at(), plan.at) || minute + METRE * far + 40.0 > LATE {
            return None;
        }
        // Something they would like to tell somebody.
        let tales = || p.news.iter().filter(|w| self.clock - w.when < FRESH && if w.who == who { !w.deed.small() } else { w.deed.big() });
        let told = |k: usize| p.news.last_word(k).unwrap_or(f64::MIN);
        // Who is there they can only tell from where they are if they can see it.
        let eye = p.at().extend(self.world.height(p.at().x, p.at().y) + p.build.height * 0.9).xzy();
        let sees = far < SIGHT && !hidden(&self.world, eye, plan.place(&self.world, Vec3::Y * 1.4));
        let friends = m.sitters.iter().filter(|s| sees && s.since.is_some());
        let friend = friends.map(|s| 0.4 + 0.15 * p.news.words(s.who).min(6) as f32 + if tales().any(|w| w.when > told(s.who)) { 0.5 } else { 0.0 }).fold(0.0, f32::max);
        let last = m.left.get(&who).copied().unwrap_or(f64::MIN);
        let bursting = tales().any(|w| w.when > last && p.news.closest().is_none_or(|k| w.when > told(k)));
        let new = !m.been.contains(&who);
        // Nor anything to say in particular, but it is a while since they saw whoever they get on with
        // best, who may well see them sitting there.
        let misses = p.news.closest().is_some_and(|k| self.clock - told(k) > MISSES);
        let much = friend + if misses { 0.3 } else { 0.0 } + if new { 0.7 } else { 0.0 } + if bursting { 0.5 } else { 0.0 };
        (much > 0.0).then_some(much + if m.house == p.house { 0.2 } else { 0.0 } - far * 0.001)
    }

    fn send_to_sit(&mut self, n: usize, minute: f32) {
        let m = &self.makings.all[n];
        if !HOURS.contains(&minute) || m.sitters.len() >= m.plan().seats.len() || self.sky_at(m.plan().at).rain > DRY {
            return;
        }
        let keen = m.knows.iter().filter_map(|&i| Some((self.would_sit(m, i, minute)?, i)));
        if let Some((_, who)) = keen.max_by(|a, b| a.0.total_cmp(&b.0)) {
            self.go_and_sit(n, who);
        }
    }

    /// Off they go, to the first free seat in the order anybody would take them.
    pub fn go_and_sit(&mut self, n: usize, who: usize) -> bool {
        let m = &self.makings.all[n];
        let plan = m.plan();
        let Some(k) = (0..plan.seats.len()).find(|&k| !m.sitters.iter().any(|s| s.seat == k)) else { return false };
        let (from, top) = (plan.spot(plan.seats[k].from), plan.place(&self.world, plan.seats[k].top));
        let p = &mut self.people[who];
        p.drawn = Some(Spot { at: from, face: heading_to(top.xz() - from), act: Act::Table });
        p.perch = Some(top);
        self.makings.all[n].sitters.push(Sitter { who, seat: k, since: None, walked: 0.0, quiet: 0.0 });
        true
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

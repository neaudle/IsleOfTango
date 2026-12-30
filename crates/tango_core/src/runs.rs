// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Regular work. Somebody packs a load, somebody else is running short of
//! it, and it wants carrying from one to the other. It is used up in its
//! own time and wanted again, for as long as people live here.
//!
//! What there is to do is what is really out: a card is pinned on the job
//! boards (`board.rs`) while a packed load has not reached whoever it is for. Nobody
//! has to take it. After a couple of nights a neighbour sees to it, and
//! the card comes down without the rover having had anything to do with it.

use crate::board::{Job, Trip};
use crate::cargo::ItemKind;
use crate::drops::Want;
use crate::game::events::RunsEvent::{Covered, Supplied};
use crate::game::{DAY, Event, Game};
use crate::island;
pub use crate::icon::Icon;
use crate::people::{Chore, Put, Stage};
use crate::world::World;
use glam::{Vec2, Vec3, Vec3Swizzles};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// Where a thing is set down, and where somebody stands to do it.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub at: Vec3,
    pub stand: Vec2,
}

/// One load that goes round: see `island/runs/`.
#[derive(Clone, Debug)]
pub struct Route {
    /// What saves call it and its container. For good.
    pub tag: &'static str,
    pub kind: ItemKind,
    pub empty_kg: f32,
    pub from: usize,
    pub to: usize,
    pub out: Spot,
    pub into: Spot,
    /// How many days a load lasts them, and how full they are on the first.
    pub days: f32,
    pub store: f32,
    /// An errand that has to be done before there is any of it to carry.
    pub needs: Option<usize>,
    pub load: &'static str,
    /// Where it waits and where it is wanted, as the end of a sentence.
    pub pick: &'static str,
    pub drop: &'static str,
    /// Where from, what, where to.
    pub icons: [Icon; 3],
    /// The same two ends as they are lettered on its card.
    pub sign: [&'static str; 2],
    pub use_line: &'static str,
}

#[derive(Clone, Debug)]
pub struct Run {
    pub route: Route,
    pub item: usize,
    /// The load is in it.
    pub packed: bool,
    /// When it was last packed or emptied, island seconds.
    pub since: f64,
    /// It has been on the rover since it was packed.
    pub rode: bool,
    /// Since when it has been lying where it is wanted, island seconds.
    pub left: Option<f64>,
    /// How much they have left of the last one, 1 full .. 0 none.
    pub store: f32,
    /// Loads the rover has brought.
    pub trips: u32,
    /// The way it goes, once somebody has asked.
    pub trip: OnceLock<Trip>,
}

#[derive(Clone, Debug, Default)]
pub struct Runs {
    pub all: Vec<Run>,
    /// When the stores were last brought up to date.
    at: f64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct RunSave {
    pub key: String,
    #[serde(default)]
    pub packed: bool,
    #[serde(default)]
    pub since: f64,
    #[serde(default)]
    pub rode: bool,
    #[serde(default)]
    pub left: Option<f64>,
    #[serde(default)]
    pub store: f32,
    #[serde(default)]
    pub trips: u32,
}

/// Less than this left and they want more.
pub const SHORT: f32 = 0.3;
/// How many loads the rover brings before Maro thinks of the matting.
pub const REGULAR: usize = 3;
/// How long a packed load waits before a neighbour takes it.
const PATIENCE: f64 = 1.6 * DAY;
/// Things are put straight overnight (minutes of the day), and by choice
/// where the rover is not looking on. One it has parked beside for another
/// whole day is fetched from under its nose, short of its own reach.
const NIGHT: std::ops::Range<f32> = 120.0..300.0;
const UNSEEN: f32 = 70.0;
const REACH: f32 = 4.0;
/// How long a load lies on its mat, at the most, before they find it, s.
const FOUND: f64 = 3600.0;
/// Hours when somebody would pack one.
const PACKING: std::ops::Range<f32> = 390.0..1200.0;
/// A load this near whoever wants it is on their mind, m.
const NOTICE: f32 = 32.0;

impl Runs {
    pub fn new(world: &World, clock: f64) -> Runs {
        if world.places.is_empty() {
            return Runs::default();
        }
        let stock = island::stock(world);
        let all = island::routes(world)
            .into_iter()
            .map(|route| Run {
                item: island::tagged(&stock, route.tag).expect("a run has a container"),
                packed: route.needs.is_none(),
                since: clock,
                rode: false,
                left: None,
                store: route.store,
                trips: 0,
                trip: OnceLock::new(),
                route,
            })
            .collect();
        Runs { all, at: clock }
    }

    pub fn save(&self) -> Vec<RunSave> {
        self.all
            .iter()
            .map(|r| RunSave { key: r.route.tag.into(), packed: r.packed, since: r.since, rode: r.rode, left: r.left, store: r.store, trips: r.trips })
            .collect()
    }

    pub fn restore(&mut self, saved: &[RunSave]) {
        for s in saved {
            if let Some(r) = self.all.iter_mut().find(|r| r.route.tag == s.key) {
                (r.packed, r.since, r.rode, r.left, r.trips) = (s.packed, s.since, s.rode, s.left, s.trips);
                r.store = if s.store.is_finite() { s.store.clamp(0.0, 1.0) } else { 0.0 };
            }
        }
    }

    pub fn of(&self, item: usize) -> Option<&Run> {
        self.all.iter().find(|r| r.item == item)
    }

    /// Loads the rover has brought, all told.
    pub fn trips(&self) -> u32 {
        self.all.iter().map(|r| r.trips).sum()
    }
}

impl Game {
    /// Whose a run's container is to deal with, and what is in it: whoever
    /// is short of the load, or whoever fills the empty.
    pub fn bound_for(&self, item: usize) -> Option<(usize, &'static str)> {
        self.runs.of(item).map(|r| if r.packed { (r.route.to, r.route.load) } else { (r.route.from, "an empty") })
    }

    /// A packed load is no longer where it was set out.
    pub fn run_taken(&self, r: &Run) -> bool {
        r.packed && self.items[r.item].pos.xz().distance(r.route.out.at.xz()) > 1.5
    }

    /// Who would carry which container where, if it came within their reach.
    pub(crate) fn plan_runs(&mut self) {
        for r in &self.runs.all {
            let it = &self.items[r.item];
            let (who, to) = if r.packed { (r.route.to, r.route.into) } else { (r.route.from, r.route.out) };
            let holding = self.people[who].carrying == Some(r.item);
            let away = it.pos.xz().distance(to.at.xz());
            // The empty is back where it goes, somebody else has it, or it is
            // too far off to be any business of theirs yet. A full one on the
            // very spot still wants unpacking.
            if !holding && (!r.packed && away < 0.3 || it.carried || away > NOTICE || self.people[who].at().distance(it.pos.xz()) > NOTICE) {
                continue;
            }
            self.chores.push(Chore { who, item: r.item, to: Put { at: to.at, stand: to.stand, lie: glam::Quat::IDENTITY } });
        }
    }

    /// Once a second: loads arrive, get used up and are packed again.
    pub(crate) fn mind_runs(&mut self) {
        let clock = self.clock;
        let gone = ((clock - self.runs.at).max(0.0) / DAY) as f32;
        self.runs.at = clock;
        let minute = self.minute_of_day();
        let rover = self.rover.pos.xz();
        let mut brought = Vec::new();
        let there: Vec<bool> = self.drops().iter().take(self.runs.all.len()).map(|d| self.want(d) == Want::There).collect();
        for k in 0..self.runs.all.len() {
            let i = self.runs.all[k].item;
            let aboard = self.aboard(i);
            let held = self.people.iter().any(|p| p.carrying == Some(i));
            let r = &mut self.runs.all[k];
            let it = &mut self.items[i];
            r.store = (r.store - gone / r.route.days).max(0.0);
            r.rode |= r.packed && aboard;
            let (out, into) = (r.route.out.at.xz(), r.route.into.at.xz());
            if it.carried && !held {
                // Set down where it was wanted, or left in mid-air by somebody
                // called away: either way it is a loose thing again.
                it.carried = false;
                it.wake();
                if r.packed && it.pos.xz().distance(into) < 0.1 {
                    r.packed = false;
                    r.since = clock;
                    r.store = 1.0;
                    r.trips += r.rode as u32;
                    if let Some(p) = self.people.get_mut(r.route.to).filter(|p| r.rode && p.at().distance(rover) < 20.0) {
                        p.wave = 1.8;
                    }
                    let (rode, to) = (r.rode, r.route.to);
                    self.events.push(Event::Runs(if rode { Supplied(k) } else { Covered(k) }));
                    if rode {
                        brought.push((k, to));
                    }
                }
            }
            // Overnight a load nobody took goes with a neighbour, and a box
            // that is not at home comes back with whoever is going that way.
            let patience = if r.packed { PATIENCE } else { 0.0 };
            r.left = if there[k] { r.left.or(Some(clock)) } else { None };
            let late = clock - r.since - patience;
            let room = if late > DAY { REACH } else { UNSEEN };
            let at = it.pos.xz();
            let quiet = !held && !aboard && NIGHT.contains(&minute) && [at, out, into].iter().all(|p| p.distance(rover) > room);
            // On the mat, and whoever it is for has come by since: they have
            // seen to it themselves, and know who brought it.
            let found = r.rode && r.left.is_some_and(|t| clock - t > FOUND) && (quiet || at.distance(rover) > UNSEEN);
            if found {
                r.packed = false;
                r.since = clock;
                r.store = 1.0;
                r.left = None;
                r.trips += 1;
                self.events.push(Event::Runs(Supplied(k)));
                brought.push((k, r.route.to));
            } else if quiet && r.packed && late > 0.0 {
                r.packed = false;
                r.since = clock;
                r.store = 1.0;
                it.send_home();
                self.events.push(Event::Runs(Covered(k)));
            } else if quiet && !r.packed && at.distance(out) > 1.0 {
                it.send_home();
            }
            let ready = r.route.needs.is_none_or(|e| self.errands.get(e).is_some_and(|e| e.stage == Stage::Done));
            if !r.packed && ready && !held && !aboard && r.store < SHORT && PACKING.contains(&minute) && it.pos.xz().distance(out) < 1.0 {
                r.packed = true;
                r.since = clock;
                r.rode = false;
            }
            it.mass = if r.packed { r.route.kind.build().1 } else { r.route.empty_kg };
        }
        for (k, to) in brought {
            self.settle_up(Job::Run(k), to);
        }
    }

    /// How much is left in the store a load fills, in a word or two.
    pub fn store_line(&self, run: usize) -> &'static str {
        match self.runs.all[run].store {
            s if s > 0.75 => "Full.",
            s if s > 0.45 => "About half gone.",
            s if s > 0.05 => "Nearly gone.",
            _ => "Empty.",
        }
    }
}

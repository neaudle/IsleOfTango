// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Hot water running down a flume to a bath, and who comes to sit round it
//! (`island/simmer.rs` is the place itself).
//!
//! Nobody is told to go. Those who live in sight of the steam see it, and everybody else hears of it from somebody who has had their feet in
//! (`news`). What gets them up there is being footsore or cold, which comes of
//! walking and of rain, and wears off slowly at home and quickly in hot water.
//! Whoever has never been goes to see for themselves.

use crate::errand::idle;
use crate::game::Game;
use crate::island::simmer::{BATH, Flume, SEATS, seat};
use crate::people::news::Deed;
use crate::people::{Act, Doing, Resident, Spot, heading_to};
use crate::world::World;
use std::collections::{BTreeMap, BTreeSet};

/// How far off the steam is seen from a door or a window, m.
const STEAM: f32 = 95.0;

/// Seconds out of doors to be worn out by nothing but being there, by walking,
/// and by standing in a downpour with no umbrella.
const OUT: f32 = 700.0;
const WALKS: f32 = 260.0;
const SOAKED: f32 = 45.0;
/// Seconds to get over it at home, and with both feet in.
const RESTS: f32 = 1500.0;
const SOAKS: f32 = 100.0;
/// How worn out anybody is who thinks of it, by day and when there is nothing else on.
const WORTH: f32 = 0.85;
const EVENING_WORTH: f32 = 0.2;
const EVENING: f32 = 1020.0;
/// Minutes of the day between which people go.
const HOURS: std::ops::Range<f32> = 330.0..1385.0;
/// Nobody walks further than this for it, m, and what a metre takes, island minutes.
const AFOOT: f32 = 340.0;
const METRE: f32 = 0.42;
/// Island seconds they stay, at the least and at the most.
const LEAST: f64 = 5400.0;
const MOST: f64 = 3.0 * 3600.0;
/// Seconds between one person thinking of it and the next.
const ASK: f32 = 5.0;
/// Seconds before anybody who cannot get there gives up.
const ASTRAY: f32 = 420.0;
/// It will do them for this long, island seconds.
const AGAIN: f64 = 6.0 * 3600.0;

/// Somebody with a place round it, there or on the way.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Bather {
    pub who: usize,
    pub seat: usize,
    /// When they got their feet in.
    pub since: Option<f64>,
    walked: f32,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Simmer {
    /// How footsore and cold everybody is, 0..1.
    pub weary: Vec<f32>,
    /// Who knows of it, and who has been in it.
    pub knows: BTreeSet<usize>,
    pub been: BTreeSet<usize>,
    pub bathers: Vec<Bather>,
    /// When everybody who has been up there last left it.
    left: BTreeMap<usize, f64>,
    ask: f32,
    #[serde(skip)]
    pub flume: Option<Flume>,
}

impl Simmer {
    pub fn new(world: &World) -> Simmer {
        Simmer { flume: Flume::of(world), ..Default::default() }
    }

    /// What lasts of how it was before the game changed.
    pub(crate) fn follow(&mut self, was: Simmer, to: &crate::game::save::since::Moves) {
        let still = |who: BTreeSet<usize>| who.into_iter().filter_map(|p| to.person(p)).collect();
        (self.knows, self.been) = (still(was.knows), still(was.been));
        self.left = was.left.into_iter().filter_map(|(p, when)| Some((to.person(p)?, when))).collect();
    }

    pub fn busy(&self, who: usize) -> bool {
        self.bathers.iter().any(|b| b.who == who)
    }
}

/// Where somebody stands to get in to a seat.
fn spot(k: usize) -> Spot {
    let at = seat(k).0;
    Spot { at, face: heading_to(BATH - at), act: Act::Soak }
}

impl Game {
    /// Ten times a second, with the rest of what there is to do (`works.rs`).
    pub(crate) fn step_simmer(&mut self, minute: f32, dt: f32) {
        if self.simmer.flume.is_none() {
            return;
        }
        self.wear(dt);
        self.see_to_bathers(minute, dt);
        self.simmer.ask -= dt;
        if self.simmer.ask <= 0.0 {
            self.simmer.ask = ASK;
            self.hear_of_it();
            self.send_bathing(minute);
        }
    }

    /// What the day does to their feet.
    fn wear(&mut self, dt: f32) {
        let weary = &mut self.simmer.weary;
        weary.resize(self.people.len(), 0.0);
        for (w, p) in weary.iter_mut().zip(&self.people) {
            let by = if soaking(p) {
                -1.0 / SOAKS
            } else if !p.outdoors() {
                -1.0 / RESTS
            } else {
                let wet = if p.brolly.is_none() { p.rain / SOAKED } else { 0.0 };
                let walks = if p.speed > 0.2 { 1.0 / WALKS } else { 0.0 };
                1.0 / OUT + walks + wet
            };
            *w = (*w + by * dt).clamp(0.0, 1.0);
        }
    }

    /// By the steam going up, or from somebody who has been.
    fn hear_of_it(&mut self) {
        let s = &mut self.simmer;
        for (i, p) in self.people.iter().enumerate() {
            let sees = p.at().distance(BATH) < STEAM;
            let told = !s.been.contains(&i) && p.news.iter().any(|n| n.deed == Deed::Soaked);
            if sees || told {
                s.knows.insert(i);
            }
        }
    }

    fn see_to_bathers(&mut self, minute: f32, dt: f32) {
        let mut bathers = std::mem::take(&mut self.simmer.bathers);
        bathers.retain_mut(|b| {
            let p = &self.people[b.who];
            if p.body.is_some() {
                // First things first.
                return true;
            }
            let still = p.drawn.is_some_and(|d| d.act == Act::Soak);
            if soaking(p) {
                if b.since.is_none() {
                    b.since = Some(self.clock);
                    self.simmer.been.insert(b.who);
                }
            } else if p.doing == Doing::Walking {
                b.walked += dt;
            }
            let lost = b.since.is_none() && b.walked > ASTRAY;
            let listens = p.talk.is_some_and(|t| !t.passing());
            let done = b.since.is_some_and(|t| {
                let long = self.clock - t;
                !listens && long > LEAST && self.simmer.weary[b.who] <= 0.0 || long > MOST
            });
            let on = still && !lost && !done && !p.sheltering && HOURS.contains(&minute);
            if !on {
                self.simmer.left.insert(b.who, self.clock);
            }
            if !on && still {
                self.people[b.who].drawn = None;
            }
            on
        });
        self.simmer.bathers = bathers;
    }

    /// Whoever would most like to, and has nothing else on.
    fn send_bathing(&mut self, minute: f32) {
        if !HOURS.contains(&minute) || self.simmer.bathers.len() >= SEATS {
            return;
        }
        let s = &self.simmer;
        // Of an evening, that somebody is up there already is reason enough.
        let company = s.bathers.len().min(3) as f32;
        let worth = if minute > EVENING { EVENING_WORTH - 0.06 * company } else { WORTH };

        let keen = |&i: &usize| -> Option<f32> {
            let p = &self.people[i];
            let at_a_loose_end = p.doing == Doing::Indoors || p.doing == Doing::Walking && p.bound_for().is_none_or(|b| b.1.is_none());
            if !at_a_loose_end || !idle(p) || p.rain > 0.1 || self.engaged(i) {
                return None;
            }
            if s.left.get(&i).is_some_and(|t| self.clock - t < AGAIN) {
                return None;
            }
            // Children go with somebody.

            if p.young && !s.bathers.iter().any(|b| self.people[b.who].house == p.house) {
                return None;
            }
            let far = p.at().distance(BATH);
            let near = far < AFOOT;
            let new = !s.been.contains(&i);
            let time = minute + METRE * far + 60.0 < HOURS.end;
            (near && time && (new || s.weary[i] > worth)).then_some(s.weary[i] + if new { 0.5 } else { 0.0 } - far * 0.001)
        };
        let Some((_, who)) = s.knows.iter().filter_map(|i| Some((keen(i)?, *i))).max_by(|a, b| a.0.total_cmp(&b.0)) else { return };
        self.go_bathing(who);
    }

    /// Up they go, to a seat by somebody if there is anybody there.
    pub fn go_bathing(&mut self, who: usize) -> bool {
        let taken: Vec<usize> = self.simmer.bathers.iter().map(|b| b.seat).collect();
        let beside = |k: &usize| taken.iter().map(|&t| seat(t).0.distance_squared(seat(*k).0)).fold(0.0, |all, d| all + d);
        // The first of them faces the bay.
        let view = |k: &usize| if taken.is_empty() { seat(*k).0.y } else { 0.0 };
        let Some(k) = (0..SEATS).filter(|k| !taken.contains(k)).min_by(|a, b| (beside(a) + view(a)).total_cmp(&(beside(b) + view(b)))) else { return false };
        self.simmer.weary.resize(self.people.len(), 0.0);
        self.people[who].drawn = Some(spot(k));
        self.simmer.bathers.push(Bather { who, seat: k, since: None, walked: 0.0 });
        true
    }
}

/// Both feet in.
pub fn soaking(p: &Resident) -> bool {
    p.act() == Some(Act::Soak) && p.crouch > 0.9
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Over the sound and back. A boat with an engine on it (`boats.rs`) goes to the other island
//! every day or so that the weather lets it, and whoever takes it calls on somebody there:
//! the one they have had most to say to, or else whoever lives nearest the landing. They stay
//! until it is time to go, or the night if it blows up.
//!
//! There is a seat for one more. It goes to somebody who knows a person on the other side, or
//! has heard of something there, and wants to see for themselves. They stay with whoever they
//! know (`people::guest`), and come home the next time it goes. Between the two of them they carry
//! what each island knows to the other, and there is no other way it gets there.

use crate::boats::{BLOWS, Boat, DRY, Leg};
use crate::errand::idle;
use crate::game::Game;
use crate::island::moor::same_shore;
use crate::people::news::{self, Deed, News};
use crate::people::{Doing, Resident};
use glam::{Vec2, Vec3Swizzles};
use std::ops::Range;

/// Minutes of the day between which they set out from home, and from the far side.
const LEAVES: Range<f32> = 330.0..870.0;
const RETURNS: Range<f32> = 330.0..1080.0;
/// From coming back to going again, and how long they stay at least, island seconds.
const EVERY: f64 = 20.0 * 3600.0;
const VISIT: f64 = 1.6 * 3600.0;
/// A guest has seen what there was to see after this long, island seconds.
const STAYS: f64 = 14.0 * 3600.0;
/// Having been over, they stay at home for this long.
const AGAIN: f64 = 4.0 * crate::game::DAY;
/// How far anybody walks to the boat, m.
const AFIELD: f32 = 420.0;

impl Boat {
    /// How many turns there are on the way over.
    pub(crate) fn turns(&self) -> usize {
        self.at_berth().over.as_ref().map_or(0, |o| o.by.len())
    }

    /// And which is next, whichever way it is going.
    pub(crate) fn heads_for(&self, turn: usize) -> Vec2 {
        let by = self.at_berth().over.as_ref().map_or(&[][..], |o| o.by);
        let k = if self.abroad { by.len().saturating_sub(turn + 1) } else { turn };
        by.get(k).copied().unwrap_or(self.at_berth().ground)
    }
}

/// Weather and light to be out on the sound in a small boat.
fn fit(game: &Game, at: Vec2, minute: f32, hours: Range<f32>) -> bool {
    hours.contains(&minute) && game.sky.wind.length() < BLOWS && game.sky_at(at).rain <= DRY
}

impl Game {
    /// Whether this one would go over now.
    pub(crate) fn would_cross(&self, k: usize, minute: f32) -> bool {
        let b = &self.boats.all[k];
        b.upright && b.engine.is_some() && b.at_berth().over.is_some() && self.clock - b.crossed > EVERY && fit(self, b.at_berth().pad, minute, LEAVES)
    }

    /// Off they go, with `mate` along, or whoever wants to come.
    pub fn go_over(&mut self, k: usize, who: usize, mate: Option<usize>) {
        self.boats.all[k].over = true;
        self.take_boat(k, who);
        match mate {
            Some(mate) => self.take_mate(k, mate),
            None => self.offer_seat(k, who),
        }
    }

    fn offer_seat(&mut self, k: usize, skipper: usize) {
        let from = self.boats.all[k].strand().0;
        let wants = |&i: &usize| {
            let p = &self.people[i];
            let free = i != skipper && !p.young && p.house.is_some() && idle(p) && p.rain <= DRY && matches!(p.doing, Doing::Indoors | Doing::Walking);
            free && same_shore(p.door, from) && p.door.distance(from) < AFIELD && !self.engaged(i)
        };
        let best = (0..self.people.len()).filter(wants).filter_map(|i| Some((self.longing(i)?, i))).max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, who)) = best {
            self.take_mate(k, who);
        }
    }

    /// How much somebody would like to be on the other side, if there is anything there for them.
    fn longing(&self, i: usize) -> Option<f32> {
        let p = &self.people[i];
        if let Some(g) = p.guest {
            // Nothing there but their own bed.
            return (self.clock - g.since > STAYS).then_some(10.0 + ((self.clock - g.since) / STAYS) as f32);
        }
        if self.boats.lately(i, self.clock - AGAIN) {
            return None;
        }
        let friend = self.friend_over(p).map(|k| 1.0 + 0.2 * p.news.words(k).min(8) as f32);
        // What they were only told of, and how fresh it is.
        let heard = p.news.iter().filter(|n| n.who != i && !same_shore(n.at.xz(), p.door) && (n.deed.big() || n.deed == Deed::Launched)).count();
        let heard = (heard > 0).then_some(0.6 + 0.1 * heard as f32);
        Some(friend.unwrap_or(0.0) + heard.unwrap_or(0.0)).filter(|&much| much > 0.0)
    }

    /// Whoever they have had most to say to of those who live on the other side, wherever they are staying.
    fn friend_over(&self, p: &Resident) -> Option<usize> {
        let from = p.guest.map_or(p.door, |g| g.door());
        let over = |&k: &usize| {
            let q = &self.people[k];
            !q.young && q.house.is_some() && p.news.words(k) > 0 && !same_shore(q.guest.map_or(q.door, |g| g.door()), from)
        };
        (0..self.people.len()).filter(over).max_by_key(|&k| p.news.words(k))
    }

    /// Who to call on over there: a friend, or the first house up from the beach.
    fn host_over(&self, who: usize, landing: Vec2) -> Option<usize> {
        self.friend_over(&self.people[who]).filter(|&k| self.people[k].guest.is_none()).or_else(|| {
            let there = |&k: &usize| !self.people[k].young && self.people[k].guest.is_none() && self.people[k].house.is_some() && same_shore(self.people[k].door, landing);
            let far = |k: usize| self.people[k].door.distance(landing);
            (0..self.people.len()).filter(there).min_by(|&a, &b| far(a).total_cmp(&far(b)))
        })
    }

    /// Up the beach with it, on either side: everybody out, and off to wherever they are going.
    pub(crate) fn ashore_with(&mut self, b: &mut Boat, who: usize) {
        let (clock, landing) = (self.clock, b.strand().0);
        let mate = b.mate.take().map(|m| m.who).filter(|&m| self.people[m].doing == Doing::Boating);
        // Found before anybody changes their door.
        let mut stays: Vec<(usize, Option<usize>)> = Vec::new();
        if let Some(m) = mate.filter(|&m| self.people[m].guest.is_none()) {
            let host = if b.abroad { self.host_over(m, landing) } else { self.friend_over(&self.people[m]).or(Some(who)) };
            stays.push((m, host));
        }
        let calls_on = self.host_over(who, landing).filter(|_| b.abroad);
        for i in [Some(who), mate].into_iter().flatten() {
            self.people[i].disembark();
            self.people[i].go_back();
            self.boats.note(i, clock);
        }
        stays.extend(calls_on.map(|host| (who, Some(host))));
        for (i, host) in stays {
            let Some(q) = host.map(|h| &self.people[h]) else { continue };
            // A host may be a guest somewhere themselves, but their bed is their own.
            let (door, house) = q.guest.map_or((q.door, q.house), |g| (g.door(), q.lives_at()));
            self.people[i].stay_with(door, house, clock);
        }
        let world = self.world.clone();
        for i in [Some(who), mate].into_iter().flatten() {
            let at = self.people[i].pos;
            news::told(&mut self.people, &world, i, Deed::Crossed, at, clock);
        }
        if !b.abroad {
            (b.over, b.crossed) = (false, clock);
            return;
        }
        if let Some(c) = &mut b.crew {
            c.leg = Leg::Visiting(clock);
        }
        if let Some(host) = calls_on {
            // At the door first, for manners. After that it is their door as well.
            let at = self.people[who].pos;
            self.go_calling(who, host, News { who, deed: Deed::Crossed, at, when: clock });
        }
    }

    /// Whoever brought it over: is it time they went?
    pub(crate) fn think_of_home(&mut self, k: usize, minute: f32) {
        let b = &self.boats.all[k];
        let Some(c) = b.crew else { return };
        let Leg::Visiting(since) = c.leg else { return };
        let p = &self.people[c.who];
        let free = idle(p) && matches!(p.doing, Doing::Indoors | Doing::Walking) && !self.engaged(c.who);
        if free && self.clock - since > VISIT && fit(self, b.strand().0, minute, RETURNS) {
            self.take_boat(k, c.who);
            self.offer_seat(k, c.who);
        }
    }
}

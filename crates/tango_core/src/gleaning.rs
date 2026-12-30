// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Going down to the shore to see what there is. Somebody who wants firewood, for
//! their own pile (`woodpiles.rs`) or the evening fire (`hearth.rs`), goes where
//! they know there is some (`people/finds.rs`). Knowing of none, they look along
//! one beach after another. The first length they set eyes on, anywhere on the way,
//! is the one they take. If what they came for has gone they look about, shrug
//! and try somewhere else. Nobody looks twice between one high water and the next.

use crate::cargo::ItemKind;
use crate::errand::Errand;
use crate::game::Game;
use crate::people::finds::{self, Want};
use crate::people::{Act, Doing, Put, Resident, Spot, heading_to};
use crate::world::World;
use glam::{Vec2, Vec3, Vec3Swizzles};

/// Seconds between one look about and the next.
const GLANCE: f32 = 0.5;
/// How long somebody stands and looks along a beach, s.
const LOOKING: f32 = 5.0;
/// How many places anybody tries before they go home without, and how far it is
/// worth going on for the next, m.
const TRIES: u32 = 5;
const ON: f32 = 110.0;
/// Seconds before anybody who cannot get to a place gives up on it.
const LOST: f32 = 300.0;
/// By now they are on the way home, minutes of the day.
const LATE: f32 = 1110.0;

/// Who the wood is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum For {
    /// The pile in this yard.
    Pile(usize),
    Fire,
}

/// Somebody out looking.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Search {
    pub who: usize,
    pub to: For,
    /// Which stretch of shore they are making for, if not something they know of.
    pub beach: Option<usize>,
    tries: u32,
    /// Seconds on the way there, and stood there.
    walked: f32,
    stood: f32,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Gleaning {
    pub out: Vec<Search>,
    glance: f32,
}

impl Gleaning {
    pub fn busy(&self, who: usize) -> bool {
        self.out.iter().any(|s| s.who == who)
    }

    pub fn count(&self, to: For) -> usize {
        self.out.iter().filter(|s| s.to == to).count()
    }
}

/// Somewhere to stand by this, and which way it is from there.
fn beside(p: &Resident, world: &World, at: Vec2) -> Option<Spot> {
    let home = (p.at() - at).normalize_or(Vec2::NEG_Y);
    let round = [0.0, 0.7, -0.7, 1.4, -1.4, 2.4, -2.4].map(|a: f32| at + Vec2::from_angle(a).rotate(home) * 1.6);
    let stand = round.into_iter().find(|s| p.can_stand(world, *s) && world.dry(s.x, s.y))?;
    Some(Spot { at: stand, face: heading_to(at - stand), act: Act::Look })
}

impl Game {
    /// Whether this is a length of wood anybody could pick up and walk off with.
    fn lies_free(&self, i: usize) -> bool {
        let it = &self.items[i];
        it.kind == ItemKind::Driftwood
            && !it.carried
            && it.asleep
            && it.pos.y > self.world.tide()
            && !self.on_trailer(i)
            && !self.on_rover(i)
            // What is by the evening fire is everybody's, and stays there.
            && self.hearth.site.as_ref().is_none_or(|s| s.rim.distance(it.pos) > 15.0)
    }

    /// Where this person would go for wood from `from`: to what they know
    /// of, or else a beach they have not looked along since the sea was last up it.
    fn somewhere(&self, who: usize, from: Vec2, far: f32) -> Option<(Spot, Option<usize>)> {
        let p = &self.people[who];
        let gap = |at: Vec3| at.xz().distance(from);
        let mut known: Vec<Vec3> = p.finds.there().map(|s| s.at).filter(|&at| gap(at) < far).collect();
        known.sort_by(|a, b| gap(*a).total_cmp(&gap(*b)));
        if let Some(spot) = known.into_iter().find_map(|at| beside(p, &self.world, at.xz())) {
            return Some((spot, None));
        }
        let tide = crate::tide::high_waters(self.clock);
        let strand = &self.hearth.site.as_ref()?.strand;
        let mut fresh: Vec<usize> = (0..strand.len()).filter(|&b| gap(strand[b].0) < far && !p.finds.has_looked(b, tide)).collect();
        fresh.sort_by(|&a, &b| gap(strand[a].0).total_cmp(&gap(strand[b].0)));
        fresh.into_iter().find_map(|b| Some((beside(p, &self.world, strand[b].0.xz())?, Some(b))))
    }

    /// Off they go to look for some, if they can think of anywhere to look
    /// within `far` of home.
    pub(crate) fn go_gleaning(&mut self, who: usize, to: For, far: f32) -> bool {
        let Some((spot, beach)) = self.somewhere(who, self.people[who].door, far) else { return false };
        self.people[who].drawn = Some(spot);
        self.gleaning.out.push(Search { who, to, beach, tries: 1, walked: 0.0, stood: 0.0 });
        true
    }

    /// Where a length for this goes, while there is any call for one.
    fn wanted_for(&self, to: For) -> Option<Put> {
        match to {
            For::Pile(k) => self.woodpiles.short(k).then(|| self.woodpiles.yards[k].onto),
            For::Fire => self.fire_wants(),
        }
    }

    /// Ten times a second, with the fires.
    pub(crate) fn step_gleaning(&mut self, minute: f32, dt: f32) {
        self.gleaning.glance += dt;
        if self.gleaning.glance < GLANCE {
            return;
        }
        let dt = std::mem::take(&mut self.gleaning.glance);
        let lying: Vec<(usize, Vec3)> = (0..self.items.len()).filter(|&i| self.lies_free(i)).map(|i| (i, self.items[i].pos)).collect();
        finds::look_about(&mut self.people, &self.world, &lying, self.clock);
        let mut out = std::mem::take(&mut self.gleaning.out);
        out.retain_mut(|s| self.search(s, minute, dt));
        self.gleaning.out = out;
        for i in 0..self.people.len() {
            let p = &self.people[i];
            self.people[i].finds.want = match p.house.and_then(|h| self.woodpiles.of(h)) {
                _ if self.gleaning.busy(i) => Want::Now,
                // Whoever has some on the way home is all right.
                _ if p.young || p.after().is_some() => Want::None,
                Some(k) if self.woodpiles.piles[k].wood <= 0.0 => Want::Now,
                Some(k) if self.woodpiles.short(k) => Want::Soon,
                _ => Want::None,
            };
        }
    }

    /// One look at how they are getting on. Whether they go on with it.
    fn search(&mut self, s: &mut Search, minute: f32, dt: f32) -> bool {
        let p = &self.people[s.who];
        let looking = p.drawn.is_some_and(|d| d.act == Act::Look);
        let put = self.wanted_for(s.to);
        // Wet, late, seen to by somebody else, or something has come up.
        let other = self.woodpiles.errands.busy(s.who) || self.hearth.errands.busy(s.who);
        let Some(put) = put.filter(|_| looking && !other && !p.sheltering && minute < LATE) else {
            if looking {
                self.people[s.who].drawn = None;
            }
            return false;
        };
        // On the ground after a tumble, or stopped for a word: it can wait.
        if p.talk.is_some_and(|t| !t.passing()) || !matches!(p.doing, Doing::Walking | Doing::At(Act::Look)) {
            return true;
        }
        if let Some(item) = self.in_sight(s.who) {
            self.people[s.who].drawn = None;
            let errand = Errand::new(s.who, item, put, true);
            match s.to {
                For::Pile(_) => self.woodpiles.errands.all.push(errand),
                For::Fire => self.hearth.errands.all.push(errand),
            }
            return false;
        }
        if p.doing == Doing::At(Act::Look) {
            s.stood += dt;
        } else {
            s.walked += dt;
        }
        // Somebody has told them of some since they set out for this beach.
        let told = s.beach.is_some() && p.finds.there().any(|f| f.at.xz().distance(p.at()) < ON);
        if s.stood < LOOKING && s.walked < LOST && !told {
            return true;
        }
        if !told {
            self.looked_along(s);
        }
        let here = self.people[s.who].at();
        let next = if s.tries < TRIES { self.somewhere(s.who, here, ON) } else { None };
        let p = &mut self.people[s.who];
        // What they walked all this way for is not here, or nothing is anywhere.
        if !told && s.beach.is_none() || next.is_none() {
            p.shrug = 1.9;
        }
        p.drawn = next.map(|n| n.0);
        let Some((_, beach)) = next else { return false };
        (s.beach, s.walked, s.stood) = (beach, 0.0, 0.0);
        s.tries += 1;
        true
    }

    /// Everything along here has been seen now, and what could not be got to is
    /// not worth another try before the next tide.
    fn looked_along(&mut self, s: &Search) {
        let tide = crate::tide::high_waters(self.clock);
        let Some(site) = self.hearth.site.clone() else { return };
        let p = &mut self.people[s.who];
        for (b, (at, _)) in site.strand.iter().enumerate() {
            if s.beach == Some(b) || at.distance(p.pos) < finds::SIGHT * 0.8 {
                p.finds.look_along(b, tide);
            }
        }
    }

    /// The nearest length in front of them that nobody else is seeing to.
    fn in_sight(&self, who: usize) -> Option<usize> {
        let p = &self.people[who];
        let gap = |i: usize| self.items[i].pos.distance(p.pos);
        let seen = p.finds.there().filter(|s| s.when == self.clock).map(|s| s.item);
        // A driver stood over one has got to it first.
        let free = |&i: &usize| self.items[i].pos.distance(self.rover.pos) > 5.0 && !self.woodpiles.wants(i) && !self.hearth.errands.spoken(i);
        seen.filter(free).min_by(|&a, &b| gap(a).total_cmp(&gap(b)))
    }
}

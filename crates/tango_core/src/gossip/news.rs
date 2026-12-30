// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What counts as news. Plenty happens that nobody would repeat: `of` picks
//! out of the game's events the ones somebody would, and the rest is gone as
//! soon as it is over.

use crate::game::Game;
use crate::game::events::*;
use crate::roster::Remap;
use glam::{Vec2, Vec3Swizzles};
use serde::{Deserialize, Serialize};

/// Something worth repeating. The numbers are people, things and holes in walls.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Deed {
    /// The rover went over.
    Tipped,
    /// It hit something, km/h.
    Knock(f32),
    /// A load came off the rack, km/h.
    Fell(usize, f32),
    Bumped(usize),
    Floored(usize),
    Righted(usize),
    Pushed(usize),
    /// It went through a board wall: which hole.
    Broke(usize),
    /// The beachcomber built in a piece the rover had brought.
    BroughtWrack(usize),
    Dislodged,
    WhaleWhole(usize),
    BroughtWood(usize),
    /// The charger on the jetty came back on.
    Cradle,
}

/// How people take a piece of news.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Take {
    Funny,
    Good,
    Bad,
}

impl Deed {
    /// The same deed on an island that counts its lists differently, if
    /// everything it is about is still there.
    pub(super) fn moved(self, now: &Remap) -> Option<Deed> {
        let who = |p| now.people.get(p);
        let what = |i| now.items.get(i);
        Some(match self {
            Deed::Fell(i, v) => Deed::Fell(what(i)?, v),
            Deed::Bumped(p) => Deed::Bumped(who(p)?),
            Deed::Floored(p) => Deed::Floored(who(p)?),
            Deed::Righted(p) => Deed::Righted(who(p)?),
            Deed::Pushed(p) => Deed::Pushed(who(p)?),
            Deed::Broke(h) => Deed::Broke(now.holes.get(h)?),
            Deed::BroughtWrack(p) => Deed::BroughtWrack(who(p)?),
            Deed::WhaleWhole(p) => Deed::WhaleWhole(who(p)?),
            Deed::BroughtWood(p) => Deed::BroughtWood(who(p)?),
            Deed::Tipped | Deed::Knock(_) | Deed::Dislodged | Deed::Cradle => self,
        })
    }

    pub(super) fn take(&self) -> Take {
        match self {
            Deed::Tipped | Deed::Floored(_) | Deed::Broke(_) | Deed::Dislodged | Deed::Fell(..) => Take::Funny,
            Deed::Knock(_) | Deed::Bumped(_) => Take::Bad,
            _ => Take::Good,
        }
    }

    /// Whoever it happened to, or who did it.
    pub(super) fn party(&self) -> Option<usize> {
        match *self {
            Deed::Floored(p)
            | Deed::Bumped(p)
            | Deed::Righted(p)
            | Deed::Pushed(p)
            | Deed::BroughtWrack(p)
            | Deed::WhaleWhole(p)
            | Deed::BroughtWood(p) => Some(p),
            _ => None,
        }
    }

    /// Whether the rover is what it is about, so that one standing by gets a look.
    pub(super) fn about_rover(&self) -> bool {
        !matches!(self, Deed::Cradle | Deed::WhaleWhole(_))
    }
}

/// What somebody would say had happened, if it is worth saying, and where.
pub(super) fn of(game: &Game, event: Event) -> Option<(Deed, Vec2)> {
    let rover = game.rover.pos.xz();
    let person = |p: usize| game.people[p].pos.xz();
    let thing = |i: usize| game.items[i].pos.xz();
    Some(match event {
        Event::Motion(MotionEvent::Knock(v)) if v * 3.6 > 14.0 => (Deed::Knock(v * 3.6), rover),
        Event::People(PeopleEvent::Bumped(p)) => (Deed::Bumped(p), person(p)),
        Event::People(PeopleEvent::Floored(p)) => (Deed::Floored(p), person(p)),
        Event::People(PeopleEvent::Righted(p)) => (Deed::Righted(p), rover),
        Event::People(PeopleEvent::Pushed(p)) => (Deed::Pushed(p), rover),
        Event::Wall(WallEvent::Broke(h)) => (Deed::Broke(h), game.holes[h].foot(&game.world).xz()),
        Event::Drift(DriftEvent::Placed(p, i, true)) => (Deed::BroughtWrack(p), thing(i)),
        Event::Drift(DriftEvent::Dislodged(i)) => (Deed::Dislodged, thing(i)),
        Event::Drift(DriftEvent::Whole(p)) => (Deed::WhaleWhole(p), game.people[p].at()),
        Event::Hearth(HearthEvent::Warmed(p, house)) => (Deed::BroughtWood(p), game.world.obstacles.get(house)?.centre.xz()),
        Event::Service(ServiceEvent::JettyPower(true)) => (Deed::Cradle, crate::island::JETTY_CRADLE),
        _ => return None,
    })
}

impl Game {
    /// Something done between simulation steps.
    pub(crate) fn record(&mut self, event: Event) {
        let start = self.events.len();
        self.events.push(event);
        self.note_since(start);
    }

    /// Put what has happened since `start` into the heads of whoever saw it.
    /// Only use a cursor within one action or step: the display drains the
    /// events between any two.
    pub(crate) fn note_since(&mut self, start: usize) {
        for i in start..self.events.len() {
            if let Some((deed, at)) = of(self, self.events[i]) {
                self.witness(at, deed);
            }
        }
    }

    /// See what is riding on the rack, and what no longer is. `quietly` only
    /// takes note (a new game, a load, a rover set down by hand).
    pub(crate) fn take_stock(&mut self, quietly: bool) {
        let was = std::mem::take(&mut self.gossip.riding);
        let held = self.arm.held.map(|h| h.item);
        let riding = |i: usize| {
            let it = &self.items[i];
            // A bounce on a rough road is not a fall.
            let over = || was.contains(&i) && self.rover.spec.over_lid(self.rover.rot.inverse() * (it.pos - self.rover.pos));
            held != Some(i) && !it.carried && (self.aboard(i) || over())
        };
        let now: Vec<usize> = (0..self.items.len()).filter(|&i| riding(i)).collect();
        let kmh = self.rover.vel.length() * 3.6;
        for i in was.into_iter().filter(|i| !quietly && kmh > 4.0 && !now.contains(i) && held != Some(*i)) {
            if !self.items[i].carried {
                self.witness(self.items[i].pos.xz(), Deed::Fell(i, kmh));
            }
        }
        self.gossip.riding = now;
    }
}

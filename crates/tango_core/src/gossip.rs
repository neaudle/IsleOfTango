// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What people talk about. `people::company` has two of them stop for a
//! word; this gives them something to say, and all of it is so. News is
//! known to whoever was out of doors and near enough to see it happen, and
//! goes on from there one conversation at a time. The rest is what anybody
//! would bring up: a load nobody has carried, a parcel that has not come,
//! the weather on its way, somewhere worth the walk.
//!
//! A subject lasts four turns: it is brought up, answered, gone into, and
//! let go. On the third they look round at whatever it is about, and an arm
//! goes out to it. A rover standing by takes in what it hears. How it all
//! reads, in pictures and in words, is in `gossip/lines.rs`.

mod lines;
mod tale;

pub use lines::Aside;
pub use tale::{CARRIES, Telling};
use crate::game::events::ExplorationEvent::Overheard;
use crate::game::{DAY, Event, Game};
use crate::ledger::{Deed, Entry};
use crate::people::{Stage, Talk};
use crate::roster::Remap;
use crate::weather;
use crate::world::PlaceKind;
use glam::{Vec2, Vec3, Vec3Swizzles};
use serde::{Deserialize, Serialize};

/// How near somebody out of doors has to be to see a thing happen, m.
const WITNESS: f32 = 45.0;
/// A rock coming down off a bank is heard a good deal further off.
const RUMBLE: f32 = 300.0;
/// How near the rover has to stand to make out the words, m.
pub const EARSHOT: f32 = 8.0;
/// How long a story goes round before it is old, island seconds.
const STALE: f64 = 2.5 * DAY;
/// The most stories going about at once.
const STORIES: usize = 24;
/// How many subjects back anybody minds repeating.
const LATELY: usize = 40;
/// Two things this near are at the same place, m.
const BESIDE: f32 = 60.0;

/// Something that happened, and who has heard.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct News {
    pub entry: Entry,
    /// Everybody who knows, and who told them. Nobody did if they saw it.
    pub knows: Vec<(usize, Option<usize>)>,
}

impl News {
    pub(crate) fn moved(self, now: &Remap) -> Option<News> {
        let deed = self.entry.deed.moved(now)?;
        let knows: Vec<_> = self.knows.into_iter().filter_map(|(who, from)| Some((now.people.get(who)?, from.and_then(|f| now.people.get(f))))).collect();
        (!knows.is_empty()).then_some(News { entry: Entry { deed, ..self.entry }, knows })
    }

    pub fn known_to(&self, who: usize) -> bool {
        self.knows.iter().any(|(k, _)| *k == who)
    }
}

#[derive(Clone, Default, Debug)]
pub struct Gossip {
    pub news: Vec<News>,
    /// Who has talked about what lately, the newest last.
    pub(crate) lately: Vec<(usize, Topic)>,
    /// What has been told to a whole room and by whom, the newest last, and
    /// when somebody last got up to.
    pub(crate) told: Vec<(usize, Telling)>,
    pub(crate) round: u64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Topic {
    News(Entry),
    /// Somewhere worth going.
    Place(usize),
    /// Something lying where nobody has picked it up: which errand, near which place.
    Lost(usize, usize),
    /// Something the tide left where Edda will not get to it: which thing,
    /// near which place.
    Wrack(usize, usize),
    /// A load that is packed and waiting: which run.
    Load(usize),
    /// Something somebody is still waiting for: which errand.
    Wants(usize),
    /// Somebody nearly out of firewood: whose pile.
    Cold(usize),
    /// Rain on its way, in this many hours.
    Rain(u32),
    Fair,
}

/// How people take a piece of news.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Take {
    Funny,
    Good,
    Bad,
}

/// Whether anybody would think a thing worth repeating, and how they take it.
fn take(deed: &Deed) -> Option<Take> {
    Some(match deed {
        Deed::Tipped | Deed::Floored(_) | Deed::Broke(..) | Deed::BotBroke(..) | Deed::Dislodged(_) => Take::Funny,
        Deed::BroughtWrack(..) | Deed::WhaleWhole(_) | Deed::BroughtWood(_) | Deed::Washed(_) | Deed::BroughtTimber(_) | Deed::BuiltBridge(..) => Take::Good,
        Deed::Fell(_, v) if *v > 4.0 => Take::Funny,
        Deed::Knock(v) if *v > 14.0 => Take::Bad,
        Deed::Flooded | Deed::Bumped(_) | Deed::StoneFell(_) | Deed::SpringStopped => Take::Bad,
        Deed::SpringFreed | Deed::Righted(_) | Deed::SetUp(_) | Deed::Pushed(_) | Deed::Charged(_) | Deed::Finished(_) | Deed::Launched(_) | Deed::Supplied(..) | Deed::Herded(_) | Deed::StoneCleared(_) | Deed::Cradle(true) => Take::Good,
        _ => return None,
    })
}

/// Whoever a thing happened to, or who did it.
fn party(game: &Game, deed: &Deed) -> Option<usize> {
    match *deed {
        Deed::Floored(p) | Deed::Bumped(p) | Deed::Righted(p) | Deed::SetUp(p) | Deed::Pushed(p) | Deed::Charged(p) | Deed::Launched(p) | Deed::Supplied(p, _) | Deed::BroughtWrack(p, _) | Deed::WhaleWhole(p) | Deed::BroughtWood(p) | Deed::Washed(p) | Deed::BroughtTimber(p) | Deed::BuiltBridge(p, _) => Some(p),
        Deed::Finished(e) => game.errands.get(e).map(|e| e.who),
        _ => None,
    }
}

/// Whether it was the rover's doing, and does it credit.
fn credit(deed: &Deed) -> bool {
    matches!(deed, Deed::Supplied(..) | Deed::BroughtWood(_) | Deed::Washed(_) | Deed::BroughtTimber(_) | Deed::BroughtWrack(..) | Deed::Finished(_) | Deed::Herded(_) | Deed::StoneCleared(_) | Deed::SpringFreed | Deed::Cradle(true))
}

/// Whether the rover is what it is about, so that one standing by gets a look.
fn about_rover(deed: &Deed) -> bool {
    !matches!(deed, Deed::BotBroke(..) | Deed::SetUp(_) | Deed::Finished(_) | Deed::Launched(_) | Deed::StoneFell(_) | Deed::Cradle(_) | Deed::WhaleWhole(_) | Deed::BuiltBridge(..))
}

fn same_kind<T>(a: &T, b: &T) -> bool {
    std::mem::discriminant(a) == std::mem::discriminant(b)
}

/// The same draw for the same two, the same subject and the same hour.
fn draw(a: usize, b: usize, clock: f64, salt: u32) -> f32 {
    let mut n = (a as u32).wrapping_mul(374_761_393) ^ (b as u32).wrapping_mul(668_265_263) ^ ((clock / 60.0) as u32).wrapping_mul(2_246_822_519) ^ salt.wrapping_mul(3_266_489_917);
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0xffff) as f32 / 65536.0
}

/// Which island a spot is on.
fn east(at: Vec2) -> bool {
    at.x > 4500.0
}

impl Game {
    /// Something just happened here. Whoever saw it has a story.
    pub(crate) fn witness(&mut self, at: Vec2, deed: Deed) {
        if take(&deed).is_none() {
            return;
        }
        let range = if matches!(deed, Deed::StoneFell(_)) { RUMBLE } else { WITNESS };
        let party = party(self, &deed);
        let saw = |i: &usize| party == Some(*i) || (self.people[*i].outdoors() && self.people[*i].at().distance(at) < range);
        let knows: Vec<_> = (0..self.people.len()).filter(saw).map(|i| (i, None)).collect();
        if knows.is_empty() {
            return;
        }
        for &(who, _) in &knows {
            self.hears_well_of_it(who, &deed);
        }
        let entry = Entry { t: self.clock, at: at.to_array(), deed };
        let news =&mut self.gossip.news;
        // The same thing again within the hour is one story, told as it last went.
        let same = |n: &News| same_kind(&n.entry.deed, &deed) && entry.t - n.entry.t < 3600.0 && Vec2::from(n.entry.at).distance(at) < BESIDE;
        if let Some(old) = news.iter_mut().find(|n| same(n)) {
            old.entry = entry;
            for k in knows {
                if !old.known_to(k.0) {
                    old.knows.push(k);
                }
            }
            return;
        }
        if news.len() >= STORIES {
            news.remove(0);
        }
        news.push(News { entry, knows });
    }

    /// A good turn, to them or to a neighbour, counts for something with
    /// somebody who has a grudge against the rover.
    fn hears_well_of_it(&mut self, who: usize, deed: &Deed) {
        if !credit(deed) {
            return;
        }
        let theirs = party(self, deed) == Some(who);
        let Some(p) = self.people.get_mut(who) else { return };
        let over_it = if theirs { p.make_up() } else { p.think_better() };
        if over_it {
            let at = p.at();
            self.ledger.write(self.clock, at, Deed::MadeUp(who));
        }
    }

    /// Find a subject for everybody who is stuck for one, pass on what is
    /// being told, and let the rover hear what is said beside it.
    pub(crate) fn step_gossip(&mut self) {
        self.step_tales();
        for i in 0..self.people.len() {
            let Some(talk) = self.people[i].talk.filter(|t| !t.passing) else { continue };
            let k = talk.with;
            if k >= self.people.len() {
                continue;
            }
            let Some(topic) = talk.topic() else {
                if talk.room() {
                    self.bring_up(i, k, &talk);
                }
                continue;
            };
            // Said, and taken in.
            if talk.opened() && talk.beat() > 0 {
                self.tell(i, k, topic);
            }
            let look = if talk.beat() == 2 { self.turned_to(i, k, &talk, topic) } else { None };
            if let Some(t) = &mut self.people[i].talk {
                t.look = look;
            }
        }
    }

    fn bring_up(&mut self, i: usize, k: usize, talk: &Talk) {
        let shared = self.people[k].talk.filter(|t| t.with == i && t.round() == talk.round()).and_then(|t| t.topic());
        let Some(topic) = shared.or_else(|| self.subject(i, k, talk)) else { return };
        if shared.is_none() {
            let lately = &mut self.gossip.lately;
            if lately.len() + 2 > LATELY {
                lately.drain(..2);
            }
            lately.extend([(i, topic), (k, topic)]);
        }
        if let Some(t) = &mut self.people[i].talk {
            t.topic = Some((t.round(), topic));
            if let Topic::News(e) = &topic {
                t.funny = take(&e.deed) == Some(Take::Funny);
            }
        }
    }

    fn tell(&mut self, i: usize, k: usize, topic: Topic) {
        if let Topic::News(entry) = topic
            && let Some(n) = self.gossip.news.iter_mut().find(|n| n.entry == entry)
            && !n.known_to(k)
        {
            n.knows.push((k, Some(i)));
        }
        let by = self.people[i].pos.distance(self.rover.pos) < EARSHOT && !self.rover.flooded;
        if let Topic::Place(j) | Topic::Lost(_, j) | Topic::Wrack(_, j) = topic
            && by
            && !self.heard[j]
            && self.found[j].is_none()
        {
            self.heard[j] = true;
            for who in [i, k] {
                if let Some(t) = &mut self.people[who].talk {
                    t.noted = Some(t.round());
                }
            }
            self.events.push(Event::Exploration(Overheard(i, j)));
        }
    }

    /// What this one would bring up with that one.
    fn subject(&self, i: usize, k: usize, talk: &Talk) -> Option<Topic> {
        let (s, l) = if talk.opened() { (i, k) } else { (k, i) };
        let here = self.people[s].at();
        let side = |at: Vec2| east(at) == east(here);
        let mut all: Vec<(f32, Topic)> = Vec::new();
        for n in &self.gossip.news {
            let age = self.clock - n.entry.t;
            if !n.known_to(s) || age > STALE || !self.still_so(&n.entry) {
                continue;
            }
            let fresh = 1.0 - (age / STALE) as f32;
            all.push((if n.known_to(l) { 1.5 } else { 9.0 } * fresh, Topic::News(n.entry)));
        }
        let places = &self.world.places;
        let beside = |at: Vec2| (0..places.len()).filter(|&j| places[j].pos.distance(at) < places[j].radius + BESIDE).min_by(|&a, &b| places[a].pos.distance(at).total_cmp(&places[b].pos.distance(at)));
        for item in crate::drift::unclaimed(self) {
            let at = self.items[item].pos.xz();
            if let Some(j) = beside(at).filter(|_| side(at)) {
                all.push((0.6, Topic::Wrack(item, j)));
            }
        }
        for (e, errand) in self.errands.iter().enumerate().filter(|(_, e)| e.stage == Stage::Waiting) {
            let at = self.items[errand.item].pos.xz();
            if errand.find {
                // Somebody has seen it lying there and left it.
                if let Some(j) = beside(at).filter(|_| !errand.known && side(at) && !self.aboard(errand.item)) {
                    all.push((0.9, Topic::Lost(e, j)));
                }
            } else if errand.who == s {
                all.push((3.0, Topic::Wants(e)));
            } else if errand.who != l && side(self.people[errand.who].door) {
                all.push((0.7, Topic::Wants(e)));
            }
        }
        for (r, run) in self.runs.all.iter().enumerate().filter(|(_, r)| r.packed) {
            let (from, to) = (run.route.from, run.route.to);
            if s == to || s == from {
                all.push((2.5, Topic::Load(r)));
            } else if side(run.route.out.at.xz()) || side(run.route.into.at.xz()) {
                all.push((0.8, Topic::Load(r)));
            }
        }
        for pile in (0..self.hearths.piles.len()).filter(|&k| side(self.hearths.piles[k].at) && self.short_of_wood(k)) {
            // Their own trouble first, and then a neighbour's.
            let [own, yours] = [s, l].map(|w| self.people[w].house == Some(self.hearths.piles[pile].house));
            all.push((if own { 2.5 } else if yours { 1.5 } else { 0.5 }, Topic::Cold(pile)));
        }
        for (j, place) in self.world.places.iter().enumerate() {
            // What somebody keeps to themselves is theirs to show.
            let secret = self.sights.iter().any(|s| s.place == j);
            // Nor is the village they live in an outing.
            let outing = if matches!(place.kind, PlaceKind::Depot | PlaceKind::Village) { 800.0 } else { 150.0 };
            if secret || !side(place.pos) || !(outing..3500.0).contains(&place.pos.distance(here)) {
                continue;
            }
            let fresh = self.found[j].is_none() && !self.heard[j];
            all.push((if fresh { 0.6 } else { 0.1 }, Topic::Place(j)));
        }
        let height = self.world.height(here.x, here.y).max(0.0);
        let wet = |hours: u32| self.weather.at(self.clock + hours as f64 * 3600.0, here, height).rain > weather::SHELTER;
        if !wet(0) {
            all.push(match (1..=3).find(|&h| wet(h)) {
                Some(h) => (2.0, Topic::Rain(h)),
                None => (0.5, Topic::Fair),
            });
        }
        // Nobody goes over the same thing twice in an afternoon.
        let sky = |t: &Topic| matches!(t, Topic::Rain(_) | Topic::Fair);
        let said = |t: &Topic| self.gossip.lately.iter().any(|(who, old)| (*who == s || *who == l) && (old == t || (sky(old) && sky(t))));
        for (w, t) in &mut all {
            if said(t) {
                *w *= 0.03;
            }
        }
        // Nor does the whole village say the one thing at once.
        for (w, t) in &mut all {
            if !matches!(t, Topic::News(_)) && self.gossip.lately.iter().any(|(_, old)| old == t) {
                *w *= 0.2;
            }
        }
        let total: f32 = all.iter().map(|(w, _)| w).sum();
        let mut left = draw(s, l, self.clock, talk.round()) * total;
        for (w, t) in &all {
            left -= w;
            if left <= 0.0 {
                return Some(*t);
            }
        }
        all.last().map(|(_, t)| *t)
    }

    /// A rock that has been moved is no longer worth a warning.
    fn still_so(&self, entry: &Entry) -> bool {
        match entry.deed {
            Deed::StoneFell(i) => self.items.get(i).is_some_and(|it| it.pos.xz().distance(Vec2::from(entry.at)) < 4.0),
            _ => true,
        }
    }

    /// What they turn to look at when they go into it, if whoever is telling
    /// it can point that way from where they are.
    fn turned_to(&self, i: usize, k: usize, talk: &Talk, topic: Topic) -> Option<Vec3> {
        let teller = &self.people[if talk.opened() { i } else { k }];
        let ground = |at: Vec2| Vec3::new(at.x, self.world.height(at.x, at.y).max(0.0) + 1.0, at.y);
        let here = teller.at();
        let by = |at: Vec2| (here.distance(at) < BESIDE).then(|| ground(at));
        let rover = Some(self.rover.pos + Vec3::Y * 0.15).filter(|at| at.distance(teller.pos) < 14.0);
        let lies = |item: usize| if self.aboard(item) { rover } else { by(self.items[item].pos.xz()) };
        let at = match topic {
            Topic::News(e) if about_rover(&e.deed) && rover.is_some() => rover,
            Topic::News(e) => by(e.at.into()),
            Topic::Place(j) | Topic::Lost(_, j) | Topic::Wrack(_, j) => Some(ground(self.world.places[j].pos)),
            Topic::Load(r) => lies(self.runs.all[r].item),
            Topic::Wants(e) => lies(self.errands[e].item),
            Topic::Cold(p) => by(self.hearths.piles[p].at),
            // Weather comes from upwind.
            Topic::Rain(_) => Some(teller.pos + Vec3::new(-weather::DRIFT.x, 0.15, -weather::DRIFT.y) * 900.0),
            Topic::Fair => None,
        }?;
        // Nobody on a bench points through the back of it.
        let to = (at.xz() - here).normalize_or_zero();
        (teller.seat < 0.1 || to.dot(teller.forward().xz()) > -0.1).then_some(at)
    }
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What has happened to people, houses and cargo, for whoever looks closely
//! at one. It is written down as it happens. Nothing on the island reads it back:
//! what people know of one another is `people::news`.
//!
//! Cargo keeps its origins and changes of hands. A reused slot starts fresh.
//!
//! This log omits events before the island was opened and unobserved events.
//!
//! `step_pasts` records news about people; `at_house` records events at houses.

use crate::cargo::ItemKind;
use crate::game::Game;
use crate::game::save::since::{Moves, legible, legible_each};
use crate::people::Doing;
use crate::people::news::Deed;
use glam::{Vec2, Vec3Swizzles};
use std::collections::BTreeMap;

/// As much as is remembered of any one of them.
const MOST: usize = 9;
/// Carried less far than this they have not been anywhere, m.
const SHIFTED: f32 = 4.0;
/// The same thing done over and over is one thing, island seconds.
const AGAIN: f64 = 3.0 * 3600.0;
/// As near as this to somewhere with a name is there, m.
const THERE: f32 = 260.0;
/// As near as this to a house is outside it, m.
const OUTSIDE: f32 = 16.0;

/// Whose doing it was.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Hand {
    Rover,
    Person(usize),
    Wind,
    Nobody,
}

#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Event {
    /// A board off the wall, and one put up (`siding.rs`).
    Broken,
    Mended,
    /// Another board on the bottom of their boat (`boats.rs`).
    Planked,
    /// An engine on the back of the boat.
    Engine,
    /// Another piece on something they are making (`makings.rs`).
    Made,
    /// Their lamb back with the others, all of them in the fold, and all of them shorn (`flock.rs`).
    Found,
    Folded,
    Shorn,
    /// Taken in.
    TakenIn { kind: ItemKind },
    /// A neighbour round for supper, and how many more came (`supper.rs`).
    CameRound { more: usize },
    /// Something somebody did, or had done to them.
    Did(Deed),
    WashedUp,
    Caught,
    Carried { from: Vec2, metres: f32 },
    /// Went on the rover's trailer.
    Rode { from: Vec2, metres: f32 },
}

/// One thing that happened.
#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Past {
    pub by: Hand,
    pub event: Event,
    pub at: Vec2,
    /// Island seconds.
    pub when: f64,
}

impl Past {
    /// Whether the rover had to do with it.
    pub fn rover(&self) -> bool {
        self.by == Hand::Rover
            || matches!(self.event, Event::Did(Deed::Knocked | Deed::Broken | Deed::Helped | Deed::Rescued | Deed::Flew | Deed::Flopped))
    }
}

/// A lift they are having: since where, where it has got to and how far that was.
#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
struct Lift {
    from: Vec2,
    at: Vec2,
    metres: f32,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
struct Life {
    #[serde(deserialize_with = "legible")]
    log: Vec<Past>,
    /// The last of their own news that is in it.
    upto: f64,
    lift: Option<Lift>,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Pasts {
    people: Vec<Life>,
    #[serde(deserialize_with = "legible_each")]
    houses: BTreeMap<usize, Vec<Past>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", deserialize_with = "legible_each")]
    cargo: BTreeMap<usize, Vec<Past>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    underway: BTreeMap<usize, Past>,
}

/// Write it down, or add it to the last line if it is more of the same.
fn note(log: &mut Vec<Past>, p: Past) {
    if let Some(last) = log.last_mut().filter(|l| l.by == p.by && l.event == p.event && p.when - l.when < AGAIN) {
        (last.at, last.when) = (p.at, p.when);
        return;
    }
    log.push(p);
    if log.len() > MOST {
        // What the rover did is kept for as long as may be.
        let old = (0..MOST).find(|&k| !log[k].rover()).unwrap_or(0);
        log.remove(old);
    }
}

impl Pasts {
    /// Oldest first.
    pub fn of_person(&self, who: usize) -> &[Past] {
        self.people.get(who).map_or(&[], |life| &life.log)
    }

    pub fn of_house(&self, house: usize) -> &[Past] {
        self.houses.get(&house).map_or(&[], |log| log)
    }

    /// Oldest first, including the trip in progress once it has gone somewhere.
    pub fn of_item(&self, item: usize) -> impl DoubleEndedIterator<Item = &Past> {
        self.cargo.get(&item).into_iter().flatten()
            .chain(self.underway.get(&item).filter(|p| travelled(p)))
    }

    pub(crate) fn origin(&mut self, item: usize, past: Past) {
        self.underway.remove(&item);
        self.cargo.insert(item, vec![past]);
    }

    fn finish_trip(&mut self, item: usize, trip: Past) {
        if travelled(&trip) {
            note(self.cargo.entry(item).or_default(), trip);
        }
    }

    /// To the people and houses there are since the game changed. What was done by
    /// somebody who is no longer here goes with them.
    pub(crate) fn follow(&mut self, to: &Moves, people: usize) {
        let kept = |log: Vec<Past>| -> Vec<Past> {
            let by = |hand| match hand {
                Hand::Person(who) => to.person(who).map(Hand::Person),
                other => Some(other),
            };
            log.into_iter().filter_map(|p| Some(Past { by: by(p.by)?, ..p })).collect()
        };
        let was = std::mem::take(&mut self.people);
        self.people.resize_with(people, Default::default);
        for (who, life) in was.into_iter().enumerate() {
            if let Some(now) = to.person(who) {
                self.people[now] = Life { log: kept(life.log), upto: life.upto, lift: None };
            }
        }
        // On migration people put things down. Keep the distance already covered.
        for (i, trip) in std::mem::take(&mut self.underway) {
            self.finish_trip(i, trip);
        }
        self.cargo = std::mem::take(&mut self.cargo).into_iter()
            .filter_map(|(i, log)| Some((to.item(i)?, kept(log)))).collect();
        let was = std::mem::take(&mut self.houses);
        self.houses = was.into_iter().filter_map(|(house, log)| Some((to.house(house)?, kept(log)))).collect();
    }
}

fn travelled(p: &Past) -> bool {
    matches!(p.event, Event::Carried { metres, .. } if metres >= SHIFTED)
}

impl Game {
    fn cargo_trips(&mut self) {
        let mut trips = std::mem::take(&mut self.pasts.underway);
        // Close the previous leg first, even for a direct handoff from the rack.
        trips.retain(|&i, trip| {
            let still = match trip.by {
                Hand::Rover => self.aboard(i),
                Hand::Person(who) => self.people.get(who).is_some_and(|p| {
                    p.carrying == Some(i) || p.brolly.is_some_and(|b| b.item == i)
                }),
                _ => false,
            };
            if !still {
                self.pasts.finish_trip(i, *trip);
            }
            still
        });
        let mut carry = |i: usize, by: Hand| {
            let at = self.items[i].pos.xz();
            let trip = trips.entry(i).or_insert(Past {
                by, at, when: self.clock, event: Event::Carried { from: at, metres: 0.0 },
            });
            // Follow bends and trips back home without counting every rattle of the rack.
            let step = at.distance(trip.at);
            if step >= 0.5 && let Event::Carried { metres, .. } = &mut trip.event {
                *metres += step;
                trip.at = at;
            }
            trip.when = self.clock;
        };
        for (i, _) in self.items.iter().enumerate().filter(|(i, _)| self.aboard(*i)) {
            carry(i, Hand::Rover);
        }
        for (who, person) in self.people.iter().enumerate() {
            for i in person.carrying.into_iter().chain(person.brolly.map(|b| b.item)) {
                carry(i, Hand::Person(who));
            }
        }
        self.pasts.underway = trips;
    }

    /// Something has happened at this house.
    pub fn at_house(&mut self, house: usize, by: Hand, event: Event) {
        self.record_house(house, by, event);
        self.owe_a_word(house, by, event);
    }

    /// Keep the history even when the rover had no part in the work.
    pub(crate) fn record_house(&mut self, house: usize, by: Hand, event: Event) {
        let past = Past { by, event, at: self.world.obstacles[house].centre.xz(), when: self.clock };
        note(self.pasts.houses.entry(house).or_default(), past);
    }

    /// This has been brought in at a house.
    pub(crate) fn taken_in(&mut self, item: usize, house: usize, by: Hand) {
        let event = Event::TakenIn { kind: self.items[item].kind };
        self.at_house(house, by, event);
        self.items[item].brought = false;
    }

    /// Ten times a second, after everybody has done what they do: what has become of them since.
    pub(crate) fn step_pasts(&mut self) {
        self.cargo_trips();
        let mut lives = std::mem::take(&mut self.pasts.people);
        lives.resize_with(self.people.len(), Default::default);
        let mut thanked = Vec::new();
        for (who, (p, life)) in self.people.iter().zip(&mut lives).enumerate() {
            let me = Hand::Person(who);
            // The current log filters out delivery deeds.
            let fresh = p.news.iter().filter(|n| n.who == who && n.when > life.upto && n.deed != Deed::Brought);
            let mut fresh: Vec<_> = fresh.copied().collect();
            fresh.sort_by(|a, b| a.when.total_cmp(&b.when));
            for n in fresh {
                note(&mut life.log, Past { by: me, event: Event::Did(n.deed), at: n.at.xz(), when: n.when });
                life.upto = n.when;
                if n.deed == Deed::Helped {
                    thanked.extend(p.house.map(|house| (house, me)));
                }
            }
            if p.doing == Doing::Riding && p.lift().is_some() {
                let at = p.at();
                life.lift = Some(life.lift.map_or(Lift { from: at, at, metres: 0.0 }, |l| Lift { at, metres: l.metres + at.distance(l.at), ..l }));
            } else if let Some(l) = life.lift.take().filter(|l| l.metres >= SHIFTED) {
                let event = Event::Rode { from: l.from, metres: l.metres };
                note(&mut life.log, Past { by: Hand::Rover, event, at: l.at, when: self.clock });
            }
        }
        self.pasts.people = lives;
        // A good turn to one of them is remembered by the whole house.
        for (house, who) in thanked {
            self.at_house(house, who, Event::Did(Deed::Helped));
        }
    }

    /// What a house is called.
    pub fn house_name(&self, house: usize) -> &'static str {
        let at = self.world.obstacles[house].centre.xz();
        self.world.plots.all.iter().find(|p| p.centre.distance(at) < 0.5).map_or("", |p| p.name)
    }

    /// What this spot is called, by the names there are on the driver's own map.
    pub fn whereabouts(&self, at: Vec2) -> Whereabouts {
        let plots = self.world.plots.all.iter().filter(|p| !p.name.is_empty() && p.centre.distance(at) < OUTSIDE);
        if let Some(plot) = plots.min_by(|a, b| a.centre.distance(at).total_cmp(&b.centre.distance(at))) {
            return Whereabouts::House(plot.name);
        }
        let nearest = |learned: bool| {
            let places = self.world.places.iter().filter(|p| !learned || self.atlas.knows(p.name));
            places.min_by(|a, b| a.pos.distance(at).total_cmp(&b.pos.distance(at)))
        };
        let there = nearest(false).filter(|p| p.pos.distance(at) < THERE.max(p.radius));
        match (there, nearest(true)) {
            (Some(p), _) if self.atlas.knows(p.name) => Whereabouts::Place(p.name),
            (None, Some(p)) => Whereabouts::Beyond(p.name, at - p.pos),
            _ => Whereabouts::Unknown,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Whereabouts {
    /// By this house.
    House(&'static str),
    Place(&'static str),
    /// Out this way from the nearest place the driver has a name for, x east and y south.
    Beyond(&'static str, Vec2),
    /// By a place the driver has no name for yet.
    Unknown,
}

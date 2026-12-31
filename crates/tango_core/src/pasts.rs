// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What has happened to everybody and at every house, for whoever looks closely
//! at one. It is written down as it happens. Nothing on the island reads it back:
//! what people know of one another is `people::news`.
//!
//! Only people and houses have a past. A thing is what it is now, and nothing
//! follows it about.
//!
//! Never make anything up for it. What happened before the island was opened, or
//! where nobody could tell, is left out.
//!
//! What is news about somebody gets in by itself (`step_pasts`). Anything else that
//! happens to a house wants an `Event`, and a call to `at_house` where it happens.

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
    /// A neighbour came to the door, and somebody was in (`calls.rs`).
    Called,
    /// Another board on the bottom of their boat (`boats.rs`).
    Planked,
    /// An engine on the back of the boat.
    Engine,
    /// Another piece on something they are making (`makings.rs`).
    Made,
    /// Taken in.
    TakenIn { kind: ItemKind },
    /// Something somebody did, or had done to them.
    Did(Deed),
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
        let was = std::mem::take(&mut self.houses);
        self.houses = was.into_iter().filter_map(|(house, log)| Some((to.house(house)?, kept(log)))).collect();
    }
}

impl Game {
    /// Something has happened at this house.
    pub(crate) fn at_house(&mut self, house: usize, by: Hand, event: Event) {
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
        let mut lives = std::mem::take(&mut self.pasts.people);
        lives.resize_with(self.people.len(), Default::default);
        let mut thanked = Vec::new();
        for (who, (p, life)) in self.people.iter().zip(&mut lives).enumerate() {
            let me = Hand::Person(who);
            // Fetching and carrying is not worth remembering.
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

//! Presentation of the simulation's place and individual-object memories.
use std::collections::BTreeMap;

use sim_core::{Content, Id, Minute, Place, Sim};

use super::{Entry, Target, clock};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PlaceAccount {
    pub nickname: Option<String>,
    pub named_at: Option<Minute>,
    pub reputation: &'static str,
    pub known_for: Option<&'static str>,
    pub lately: Option<&'static str>,
    pub naming_example: Option<Entry>,
    pub latest: Vec<Entry>,
}

impl PlaceAccount {
    pub fn summary(&self) -> Vec<String> {
        let mut lines = Vec::new();
        if let Some(name) = &self.nickname {
            lines.push(match self.named_at {
                Some(time) => format!("Called “{name}” since {}", clock(time)),
                None => format!("Known as “{name}”"),
            });
        }
        lines.push(format!("Island reputation · {}", self.reputation));
        if let Some(known) = self.known_for {
            lines.push(format!("Known for {known}"));
        }
        if let Some(lately) = self.lately {
            lines.push(format!("Lately associated with {lately}"));
        }
        lines
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Accounts {
    pub rooms: BTreeMap<Id, PlaceAccount>,
    pub objects: BTreeMap<u32, Vec<Entry>>,
    feelings: BTreeMap<Id, BTreeMap<Id, i32>>,
}

impl Accounts {
    pub fn read(sim: &Sim) -> Self {
        let h = sim.history();
        let now = sim.state().clock.now;
        let rooms = h
            .places
            .iter()
            .filter(|(_, p)| p.nickname.is_some() || !p.moments.is_empty() || !p.tally.is_empty())
            .map(|(&room, p)| {
                let naming_example = p.nickname.as_deref().and_then(|name| {
                    p.moments.iter().rev().find(|m| {
                        m.mark.epithet() == name && p.named_at.is_none_or(|time| m.time <= time)
                    })
                });
                let latest = p
                    .moments
                    .iter()
                    .rev()
                    .filter(|m| naming_example.is_none_or(|example| example.event != m.event))
                    .take(4)
                    .map(|m| Entry::of(sim, m))
                    .collect();
                (
                    room,
                    PlaceAccount {
                        nickname: p.nickname.clone(),
                        named_at: p.named_at,
                        reputation: p.reputation(now),
                        known_for: p.known_for().map(|mark| mark.word()),
                        lately: h.lately(room).map(|(word, _)| word),
                        naming_example: naming_example.map(|m| Entry::of(sim, m)),
                        latest,
                    },
                )
            })
            .collect();
        let objects = h
            .objects
            .iter()
            .filter(|(_, moments)| !moments.is_empty())
            .map(|(&serial, moments)| {
                (
                    serial,
                    moments.iter().rev().map(|m| Entry::of(sim, m)).collect(),
                )
            })
            .collect();
        Self {
            rooms,
            objects,
            feelings: h.felt.clone(),
        }
    }

    pub fn association(&self, data: &Content, who: Id, room: Id) -> Option<String> {
        let person = &data.people.get(who)?.name;
        let feeling = self.feelings.get(&who)?.get(&room)?;
        let words = match feeling {
            ..=-1 => "has bad memories of this place",
            0 => "has no strong feelings about this place",
            _ => "has fond memories of this place",
        };
        Some(format!("{person} {words}."))
    }
}

pub(crate) fn current_target(data: &Content, place: Place, user: Option<Id>) -> Option<Target> {
    if let Some(who) = user.or_else(|| place.holder(data)) {
        return data.people.get(who).map(|_| Target::Resident(who));
    }
    match place {
        Place::Carried(_) | Place::Worn(_) => None,
        Place::Room(room) => data.rooms.get(room).map(|_| Target::Place(room)),
        Place::Stored(container) => {
            let room = data.containers.get(container)?.room?;
            data.rooms.get(room).map(|_| Target::Place(room))
        }
    }
}

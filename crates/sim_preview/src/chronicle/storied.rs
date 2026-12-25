//! Presentation of the simulation's place and individual-object memories.
use std::collections::BTreeMap;

use sim_core::{Content, Id, Place, Sim};

use super::Entry;
use crate::finder::Target;

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Accounts {
    /// The latest moments at each place, newest first.
    pub rooms: BTreeMap<Id, Vec<Entry>>,
    pub objects: BTreeMap<u32, Vec<Entry>>,
}

impl Accounts {
    pub fn read(sim: &Sim) -> Self {
        let h = sim.history();
        let newest_first = |moments: &std::collections::VecDeque<sim_core::Moment>| -> Vec<Entry> {
            moments.iter().rev().map(|m| Entry::of(sim, m)).collect()
        };
        Self {
            rooms: h
                .places
                .iter()
                .filter(|(_, p)| !p.moments.is_empty())
                .map(|(&room, p)| (room, newest_first(&p.moments)))
                .collect(),
            objects: h
                .objects
                .iter()
                .filter(|(_, moments)| !moments.is_empty())
                .map(|(&serial, moments)| (serial, newest_first(moments)))
                .collect(),
        }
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

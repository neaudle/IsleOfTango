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
                        lately: p.lately().map(|(word, _)| word),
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
    if let Some(who) = user {
        return data.people.get(who).map(|_| Target::Resident(who));
    }
    match place {
        Place::Carried(who) => data.people.get(who).map(|_| Target::Resident(who)),
        Place::Room(room) => data.rooms.get(room).map(|_| Target::Place(room)),
        Place::Stored(container) => {
            let container = data.containers.get(container)?;
            if let Some(room) = container.room {
                data.rooms.get(room).map(|_| Target::Place(room))
            } else {
                container
                    .owner
                    .and_then(|who| data.people.get(who).map(|_| Target::Resident(who)))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chronicle::Book;
    use sim_core::{Event, History, Mark, Outcome, Payload, VILLAGE};

    #[test]
    fn storied_places() {
        let sim = Sim::new(42, VILLAGE);
        let (state, people) = sim.save_view();
        let mut state = state.clone();
        let data = &state.data;
        let room = 0;
        let other = (1..data.rooms.len())
            .find(|&room| data.district(room) != data.district(0))
            .unwrap();
        let quiet = (1..data.rooms.len()).find(|&room| room != other).unwrap();
        let a = &sim.things()[0];
        let b = sim
            .things()
            .iter()
            .find(|thing| thing.kind == a.kind && thing.serial != a.serial)
            .unwrap();

        // A saved place with a long-standing association and two similar skiffs
        // with different repair records.
        let now = state.clock.now;
        let mut history = History::default();
        let event = |id, room, system: &str, kind: &str, detail: &str, payload| Event {
            id,
            time: now,
            actor: 0,
            peer: None,
            room,
            system: system.into(),
            kind: kind.into(),
            detail: detail.into(),
            payload,
            parents: Vec::new(),
            links: Vec::new(),
            outcome: Outcome::Fine,
        };
        history.note(&event(
            1,
            room,
            "community",
            "festival",
            "",
            Payload::Wage { amount: 0 },
        ));
        history.note(&event(
            2,
            other,
            "community",
            "festival",
            "",
            Payload::Wage { amount: 0 },
        ));
        for (id, (thing, detail)) in [(a.serial, "hull put right"), (b.serial, "new oar fitted")]
            .into_iter()
            .enumerate()
        {
            history.note(&event(
                id as u64 + 3,
                room,
                "vessel",
                "mend",
                detail,
                Payload::Mend {
                    thing,
                    fault: None,
                    left: 20,
                },
            ));
        }
        let memory = history.places.get_mut(&room).unwrap();
        memory.nickname = Some(Mark::Festival.epithet().to_string());
        memory.named_at = Some(now);
        history.felt.entry(1).or_default().insert(room, -4);
        state.history = history;
        let sim = Sim::restore(state, people.to_vec()).unwrap();
        let data = &sim.state().data;
        let book = Book::read(&sim);
        let account = &book.accounts.rooms[&room];
        let lines = account.summary();
        assert!(lines[0].contains("the Merry Ground"));
        assert!(lines[0].contains(&clock(now)));
        assert_eq!(lines[1], "Island reputation · well-liked");
        assert_eq!(lines[2], "Known for festivals");
        assert_eq!(lines[3], "Lately associated with celebrations");
        let reason = account.naming_example.as_ref().unwrap();
        assert!(reason.sentence.contains("kept the festival"));
        assert!(reason.targets().contains(&Target::Place(room)));
        assert!(account.latest.iter().any(|m| m.event == 3));
        assert!(
            book.accounts
                .association(data, 0, room)
                .unwrap()
                .contains("fond memories")
        );
        assert_eq!(
            book.accounts.association(data, 1, room).unwrap(),
            format!("{} has bad memories of this place.", data.people[1].name)
        );
        assert_eq!(book.accounts.association(data, 1, quiet), None);
        assert!(!book.accounts.rooms.contains_key(&quiet));

        let groups = book.places_by_settlement(data);
        assert_eq!(groups[&data.district(room)][0].room, room);
        assert_eq!(groups[&data.district(other)][0].room, other);
        let first = &book.accounts.objects[&a.serial];
        let second = &book.accounts.objects[&b.serial];
        assert_eq!(first.len(), 1);
        assert_eq!(second.len(), 1);
        assert_eq!(
            (first[0].time, first[0].detail.as_str()),
            (now, "hull put right")
        );
        assert_eq!(second[0].detail, "new oar fitted");
        assert!(!book.accounts.objects.contains_key(&u32::MAX));
        assert_eq!(
            current_target(data, Place::Room(room), None),
            Some(Target::Place(room))
        );
        assert_eq!(
            current_target(data, Place::Room(room), Some(1)),
            Some(Target::Resident(1))
        );
        assert_eq!(
            current_target(data, Place::Carried(0), None),
            Some(Target::Resident(0))
        );
        assert_eq!(current_target(data, Place::Room(usize::MAX), None), None);
    }
}

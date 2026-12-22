//! Read-only index of the typed events used by the social ledger.
use sim_core::{Event, Id, Minute, Payload, Rift, Sim, Tale, Tiding};
use std::collections::BTreeMap;
use std::sync::Arc;

pub(crate) fn pair(a: Id, b: Id) -> (Id, Id) {
    (a.min(b), a.max(b))
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Record {
    pub events: BTreeMap<u64, Arc<Event>>,
    pairs: BTreeMap<(Id, Id), Vec<u64>>,
    pub tellings: BTreeMap<u64, Vec<u64>>,
    pub reconciliations: BTreeMap<u64, Vec<u64>>,
}

impl Record {
    pub fn observe(record: &mut Arc<Self>, e: &Event) {
        let people = match &e.payload {
            Payload::Tell { .. } => None,
            Payload::Decision(plan) if plan.is_amends_visit() => {
                e.peer.map(|peer| pair(e.actor, peer))
            }
            Payload::Urged { with, .. } => e.peer.map(|listener| pair(listener, *with)),
            Payload::Gift {
                giver, receiver, ..
            } => Some(pair(*giver, *receiver)),
            Payload::Exchange { aid: Some(aid), .. } => Some(pair(aid.helper, aid.recipient)),
            Payload::Exchange { intent, .. }
                if matches!(
                    intent.as_str(),
                    "complain" | "disagree" | "make amends" | "apologize"
                ) =>
            {
                e.peer.map(|peer| pair(e.actor, peer))
            }
            Payload::Failure
                if e.system == "social"
                    && e.kind == "declined"
                    && matches!(e.detail.as_str(), "make amends" | "apologize" | "keep away") =>
            {
                e.peer.map(|peer| pair(e.actor, peer))
            }
            Payload::Quarrel { .. }
            | Payload::Amends { .. }
            | Payload::Friends { .. }
            | Payload::Stranded { .. } => e.peer.map(|peer| pair(e.actor, peer)),
            _ => return,
        };
        let record = Arc::make_mut(record);
        match e.payload {
            Payload::Tell { origin, .. } => record.tellings.entry(origin).or_default().push(e.id),
            Payload::Urged { quarrel, .. } | Payload::Amends { quarrel, .. } => {
                record
                    .reconciliations
                    .entry(quarrel)
                    .or_default()
                    .push(e.id);
            }
            _ => {}
        }
        if let Some(people) = people {
            record.pairs.entry(people).or_default().push(e.id);
        }
        record.events.insert(e.id, Arc::new(e.clone()));
    }

    pub fn shared(&self, a: Id, b: Id) -> impl DoubleEndedIterator<Item = &Event> {
        self.resolve(self.pairs.get(&pair(a, b)))
    }

    pub fn resolve(&self, ids: Option<&Vec<u64>>) -> impl DoubleEndedIterator<Item = &Event> {
        ids.into_iter()
            .flatten()
            .map(move |id| self.events[id].as_ref())
    }

    pub fn peers(&self, who: Id) -> impl Iterator<Item = Id> + '_ {
        self.pairs.keys().filter_map(move |&(a, b)| {
            if a == who {
                Some(b)
            } else if b == who {
                Some(a)
            } else {
                None
            }
        })
    }

    pub fn exchange(&self, quarrel: &Event) -> Option<&Event> {
        let e = self.events.get(quarrel.parents.first()?)?;
        matches!(e.payload, Payload::Exchange { .. }).then_some(e.as_ref())
    }

    pub fn heard(&self, origin: u64, who: Id) -> bool {
        self.resolve(self.tellings.get(&origin))
            .any(|e| e.peer == Some(who))
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Tie {
    pub trust: i32,
    pub friends: bool,
    pub rift: Option<Rift>,
    pub feud: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct People {
    pub now: Minute,
    pub bonds: Vec<BTreeMap<Id, Tie>>,
    pub circles: Vec<Vec<Id>>,
    pub tidings: Vec<Vec<Tiding>>,
}

impl People {
    pub fn read(sim: &Sim) -> Self {
        let ids = 0..sim.state().data.people.len();
        Self {
            now: sim.state().clock.now,
            bonds: ids
                .clone()
                .map(|i| {
                    sim.get(i)
                        .bonds
                        .iter()
                        .map(|(&j, b)| {
                            (
                                j,
                                Tie {
                                    trust: b.trust,
                                    friends: b.friends.is_some(),
                                    rift: b.rift,
                                    feud: b.feud.is_some(),
                                },
                            )
                        })
                        .collect()
                })
                .collect(),
            circles: sim.circles(),
            tidings: ids.map(|i| sim.get(i).tidings.clone()).collect(),
        }
    }

    pub fn between(&self, a: Id, b: Id) -> [Option<Tie>; 2] {
        [(a, b), (b, a)].map(|(i, j)| self.bonds.get(i).and_then(|b| b.get(&j)).copied())
    }

    pub fn status(&self, a: Id, b: Id) -> &'static str {
        let ties = self.between(a, b);
        if ties.iter().flatten().any(|t| t.rift.is_some() || t.feud) {
            "Falling-out"
        } else if ties.iter().all(|t| t.is_some_and(|t| t.friends)) {
            "Friends"
        } else if ties.iter().any(Option::is_some) {
            "Acquaintances"
        } else {
            "No current bond recorded"
        }
    }

    pub fn accounts(&self, who: Id, origin: u64) -> impl Iterator<Item = &Tiding> {
        self.tidings
            .get(who)
            .into_iter()
            .flatten()
            .filter(move |t| t.origin == origin)
    }
}

pub(crate) fn news_event(e: &Event) -> Option<(Tale, Id, Id)> {
    match &e.payload {
        Payload::Tell {
            tale, who, other, ..
        } => Some((*tale, *who, *other)),
        Payload::Exchange { aid: Some(aid), .. } => Some((
            if aid.repayment {
                Tale::Repaid
            } else {
                Tale::Helped
            },
            aid.helper,
            aid.recipient,
        )),
        Payload::Gift {
            giver, receiver, ..
        } => Some((Tale::Gift, *giver, *receiver)),
        payload => {
            let tale = match payload {
                Payload::Quarrel { .. } => Tale::Quarrel,
                Payload::Friends { .. } => Tale::Friends,
                Payload::Amends { .. } => Tale::Amends,
                _ => return None,
            };
            Some((tale, e.actor, e.peer?))
        }
    }
}

pub(crate) fn headline(tale: Tale, a: &str, b: &str) -> String {
    match tale {
        Tale::Helped => format!("{a} helped {b}"),
        Tale::Repaid => format!("{a} returned a favor to {b}"),
        Tale::Gift => format!("{a} gave {b} a keepsake"),
        Tale::Friends => format!("{a} and {b} became friends"),
        Tale::Quarrel => format!("{a} and {b} fell out"),
        Tale::Amends => format!("{a} and {b} made up"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::{Bond, Outcome, VILLAGE};

    fn event(id: u64, actor: Id, peer: Id, payload: Payload, parents: Vec<u64>) -> Event {
        Event {
            id,
            time: id * 10,
            actor,
            peer: Some(peer),
            room: 0,
            payload,
            kind: String::new(),
            detail: String::new(),
            system: "social".into(),
            parents,
            outcome: Outcome::Fine,
            links: vec![],
        }
    }

    #[test]
    fn social_ledger() {
        let exchange = |id, intent: &str| {
            event(
                id,
                0,
                1,
                Payload::Exchange {
                    intent: intent.into(),
                    trust_delta: [0; 2],
                    aid: None,
                },
                vec![],
            )
        };
        let quarrel = |id, parent| {
            event(
                id,
                0,
                1,
                Payload::Quarrel {
                    over: sim_core::Over::Words,
                    blame: [1, 0],
                    trust: 8,
                },
                vec![parent],
            )
        };
        let tell = |id, origin, actor, peer, hops, believed| {
            event(
                id,
                actor,
                peer,
                Payload::Tell {
                    origin,
                    hops,
                    believed,
                    tale: Tale::Quarrel,
                    who: 0,
                    other: 1,
                    blame: Some(0),
                    confidence: 42,
                    garbled: false,
                    moved: vec![],
                },
                vec![origin],
            )
        };
        let mut record = Arc::new(Record::default());
        for e in [
            exchange(1, "complain"),
            exchange(2, "disagree"),
            quarrel(3, 1),
            tell(4, 3, 0, 2, 1, true),
            tell(5, 3, 2, 3, 2, false),
            event(
                6,
                2,
                1,
                Payload::Urged {
                    with: 0,
                    quarrel: 3,
                },
                vec![3],
            ),
            event(
                7,
                0,
                1,
                Payload::Amends {
                    quarrel: 3,
                    days: 0,
                    mediator: Some(2),
                },
                vec![3],
            ),
            quarrel(8, 2),
            tell(9, 8, 0, 2, 1, true),
        ] {
            Record::observe(&mut record, &e);
        }
        assert_eq!(record.exchange(&record.events[&3]).unwrap().id, 1);
        assert_eq!(record.exchange(&record.events[&8]).unwrap().id, 2);
        assert_eq!(record.tellings[&3], [4, 5]);
        assert_eq!(record.tellings[&8], [9]);
        assert_eq!(record.reconciliations[&3], [6, 7]);
        assert!(!record.reconciliations.contains_key(&8));
        assert_eq!(
            record.shared(1, 0).map(|e| e.id).collect::<Vec<_>>(),
            [1, 2, 3, 6, 7, 8]
        );
        assert!(record.shared(1, 2).next().is_none());
        assert!(record.heard(3, 3));
        assert!(!record.heard(8, 3));
        assert!(!record.heard(3, 4));

        let sim = Sim::new(42, VILLAGE);
        let mut agents: Vec<_> = (0..sim.state().data.people.len())
            .map(|i| sim.get(i).clone())
            .collect();
        for (a, b) in [(0, 2), (2, 0), (2, 3), (3, 2)] {
            agents[a].bonds.insert(
                b,
                Bond {
                    friends: Some(10),
                    ..Bond::default()
                },
            );
        }
        agents[2].tidings.push(Tiding {
            tale: Tale::Quarrel,
            who: 0,
            other: 1,
            blame: Some(0),
            origin: 3,
            at: 30,
            from: 0,
            hops: 1,
            confidence: 42,
            told: 1,
        });
        let sim = Sim::restore(sim.state().clone(), agents).unwrap();
        let people = People::read(&sim);
        assert!(people.circles.contains(&vec![0, 2, 3]));
        assert_eq!(people.status(0, 2), "Friends");
        assert_ne!(people.status(0, 3), "Friends");
        assert_eq!(people.accounts(2, 3).count(), 1);
        assert_eq!(people.accounts(2, 8).count(), 0);
        assert_eq!(people.accounts(3, 3).count(), 0); // heard and doubted
        assert_eq!(people.accounts(4, 3).count(), 0); // no telling reached them
    }
}

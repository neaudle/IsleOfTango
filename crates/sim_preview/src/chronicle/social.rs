//! Read-only index of the typed events used by the social ledger.
use sim_core::{Event, Id, Payload, Rift, Sim, Tale};
use std::collections::BTreeMap;
use std::sync::Arc;

pub(crate) fn pair(a: Id, b: Id) -> (Id, Id) {
    (a.min(b), a.max(b))
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Record {
    pub events: BTreeMap<u64, Arc<Event>>,
    pairs: BTreeMap<(Id, Id), Vec<u64>>,
    pub reconciliations: BTreeMap<u64, Vec<u64>>,
}

impl Record {
    pub fn observe(record: &mut Arc<Self>, e: &Event) {
        let people = match &e.payload {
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
        if let Payload::Urged { quarrel, .. } | Payload::Amends { quarrel, .. } = e.payload {
            record
                .reconciliations
                .entry(quarrel)
                .or_default()
                .push(e.id);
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

    pub fn exchange(&self, quarrel: &Event) -> Option<&Event> {
        let e = self.events.get(quarrel.parents.first()?)?;
        matches!(e.payload, Payload::Exchange { .. }).then_some(e.as_ref())
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Tie {
    pub friends: bool,
    pub rift: Option<Rift>,
    pub feud: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct People {
    pub bonds: Vec<BTreeMap<Id, Tie>>,
}

impl People {
    pub fn read(sim: &Sim) -> Self {
        let ids = 0..sim.state().data.people.len();
        Self {
            bonds: ids
                .map(|i| {
                    sim.get(i)
                        .bonds
                        .iter()
                        .map(|(&j, b)| {
                            (
                                j,
                                Tie {
                                    friends: b.friends.is_some(),
                                    rift: b.rift,
                                    feud: b.feud.is_some(),
                                },
                            )
                        })
                        .collect()
                })
                .collect(),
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
            "Not yet acquainted"
        }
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

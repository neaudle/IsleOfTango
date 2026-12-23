//! One pinned narrative assembled from recorded causal links, not inferred proximity.
use super::news;
use sim_core::{Content, Event, FindMoment, Payload};
use std::collections::{BTreeMap, BTreeSet};

const MAX_STEPS: usize = 24;

pub(super) struct StoryThread {
    anchor: u64,
    events: BTreeMap<u64, Event>,
}

pub(super) fn can_open(event: &Event) -> bool {
    matches!(event.system.as_str(), "lost" | "inquiry")
        || (relevant(event) && !event.parents.is_empty())
}

fn thanks_outing(event: &Event) -> Option<&sim_core::Plan> {
    if let Payload::Decision(plan) = &event.payload
        && plan
            .why
            .as_ref()
            .is_some_and(|reason| reason.provider == "thank a finder")
    {
        return Some(plan);
    }
    None
}

fn relevant(event: &Event) -> bool {
    matches!(
        event.system.as_str(),
        "lost"
            | "inquiry"
            | "social"
            | "harbor-help"
            | "thanks"
            | "welcome"
            | "trend"
            | "boat-assist"
            | sim_core::swimming::OFFER
    ) || (event.system == "potluck" && matches!(event.kind.as_str(), "invited" | "served"))
        || thanks_outing(event).is_some()
}

impl StoryThread {
    pub(super) fn new(event: &Event) -> Self {
        Self {
            anchor: event.id,
            events: BTreeMap::from([(event.id, event.clone())]),
        }
    }

    pub(super) fn update<'a>(&mut self, incoming: impl Iterator<Item = &'a Event>) {
        let incoming: BTreeMap<_, _> = incoming
            .filter(|e| relevant(e))
            .map(|e| (e.id, e))
            .collect();
        let mut known: BTreeSet<_> = self.events.keys().copied().collect();
        let mut wanted: BTreeSet<u64> = self
            .events
            .values()
            .flat_map(|e| e.parents.iter().copied())
            .collect();

        // Simulation event IDs increase, so a reverse pass walks causes and a forward pass
        // follows the resulting actions. Raw movement/custody records are not new story beats.
        for (&id, e) in incoming.iter().rev() {
            if wanted.contains(&id) {
                known.insert(id);
                wanted.extend(e.parents.iter().copied());
            }
        }
        for (&id, e) in &incoming {
            if e.parents.iter().any(|p| known.contains(p)) {
                known.insert(id);
            }
        }
        for (id, event) in incoming {
            if known.contains(&id) && !self.events.contains_key(&id) {
                self.events.insert(id, event.clone());
            }
        }
        while self.events.len() > MAX_STEPS {
            // Keep the first recorded cause and selected event alongside recent steps.
            let first = *self.events.first_key_value().unwrap().0;
            if let Some(old) = self
                .events
                .keys()
                .copied()
                .find(|&id| id != first && id != self.anchor)
            {
                self.events.remove(&old);
            }
        }
    }

    pub(super) fn steps(&self) -> impl Iterator<Item = &Event> {
        self.events.values()
    }
}

pub(super) fn phase(event: &Event) -> &'static str {
    if event.system == "lost" && matches!(event.kind.as_str(), "thanked" | "missed thanks") {
        return "What happened later";
    }
    // A rescue, the bonfire that thanked its helper, and the favor returned after.
    match event.system.as_str() {
        "boat-assist" => return "How it started",
        s if s == sim_core::swimming::OFFER => return "How it started",
        "thanks" => return "What happened",
        // An older resident's supper for a neighbour, and the visit back.
        // An island fashion: seeing it and taking it up, then folding it away.
        "trend" => {
            return match event.kind.as_str() {
                "folded" => "What happened later",
                "took up" | "passed" => "What happened",
                _ => "How it started",
            };
        }
        "welcome" => {
            return match event.kind.as_str() {
                "checked in" | "nobody in" => "What happened later",
                "supper" | "missed" => "What happened",
                _ => "How it started",
            };
        }
        "social" if matches!(&event.payload, Payload::Exchange { aid: Some(aid), .. } if aid.repayment) =>
        {
            return "What happened later";
        }
        _ => {}
    }
    if let Payload::Inquiry { step, .. } = event.payload {
        use sim_core::inquiry::Step;
        return match step {
            Step::Reported | Step::WeakLead | Step::Opened => "How it started",
            Step::RuledOut | Step::LeftOpen => "What happened",
            Step::Ruling => "What was decided",
            Step::SetOut | Step::BoatMissed | Step::Departed | Step::Aftermath => "Afterwards",
            _ => "What they did",
        };
    }
    match event.payload {
        Payload::LostFound {
            moment: FindMoment::SetDown | FindMoment::LeftBehind,
            ..
        } => "How it started",
        Payload::LostFound {
            moment:
                FindMoment::Collected
                | FindMoment::Returned
                | FindMoment::Recovered
                | FindMoment::Reminded,
            ..
        } => "What happened",
        _ => "What they did",
    }
}

pub(super) fn sentence(data: &Content, event: &Event, vessels: &[sim_core::ThingRecord]) -> String {
    if let Some(plan) = thanks_outing(event) {
        return format!(
            "{} decided to visit {} to thank the finder.",
            data.people[event.actor].name, data.rooms[plan.to].name
        );
    }
    news::sentence(data, event, vessels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::Outcome;

    fn event(id: u64, system: &str, kind: &str, parents: Vec<u64>) -> Event {
        Event {
            payload: Payload::Failure,
            id,
            time: id,
            actor: 0,
            room: 0,
            peer: None,
            kind: kind.to_owned(),
            detail: kind.to_owned(),
            parents,
            system: system.to_owned(),
            outcome: Outcome::Fine,
            links: Vec::new(),
        }
    }

    #[test]
    fn pinned_story_tracks_recorded_cause_and_consequence_without_inventing_either() {
        let cause = event(1, "lost", "set down", vec![]);
        let action = event(4, "lost", "asked", vec![1]);
        let nearby = event(5, "lost", "asked", vec![2]);
        let noise = event(6, "items", "move", vec![4]);
        let result = event(8, "lost", "returned", vec![4, 6]);
        let followup = event(15, "social", "accepted", vec![8]);
        let mut story = StoryThread::new(&action);
        story.update([&nearby, &action, &cause].into_iter());
        assert_eq!(story.steps().map(|e| e.id).collect::<Vec<_>>(), [1, 4]);
        story.update([&followup, &result, &noise].into_iter());
        assert_eq!(
            story.steps().map(|e| e.id).collect::<Vec<_>>(),
            [1, 4, 8, 15]
        );
        story.update(std::iter::empty());
        assert_eq!(
            story.steps().map(|e| e.id).collect::<Vec<_>>(),
            [1, 4, 8, 15]
        );
    }
}

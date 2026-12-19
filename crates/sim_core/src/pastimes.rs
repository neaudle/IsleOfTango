//! A suggestion can redirect free evenings. Only the listener knows the verdict.
use super::*;

impl Sim {
    pub(super) fn consider_pastime(&mut self, i: Id, j: Id, event: u64) {
        let a = self.get(i);
        let now = self.s.clock.now;
        let (Some(previous), Some(hobby)) = (a.hobby, self.get(j).hobby) else {
            return;
        };
        let p = &self.s.data.people[i];
        let bond = &a.bonds[&j];
        let suggested = self.s.data.hobby(hobby);
        if a.trial.is_some()
            || self.get(j).trial.is_some()
            || now < a.reconsider
            // Authored keys may be synonyms, e.g. drums and drumming.
            || suggested.name == self.s.data.hobby(previous).name
            || self.free_minutes(i) == 0
            || bond.trust < 4
            || bond.familiar < 2
            || p.dislikes == suggested.name
            || dislike_matches_hobby(&p.dislikes, &suggested.key)
            || (draw(self.s.seed, i, now + 17) % 200) as i32 >= p.social + bond.trust - p.duty / 2
        {
            return;
        }
        let trial = Trial {
            source: j,
            previous,
            started: now,
            last_day: None,
            visits: 0,
            enjoyment: 0,
            root: event,
            last: event,
        };
        self.edit(i).hobby = Some(hobby);
        self.pastime_event(i, trial, "suggested", 0);
    }

    pub(super) fn record_visit(&mut self, i: Id, lift: i32) {
        let Some(mut t) = self.get(i).trial else {
            return;
        };
        let day = self.s.clock.now / 1440;
        if t.last_day == Some(day) {
            return;
        }
        t.last_day = Some(day);
        t.visits += 1;
        t.enjoyment += lift;
        let trust = self.get(i).bonds[&t.source].trust;
        let bar = self.s.data.hobby(t.previous).mood * 2;
        let kind = if t.visits < 3 {
            "practised"
        } else if t.enjoyment + trust >= bar {
            "adopted"
        } else {
            "resumed"
        };
        self.pastime_event(i, t, kind, lift);
    }

    pub(super) fn expire_trial(&mut self, i: Id) {
        if let Some(t) = self.get(i).trial
            && self.s.clock.now >= t.started + 10 * 1440
        {
            self.pastime_event(i, t, "lapsed", 0);
        }
    }

    fn pastime_event(&mut self, i: Id, mut trial: Trial, kind: &str, lift: i32) {
        let a = self.get(i);
        let hobby = a.hobby.unwrap();
        let trust = a.bonds[&trial.source].trust;
        let detail = format!(
            "{} via {} ({} practice days)",
            self.s.data.hobby(hobby).name,
            self.s.data.people[trial.source].name,
            trial.visits
        );
        let id = self.log(
            i,
            "pastime",
            kind,
            (trial.visits == 0 && kind == "suggested").then_some(trial.source),
            detail.clone(),
            Payload::Pastime {
                trial,
                hobby,
                trust,
                lift,
            },
            vec![trial.last],
        );
        let now = self.s.clock.now;
        let a = self.edit(i);
        if matches!(kind, "suggested" | "practised") {
            trial.last = id;
            a.trial = Some(trial);
        } else {
            if kind != "adopted" {
                a.hobby = Some(trial.previous);
            }
            a.trial = None;
            a.reconsider = now + 21 * 1440;
        }
        self.remember(i, id, format!("{kind}: {detail}"));
    }
}

pub(crate) fn dislike_matches_hobby(dislike: &str, hobby_key: &str) -> bool {
    dislike == hobby_key
        || matches!(
            (dislike, hobby_key),
            ("drums", "drumming") | ("drumming", "drums")
        )
}

#[cfg(test)]
mod dislike_tests {
    #[test]
    fn dislike_matches_hobby() {
        assert!(super::dislike_matches_hobby("drums", "drums"));
        assert!(super::dislike_matches_hobby("drums", "drumming"));
        assert!(super::dislike_matches_hobby("drumming", "drums"));
        assert!(super::dislike_matches_hobby("jazz", "jazz"));
        for key in ["drums", "drumming", "jazz"] {
            assert!(!super::dislike_matches_hobby("rain", key));
        }
    }
}

#[test]
fn aliases_do_not_start_a_trial() {
    let (mut s, mut people) = Sim::initial_state(42, VILLAGE);
    let j = s.data.people[0].friend;
    people[0].hobby = Some(s.data.leisure("drums").unwrap());
    people[j].hobby = Some(s.data.leisure("drumming").unwrap());
    assert_ne!(people[0].hobby, people[j].hobby);
    s.data.people[0].social = 100;
    people[0].bonds.get_mut(&j).unwrap().trust = 30;
    let mut sim = Sim::restore(s, people).unwrap();
    for minute in 0..100 {
        sim.s.clock.now = minute;
        sim.consider_pastime(0, j, 1);
        assert!(sim.get(0).trial.is_none());
    }
}

#[test]
fn trusted_friend_cannot_talk_a_drum_hater_into_drumming() {
    let (mut state, mut people) = Sim::initial_state(42, VILLAGE);
    let j = state.data.people[0].friend;
    let drumming = state.data.leisure("drumming").unwrap();
    people[0].hobby = state.data.leisure("baking");
    assert!(people[0].hobby.is_some());
    people[j].hobby = Some(drumming);
    state.data.people[0].social = 100;
    state.data.people[0].duty = 0;
    let bond = people[0].bonds.get_mut(&j).unwrap();
    bond.trust = 30;
    bond.familiar = 5;
    let minute = (0..100)
        .find(|&minute| draw(state.seed, 0, minute + 17) % 200 < 130)
        .unwrap();

    for (dislike, expected) in [("rain", true), ("drums", false)] {
        state.data.people[0].dislikes = dislike.into();
        let mut sim = Sim::restore(state.clone(), people.clone()).unwrap();
        sim.s.clock.now = minute;
        sim.consider_pastime(0, j, 1);
        assert_eq!(sim.get(0).trial.is_some(), expected, "dislikes {dislike}");
    }
}

#[test]
fn trial_and_favor_chains_survive_resume() {
    use std::collections::BTreeMap;
    let mut sim = Sim::new(42, VILLAGE);
    let mut days = BTreeMap::new();
    let mut favors = BTreeMap::new();
    let (mut resumed, mut closed, mut paid) = (false, 0, 0);
    for tick in 1..=120 {
        let prior = sim.state().stats.events;
        sim.advance(tick * 360);
        for e in sim.state().events.iter().filter(|e| e.id > prior) {
            match &e.payload {
                Payload::Pastime { trial, .. } => {
                    assert!(e.parents.contains(&trial.last));
                    let count = days.entry(trial.root).or_insert(Vec::new());
                    if !matches!(e.kind.as_str(), "suggested" | "lapsed") {
                        assert!(!count.contains(&(e.time / 1440)));
                        count.push(e.time / 1440);
                    }
                    assert_eq!(count.len(), trial.visits as usize);
                    if matches!(e.kind.as_str(), "adopted" | "resumed") {
                        assert_eq!(count.len(), 3);
                        closed += 1;
                    }
                }
                Payload::Exchange { aid: Some(a), .. } => {
                    if let Some(root) = a.origin {
                        assert!(a.repayment && e.parents.contains(&root));
                        assert_eq!(favors[&root], (a.recipient, a.helper));
                        paid += 1;
                    }
                    favors.insert(e.id, (a.helper, a.recipient));
                }
                _ => {}
            }
        }
        if !resumed && (0..VILLAGE).any(|i| sim.get(i).trial.is_some_and(|t| t.visits == 1)) {
            let (s, a) = sim.snapshot();
            sim = Sim::restore(s, a).unwrap();
            resumed = true;
        }
    }
    assert!(resumed && closed > 0 && paid > 0);
}

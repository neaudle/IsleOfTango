//! A suggestion can redirect free evenings. Only the listener knows the verdict.
use super::*;

/// A read-only comparison at the close of a completed pastime trial.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PastimeShadow {
    pub utility_keeps: bool,
    pub neural_score: i32,
    pub enjoyment_margin: i32,
    pub trust: i32,
    pub last_lift: i32,
}

impl PastimeShadow {
    pub fn neural_keeps(self) -> bool {
        self.neural_score >= 0
    }
}

// Fixed integer weights for a 3 -> 4 ReLU -> 1 network. The first two
// units retain the signed enjoyment margin, the third retains trust,
// and the fourth penalizes a disappointing final session. The weights
// encode a hypothesis about retention and were chosen by hand.
fn neural_score(inputs: [i32; 3]) -> i32 {
    const HIDDEN: [([i32; 3], i32); 4] = [
        ([1, 0, 0], 0),
        ([-1, 0, 0], 0),
        ([0, 1, 0], 100),
        ([0, 0, -1], 0),
    ];
    const OUTPUT: [i32; 4] = [2, -2, 2, -3];
    let hidden = HIDDEN.map(|(weights, bias)| {
        let sum: i32 = weights.iter().zip(inputs).map(|(w, x)| w * x).sum();
        (sum + bias).max(0)
    });
    hidden.iter().zip(OUTPUT).map(|(h, w)| h * w).sum::<i32>() - 200
}

impl Sim {
    /// Score the exact evidence the utility verdict saw, including the net
    /// enjoyment of the final practice day. This runs only on request over
    /// recorded verdicts. It cannot offer an action or change a hobby.
    pub fn pastime_shadow(&self, event: &Event) -> Option<PastimeShadow> {
        let Payload::Pastime {
            trial, trust, lift, ..
        } = &event.payload
        else {
            return None;
        };
        let utility_keeps = match event.kind.as_str() {
            "adopted" => true,
            "resumed" => false,
            _ => return None,
        };
        if trial.visits != 3 {
            return None;
        }
        let old_mood = self.s.data.hobby_list.get(trial.previous)?.mood;
        let enjoyment_margin =
            (i64::from(trial.enjoyment) - 2 * i64::from(old_mood)).clamp(-128, 128) as i32;
        let trust = (*trust).clamp(-100, 100);
        let last_lift = (*lift).clamp(-128, 128);
        Some(PastimeShadow {
            utility_keeps,
            neural_score: neural_score([enjoyment_margin, trust, last_lift]),
            enjoyment_margin,
            trust,
            last_lift,
        })
    }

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
fn pastime_shadow_replays_completed_trial() {
    // At the utility tie, a disappointing final visit can tip the neural
    // verdict back to the old hobby. A good final visit leaves the tie alone.
    assert_eq!(neural_score([-6, 6, -8]), -24);
    assert_eq!(neural_score([-6, 6, 8]), 0);

    let mut sim = Sim::new(42, VILLAGE);
    let mut resumed = None;
    for tick in 1..=120 {
        let prior = sim.s.stats.events;
        sim.advance(tick * 360);
        if let Some(replay) = resumed.as_mut() {
            let replay: &mut Sim = replay;
            replay.advance(tick * 360);
            let verdicts = |sim: &Sim| {
                sim.s
                    .events
                    .iter()
                    .filter(|e| e.id > prior)
                    .filter_map(|e| {
                        let shadow = sim.pastime_shadow(e)?;
                        Some((e.id, e.actor, e.room, shadow, sim.get(e.actor).hobby))
                    })
                    .collect::<Vec<_>>()
            };
            let actual = verdicts(&sim);
            assert_eq!(actual, verdicts(replay));
            if !actual.is_empty() {
                for (event, actor, room, shadow, _) in actual {
                    println!(
                        "Seed 42 event {event}: {} at {}. Utility keeps: {}. Neural keeps: {} (score {}).",
                        sim.s.data.people[actor].name,
                        sim.s.data.rooms[room].name,
                        shadow.utility_keeps,
                        shadow.neural_keeps(),
                        shadow.neural_score,
                    );
                }
                return;
            }
        } else if sim
            .agents
            .iter()
            .any(|a| a.trial.is_some_and(|t| t.visits == 2))
        {
            let (state, agents) = sim.snapshot();
            resumed = Some(Sim::restore(state, agents).unwrap());
        }
    }
    panic!("seed 42 never replayed a completed pastime trial after the checkpoint");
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

/// Held-out evaluation of the shadow scorer. Seed 42 is the baseline; the
/// other seeds were never used to pick the hand-set weights. For each seed it
/// counts completed trials and disagreements, checks that a world restored
/// from a save taken before the first verdict reaches the same verdicts, and
/// times the scorer. For each disagreement it forks one save just before the
/// verdict, lets one copy follow the utility rule and the other follow the
/// neural verdict, and watches the resident's next two weeks. The live rule
/// is never changed: the neural copy only swaps the hobby after the verdict.
#[test]
fn pastime_shadow_held_out_seeds() {
    use std::time::{Duration, Instant};
    const SEEDS: [u64; 5] = [42, 7, 19, 2027, 90210];
    const DAYS: u64 = 40;
    const WATCH: u64 = 14 * 1440;
    let (mut total, mut disagreements, mut forks) = (0, 0, 0);
    let (mut scoring, mut slowest, mut stepping) = (Duration::ZERO, Duration::ZERO, Duration::ZERO);
    for seed in SEEDS {
        let mut sim = Sim::new(seed, VILLAGE);
        let mut replay: Option<Sim> = None;
        let (mut verdicts, mut disagree, mut parity) = (0, 0, 0);
        for tick in 1..=DAYS * 4 {
            let prior = sim.s.stats.events;
            // A save just before any tick that can close a trial lets a
            // disagreement fork from the last moment before its verdict.
            let before = sim
                .agents
                .iter()
                .any(|a| a.trial.is_some_and(|t| t.visits == 2))
                .then(|| sim.snapshot());
            let started = Instant::now();
            sim.advance(tick * 360);
            stepping += started.elapsed();
            let mut found = Vec::new();
            for e in sim.s.events.iter().filter(|e| e.id > prior) {
                let started = Instant::now();
                let shadow = sim.pastime_shadow(e);
                let spent = started.elapsed();
                scoring += spent;
                slowest = slowest.max(spent);
                if let Some(shadow) = shadow {
                    found.push((e.id, e.actor, e.time, shadow));
                }
            }
            if let Some(copy) = replay.as_mut() {
                copy.advance(tick * 360);
                let theirs: Vec<_> = copy
                    .s
                    .events
                    .iter()
                    .filter(|e| e.id > prior)
                    .filter_map(|e| Some((e.id, e.actor, e.time, copy.pastime_shadow(e)?)))
                    .collect();
                assert_eq!(found, theirs, "seed {seed} replay diverged at tick {tick}");
                parity += found.len();
            } else if sim
                .agents
                .iter()
                .any(|a| a.trial.is_some_and(|t| t.visits == 2))
            {
                let (state, agents) = sim.snapshot();
                replay = Some(Sim::restore(state, agents).unwrap());
            }
            for &(event, actor, time, shadow) in &found {
                verdicts += 1;
                let e = sim.s.events.iter().find(|e| e.id == event).unwrap();
                let Payload::Pastime { trial, .. } = &e.payload else {
                    unreachable!()
                };
                println!(
                    "seed {seed} day {} event {event} | {} | trial {} vs old {} | utility {} neural {} (score {:+}) | margin {:+} trust {:+} last {:+}",
                    time / 1440,
                    sim.s.data.people[actor].name,
                    sim.s.data.hobby(e.payload_hobby()).name,
                    sim.s.data.hobby(trial.previous).name,
                    if shadow.utility_keeps {
                        "keep"
                    } else {
                        "resume"
                    },
                    if shadow.neural_keeps() {
                        "keep"
                    } else {
                        "resume"
                    },
                    shadow.neural_score,
                    shadow.enjoyment_margin,
                    shadow.trust,
                    shadow.last_lift,
                );
                if shadow.utility_keeps == shadow.neural_keeps() {
                    continue;
                }
                disagree += 1;
                // A trial can also close across midnight from one visit at
                // the tick start; those verdicts have no clean save to fork.
                let Some(save) = before.as_ref().filter(|_| forks < 6) else {
                    continue;
                };
                forks += 1;
                let neural_hobby = if shadow.neural_keeps() {
                    e.payload_hobby()
                } else {
                    trial.previous
                };
                watch_fork(save, seed, event, actor, neural_hobby, WATCH);
            }
        }
        assert!(
            replay.is_none() || parity > 0 || verdicts == 0,
            "seed {seed} restored a save but compared no verdicts"
        );
        println!(
            "seed {seed}: {verdicts} completed trials, {disagree} disagreements, {parity} verdicts matched after restore{}",
            if replay.is_none() {
                " (no save point reached)"
            } else {
                ""
            }
        );
        total += verdicts;
        disagreements += disagree;
    }
    println!(
        "held-out total: {total} completed trials, {disagreements} disagreements, {forks} forked; scoring {:?} total, slowest call {:?}, sim stepping {:?}",
        scoring, slowest, stepping
    );
    assert!(total > 0, "no completed pastime trials on any seed");
}

#[cfg(test)]
impl Event {
    fn payload_hobby(&self) -> Id {
        match &self.payload {
            Payload::Pastime { hobby, .. } => *hobby,
            _ => unreachable!(),
        }
    }
}

/// Start two worlds from one save, step them hour by hour until the verdict
/// lands, give the neural copy the other hobby, and compare two weeks of the
/// resident's leisure, mood and later pastime choices.
#[cfg(test)]
fn watch_fork(
    save: &(State, Vec<Agent>),
    seed: u64,
    verdict: u64,
    actor: Id,
    neural: Id,
    watch: Minute,
) {
    let mut utility = Sim::restore(save.0.clone(), save.1.clone()).unwrap();
    let mut neural_sim = Sim::restore(save.0.clone(), save.1.clone()).unwrap();
    let mut end = None;
    #[derive(Default, Debug)]
    struct Watch {
        sessions: usize,
        hobby_sessions: usize,
        mood: i64,
        samples: i64,
        later: Vec<String>,
    }
    let (mut a, mut b) = (Watch::default(), Watch::default());
    let mut now = utility.s.clock.now;
    loop {
        now += 60;
        let (pa, pb) = (utility.s.stats.events, neural_sim.s.stats.events);
        utility.advance(now);
        neural_sim.advance(now);
        if end.is_none() {
            if !utility.s.events.iter().any(|e| e.id == verdict) {
                continue;
            }
            neural_sim.edit(actor).hobby = Some(neural);
            end = Some(now + watch);
            continue;
        }
        for (sim, w, prior) in [(&utility, &mut a, pa), (&neural_sim, &mut b, pb)] {
            let current = sim.get(actor).hobby;
            for e in sim
                .s
                .events
                .iter()
                .filter(|e| e.id > prior && e.actor == actor)
            {
                match (&e.kind[..], &e.payload) {
                    ("leisure", Payload::Activity { hobby, .. }) => {
                        w.sessions += 1;
                        w.hobby_sessions += usize::from(*hobby == current);
                    }
                    (kind, Payload::Pastime { hobby, .. }) => {
                        w.later.push(format!(
                            "day {} {kind} {}",
                            e.time / 1440,
                            sim.s.data.hobby(*hobby).name
                        ));
                    }
                    _ => {}
                }
            }
            w.mood += i64::from(sim.get(actor).mood);
            w.samples += 1;
        }
        if now >= end.unwrap() {
            break;
        }
    }
    let name = &utility.s.data.people[actor].name;
    for (label, w) in [("utility", &a), ("neural", &b)] {
        println!(
            "  fork seed {seed} event {verdict} {name} [{label}]: {} leisure sessions ({} in held hobby), mean mood {}, later pastime events {:?}",
            w.sessions,
            w.hobby_sessions,
            w.mood / w.samples.max(1),
            w.later,
        );
    }
}

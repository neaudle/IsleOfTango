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

use super::*;
impl Sim {
    /// Why the district's main counter is shut right now, or `None` when it
    /// is open. Only causes the island already tracks count: no stock, a
    /// storm blowing, or every resident posted to the counter being ill.
    pub(super) fn closed(&self, local: usize) -> Option<String> {
        let counter = self.s.data.index.towns[local].primary;
        self.primary_counter_closure(counter)
            .map(|reason| self.counter_closure_detail(reason))
    }

    pub(super) fn counter_closure_detail(&self, reason: ServiceReason) -> String {
        match reason {
            ServiceReason::NoStock => "no stock".into(),
            ServiceReason::NoStaff => "the baker is away".into(),
            ServiceReason::Gale => "a storm is on".into(),
            ServiceReason::StaffIll { only: Some(who) } => {
                format!("the cook is ill ({})", self.s.data.people[who].name)
            }
            ServiceReason::StaffIll { only: None } => "the counter staff are ill".into(),
            other => other.describe(&self.s.data),
        }
    }
    pub(super) fn remember(&mut self, i: Id, e: u64, note: String) {
        let a = self.edit(i);
        a.memories.push_back((e, note));
        if a.memories.len() > 32 {
            a.memories.pop_front();
        }
        a.observations.push_back(e);
        if a.observations.len() > 12 {
            a.observations.pop_front();
        }
    }
    pub(super) fn observe(&mut self, i: Id) {
        let local = self.s.data.district(self.get(i).room);
        assert!(self.s.data.primary(self.get(i).room));
        let time = self.s.clock.now;
        let cause = self.closed(local);
        let closed = cause.is_some();
        let note = match &cause {
            Some(c) => format!("the cafe was shut: {c}"),
            None => "Cafe closed = false".to_string(),
        };
        let evidence = self.log(
            i,
            "perception",
            "read sign",
            None,
            note.clone(),
            Payload::Service {
                closed,
                confidence: 100,
                cause,
            },
            vec![],
        );
        self.edit(i).belief = Some(Belief {
            district: local,
            day: time / 1440,
            closed,
            source: i,
            confidence: 100,
            evidence,
            time,
        });
        self.remember(i, evidence, note)
    }
    /// The recorded events the kernel writes as the reason for a decision. A
    /// reason is an event id the kernel has in hand, never a guess from what
    /// two residents were seen doing near each other.
    pub(super) fn reason(&mut self, i: Id, p: &Plan) -> Vec<Cause> {
        if let Some(returned) = self.lost_thanks_reason(i, p) {
            return vec![returned];
        }

        if p.is_amends_visit() {
            return p
                .peer
                .and_then(|j| self.get(i).bonds.get(&j)?.rift)
                .map(|rift| Cause::new(rift.event, Why::Answers).who(p.peer))
                .into_iter()
                .collect();
        }
        if p.act == MendBoat {
            return self
                .get(i)
                .harbor_account
                .and_then(|a| {
                    Some(
                        Cause::new(a.report?, Why::Talk)
                            .who(a.witness)
                            .place(a.harbor)
                            .thing(a.boat),
                    )
                })
                .into_iter()
                .collect();
        }
        // A walk back to the room a help was done in stands on that help. The
        // kernel writes the accepted exchange's own id into the choice that
        // sends the owed resident out for the person who helped them, so the
        // walk is joined to the favor by that id and not by the two of them
        // ever being met in one room. The choice is written where the resident
        // stands, which is not the room the favor was done in.
        if p.act == Personal
            && let Some(j) = p.peer
            && let Some(Bond {
                favor_event: Some(favor),
                revisit: Some(venue),
                ..
            }) = self.get(i).bonds.get(&j).cloned()
            && venue.0 == p.to
            && venue.0 != self.get(i).room
        {
            return vec![Cause::new(favor, Why::Answers).who(j).place(venue.0)];
        }
        if p.act != Eat
            || p.packed.is_some()
            || self.s.data.index.counters[p.to].is_none()
            || self.s.data.primary(p.to)
        {
            return vec![];
        }
        let now = self.s.clock.now;
        if let Some(b) = self.get(i).belief.clone()
            && b.district == self.s.data.district(p.to)
            && b.closed
            && b.day == now / 1440
            && b.confidence >= 40
            && draw(self.s.seed, i, now) % 45 >= 12
        {
            if b.source != i {
                self.s.stats.reroutes += 1;
                if self.s.stats.example.is_none() {
                    let original = self.find(b.evidence).map(|e| e.parents.first());
                    self.s.stats.example = Some(format!(
                        "minute {now}: {} chose store instead of cafe after {} reported closure (report #{}, prior evidence {:?}, decision #{})",
                        self.s.data.people[i].name,
                        self.s.data.people[b.source].name,
                        b.evidence,
                        original.flatten().copied().unwrap_or_default(),
                        self.s.stats.events + 1
                    ));
                }
            }
            let why = if b.source == i {
                Why::Witnessed
            } else {
                Why::Talk
            };
            return vec![
                Cause::new(b.evidence, why)
                    .who(b.source)
                    .place(self.counter_room(b.district)),
            ];
        }
        vec![]
    }
    fn counter_room(&self, district: usize) -> Id {
        self.s.data.objects[self.s.data.index.towns[district].primary].room
    }

    /// Exchange at most one current, local account per accepted conversation.
    pub(super) fn share_service(&mut self, i: Id, j: Id, room: Id, event: u64) {
        let now = self.s.clock.now;
        for (x, y) in [(i, j), (j, i)] {
            if let Some(b) = self.get(x).belief.clone()
                && b.day == now / 1440
                && b.district == self.s.data.district(room)
            {
                let confidence = (b.confidence - 15 + self.get(y).bonds[&x].trust / 2).clamp(0, 95);
                let place = self.counter_room(b.district);
                let prior = |belief: &Belief, holder| {
                    let why = if belief.source == holder {
                        Why::Witnessed
                    } else {
                        Why::Talk
                    };
                    Cause::new(belief.evidence, why)
                        .who(belief.source)
                        .place(place)
                };
                let talk = Cause::new(event, Why::Talk).who(y).place(room);
                let note = format!("Cafe closed = {} confidence {confidence}", b.closed);
                if let Some(existing) = self.get(y).belief.clone()
                    && existing.district == b.district
                    && existing.day == b.day
                    && existing.closed != b.closed
                {
                    let evidence = self.log_caused(
                        x,
                        "social",
                        "share",
                        Some(y),
                        format!(
                            "Competing account: {note}; prior account closed = {}",
                            existing.closed
                        ),
                        Payload::Service {
                            closed: b.closed,
                            confidence,
                            cause: None,
                        },
                        vec![prior(&b, x), talk, prior(&existing, y)],
                    );
                    self.edit(y).cause = evidence;
                    self.remember(
                        y,
                        evidence,
                        format!(
                            "Competing account: {note}; prior account closed = {}",
                            existing.closed
                        ),
                    );
                    self.s.stats.transfers += 1;
                    break;
                }
                if self.get(y).belief.as_ref().is_some_and(|k| k.day >= b.day) {
                    continue;
                }
                let evidence = self.log_caused(
                    x,
                    "social",
                    "share",
                    Some(y),
                    note.clone(),
                    Payload::Service {
                        closed: b.closed,
                        confidence,
                        cause: None,
                    },
                    vec![prior(&b, x), talk],
                );
                self.edit(y).belief = Some(Belief {
                    source: x,
                    confidence,
                    time: now,
                    evidence,
                    ..b
                });
                self.edit(y).cause = evidence;
                self.remember(y, evidence, note);
                self.s.stats.transfers += 1;
                break;
            }
        }
    }
}

#[test]
fn conflicting_service_accounts_are_remembered_without_overwrite() {
    let mut sim = Sim::new(42, VILLAGE);
    sim.s.clock.now = 200;
    let room = sim.s.data.people[0].home;
    sim.edit(0).room = room;
    sim.edit(1).room = room;
    for i in [0, 1] {
        let old_end = sim.get(i).end;
        sim.s.clock.queue.remove(&(old_end, i));
        let agent = sim.edit(i);
        agent.act = Rest;
        agent.start = 100;
        agent.end = 300;
        agent.last_chat = 0;
        sim.s.clock.queue.insert((300, i));
    }
    sim.edit(0).belief = Some(Belief {
        district: sim.s.data.district(room),
        day: 0,
        closed: false,
        source: 0,
        confidence: 100,
        evidence: 1,
        time: 100,
    });
    sim.edit(1).belief = Some(Belief {
        district: sim.s.data.district(room),
        day: 0,
        closed: true,
        source: 1,
        confidence: 100,
        evidence: 2,
        time: 100,
    });
    sim.edit(0).bonds.get_mut(&1).unwrap().trust = 100;
    sim.edit(0).bonds.get_mut(&1).unwrap().owed = 1;
    sim.edit(1).bonds.get_mut(&0).unwrap().trust = 100;

    sim.talk(0, 1);

    let belief = sim.get(1).belief.clone().unwrap();
    assert!(belief.closed);
    assert_eq!(belief.source, 1);
    assert!(
        sim.get(1)
            .memories
            .iter()
            .any(|(_, note)| note.contains("Competing account"))
    );
    assert_eq!(sim.s.stats.help_outcomes, 1);
}

#[test]
fn counter_closes_only_for_a_cause() {
    // A seed with no gale on any of the first 30 middays.
    let seed = (1..2000u64)
        .find(|&s| {
            (0..30).all(|d| {
                storms::spell_at(s, d * 1440 + 720)
                    .is_none_or(|sp| sp.kind != storms::SpellKind::Gale)
            })
        })
        .expect("some seed has 30 calm days");
    let mut sim = Sim::new(seed, VILLAGE);
    let counter = sim.s.data.index.towns[0].primary;
    let room = sim.s.data.objects[counter].room;
    let local = sim.s.data.district(room);
    sim.s.stock[counter] = 10;
    for j in 0..sim.s.data.people.len() {
        sim.edit(j).ill_until = 0;
    }
    for day in 0..30 {
        sim.s.clock.now = day * 1440 + 720;
        assert_eq!(sim.closed(local), None, "open on day {day}");
    }
    // Without stock it is shut, and the sign says why.
    sim.s.stock[counter] = 0;
    assert_eq!(sim.closed(local).as_deref(), Some("no stock"));
    let reader = (0..sim.s.data.people.len()).next().unwrap();
    sim.edit(reader).room = room;
    sim.observe(reader);
    let e = sim
        .s
        .events
        .iter()
        .rev()
        .find(|e| e.kind == "read sign")
        .expect("sign read");
    assert!(
        e.detail.contains("the cafe was shut: no stock"),
        "{}",
        e.detail
    );
    assert!(matches!(
        &e.payload,
        Payload::Service { closed: true, cause: Some(c), .. } if c == "no stock"
    ));
}

#[test]
fn isolation_and_direction() {
    let mut s = Sim::new(42, 15);
    assert_ne!(s.get(0).bonds[&1].trust, s.get(1).bonds[&0].trust);
    for t in 360..1440 {
        s.advance(t);
        if (0..15).any(|i| s.get(i).belief.is_some()) {
            assert!((0..15).any(|i| s.get(i).belief.is_none()));
            return;
        }
    }
    panic!("nobody observed")
}

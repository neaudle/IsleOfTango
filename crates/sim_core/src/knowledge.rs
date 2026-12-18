use super::*;
impl Sim {
    pub(super) fn closed(&self, local: usize) -> bool {
        self.s.stock[self.s.data.index.towns[local].primary] == 0
            || draw(self.s.seed, 901 + local, self.s.clock.now / 1440) % 5 == 0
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
        let closed = self.closed(local);
        let note = format!("Cafe closed = {closed}");
        let evidence = self.log(
            i,
            "perception",
            "read sign",
            None,
            note.clone(),
            Payload::Service {
                closed,
                confidence: 100,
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
    pub(super) fn reason(&mut self, i: Id, p: &Plan) -> Vec<u64> {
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
            return vec![favor];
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
                    let original = self
                        .s
                        .events
                        .iter()
                        .find(|e| e.id == b.evidence)
                        .map(|e| e.parents.first());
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
            return vec![b.evidence];
        }
        vec![]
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
                let note = format!("Cafe closed = {} confidence {confidence}", b.closed);
                if let Some(existing) = self.get(y).belief.clone()
                    && existing.district == b.district
                    && existing.day == b.day
                    && existing.closed != b.closed
                {
                    let evidence = self.log(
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
                        },
                        vec![b.evidence, event, existing.evidence],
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
                let evidence = self.log(
                    x,
                    "social",
                    "share",
                    Some(y),
                    note.clone(),
                    Payload::Service {
                        closed: b.closed,
                        confidence,
                    },
                    vec![b.evidence, event],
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

use super::*;
impl Sim {
    pub(super) fn closed(&self, local: usize) -> bool {
        self.s.stock[self.s.data.index.towns[local].primary] == 0
            || draw(self.s.seed, 901 + local, self.s.clock.now / 1440) % 5 == 0
    }
    fn remember(&mut self, i: Id, e: u64, note: String) {
        let mut a = self.edit(i);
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
        let evidence = self.log(i, "perception", "read sign", None, note.clone(), vec![]);
        self.s.events.back_mut().unwrap().payload = Payload::Service {
            closed,
            confidence: 100,
        };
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
    pub(super) fn reason(&mut self, i: Id, p: &Plan) -> Vec<u64> {
        if p.act != Eat || self.s.data.primary(p.to) {
            return vec![];
        }
        let now = self.s.clock.now;
        let district = self.s.data.district(p.to);
        let day = now / 1440;
        let recalled = if let Some(b) = self.get(i).belief.clone()
            && b.district == district
            && b.closed
            && b.day == day
            && b.confidence >= 40
        {
            Some((b.source, b.evidence, b.confidence))
        } else {
            let observations = self.get(i).observations.clone();
            observations.iter().rev().find_map(|&evidence| {
                let event = self.s.events.iter().find(|event| event.id == evidence)?;
                if event.time / 1440 != day
                    || self.s.data.district(event.room) != district
                {
                    return None;
                }
                match event.payload {
                    Payload::Service {
                        closed: true,
                        confidence,
                    } if confidence >= 40 => Some((event.actor, evidence, confidence)),
                    _ => None,
                }
            })
        };
        if let Some((source, evidence, _confidence)) = recalled
            && draw(self.s.seed, i, now) % 45 >= 12
        {
            if source != i {
                self.s.stats.reroutes += 1;
                if self.s.stats.example.is_none() {
                    let original = self
                        .s
                        .events
                        .iter()
                        .find(|e| e.id == evidence)
                        .map(|e| e.parents.first());
                    self.s.stats.example = Some(format!(
                        "minute {now}: {} chose store instead of cafe after {} reported closure (report #{}, prior evidence {:?}, decision #{})",
                        self.s.data.people[i].name,
                        self.s.data.people[source].name,
                        evidence,
                        original.flatten().copied().unwrap_or_default(),
                        self.s.stats.events + 1
                    ));
                }
            }
            return vec![evidence];
        }
        vec![]
    }
    fn available(&self, j: Id) -> bool {
        let a = self.get(j);
        let now = self.s.clock.now;
        matches!(a.act, Personal | Rest | Work)
            && a.end > now
            && now > a.last_chat + 105
            && now >= a.start + 10
    }
    pub(super) fn contact(&self, i: Id) -> Option<(Id, i32)> {
        let a = self.get(i);
        let now = self.s.clock.now;
        let p = &self.s.data.people[i];
        if now < a.last_chat + 115 {
            return None;
        }
        let peers = &self.present[a.room];
        let offset = (draw(self.s.seed, i, now + 1) as usize) % peers.len();
        peers
            .iter()
            .cycle()
            .skip(offset)
            .take(peers.len().min(8))
            .copied()
            .filter(|&j| i != j && self.available(j))
            .map(|j| {
                let bond = a.bonds.get(&j);
                let score = 48
                    + p.social / 2
                    + p.community / 5
                    + a.mood
                    + bond.map_or(0, |b| b.trust / 2 + b.owed * 9)
                    + (draw(self.s.seed, j, now) % 40) as i32;
                (j, score)
            })
            .max_by_key(|x| x.1)
    }
    pub(super) fn talk(&mut self, i: Id, j: Id) {
        let now = self.s.clock.now;
        let room = self.get(i).room;
        if room != self.get(j).room || !self.available(j) {
            return self.fail(i, "partner busy");
        }
        let b = self.get(j);
        let q = &self.s.data.people[j];
        let trust = b.bonds.get(&i).map_or(0, |x| x.trust);
        let organic = q.machine.is_none();
        let resistance = if b.act == Work { q.duty / 2 } else { 0 } + b.hunger / 12;
        let roll = (draw(self.s.seed, j, now + 2) % 100) as i32;
        let accepts = q.social + trust + b.mood + roll > 48 + resistance;
        let old_trust = self.get(i).bonds.get(&j).map_or(0, |x| x.trust);
        let prior = b.cause;
        let until = b.end;
        let elapsed = (now - b.start) as i32;
        let helping = self.get(i).bonds.get(&j).is_some_and(|x| x.owed > 0) || roll % 6 == 0;
        let intent = if helping {
            if roll % 2 == 0 {
                "offer help"
            } else {
                "request help"
            }
        } else if trust < -8 {
            "apologize"
        } else {
            [
                "greet",
                if roll < 50 { "chat" } else { "greet" },
                "question",
                "complain",
                "appreciate",
                "disagree",
            ][(roll % 6) as usize]
        };
        self.edit(i).last_chat = now;
        if !accepts {
            self.s.stats.declined += 1;
            self.log(i, "social", "declined", Some(j), intent.into(), vec![prior]);
            self.edit(i).emotion = -3;
            self.start(i, Wait, room, 5);
            return;
        }
        assert!(self.s.clock.queue.remove(&(until, j)));
        self.s.stats.interrupted += 1;
        self.s.stats.social += 1;
        let event = self.log(
            i,
            "social",
            "accepted",
            Some(j),
            format!("{intent} about {}", self.s.data.people[j].task),
            vec![prior],
        );
        {
            let mut a = self.edit(j);
            if organic {
                a.hunger += elapsed;
            }
            a.fatigue += elapsed;
            if a.act == Work {
                a.strain += elapsed
            }
            a.last_chat = now;
            a.cause = event;
        }
        for (x, y) in [(i, j), (j, i)] {
            let p = &self.s.data.people[x];
            let other = &self.s.data.people[y];
            let compatible = p.likes == other.likes;
            let conflict = p.dislikes == other.likes;
            let feeling = (draw(self.s.seed, x, now + 3) % 13) as i32 - 7
                + p.community / 25
                + self.get(x).mood / 4
                + if helping {
                    3
                } else if conflict || matches!(intent, "complain" | "disagree") {
                    -4
                } else if compatible || intent == "apologize" {
                    3
                } else {
                    0
                };
            let mut a = self.edit(x);
            let bond = a.bonds.entry(y).or_insert(Bond {
                trust: 0,
                familiar: 0,
                cause: 0,
                owed: 0,
            });
            let old = bond.trust;
            bond.trust = (old + feeling.signum() * 2 - old / 18).clamp(-40, 40);
            bond.familiar += 1;
            if helping {
                bond.owed = 0
            }
            let new = bond.trust;
            if old != new {
                bond.cause = event;
                self.s.stats.changes += 1
            }
            self.edit(x).emotion = feeling;
            self.remember(
                x,
                event,
                format!("{intent} with #{y}, trust {old} -> {new}"),
            );
            self.start(
                x,
                if helping { Assist } else { Talk },
                room,
                if helping { 30 } else { 16 },
            );
            self.edit(x).partner = Some(y);
        }
        for (x, y) in [(i, j), (j, i)] {
            if x == i {
                self.s.events.back_mut().unwrap().payload = Payload::Exchange {
                    intent: intent.into(),
                    trust_delta: [
                        self.get(i).bonds[&j].trust - old_trust,
                        self.get(j).bonds[&i].trust - trust,
                    ],
                };
            }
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
                    vec![b.evidence, event],
                );
                self.s.events.back_mut().unwrap().payload = Payload::Service {
                    closed: b.closed,
                    confidence,
                };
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

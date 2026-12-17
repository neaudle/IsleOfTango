use super::*;
impl Sim {
    pub(super) fn closed(&self, local: usize) -> bool {
        self.s.stock[self.s.data.index.towns[local].primary] == 0
            || draw(self.s.seed, 901 + local, self.s.clock.now / 1440) % 5 == 0
    }
    pub(super) fn remember(&mut self, i: Id, e: u64, note: String) {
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

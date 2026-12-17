use super::*;
impl Sim {
    /// The help one resident agrees to give another when the island has a
    /// thing the other's work needs and the one who asked does not have it:
    /// the thing changes hands here, in the open, between two people who are
    /// standing in the same room. When there is nothing to pass, accepting is
    /// company and nothing more.
    fn help_with_the_work(&mut self, helper: Id, recipient: Id) {
        if self.hand_over(helper, recipient).is_some() {
            self.s.stats.help_items += 1;
        }
    }
    pub(super) fn available(&self, j: Id) -> bool {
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
        let owes = |x, y| self.get(x).bonds.get(&y).is_some_and(|bond| bond.owed > 0);
        let returning = owes(i, j);
        let helping = returning || roll % 6 == 0;
        // A strained initiator can ask for help without inspecting the peer's needs.
        let requesting = helping && !returning && self.get(i).strain >= 120;
        let (helper, recipient) = if requesting { (j, i) } else { (i, j) };
        let repaying = helping && owes(helper, recipient);
        let intent = if helping {
            if !requesting {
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
            if helping {
                self.s.stats.help_declined += 1;
            }
            self.log(i, "social", "declined", Some(j), intent.into(), vec![prior]);
            self.edit(i).emotion = -3;
            self.start(i, Wait, room, 5);
            return;
        }
        assert!(self.s.clock.queue.remove(&(until, j)));
        self.s.stats.interrupted += 1;
        self.s.stats.social += 1;
        if helping {
            self.s.stats.help_outcomes += 1;
        }
        let event = self.log(
            i,
            "social",
            "accepted",
            Some(j),
            format!("{intent} about {}", self.s.data.people[recipient].task),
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
            // One outstanding favor per direction. A return never creates a new debt.
            if repaying && x == helper {
                bond.owed = 0;
            } else if helping && !repaying && x == recipient {
                bond.owed = 1;
            }
            let new = bond.trust;
            if old != new {
                bond.cause = event;
                self.s.stats.changes += 1
            }
            let memory = if helping {
                let action = if repaying {
                    "returned a favor to"
                } else {
                    "helped"
                };
                format!("#{helper} {action} #{recipient}, trust {old} -> {new}")
            } else {
                format!("{intent} with #{y}, trust {old} -> {new}")
            };
            self.edit(x).emotion = feeling;
            self.remember(x, event, memory);
            self.start(
                x,
                if helping { Assist } else { Talk },
                room,
                if helping { 30 } else { 16 },
            );
            self.edit(x).partner = Some(y);
        }
        // Accepting a help is agreeing to do the thing. Where the island has
        // the tool the work needs and the one who asked has none, the help is
        // the tool changing hands.
        if helping {
            self.help_with_the_work(helper, recipient);
        }
        self.s.events.back_mut().unwrap().payload = Payload::Exchange {
            intent: intent.into(),
            trust_delta: [
                self.get(i).bonds[&j].trust - old_trust,
                self.get(j).bonds[&i].trust - trust,
            ],
        };
        self.share_service(i, j, room, event);
    }
}

#[test]
fn monthly_favors_reconcile_with_accepted_exchanges() {
    use std::collections::BTreeSet;

    fn outstanding(sim: &Sim) -> BTreeSet<(Id, Id)> {
        let mut favors = BTreeSet::new();
        for i in 0..VILLAGE {
            for (&j, bond) in &sim.get(i).bonds {
                assert!(matches!(bond.owed, 0 | 1));
                if bond.owed == 1 {
                    favors.insert((i, j));
                }
            }
        }
        favors
    }

    let mut sim = Sim::new(42, VILLAGE);
    let mut expected = outstanding(&sim);
    let (mut offers, mut requests, mut returns, mut last) = (0, 0, 0, 0);
    for step in 1..=120 {
        sim.advance(step * 360);
        for event in sim.s.events.iter().filter(|e| e.id > last) {
            let Payload::Exchange { intent, .. } = &event.payload else {
                continue;
            };
            let (helper, recipient) = match intent.as_str() {
                "offer help" => {
                    offers += 1;
                    (event.actor, event.peer.unwrap())
                }
                "request help" => {
                    requests += 1;
                    (event.peer.unwrap(), event.actor)
                }
                _ => continue,
            };
            if expected.remove(&(helper, recipient)) {
                returns += 1;
            } else {
                expected.insert((recipient, helper));
            }
        }
        last = sim.s.stats.events;
        assert_eq!(offers + requests, sim.s.stats.help_outcomes);
        assert_eq!(outstanding(&sim), expected);
        if step == 60 {
            let (state, agents) = sim.snapshot();
            sim = Sim::restore(state, agents).unwrap();
            assert_eq!(outstanding(&sim), expected);
        }
    }
    assert!(requests > 0 && offers > 0 && returns > 0 && sim.s.stats.help_declined > 0);
    eprintln!(
        "{offers} offers, {requests} requests, {returns} repayments, {} outstanding",
        expected.len()
    );
}

use super::*;
impl Sim {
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

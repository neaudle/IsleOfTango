use super::*;
impl Sim {
    pub(super) fn available(&self, j: Id) -> bool {
        let a = self.get(j);
        let now = self.s.clock.now;
        matches!(a.act, Personal | Rest | Work)
            && a.end > now
            && now > a.last_chat + 105
            && now >= a.start + 10
    }
    #[cfg(test)]
    pub(super) fn contact(&self, i: Id) -> Option<(Id, i32)> {
        // The last of equals, as `max_by_key` always chose.
        let all = self.contacts(i);
        let top = all.first()?.1;
        all.into_iter().rfind(|x| x.1 == top)
    }

    /// Everyone at hand worth a word, the most wanted first.
    pub(super) fn contacts(&self, i: Id) -> Vec<(Id, i32)> {
        self.contact_candidates(i).unwrap_or_default()
    }

    fn contact_candidates(&self, i: Id) -> Option<Vec<(Id, i32)>> {
        let a = self.get(i);
        let now = self.s.clock.now;
        let p = &self.s.data.people[i];
        if now < a.last_chat + 115 {
            return None;
        }
        let peers = &self.present[a.room];
        let offset = (draw(self.s.seed, i, now + 1) as usize) % peers.len();
        if peers.is_empty() {
            return None;
        }
        let mut all: Vec<(Id, i32)> = peers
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
                    + if a.trial.is_some_and(|t| t.source == j) {
                        22
                    } else {
                        0
                    }
                    + p.community / 5
                    + a.mood
                    + bond.map_or(0, |b| b.trust / 2 + b.owed * 9)
                    // A friend is sought out; someone fallen out with is
                    // avoided until the one choosing is ready to make it up.
                    + if self.friends(i, j) { 14 } else { 0 }
                    + bond.and_then(|b| b.rift).map_or(0, |_| {
                        if self.ready(i, j) { 45 } else { -90 }
                    })
                    + (draw(self.s.seed, j, now) % 40) as i32;
                (j, score)
            })
            .collect();
        // Later of equals first, as `max_by_key` always chose.
        all.reverse();
        all.sort_by_key(|x| std::cmp::Reverse(x.1));
        Some(all)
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
        // A quarrel not yet put down colors everything: the one ready to make
        // it up may be forgiven or turned away; nobody is easy company before.
        let rifts = [
            self.get(i).bonds.get(&j).and_then(|x| x.rift),
            b.bonds.get(&i).and_then(|x| x.rift),
        ];
        let amending = rifts[0].is_some() && self.ready(i, j);
        let cold = rifts[0].is_some() && !amending;
        let accepts = if amending {
            roll < if self.ready(j, i) {
                30 + q.community / 2 + q.duty / 4
            } else {
                6
            }
        } else {
            !cold && q.social + trust + b.mood + roll > 48 + resistance
        };
        let old_trust = self.get(i).bonds.get(&j).map_or(0, |x| x.trust);
        let prior = b.cause;
        let until = b.end;
        let elapsed = (now - b.start) as i32;
        let owes = |x, y| self.get(x).bonds.get(&y).is_some_and(|bond| bond.owed > 0);
        let returning = owes(i, j);
        let friends = self.friends(i, j);
        let helping = !amending && !cold && (returning || roll % if friends { 4 } else { 6 } == 0);
        // A strained initiator can ask for help without inspecting the peer's needs.
        let requesting = helping && !returning && self.get(i).strain >= 120;
        let (helper, recipient) = if requesting { (j, i) } else { (i, j) };
        let repaying = helping && owes(helper, recipient);
        let intent = if amending {
            "make amends"
        } else if cold {
            "keep away"
        } else if helping {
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
        self.pass_bulletin(i, j);
        if !accepts {
            self.s.stats.declined += 1;
            if helping {
                self.s.stats.help_declined += 1;
            }
            self.log(
                i,
                "social",
                "declined",
                Some(j),
                intent.into(),
                Payload::Failure,
                vec![prior],
            );
            self.edit(i).emotion = -3;
            if amending {
                // A turned-down apology starts the waiting again.
                let b = self.edit(i).bonds.get_mut(&j).unwrap();
                b.rift.as_mut().unwrap().since = now;
                b.trust = (b.trust - 1).max(-40);
            }
            self.start(i, Wait, room, 5);
            return;
        }
        self.peer_sale(i, j);
        assert!(self.s.clock.queue.remove(&(until, j)));
        self.s.stats.interrupted += 1;
        self.s.stats.social += 1;
        if helping {
            self.s.stats.help_outcomes += 1;
        }
        let reactions = [(i, j, old_trust), (j, i, trust)].map(|(x, y, old)| {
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
                } else if compatible || matches!(intent, "apologize" | "make amends") {
                    3
                } else {
                    0
                };
            let new = (old + feeling.signum() * 2 - old / 18).clamp(-40, 40);
            (x, y, feeling, old, new)
        });
        // Account for the interrupted activity up to the moment of agreement.
        {
            let a = self.edit(j);
            if organic {
                a.hunger += elapsed;
            }
            a.fatigue = Self::fatigue_after(a.fatigue, a.act, elapsed);
            if a.act == Work {
                a.strain += elapsed
            }
            a.last_chat = now;
        }
        // Splitting the load relieves accumulated strain. Both still spend
        // the full half hour on Assist and incur its normal exertion.
        let aid = helping.then(|| {
            let strain_before = self.get(recipient).strain;
            let relief = strain_before.min(60).max(0);
            let origin = if repaying {
                self.get(helper).bonds[&recipient].favor_event
            } else {
                None
            };
            Aid {
                helper,
                recipient,
                repayment: repaying,
                origin,
                strain_before,
                relief,
            }
        });
        let mut parents = vec![prior];
        if let Some(help) = &aid {
            self.edit(recipient).strain -= help.relief;
            if let Some(id) = help.origin
                && id != prior
            {
                parents.push(id);
            }
        }
        let event = self.log(
            i,
            "social",
            "accepted",
            Some(j),
            format!("{intent} about {}", self.s.data.people[recipient].task),
            Payload::Exchange {
                intent: intent.into(),
                aid,
                trust_delta: reactions.map(|(_, _, _, old, new)| new - old),
            },
            parents,
        );
        self.edit(j).cause = event;
        let revisit = (self.s.data.rooms[room].rule() == Entry::Public
            && !self.s.data.rooms[room].private)
            .then_some((room, now));
        for (x, y, feeling, old, new) in reactions {
            let a = self.edit(x);
            let bond = a.bonds.entry(y).or_default();
            bond.trust = new;
            bond.familiar += 1;
            // One outstanding favor per direction. A return never creates a new debt.
            if repaying && x == helper {
                bond.owed = 0;
                bond.favor_event = None;
                bond.revisit = None;
            } else if helping && !repaying && x == recipient && bond.owed == 0 {
                bond.favor_event = Some(event);
                bond.revisit = revisit;
                bond.owed = 1;
                bond.owed_at = now;
            }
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
        if helping && self.hand_over(helper, recipient).is_some() {
            self.s.stats.help_items += 1;
        }
        self.share_service(i, j, room, event);
        if !helping {
            self.maybe_gift(i, j, event);
        }
        if !helping && matches!(intent, "question" | "appreciate") && reactions[0].2 > 0 {
            self.consider_pastime(i, j, event);
        }
        self.affairs(
            i,
            j,
            event,
            intent,
            helping.then_some((helper, recipient, repaying)),
            [reactions[0].2, reactions[1].2],
            rifts,
        );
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

/// A help accepted at a public room is the recorded reason for the later choice
/// that sends the owed resident back to it: the kernel writes that accepted
/// exchange's own id into the choice, the choice is logged at the room the
/// resident is standing in, which is not the room the help was done in, and it
/// asks for the one who helped. Nothing here is read off two residents met in
/// one room.
#[test]
fn a_favor_that_sends_somebody_walking_names_the_favor_it_stands_on() {
    struct Favor {
        debtor: Id,
        creditor: Id,
        venue: Id,
        at: Minute,
    }
    let mut sim = Sim::new(7, VILLAGE);
    let mut favors: BTreeMap<u64, Favor> = BTreeMap::new();
    let (mut last, mut walked, mut found_before_evening) = (0, 0, 0);
    // Read the log every six hours, before its ring of 4,096 events turns over.
    for step in 1..=60 {
        sim.advance(step * 360);
        for e in sim.s.events.iter().filter(|e| e.id > last) {
            match &e.payload {
                // A help accepted at a room anyone may walk into is one the
                // owed resident is left remembering, and where they may be
                // looked for.
                Payload::Exchange { aid: Some(aid), .. }
                    if !aid.repayment
                        && sim.state().data.rooms[e.room].rule() == Entry::Public
                        && !sim.state().data.rooms[e.room].private =>
                {
                    favors.insert(
                        e.id,
                        Favor {
                            debtor: aid.recipient,
                            creditor: aid.helper,
                            venue: e.room,
                            at: e.time,
                        },
                    );
                }
                // The choice to set out names the help it stands on by its id.
                Payload::Decision(plan) if plan.act == Personal => {
                    let Some(&cause) = e.parents.iter().find(|p| favors.contains_key(p)) else {
                        continue;
                    };
                    let favor = &favors[&cause];
                    assert_eq!(e.actor, favor.debtor, "the owed resident chooses");
                    assert_eq!(
                        plan.peer,
                        Some(favor.creditor),
                        "and asks for the one who helped"
                    );
                    assert_eq!(plan.to, favor.venue, "at the room the help was done in");
                    assert_ne!(e.room, favor.venue, "choosing from another room");
                    assert!(e.time >= favor.at + 1440, "a day at least after it");
                    walked += 1;
                }
                Payload::Revisit {
                    origin,
                    available: true,
                } if e.time % 1440 < 17 * 60 => {
                    let favor = &favors[origin];
                    assert_eq!(
                        (e.actor, e.room, e.peer),
                        (favor.debtor, favor.venue, Some(favor.creditor))
                    );
                    assert!(e.parents.contains(origin));
                    found_before_evening += 1;
                }
                _ => {}
            }
        }
        last = sim.s.stats.events;
    }
    eprintln!(
        "{walked} choices walked back to a favor, {} favors owed",
        favors.len()
    );
    assert!(
        walked > 0,
        "nobody was sent back for a favor in fifteen days"
    );
    assert!(
        found_before_evening > 0,
        "no revisit found the creditor before evening"
    );
}

#[test]
fn help_counts_strain_from_the_interrupted_shift() {
    let mut sim = Sim::new(42, VILLAGE);
    let mut shifts = BTreeSet::new();
    let (mut last, mut helped_during_work) = (0, 0);
    for step in 1..=16 {
        sim.advance(step * 720);
        for event in sim.s.events.iter().filter(|event| event.id > last) {
            match &event.payload {
                Payload::Decision(plan) if plan.act == Work => {
                    shifts.insert(event.id);
                }
                Payload::Exchange { aid: Some(aid), .. }
                    if event.peer == Some(aid.recipient)
                        && event
                            .parents
                            .first()
                            .is_some_and(|parent| shifts.contains(parent)) =>
                {
                    // A peer must have worked at least ten minutes to be interruptible.
                    assert!(aid.strain_before >= 10, "{event:?}");
                    assert_eq!(aid.relief, aid.strain_before.min(60));
                    helped_during_work += 1;
                }
                _ => {}
            }
        }
        last = sim.s.stats.events;
    }
    assert!(helped_during_work > 0);
}

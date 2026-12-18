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
                    + if a.trial.is_some_and(|t| t.source == j) {
                        22
                    } else {
                        0
                    }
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
        // A grudge is kept by the hands that were in it, and only by hands that
        // can keep one: a unit that serves at a counter stands in nobody's
        // memory and is asked for no apology.
        let flesh = organic && self.s.data.people[i].machine.is_none();
        // One half of a disagreement these hands still carry, spoken to the very
        // hands it was with: the island's own `apologize` intent, volunteered by
        // the resident who carries the memory and by nobody else. Nothing
        // schedules it - it lands on the minute these hands next choose to speak
        // to that pair of hands - and it buys nothing by itself.
        let apology = self
            .get(i)
            .breach
            .filter(|owed| owed.peer == j)
            .map(|owed| (owed.said, owed.at, owed.room));
        let intent = if helping {
            if !requesting {
                "offer help"
            } else {
                "request help"
            }
        } else if trust < -8 || apology.is_some() {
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
                } else if compatible || intent == "apologize" {
                    3
                } else {
                    0
                };
            let new = (old + feeling.signum() * 2 - old / 18).clamp(-40, 40);
            (x, y, feeling, old, new)
        });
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
            a.cause = event;
        }
        let revisit = (self.s.data.rooms[room].rule() == Entry::Public
            && !self.s.data.rooms[room].private)
            .then_some((room, now));
        for (x, y, feeling, old, new) in reactions {
            let a = self.edit(x);
            let bond = a.bonds.entry(y).or_insert(Bond {
                trust: 0,
                familiar: 0,
                cause: 0,
                owed: 0,
                favor_event: None,
                revisit: None,
            });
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
        // A disagreement that cost both halves of it standing is a thing the
        // island keeps the memory of, in each pair of hands' own keeping: who it
        // was with, where, when, and which telling it was. Two copies of one
        // event, and each of the pair carries their own account of it.
        if flesh && intent == "disagree" && reactions.iter().all(|&(_, _, _, old, new)| new < old) {
            let at = self.s.clock.now;
            for (x, y) in [(i, j), (j, i)] {
                self.edit(x).breach = Some(Breach {
                    peer: y,
                    said: event,
                    room,
                    at,
                });
            }
        }
        // And the attempt, on the minute it is made. The exchange above is the
        // island's own `apologize` intent answered by the island's own reaction
        // rule, untouched; this is the record that the attempt was made, parented
        // on the disagreement it answers. It ends nothing: the peer keeps their
        // own memory of the disagreement whatever they answered, and an apology
        // that is not heard is no apology at all.
        if let Some((said, at, at_room)) = apology
            && accepts
        {
            self.edit(i).breach = None;
            self.s.stats.apologies += 1;
            let (mine, theirs) = (&self.s.data.people[i].name, &self.s.data.people[j].name);
            let told = self.log(
                i,
                "social",
                "apologized",
                Some(j),
                format!(
                    "{mine} offered an apology to {theirs}, owed for the disagreement \
                     of m{at} at {}",
                    self.s.data.rooms[at_room].name
                ),
                Payload::Apology {
                    breach: said,
                    peer: j,
                    room,
                },
                vec![event],
            );
            self.remember(
                i,
                told,
                format!("offered an apology to #{j}, owed for the disagreement #{said}"),
            );
        }
        if helping && self.hand_over(helper, recipient).is_some() {
            self.s.stats.help_items += 1;
        }
        self.share_service(i, j, room, event);
        if !helping && matches!(intent, "question" | "appreciate") && reactions[0].2 > 0 {
            self.consider_pastime(i, j, event);
        }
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

/// The last disagreement of the run that both halves of it still carry: an
/// accepted `disagree` exchange that cost each of the pair standing, told
/// between two residents, and named by both of their own keepings.
#[cfg(test)]
fn carried_breach(sim: &Sim) -> Option<(Id, Id, u64)> {
    for e in sim.s.events.iter().rev() {
        let Payload::Exchange {
            intent,
            trust_delta,
            ..
        } = &e.payload
        else {
            continue;
        };
        let peer = e.peer?;
        if e.system != "social"
            || e.kind != "accepted"
            || intent != "disagree"
            || !trust_delta.iter().all(|d| *d < 0)
            || sim.s.data.people[e.actor].machine.is_some()
            || sim.s.data.people[peer].machine.is_some()
        {
            continue;
        }
        let (mine, theirs) = (sim.get(e.actor).breach, sim.get(peer).breach);
        if mine.is_some_and(|b| b.peer == peer && b.said == e.id)
            && theirs.is_some_and(|b| b.peer == e.actor && b.said == e.id)
        {
            return Some((e.actor, peer, e.id));
        }
    }
    None
}

/// One half of a recorded disagreement speaks to the other half about it, with
/// the island's own conversation rule carrying the words: the attempt is told
/// once, named for that disagreement's own telling and for that pair, and the
/// peer answers by the rule every conversation is answered by. Nothing here
/// forgives, settles, or schedules anything.
#[test]
fn one_half_of_a_disagreement_offers_an_apology_to_the_other() {
    use crate::tests::relocate;

    let mut sim = Sim::new(42, VILLAGE);
    // The disagreement is the island's own, and so is the memory of it: the run
    // is walked until a pair stands in one, and no quarrel is written by hand.
    let (i, j, said) = (1..=12)
        .find_map(|day| {
            sim.advance(day * 1440);
            carried_breach(&sim)
        })
        .expect("the island has a disagreement it keeps the memory of within 12 days");
    let (record, peer_record) = (sim.get(i).breach.unwrap(), sim.get(j).breach.unwrap());
    let breach = sim
        .s
        .events
        .iter()
        .find(|e| e.id == said)
        .expect("the disagreement is in the book");
    let (said_at, said_room) = (breach.time, breach.room);
    assert_eq!(
        (record.peer, record.said, record.at, record.room),
        (j, said, said_at, said_room),
        "the memory each of them carries is the disagreement's own"
    );
    assert_eq!((peer_record.peer, peer_record.said), (i, said));
    let (quarrel, quarrel_peer) = (breach.actor, breach.peer);
    assert_eq!(
        (quarrel, quarrel_peer),
        (i, Some(j)),
        "the disagreement this answers is that pair's"
    );
    assert_eq!(sim.s.stats.apologies, 0, "nothing has been offered yet");
    assert_eq!(
        sim.s
            .events
            .iter()
            .filter(|e| e.system == "social" && e.kind == "apologized")
            .count(),
        0,
        "and no attempt has been told"
    );
    // The pair are at the gathering place of the settlement they both belong
    // to, on their feet, with the hour ahead of them. Only the room and the
    // clock are set here: no intent, no bond and no apology is written here.
    let local = sim.s.data.district(sim.s.data.people[i].home);
    assert_eq!(
        sim.s.data.district(sim.s.data.people[j].home),
        local,
        "the pair belong to one settlement"
    );
    let room = sim.s.data.index.towns[local].gather;
    let now = sim.s.clock.now;
    relocate(&mut sim, i, room);
    relocate(&mut sim, j, room);
    for k in [i, j] {
        let due = sim.get(k).end;
        assert!(sim.s.clock.queue.remove(&(due, k)));
        sim.s.clock.queue.insert((now + 180, k));
        let a = sim.edit(k);
        (a.start, a.end, a.last_chat) = (now - 30, now + 180, 0);
    }
    let (trust, favour) = (sim.get(j).bonds[&i].trust, sim.get(i).bonds[&j].trust);
    // The speaker is the one who walks up, so their own minute is the one spent:
    // `run_plan` spends it before a conversation is spoken, and this test does
    // the same before calling the island's own conversation rule.
    assert!(sim.s.clock.queue.remove(&(now + 180, i)));
    sim.talk(i, j);
    let told: Vec<&Event> = sim
        .s
        .events
        .iter()
        .filter(|e| e.system == "social" && e.kind == "apologized")
        .collect();
    let heard = sim.get(i).breach.is_none();
    assert_eq!(heard, !told.is_empty(), "a telling for each heard offer");
    assert_eq!(
        told.len() as u64,
        sim.s.stats.apologies,
        "the count is the tellings"
    );
    let attempt = told.first().expect("the offer was made and heard");
    let exchange = sim
        .s
        .events
        .iter()
        .find(|e| e.id == attempt.parents[0])
        .expect("the attempt is parented on the talk that carried it");
    assert_eq!(
        (attempt.actor, attempt.peer),
        (i, Some(j)),
        "that pair spoke, and they were the pair it was owed to"
    );
    assert_eq!((attempt.room, attempt.time), (room, now), "and there, then");
    assert!(
        matches!(attempt.payload, Payload::Apology { breach, peer, room: at }
                 if breach == said && peer == j && at == room),
        "the attempt names that disagreement, that peer and that place"
    );
    assert!(
        matches!(&exchange.payload, Payload::Exchange { intent, .. }
                 if intent == "apologize"),
        "carried by the island's own apologize intent, not a new one"
    );
    assert_eq!((exchange.actor, exchange.peer), (i, Some(j)));
    // No automatic forgiveness: the answer is the reaction rule every
    // conversation is answered by, and that rule moves standing by two at most.
    let (after, back) = (sim.get(j).bonds[&i].trust, sim.get(i).bonds[&j].trust);
    assert!(
        (after - trust).abs() <= 2 && (back - favour).abs() <= 2,
        "one conversation moved standing by {} and {}, the standing rule's own reach",
        after - trust,
        back - favour
    );
    assert!(
        matches!(&exchange.payload, Payload::Exchange { trust_delta, .. }
                 if trust_delta == &[back - favour, after - trust]),
        "and the bond moved by exactly what that exchange told"
    );
    assert_eq!(
        sim.get(j).breach,
        Some(peer_record),
        "the peer keeps their own memory of the disagreement"
    );
    assert!(
        sim.get(i).breach.is_none(),
        "and the one who spoke carries nothing"
    );
    assert!(
        sim.get(i).observations.contains(&attempt.id),
        "the offer is in the speaker's own keeping of what they were at"
    );
    assert!(
        sim.get(i)
            .memories
            .back()
            .is_some_and(|(_, note)| note.contains(&format!("#{said}"))),
        "and their own memory of it names the disagreement it answers"
    );
    assert_eq!(
        sim.s.stats.apologies, 1,
        "offered once, for that one record"
    );
    eprintln!(
        "{} offered an apology to {} at m{now}: for the disagreement #{said} of day {} at {}, \
         and the answer moved standing by {} and {}",
        sim.s.data.people[i].name,
        sim.s.data.people[j].name,
        said_at / 1440,
        sim.s.data.rooms[said_room].name,
        after - trust,
        back - favour
    );

    // The record is the pair's, and it is each half's to answer: the other half
    // of that same disagreement stands in the same standing to speak, and every
    // attempt in the run names that one disagreement and this one pair.
    for k in [i, j] {
        let a = sim.edit(k);
        (a.act, a.start, a.last_chat) = (Rest, now - 30, 0);
    }
    let due = sim.get(j).end;
    assert!(sim.s.clock.queue.remove(&(due, j)));
    sim.talk(j, i);
    let attempts: Vec<&Event> = sim
        .s
        .events
        .iter()
        .filter(|e| e.system == "social" && e.kind == "apologized")
        .collect();
    assert_eq!(
        attempts.len() as u64,
        sim.s.stats.apologies,
        "every telling is an apology offered"
    );
    for e in &attempts {
        assert!(
            matches!(e.payload, Payload::Apology { breach, peer, .. }
                     if breach == said
                         && (peer == j && e.actor == i || peer == i && e.actor == j)),
            "and every one of them names this disagreement and this pair"
        );
    }
    assert!(
        attempts.len() <= 2,
        "one offer a side at most, from a pair that has said it"
    );
    sim.check();

    // Does the island come to this on its own? A second seed, a fortnight.
    let mut live = Sim::new(7, VILLAGE);
    for day in 1..=15 {
        live.advance(day * 1440);
    }
    let carrying = (0..VILLAGE)
        .filter(|&k| live.get(k).breach.is_some())
        .count();
    assert!(
        carrying > 0,
        "the island comes by a disagreement it remembers on its own"
    );
    assert!(
        live.s.stats.apologies > 0,
        "and one half of one of them speaks to the other, unasked, in a fortnight"
    );
    eprintln!(
        "a second seed, a fortnight: {} apologies offered, {carrying} residents carrying a \
         disagreement",
        live.s.stats.apologies
    );
}

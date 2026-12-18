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
        // The hands an accepted request would name, read off the aid the
        // exchange below is about to take into its own record: a request
        // answered with hands is answered by those very hands, by id, and by
        // nobody the island merely happens to be standing near.
        let co_carry = aid
            .as_ref()
            .map(|help| (help.helper, help.recipient))
            .filter(|_| requesting);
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
        // An accepted REQUEST for help is answered with hands when the hands
        // that asked have a full hand-load in them: the very helper that
        // exchange names, by the id the island just wrote into its own telling,
        // takes the other end of that load and walks it to the bench the
        // deferred job is waiting at. A declined one buys nothing, as ever.
        if let Some((hands, asking)) = co_carry.filter(|_| accepts) {
            self.share_the_load(hands, asking, event);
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

/// A pair of hands stood in a room with nothing in them: the island's own
/// `relocate`, plus the meal they were eating left behind - a body lifted into
/// another room is not still seated to a packed portion, and the island's own
/// state check keeps those two facts apart. The minute the island has for these
/// hands is their own: a conversation is spoken to them on it, so the clock is
/// left as the island left it.
#[cfg(test)]
fn stand_in(sim: &mut Sim, i: Id, room: Id) {
    crate::tests::relocate(sim, i, room);
    sim.edit(i).packed = None;
}

/// The other end of a heavy load: the minute an ACCEPTED request for help finds
/// the hands that asked standing with a full hand-load in them, the one pair of
/// hands that request names takes half of that very load into their own hands
/// and walks it to the bench the deferred job is waiting at. Measured off the
/// load that is really in those hands, the residents who really lifted and
/// really took it, and the store it really arrives in.
#[test]
fn an_accepted_request_for_help_takes_the_other_end_of_the_load() {
    use crate::production::HAND_KG;

    let mut sim = Sim::new(7, VILLAGE);
    // The morning the island is found in: a morning's living, so the pair of
    // hands, their bench and the room the material lies in are the ones the
    // island has come to by itself and the clock is a clock.
    sim.advance(540);
    // The heavy load is the island's own heaviest, and the arithmetic that asks
    // for it is the island's own. Read off content first: the jobs that cannot be
    // worked for want of ONE material, where that material's whole need - what
    // the job takes plus what the settlement uses in a day - is a hand-load or
    // more, and lies in a room other than the one the job is worked at.
    let wants: Vec<(Id, Id, Id, Id, Id)> = (0..sim.s.data.recipes.len())
        .filter_map(|k| {
            let recipe = &sim.s.data.recipes[k];
            let work = recipe.work_room;
            let carrier = (0..VILLAGE).find(|&i| {
                sim.s.data.people[i].machine.is_none()
                    && sim.s.data.people[i].job == work
                    && sim.may_make(i, recipe)
            })?;
            let res = recipe.inputs.iter().find_map(|input| {
                let body = &sim.s.data.resources[input.resource_id];
                // The material has to lie in a room these hands must walk to.
                body.destination_room.filter(|&room| room != work)?;
                (body.daily_use + input.kg >= HAND_KG
                    && body.storage_capacity.unwrap_or(usize::MAX) >= HAND_KG)
                    .then_some(input.resource_id)
            })?;
            let source = sim.s.data.resources[res].destination_room?;
            // The load is fetched on the island's own walk, and the island's own
            // clock refuses to count a walk of no minutes at all: the road from
            // the bench to where the material lies has to take minutes.
            let walked = sim
                .s
                .data
                .route_for(carrier, work, source)
                .and_then(|path| path.first().copied())
                .is_some_and(|next| sim.leg_minutes(work, next) > 0);
            if !walked {
                return None;
            }
            // The ask is made where the material lies, and a store room with no
            // counter in it is where a load of material is stood down: no serving
            // is shared out over such a conversation, and the pair of hands that
            // agree are left to the load itself.
            if sim.s.data.index.counters[source].is_some() {
                return None;
            }
            Some((carrier, k, res, work, source))
        })
        .collect();
    // The premise, in the island's own words: the shelf the finished job is kept
    // on stands empty and has room for the job's output, so the job is idle; every
    // OTHER material that job wants is on the shelf it is kept on; and the store of
    // the one material it lacks stands empty with a whole hand-load of it lying
    // where it lies. Those are the island's own fields, and it is `deferred_job`,
    // `material_request` and `lift` that turn them into a load in somebody's
    // hands - this test writes no ask, no weight, no source and no walk. The
    // premise is only the premise when the island itself writes that ask, so the
    // first job that really does it is the one this is measured on.
    let mut premise = None;
    for (carrier, job, res, bench, source) in wants {
        let mut shelf = std::collections::BTreeMap::new();
        for (k, other) in sim.s.data.recipes.iter().enumerate() {
            if other.work_room != bench
                || shelf.contains_key(&(other.output_container, other.output_item))
            {
                continue;
            }
            // The job the island finds first is the one it is idle on: the shelf
            // its output is kept on is the only one left standing empty.
            let slot = (other.output_container, other.output_item);
            shelf.insert(slot, sim.s.container_inventory[slot.0][slot.1].count);
            sim.s.container_inventory[slot.0][slot.1].count = usize::from(k != job);
        }
        let inputs = sim.s.data.recipes[job].inputs.clone();
        let mut stores = std::collections::BTreeMap::new();
        for input in &inputs {
            if !stores.contains_key(&input.resource_id) {
                stores.insert(
                    input.resource_id,
                    (
                        sim.s.resources[input.resource_id].stored,
                        sim.s.resources[input.resource_id].gathered,
                    ),
                );
            }
            // Every material the job wants but does not lack is on the shelf it
            // is kept on, so the one it lacks is the one the ask names.
            sim.s.resources[input.resource_id].stored =
                input.kg + sim.s.data.resources[input.resource_id].daily_use;
        }
        stores
            .entry(res)
            .or_insert((sim.s.resources[res].stored, sim.s.resources[res].gathered));
        sim.s.resources[res].stored = 0;
        sim.s.resources[res].gathered = sim.s.resources[res].gathered.max(HAND_KG);
        stand_in(&mut sim, carrier, bench);
        let asked = sim.material_request(carrier);
        if !matches!(&asked, Some(asked) if asked.kg == HAND_KG
            && asked.resource == res
            && asked.from == source
            && asked.to == bench
            && asked.recipe == job)
        {
            for (slot, count) in shelf {
                sim.s.container_inventory[slot.0][slot.1].count = count;
            }
            for (body, store) in stores {
                sim.s.resources[body].stored = store.0;
                sim.s.resources[body].gathered = store.1;
            }
            continue;
        }
        let asked = asked.unwrap();
        premise = Some((carrier, job, res, bench, source, asked));
        break;
    }
    let (carrier, job, res, bench, source, asked) = premise.expect(
        "the island authors a job it cannot work for want of a whole hand-load of one material, \
         and asks for that hand-load by name",
    );
    let (gathered, stored, fetched) = (
        sim.s.resources[res].gathered,
        sim.s.resources[res].stored,
        sim.s.stats.fetched,
    );
    assert_eq!(
        (
            asked.kg,
            asked.lifted,
            asked.resource,
            asked.from,
            asked.to,
            asked.recipe
        ),
        (HAND_KG, Minute::MAX, res, source, bench, job),
        "a full hand-load, promised and not yet lifted, of the material the idle job waits on"
    );
    // The walk the island itself sends these hands on: out to where the material
    // lies, and the load lifted there by the island's own `lift`.
    let to_the_source = Plan {
        packed: None,
        act: Act::Fetch,
        to: source,
        peer: None,
        score: 1,
        errand: None,
    };
    sim.run_plan(carrier, to_the_source.clone());
    stand_in(&mut sim, carrier, source);
    sim.run_plan(carrier, to_the_source);
    let now = sim.s.clock.now;
    let load = sim
        .get(carrier)
        .carried
        .expect("the load is lifted and standing in these hands");
    assert_eq!(
        (load.kg, load.resource, load.from, load.to, load.recipe),
        (HAND_KG, res, source, bench, job),
        "the load these hands stand under is the one the deferred job asked for"
    );
    assert!(load.lifted < Minute::MAX, "and it is in the hands");
    assert_eq!(
        sim.s.resources[res].gathered,
        gathered - HAND_KG,
        "the pile at the source is one hand-load smaller"
    );
    // Two pairs of hands of that same settlement stand where the material lies,
    // with nothing in their own hands - the island's own rule that a pair of
    // hands carries one thing at a time is what keeps them out of the load until
    // it is asked for. Only the room they stand in is set here.
    let local = sim.s.data.district(bench);
    let neighbours: Vec<Id> = (0..VILLAGE)
        .filter(|&h| {
            h != carrier
                && sim.s.data.people[h].machine.is_none()
                && sim.s.data.district(sim.s.data.people[h].job) == local
        })
        .take(24)
        .collect();
    assert!(
        neighbours.len() > 12,
        "a settlement has neighbours to ask: {} ",
        neighbours.len()
    );
    for h in &neighbours {
        stand_in(&mut sim, *h, source);
    }
    let peers: Vec<Id> = sim
        .occupants(source)
        .iter()
        .copied()
        .filter(|&h| h != carrier && sim.s.data.people[h].machine.is_none())
        .collect();
    assert!(
        peers.len() > 1,
        "two pairs of hands stand where the load was lifted"
    );

    // The hands that are asked are the ones standing where the load was lifted.
    // Nothing is read off nearness here: the helper is the one the ACCEPTED
    // request itself names, and all this chooses is whom to ask.
    let mut helper = None;
    for h in &peers {
        // The one thing set for these hands is that they are free of anything in
        // their own keeping, awake, and in no mind to refuse the ask. The island's
        // own coin, its own `request help` intent and its own acceptance rule do
        // the rest, on the minute the island has for them. Hands with a thing of
        // their own to hand over are answered with THAT, on a walk of the island's
        // own writing, and not with hands - so the hands asked here are the ones
        // with nothing in their keeping, the same hands the load is shared with.
        if sim.get(*h).inventory.iter().any(|slot| slot.count > 0) {
            continue;
        }
        stand_in(&mut sim, *h, source);
        let a = sim.edit(*h);
        (a.last_chat, a.hunger, a.mood) = (0, 0, 1000);
        assert_eq!(
            sim.get(*h).carried,
            None,
            "these hands carry nothing of their own"
        );
        sim.edit(carrier).strain = 400;
        sim.edit(carrier).carried = Some(load);
        sim.talk(carrier, *h);
        if sim.s.stats.co_carried > 0 {
            helper = Some(*h);
            break;
        }
        // Not accepted, so nothing was taken up: the load is whole again in the
        // hands that lifted it and the hands that were asked keep their own.
        sim.edit(carrier).carried = Some(load);
        sim.edit(*h).carried = None;
    }
    let helper = match helper {
        Some(h) => h,
        None => panic!(
            "{} requests for help were answered and {} loads co-carried: the ask was answered \
             the other way, or there was no whole hand-load to share",
            sim.s.stats.help_outcomes, sim.s.stats.co_carried
        ),
    };
    // The load, shared: the half the hands that lifted it keep, the half that
    // went into the hands the accepted request named, and no gram more.
    let (mine, theirs) = (sim.get(carrier).carried, sim.get(helper).carried);
    assert_eq!(
        mine.map(|l| (
            l.kg, l.resource, l.from, l.to, l.recipe, l.request, l.lifted
        )),
        Some((
            HAND_KG / 2,
            res,
            source,
            bench,
            job,
            load.request,
            load.lifted
        )),
        "the hands that asked keep half of the very load they lifted"
    );
    assert_eq!(
        mine.map(|l| l.kg).unwrap() + theirs.map(|l| l.kg).unwrap(),
        HAND_KG,
        "one load, two pairs of hands, and nothing doubled"
    );
    assert_eq!(
        theirs.map(|l| (l.kg, l.resource, l.from, l.to, l.recipe, l.request)),
        Some((HAND_KG - HAND_KG / 2, res, source, bench, job, load.request)),
        "and the helper's own hands carry the other half of it, to the same bench"
    );
    assert_eq!(
        theirs.map(|l| l.lifted),
        Some(now),
        "into their hands this minute"
    );
    // The accepted request is the island's own telling, and it names both of
    // these residents by id.
    let said = sim
        .s
        .events
        .iter()
        .rev()
        .find(|e| e.system == "social" && e.kind == "accepted")
        .expect("the request was accepted");
    assert!(
        matches!(&said.payload, Payload::Exchange { intent, aid: Some(help), .. }
            if intent == "request help"
                && help.helper == helper
                && help.recipient == carrier),
        "{:?}",
        said.payload
    );
    assert_eq!(
        (said.actor, said.peer, said.room, said.time),
        (carrier, Some(helper), source, now)
    );

    // The co-carry, told once, named by the load's own ids and by these
    // residents' own ids, parented on the accepted exchange that bought it.
    let told: Vec<&Event> = sim
        .s
        .events
        .iter()
        .filter(|e| e.system == "resources" && e.kind == "co-carried")
        .collect();
    assert_eq!(told.len(), 1, "one load, one telling");
    let e = told[0];
    assert_eq!(
        (e.actor, e.peer, e.room, e.time),
        (helper, Some(carrier), source, now)
    );
    assert!(
        matches!(e.payload, Payload::CoCarried { resource, kg, from, to, recipe, carrier: kept, helper: hands }
            if (resource, kg, from, to, recipe, kept, hands)
                == (res, HAND_KG / 2, source, bench, job, carrier, helper)),
        "{:?}",
        e.payload
    );
    assert!(
        e.parents.contains(&said.id),
        "bought by that accepted request"
    );
    assert_eq!(sim.s.stats.co_carried, 1, "the count is the tellings");
    // The cost is the helper's own half hour, and it is spent walking: the
    // island's own fetch plan, to the bench the load was promised to.
    assert_eq!(
        (sim.get(helper).act, sim.get(helper).carried.is_some()),
        (Travel, true),
        "the hands that agreed are on their feet with half the load"
    );
    assert!(
        sim.get(helper)
            .plan
            .as_ref()
            .is_some_and(|plan| plan.act == Act::Fetch && plan.to == bench),
        "{:?}",
        sim.get(helper).plan
    );
    for who in [carrier, helper] {
        assert!(
            sim.get(who).memories.iter().any(|(id, _)| *id == e.id),
            "resident {who} has the load in their own memory"
        );
    }
    sim.check();
    // The consequence, at the bench: the two halves walk there on the walk the
    // load was already being walked, and the store the deferred job asks of
    // takes the whole hand-load - more than one pair of hands could carry, and
    // less than a hand-load each. The walk is a walk across one settlement, so
    // the minutes the island needs for it are minutes, not days.
    for _ in 0..90 {
        sim.advance(sim.s.clock.now + 10);
        if sim.get(carrier).carried.is_none() && sim.get(helper).carried.is_none() {
            break;
        }
    }
    assert!(
        sim.get(carrier).carried.is_none() && sim.get(helper).carried.is_none(),
        "both pairs of hands stand at the {} with their half of the load in the store",
        sim.s.data.rooms[bench].name
    );
    let landed: std::collections::BTreeSet<(Id, usize)> = sim
        .s
        .events
        .iter()
        .filter_map(|ev| match &ev.payload {
            Payload::Deliver {
                resource,
                kg,
                to,
                recipe,
                ..
            } if *resource == res && *to == bench && *recipe == job && ev.time >= now => {
                Some((ev.actor, *kg))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        landed,
        [(carrier, HAND_KG / 2), (helper, HAND_KG - HAND_KG / 2)]
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>(),
        "one half per pair of hands, into the store that asked"
    );
    assert!(
        sim.s.resources[res].stored >= stored + HAND_KG,
        "the whole hand-load is in the store, and no gram twice"
    );
    assert!(
        sim.s.stats.fetched >= fetched + HAND_KG as u64,
        "one load, two pairs of hands"
    );
    sim.check();
    eprintln!(
        "{} carried {} kg of {} to the {} and {} took the other end of it at m{now}: {} kg and \
         {} kg, {} minutes afoot",
        sim.s.data.people[carrier].name,
        HAND_KG,
        sim.s.data.resources[res].name,
        sim.s.data.rooms[bench].name,
        sim.s.data.people[helper].name,
        mine.map(|l| l.kg).unwrap_or(0),
        theirs.map(|l| l.kg).unwrap_or(0),
        sim.walk_minutes(source, bench).unwrap_or(0)
    );

    // The counterfactual is the island's own coin: the SAME ask, of the same
    // bench, with the same whole hand-load in the same hands, answered the
    // other way. Nothing is written into these hands here: the load is laid
    // down where it was lifted (the island's own `drop_ask`, the same one a walk
    // given up on leaves behind), walked out and lifted afresh by the island's
    // own `material_request`, `lift` and `deliver` chain, and the ask is spoken
    // on the minute the island has for the hands that carry it - a declined
    // conversation sends those hands to stand for five minutes, and the island's
    // own clock keeps one minute for one pair of hands.
    let walked = Plan {
        packed: None,
        act: Act::Fetch,
        to: source,
        peer: None,
        score: 1,
        errand: None,
    };
    sim.drop_ask(carrier);
    stand_in(&mut sim, carrier, source);
    sim.run_plan(carrier, walked.clone());
    stand_in(&mut sim, carrier, source);
    sim.run_plan(carrier, walked);
    let asked_afresh = sim
        .get(carrier)
        .carried
        .expect("the whole hand-load is in these hands again");
    assert_eq!(
        (
            asked_afresh.kg,
            asked_afresh.resource,
            asked_afresh.to,
            asked_afresh.recipe
        ),
        (HAND_KG, res, bench, job),
        "the same whole hand-load, lifted afresh for the same job"
    );
    let due = sim.get(carrier).end;
    sim.advance(due);
    assert_eq!(
        sim.s.clock.now, due,
        "and the ask is spoken on the island's own minute"
    );
    let delivered = sim
        .s
        .events
        .iter()
        .filter(|ev| {
            matches!(&ev.payload, Payload::Deliver { resource, to, recipe, .. }
                if *resource == res && *to == bench && *recipe == job)
        })
        .count();
    let arrived = sim.get(carrier).room;
    let mut refused = None;
    for h in peers.iter().copied().rev().filter(|&h| h != helper) {
        stand_in(&mut sim, h, arrived);
        let a = sim.edit(h);
        (a.last_chat, a.hunger, a.mood) = (0, 0, -1000);
        sim.edit(carrier).strain = 400;
        sim.edit(carrier).carried = Some(asked_afresh);
        sim.talk(carrier, h);
        if sim
            .s
            .events
            .iter()
            .any(|ev| ev.system == "social" && ev.kind == "declined" && ev.peer == Some(h))
        {
            refused = Some(h);
            break;
        }
        sim.edit(carrier).carried = Some(asked_afresh);
    }
    let refused = refused.expect(
        "the island's own coin refuses at least one of the neighbours stood where the load is \
         carried",
    );
    assert_eq!(
        sim.get(carrier).carried,
        Some(asked_afresh),
        "and the load stays whole in the hands that lifted it"
    );
    assert_eq!(
        sim.get(refused).carried,
        None,
        "nobody else's hands are under it"
    );
    assert_eq!(
        sim.s.stats.co_carried, 1,
        "and nothing is counted that did not happen"
    );
    assert_eq!(
        sim
            .s
            .events
            .iter()
            .filter(|ev| ev.system == "resources" && ev.kind == "co-carried")
            .count(),
        1
    );
    assert_eq!(
        sim.s
            .events
            .iter()
            .filter(|ev| {
                matches!(&ev.payload, Payload::Deliver { resource, to, recipe, .. }
                    if *resource == res && *to == bench && *recipe == job)
            })
            .count(),
        delivered,
        "a refused ask moves no gram"
    );

    // Does the island come to this on its own? One seed, a fortnight, nothing
    // written by hand: a full hand-load in the hands of a resident strained
    // enough to ask, asking a neighbour, and being answered with hands.
    let mut live = Sim::new(7, VILLAGE);
    for day in 1..=15 {
        live.advance(day * 1440);
    }
    eprintln!(
        "a fortnight of the whole island, nothing written by hand: {} loads co-carried, {} \
         requests for help answered",
        live.s.stats.co_carried, live.s.stats.help_outcomes
    );
    assert!(live.s.stats.co_carried <= live.s.stats.help_outcomes);
}

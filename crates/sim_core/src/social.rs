use super::*;

pub(super) const AMENDS_VISIT: &str = "seeking someone to make amends";

pub(super) fn offers_help(seed: u64, speaker: Id, now: Minute, friends: bool) -> bool {
    // The listener's acceptance roll must not choose the speaker's intention.
    draw(seed, speaker, now + 31) % if friends { 4 } else { 6 } == 0
}

impl Sim {
    pub(super) fn available(&self, j: Id) -> bool {
        self.can_interrupt_routine(j)
            && self.s.clock.now > self.get(j).last_chat + 105
            && self.s.clock.now >= self.get(j).start + 10
    }

    pub(super) fn can_interrupt_routine(&self, j: Id) -> bool {
        if self.active_resident(j).is_none() {
            return false;
        }
        let a = self.get(j);
        if self.family_care(j).is_some() || self.visitor_story_place(j).is_some() {
            return false;
        }
        !self.washing_clothes(j)
            && !self.on_field(j)
            && exercise::active(a).is_none()
            && !self
                .table_game()
                .is_some_and(|g| g.status.live() && g.players.contains(&Some(j)))
            && matches!(a.act, Personal | Rest | Work)
            && !(a.errand.is_some() && a.partner.is_some())
            && a.end > self.s.clock.now
    }
    pub(super) fn account_for_interrupted_chat(&mut self, i: Id, now: Minute) {
        let organic = self.s.data.people[i].machine.is_none();
        let a = self.edit(i);
        let elapsed = (now - a.start) as i32;
        if organic {
            a.hunger += elapsed;
        }
        a.fatigue = Self::fatigue_after(a.fatigue, a.act, elapsed);
        if a.act == Work {
            a.strain += elapsed;
        }
        a.last_chat = now;
    }

    pub(super) fn talk(&mut self, i: Id, j: Id) {
        let now = self.s.clock.now;
        let room = self.get(i).room;
        if !self.available(j) || room != self.get(j).room {
            return self.fail(i, "partner busy");
        }
        let b = self.get(j);
        let q = &self.s.data.people[j];
        let trust = b.bonds.get(&i).map_or(0, |x| x.trust);
        let resistance = if b.act == Work { q.duty / 2 } else { 0 } + b.hunger / 12;
        let roll = (draw(self.s.seed, j, now + 2) % 100) as i32;
        // A quarrel not yet put down colors everything: the one ready to make
        // it up may be forgiven or turned away; nobody is easy company before.
        let rifts = [
            self.get(i).bonds.get(&j).and_then(|x| x.rift),
            b.bonds.get(&i).and_then(|x| x.rift),
        ];
        let amending = rifts[0].is_some() && self.ready(i, j);
        let cold = rifts.iter().any(Option::is_some) && !amending;
        let accepts = if amending {
            // A willing speaker can try early, but an apology can close the
            // rift only once the listener has cooled down too.
            self.ready(j, i) && roll < 30 + q.community / 2 + q.duty / 4
        } else {
            !cold && q.social + trust + b.mood + roll > 48 + resistance
        };
        let old_trust = self.get(i).bonds.get(&j).map_or(0, |x| x.trust);
        let prior = b.cause;
        let until = b.end;
        let owes = |x, y| self.get(x).bonds.get(&y).is_some_and(|bond| bond.owed > 0);
        let returning = owes(i, j);
        let stacking = self.stacking_alone(j);
        let helping = if stacking {
            self.can_offer_stacking(i, j)
        } else {
            !amending
                && !cold
                && (returning || offers_help(self.s.seed, i, now, self.friends(i, j)))
        };
        // A strained initiator may ask; approaching a visible stack is an offer.
        let requesting = helping && !stacking && !returning && self.get(i).strain >= 120;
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
        // A store hand stacking a consignment alone can be offered a hand
        // with it, and only that: a chat would leave the bags on the floor.
        if stacking && !helping {
            return self.fail(i, "partner busy stacking freight");
        }
        self.edit(i).last_chat = now;
        self.pass_bulletin(i, j);
        let stack_detail = stacking.then(|| {
            let stack = self.store_stack().unwrap();
            format!(
                "{} offered to split the remaining lifts with {} at {} (ferry consignment #{}).",
                self.name(i),
                self.name(j),
                self.s.data.rooms[room].name,
                stack.order
            )
        });
        if accepts && !amending && self.notices_laundry_odour(j, i, room) {
            self.log(
                j,
                "social",
                "quiet word about washing",
                Some(i),
                format!(
                    "{} quietly suggested to {} that it might be time for a wash.",
                    self.name(j),
                    self.name(i)
                ),
                Payload::Exchange {
                    intent: "suggested a wash".into(),
                    aid: None,
                    trust_delta: [0, 0],
                },
                vec![],
            );
        }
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
                stack_detail.map_or_else(
                    || intent.into(),
                    |offer| format!("{offer} {} chose to finish alone.", self.name(j)),
                ),
                Payload::Failure,
                std::iter::once(prior)
                    .chain(rifts.into_iter().flatten().map(|rift| rift.event).take(1))
                    .collect(),
            );
            self.edit(i).emotion = -3;
            self.snub(i, j);
            if amending {
                // The rift still dates to the quarrel. The chat cooldown
                // already keeps the speaker from immediately trying again.
                let b = self.edit(i).bonds.get_mut(&j).unwrap();
                b.trust = (b.trust - 1).max(-40);
            }
            self.start(i, Wait, room, 5);
            return;
        }
        self.peer_sale(i, j);
        assert!(self.s.clock.queue.remove(&(until, j)));
        self.s.stats.interrupted += 1;
        self.s.stats.social += 1;
        self.confide(i, j);
        if helping {
            self.s.stats.help_outcomes += 1;
        }
        if matches!(intent, "chat" | "greet" | "question" | "appreciate") {
            self.share_wildlife_tip(i, j);
            self.share_wildlife_tip(j, i);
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
        self.account_for_interrupted_chat(j, now);
        // Splitting the load relieves accumulated strain. Both still spend
        // the full half hour on Assist and incur its normal exertion.
        let aid = helping.then(|| {
            let strain_before = self.get(recipient).strain;
            let relief = if stacking {
                0
            } else {
                strain_before.clamp(0, 60)
            };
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
        let amends = aid.as_ref().and_then(|_| {
            self.get(i)
                .bonds
                .get(&j)
                .and_then(|bond| bond.amends_before_help)
        });
        let mut parents = vec![prior];
        if let Some(amends) = amends.filter(|id| *id != prior) {
            parents.push(amends);
        }
        if let Some(help) = &aid {
            self.edit(recipient).strain -= help.relief;
            if let Some(id) = help.origin
                && id != prior
            {
                parents.push(id);
            }
        }
        // An ordinary favor is not work on the resident's authored job.
        // Concrete help (e.g. a workshop repair) comes from its own event.
        let detail = if let Some(offer) = stack_detail {
            format!("{offer} {} accepted.", self.name(j))
        } else if helping {
            intent.to_owned()
        } else {
            format!("{intent} about {}", self.s.data.people[recipient].task)
        };
        let event = self.log(
            i,
            "social",
            "accepted",
            Some(j),
            detail,
            Payload::Exchange {
                intent: intent.into(),
                aid,
                trust_delta: reactions.map(|(_, _, _, old, new)| new - old),
            },
            parents,
        );
        self.edit(j).cause = event;
        // An accepted offer to the stacking hand is the stack itself: the
        // helper takes the other end of the same bags for what is left of it.
        let shared = if stacking {
            self.join_store_stack(i, j, until.saturating_sub(now), event)
        } else {
            None
        };
        let revisit = (self.s.data.rooms[room].rule() == Entry::Public
            && !self.s.data.rooms[room].private)
            .then_some((room, now));
        let revisitable_favor = revisit
            .filter(|_| helping && !repaying)
            .and_then(|_| self.s.event(event).cloned())
            .map(Box::new);
        for (x, y, feeling, old, new) in reactions {
            let a = self.edit(x);
            let bond = a.bonds.entry(y).or_default();
            bond.trust = new;
            bond.familiar += 1;
            if amends.is_some() {
                bond.amends_before_help = None;
            }
            // One outstanding favor per direction. A return never creates a new debt.
            if repaying && x == helper {
                bond.owed = 0;
                bond.favor_event = None;
                bond.revisit = None;
            } else if helping && !repaying && x == recipient && bond.owed == 0 {
                bond.favor_event = Some(event);
                bond.revisit = revisit;
                if revisitable_favor.is_some() {
                    bond.last_revisitable_favor = revisitable_favor.clone();
                }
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
                format!("{} {action} {}", self.name(helper), self.name(recipient))
            } else {
                format!(
                    "{} and I spoke at {}. {}",
                    self.name(y),
                    self.s.data.rooms[room].name,
                    if new > old {
                        "I trust them more now."
                    } else if new < old {
                        "I’m less sure of them now."
                    } else {
                        "I feel much the same about them."
                    }
                )
            };
            self.edit(x).emotion = feeling;
            self.remember(x, event, memory);
            self.start(
                x,
                if helping { Assist } else { Talk },
                room,
                shared.unwrap_or(if helping { 30 } else { 16 }),
            );
            self.edit(x).partner = Some(y);
            self.edit(x).started_talk = !helping && x == i;
        }
        if helping && !stacking && self.hand_over(helper, recipient).is_some() {
            self.s.stats.help_items += 1;
        }
        self.share_service(i, j, room, event);
        self.share_harbor_account(i, j, event);
        self.mention_visitor(i, j, event);
        self.trend_talk(i, j, event);
        self.lost_found_talk(i, j, event);
        self.inquiry_talk(i, j, event);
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
fn favors_reconcile_with_accepted_exchanges_across_restore() {
    check_favor_ledger(20);
}

#[test]
#[ignore = "milestone proof: audits a month of favor exchanges; see docs/BUILD.md"]
fn monthly_favors_reconcile_with_accepted_exchanges() {
    check_favor_ledger(120);
}

#[cfg(test)]
fn check_favor_ledger(six_hour_steps: u64) {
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
    for step in 1..=six_hour_steps {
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
        if step == six_hour_steps / 2 {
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
                    if walked < 2 {
                        eprintln!(
                            "Preview seed 7 minute {}: {} leaves {} for {} to find {} (favor #{cause})",
                            e.time,
                            sim.s.data.people[e.actor].name,
                            sim.s.data.rooms[e.room].name,
                            sim.s.data.rooms[plan.to].name,
                            sim.s.data.people[favor.creditor].name,
                        );
                    }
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

#[test]
fn favor_contrast_changes_the_residents_choice() {
    use crate::tests::relocate;

    let mut sim = Sim::new(7, VILLAGE);
    let resident = |name| {
        sim.s
            .data
            .people
            .iter()
            .position(|p| p.name == name)
            .unwrap()
    };
    let debtor = resident("Hal Rice");
    let creditor = resident("Yuri Li");
    let home = sim.s.data.people[debtor].home;
    let creditor_home = sim.s.data.people[creditor].home;
    let venue = sim.s.data.people[debtor].job;
    assert_eq!(sim.s.data.rooms[venue].rule(), Entry::Public);

    // The speaker proposes help and the listener separately agrees to talk.
    let help_at = (14 * 60..15 * 60)
        .find(|&minute| {
            draw(7, creditor, minute + 2) % 100 >= 60 && offers_help(7, debtor, minute, false)
        })
        .unwrap();
    sim.advance(help_at);
    for (person, peer) in [(debtor, creditor), (creditor, debtor)] {
        if sim.get(person).room != venue {
            relocate(&mut sim, person, venue);
        }
        let end = sim.get(person).end;
        assert!(sim.s.clock.queue.remove(&(end, person)));
        sim.start(person, Rest, venue, 60);
        let agent = sim.edit(person);
        agent.start = help_at - 10;
        agent.last_chat = 0;
        agent.bonds.remove(&peer);
    }
    sim.edit(debtor).strain = 150;
    sim.edit(creditor).mood = 0;
    sim.edit(creditor).hunger = 0;
    // The decision loop normally dequeues the initiator before calling talk.
    let end = sim.get(debtor).end;
    assert!(sim.s.clock.queue.remove(&(end, debtor)));
    sim.talk(debtor, creditor);
    let bond = &sim.get(debtor).bonds[&creditor];
    let favor = bond.favor_event.unwrap();
    assert_eq!(bond.revisit, Some((venue, help_at)));

    // Keep the pair apart until the next afternoon, so the fixture preserves
    // the debt without relying on how a day of incidental encounters unfolds.
    let minute = help_at + 1440;
    for (person, room) in [(debtor, home), (creditor, creditor_home)] {
        relocate(&mut sim, person, room);
        let end = sim.get(person).end;
        assert!(sim.s.clock.queue.remove(&(end, person)));
        sim.start(person, Wait, room, minute + 1 - help_at);
    }
    sim.advance(minute - 1);
    let end = sim.get(debtor).end;
    assert!(sim.s.clock.queue.remove(&(end, debtor)));
    sim.start(debtor, Wait, home, 1);
    let agent = sim.edit(debtor);
    agent.hunger = 150;
    agent.fatigue = 100;
    agent.mood = 0;
    agent.intention = None;
    agent.plan = None;
    agent.agenda.clear();

    let (state, agents) = sim.snapshot();
    let mut control = Sim::restore(state.clone(), agents.clone()).unwrap();
    let mut with_memory = Sim::restore(state, agents).unwrap();
    let resident = control.edit(debtor);
    resident.memories.retain(|(event, _)| *event != favor);
    let debt = resident.bonds.get_mut(&creditor).unwrap();
    debt.owed = 0;
    debt.owed_at = 0;
    debt.favor_event = None;
    debt.revisit = None;

    fn decision(sim: &mut Sim, debtor: Id, minute: Minute) -> (&Plan, &[u64]) {
        sim.advance(minute);
        sim.s
            .events
            .iter()
            .rev()
            .find_map(|event| {
                if event.actor == debtor
                    && event.time == minute
                    && let Payload::Decision(plan) = &event.payload
                {
                    return Some((plan, event.parents.as_slice()));
                }
                None
            })
            .expect("Hal makes a scored decision at the checkpoint minute")
    }

    let (with_favor, with_parents) = decision(&mut with_memory, debtor, minute);
    let (without_favor, without_parents) = decision(&mut control, debtor, minute);
    let choice = |plan: &Plan| (plan.act, plan.to, plan.peer);
    eprintln!(
        "Hal Rice at minute {minute}, favor #{favor}: with favor {:?} score {}; without favor {:?} score {}",
        choice(with_favor),
        with_favor.score,
        choice(without_favor),
        without_favor.score,
    );
    assert_eq!(choice(with_favor), (Personal, venue, Some(creditor)));
    assert!(with_parents.contains(&favor));
    assert_ne!(choice(without_favor), choice(with_favor));
    assert!(!without_parents.contains(&favor));
}

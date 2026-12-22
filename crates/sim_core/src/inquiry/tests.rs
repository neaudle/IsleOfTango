//! Mechanism checks for inquiries. These stage the lost things directly, so
//! they prove the rules, not that the island reaches them on its own.
use super::*;

fn move_to(sim: &mut Sim, who: Id, room: Id) {
    let from = sim.agents[who].room;
    sim.present[from].remove(&who);
    sim.present[room].insert(who);
    sim.agents[who].room = room;
}

fn room(sim: &Sim, key: &str) -> Id {
    sim.s.data.rooms.iter().position(|r| r.key == key).unwrap()
}

/// Residents who carry a thing of their own, with that thing.
fn owners(sim: &Sim) -> Vec<(Id, u32)> {
    (0..sim.s.data.people.len())
        .filter(|&i| sim.s.data.people[i].machine.is_none() && sim.s.data.people[i].age >= 18)
        .filter_map(|i| {
            let t = sim.carried_things(i).into_iter().find(|&t| {
                sim.thing(t)
                    .is_some_and(|r| r.owner == Owner::Person(i) && r.loan.is_none())
            })?;
            Some((i, t))
        })
        .collect()
}

/// Leave an owner's thing lying at a venue, seen by `seen`, and let NOTICE pass.
fn leave(sim: &mut Sim, owner: Id, thing: u32, venue: Id, seen: Vec<Id>, origin: u64) {
    move_to(sim, owner, venue);
    assert!(sim.set_down(owner, thing));
    sim.s.inquiry.pending.push(Pending {
        thing,
        owner,
        site: venue,
        since: sim.s.clock.now,
        origin,
        seen,
    });
    let home = sim.s.data.people[owner].home;
    move_to(sim, owner, home);
    sim.s.clock.now += NOTICE;
    sim.inquiry_here(owner);
}

fn steps(sim: &Sim) -> Vec<Step> {
    sim.inquiry()
        .unwrap()
        .steps
        .iter()
        .map(|s| s.step)
        .collect()
}

#[test]
fn two_things_left_at_one_venue_open_a_case_that_witnesses_and_a_sighting_rule_out() {
    let mut sim = Sim::new(42, VILLAGE);
    let cafe = room(&sim, "reach-cafe");
    let people = owners(&sim);
    let (a, ta) = people[0];
    let (b, tb) = people[1];
    let witness = (0..sim.s.data.people.len())
        .find(|&j| ![a, b].contains(&j) && sim.s.data.people[j].machine.is_none())
        .unwrap();
    leave(&mut sim, a, ta, cafe, vec![witness], 0);
    assert!(sim.s.inquiry.open.is_none(), "one report is only a claim");
    leave(&mut sim, b, tb, cafe, vec![], 0);
    let case = sim
        .inquiry()
        .cloned()
        .expect("a second report at the venue opens a case");
    assert_eq!(case.link, Link::SameVenue(cafe));
    let inv = case.investigator;
    assert!(
        ![a, b, witness].contains(&inv),
        "no owner or witness investigates"
    );
    assert_eq!(steps(&sim), vec![Step::Opened]);

    // The witness tells the investigator what they saw.
    sim.inquiry_talk(inv, witness, 0);
    assert_eq!(sim.inquiry().unwrap().reports[0].statements.len(), 1);
    assert!(
        sim.s.inquiry.open.is_some(),
        "the other report is still a claim"
    );

    // The investigator walks to the venue and finds the other thing there.
    if let Some(offer) = sim.inquiry_offer(inv) {
        assert_eq!(offer.1, cafe, "the walk is to the venue");
    }
    move_to(&mut sim, inv, cafe);
    sim.lost_found_here(inv);
    sim.inquiry_here(inv);
    let done = sim.inquiry().unwrap();
    assert_eq!(done.end, Some(CaseEnd::RuledOut));
    assert!(done.reports.iter().all(Report::explained));
    let kinds = steps(&sim);
    assert!(kinds.contains(&Step::Statement) && kinds.contains(&Step::Seen));
    assert_eq!(kinds.last(), Some(&Step::RuledOut));
    // Every step is in the event log under the case, with its causes.
    let logged: Vec<_> = sim
        .s
        .events
        .iter()
        .filter(|e| matches!(e.payload, Payload::Inquiry { case, .. } if case == done.id))
        .collect();
    assert_eq!(logged.len(), done.steps.len());
    assert!(logged.iter().all(|e| !e.parents.is_empty()));
    // Nobody is careful yet: owners are told only once they meet the investigator.
    assert!(!sim.keeps_hold(a));
}

#[test]
fn an_owner_told_a_witness_saw_them_keeps_hold_of_their_things() {
    let mut sim = Sim::new(42, VILLAGE);
    let cafe = room(&sim, "reach-cafe");
    let people = owners(&sim);
    let ((a, ta), (b, tb)) = (people[0], people[1]);
    let witness = (0..sim.s.data.people.len())
        .find(|&j| ![a, b].contains(&j) && sim.s.data.people[j].machine.is_none())
        .unwrap();
    leave(&mut sim, a, ta, cafe, vec![witness], 0);
    leave(&mut sim, b, tb, cafe, vec![], 0);
    let inv = sim.inquiry().unwrap().investigator;
    sim.inquiry_talk(inv, witness, 0);
    sim.inquiry_talk(inv, a, 0);
    assert!(
        sim.keeps_hold(a),
        "told by a witness's account, the owner changes habit"
    );
    assert!(
        !sim.keeps_hold(b),
        "an unexplained report changes nobody's habits"
    );
    assert!(steps(&sim).contains(&Step::Told));
}

#[test]
fn a_claim_alone_leaves_the_case_open_and_blames_nobody() {
    let mut sim = Sim::new(42, VILLAGE);
    let cafe = room(&sim, "reach-cafe");
    let people = owners(&sim);
    let ((a, ta), (b, tb)) = (people[0], people[1]);
    leave(&mut sim, a, ta, cafe, vec![], 0);
    leave(&mut sim, b, tb, cafe, vec![], 0);
    // Someone else picks both things up before the investigator gets there.
    let other = (0..sim.s.data.people.len())
        .find(|&j| {
            ![a, b, sim.inquiry().unwrap().investigator].contains(&j)
                && sim.s.data.people[j].machine.is_none()
        })
        .unwrap();
    move_to(&mut sim, other, cafe);
    for t in [ta, tb] {
        sim.pick_up(other, t);
    }
    sim.s.clock.now += CASE_DAYS;
    sim.inquiry_deadline();
    let case = sim.inquiry().unwrap();
    assert_eq!(case.end, Some(CaseEnd::LeftOpen));
    assert!(
        case.steps
            .last()
            .unwrap()
            .note
            .contains("nobody was blamed")
    );
    assert!(!sim.keeps_hold(a) && !sim.keeps_hold(b));
    // A closed case keeps the island quiet; a third report opens nothing.
    assert!(sim.s.clock.now < sim.s.inquiry.quiet_until);
}

#[test]
fn reports_with_nothing_in_common_are_a_weak_lead_nobody_follows() {
    let mut sim = Sim::new(42, VILLAGE);
    let cafe = room(&sim, "reach-cafe");
    let other_venue = (0..sim.s.data.rooms.len())
        .find(|&r| r != cafe && sim.s.data.index.counters[r].is_some())
        .unwrap();
    let people = owners(&sim);
    let ((a, ta), (b, tb)) = (people[0], people[1]);
    leave(&mut sim, a, ta, cafe, vec![], 0);
    leave(&mut sim, b, tb, other_venue, vec![], 0);
    assert!(sim.inquiry().is_none(), "no case opens");
    assert!(sim.s.events.iter().any(|e| matches!(
        e.payload,
        Payload::Inquiry {
            step: Step::WeakLead,
            case: 0,
            ..
        }
    )));
    assert!(sim.inquiry_offer(a).is_none() && sim.inquiry_offer(b).is_none());
}

#[test]
fn an_inquiry_survives_save_and_reload_without_duplicates() {
    let mut sim = Sim::new(42, VILLAGE);
    let cafe = room(&sim, "reach-cafe");
    let people = owners(&sim);
    let ((a, ta), (b, tb)) = (people[0], people[1]);
    leave(&mut sim, a, ta, cafe, vec![], 0);
    leave(&mut sim, b, tb, cafe, vec![], 0);
    let before = sim.s.inquiry.clone();
    let json = serde_json::to_string(&sim.s.inquiry).unwrap();
    let back: Inquiries = serde_json::from_str(&json).unwrap();
    assert_eq!(back, before);
    assert_eq!(back.open.as_ref().unwrap().reports.len(), 2);
    assert!(back.reports.is_empty() && back.pending.is_empty());
}

/// Three owners and someone else who was in the room: (a, ta), (b, tb), the
/// resident who will have their things, and a witness.
fn cast(sim: &Sim) -> ((Id, u32), (Id, u32), Id, Id) {
    let people = owners(sim);
    let (a, b) = (people[0], people[1]);
    let keeper = people[2].0;
    let witness = (0..sim.s.data.people.len())
        .find(|&j| ![a.0, b.0, keeper].contains(&j) && sim.s.data.people[j].machine.is_none())
        .unwrap();
    (a, b, keeper, witness)
}

/// A kept find: the keeper picks the owner's thing up off the venue's table
/// with the witness in the room, and keeps it.
fn kept(sim: &mut Sim, owner: Id, thing: u32, keeper: Id, witness: Id, venue: Id) {
    leave(sim, owner, thing, venue, vec![], 0);
    move_to(sim, keeper, venue);
    move_to(sim, witness, venue);
    assert!(sim.pick_up(keeper, thing));
    sim.note_kept(thing, owner, keeper, venue, vec![witness], 0);
    move_to(sim, witness, sim.s.data.people[witness].home);
}

#[test]
fn an_accusation_alone_opens_a_case_that_blames_nobody() {
    let mut sim = Sim::new(42, VILLAGE);
    let cafe = room(&sim, "reach-cafe");
    let ((a, ta), _, keeper, _) = cast(&sim);
    leave(&mut sim, a, ta, cafe, vec![], 0);
    move_to(&mut sim, keeper, cafe);
    assert!(sim.pick_up(keeper, ta));
    move_to(&mut sim, a, cafe);
    sim.inquiry_here(a);
    let case = sim.inquiry().cloned().expect("an accusation opens a case");
    assert_eq!(case.link, Link::Accused(keeper));
    assert_ne!(case.investigator, keeper, "the accused never investigates");
    assert_eq!(steps(&sim), vec![Step::Opened, Step::Accused]);
    assert_eq!(Step::Accused.evidence(), Evidence::Claim);
    // Nobody saw it picked up: the claim never becomes proof.
    sim.s.clock.now += CASE_DAYS;
    sim.inquiry_deadline();
    let case = sim.inquiry().unwrap();
    assert_eq!(case.end, Some(CaseEnd::LeftOpen));
    assert!(
        case.steps
            .last()
            .unwrap()
            .note
            .contains("nobody was blamed")
    );
    assert!(sim.s.inquiry.warnings.is_empty() && sim.s.inquiry.exiles.is_empty());
    assert!(sim.active_resident(keeper).is_some());
}

/// Accuse, see it in hand, hear the witness, and hold the hearing.
fn prove_and_hear(sim: &mut Sim, owner: Id, keeper: Id, witness: Id, venue: Id) -> Id {
    move_to(sim, owner, venue);
    sim.inquiry_here(owner);
    let inv = sim
        .inquiry()
        .filter(|c| c.closed_at == 0)
        .unwrap()
        .investigator;
    assert!(![owner, keeper, witness].contains(&inv));
    move_to(sim, inv, venue);
    sim.inquiry_here(inv);
    assert!(sim.inquiry().unwrap().reports[0].in_hands.is_some());
    assert!(
        sim.inquiry().unwrap().awaiting_hearing().is_none(),
        "the investigator's own sighting is not enough"
    );
    sim.inquiry_talk(inv, witness, 0);
    assert_eq!(
        sim.inquiry().unwrap().awaiting_hearing(),
        Some((0, keeper)),
        "a sighting and a witness to the pickup prove it"
    );
    sim.inquiry_talk(inv, keeper, 0);
    inv
}

#[test]
fn a_proven_taking_is_warned_and_a_second_sends_them_away_only_on_a_boat_that_comes() {
    let mut sim = Sim::new(42, VILLAGE);
    let cafe = room(&sim, "reach-cafe");
    let ((a, ta), (b, tb), keeper, witness) = cast(&sim);

    kept(&mut sim, a, ta, keeper, witness, cafe);
    prove_and_hear(&mut sim, a, keeper, witness, cafe);
    let first = sim.inquiry().unwrap().clone();
    assert_eq!(first.end, Some(CaseEnd::Heard(Ruling::Warned)));
    assert!(first.steps.iter().any(|s| s.step == Step::Ruling));
    assert!(sim.s.inquiry.warnings.contains_key(&keeper));
    assert!(
        sim.s.inquiry.exiles.is_empty(),
        "a first taking is a warning"
    );
    assert_ne!(
        sim.thing(ta).unwrap().place,
        Place::Carried(keeper),
        "the hearing took it back"
    );

    // A second proven taking, after the quiet.
    sim.s.clock.now = sim.s.clock.now.max(sim.s.inquiry.quiet_until);
    kept(&mut sim, b, tb, keeper, witness, cafe);
    prove_and_hear(&mut sim, b, keeper, witness, cafe);
    assert_eq!(
        sim.inquiry().unwrap().end,
        Some(CaseEnd::Heard(Ruling::Exiled))
    );
    assert_eq!(sim.exiles().count(), 1);
    assert!(sim.ordered_away(keeper));
    assert!(
        sim.active_resident(keeper).is_some(),
        "an order is not a departure"
    );

    // A boat turned back leaves them on the island.
    let (_, harbor) = sim.tourist_ferry().unwrap();
    move_to(&mut sim, keeper, harbor);
    let at = sim.s.clock.now + 120;
    sim.s.tourists.due = Some(crate::tourists::Arrival {
        at,
        party: 1,
        nights: 1,
    });
    assert!(sim.continue_exile(keeper), "they set out for the boat");
    assert_eq!(sim.exiles().next().unwrap().set_out_for, Some(at));
    sim.s.tourists.due = None;
    sim.s.clock.now = at;
    assert!(!sim.continue_exile(keeper));
    let e = sim.exiles().next().unwrap().clone();
    assert_eq!((e.missed, e.left_at, e.set_out_for), (1, None, None));
    assert!(sim.active_resident(keeper).is_some());

    // The next boat comes in, and they board it.
    let at = sim.s.clock.now + 120;
    sim.s.tourists.due = Some(crate::tourists::Arrival {
        at,
        party: 1,
        nights: 1,
    });
    assert!(sim.continue_exile(keeper), "they wait at the harbour");
    sim.s.tourists.due = None;
    sim.s.clock.now = at;
    sim.note_boat_in();
    assert!(sim.continue_exile(keeper));
    assert!(
        sim.active_resident(keeper).is_none(),
        "gone from the roster"
    );
    assert!(sim.present.iter().all(|r| !r.contains(&keeper)));
    assert!(
        !sim.s.data.people[keeper].name.is_empty(),
        "history keeps the slot"
    );
    let e = sim.exiles().next().unwrap().clone();
    assert_eq!(e.left_at, Some(at));
    assert!(!sim.continue_exile(keeper), "nobody leaves twice");
    let kinds: Vec<Step> = sim
        .s
        .events
        .iter()
        .filter_map(|ev| match ev.payload {
            Payload::Inquiry { case, step, .. } if case == e.case => Some(step),
            _ => None,
        })
        .collect();
    for step in [
        Step::Ruling,
        Step::SetOut,
        Step::BoatMissed,
        Step::Departed,
        Step::Aftermath,
    ] {
        assert_eq!(
            kinds.iter().filter(|&&s| s == step).count(),
            1,
            "{step:?} once under the case"
        );
    }
    // The save carries it whole.
    let json = serde_json::to_string(&sim.s.inquiry).unwrap();
    let back: Inquiries = serde_json::from_str(&json).unwrap();
    assert_eq!(back, sim.s.inquiry);
}

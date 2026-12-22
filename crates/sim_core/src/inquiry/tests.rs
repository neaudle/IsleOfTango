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

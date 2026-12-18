use super::*;
pub(super) fn relocate(sim: &mut Sim, person: Id, room: Id) {
    let old = sim.get(person).room;
    let now = sim.s.clock.now;
    let end = sim.get(person).end;
    assert!(sim.s.clock.queue.remove(&(end, person)));
    sim.s.clock.queue.insert((end, person));
    if sim.get(person).seat.is_some() {
        sim.seats[sim.s.data.counter(old)] -= 1;
    }
    assert!(sim.present[old].remove(&person));
    assert!(sim.present[room].insert(person));
    let agent = sim.edit(person);
    agent.room = room;
    agent.act = Rest;
    agent.start = now;
    agent.target = room;
    agent.plan = None;
    agent.seat = None;
}

pub(super) fn room(data: &Content, key: &str) -> Id {
    data.rooms.iter().position(|r| r.key == key).unwrap()
}

#[test]
fn order() {
    let mut c = Clock::default();
    c.schedule(5, 3);
    c.schedule(5, 1);
    assert_eq!(c.next_batch(10), [1, 3]);
    assert_eq!(draw(1, 2, 3), draw(1, 2, 3));
}
#[test]
fn month() {
    let mut s = Sim::new(42, 15);
    for day in 1..=30 {
        s.advance(1440 * day);
        s.check()
    }
    assert!(
        s.s.stats.transfers > 0
            && s.s.stats.reroutes > 0
            && s.s.stats.interrupted > 0
            && s.s.stats.changes > 0
    );
    assert_eq!(s.s.events.len(), 4096);
    for i in 0..15 {
        let a = s.get(i);
        for k in [Travel, Sleep, Work, Eat, Personal, Talk] {
            assert!(a.counts[&k] > 0)
        }
        assert!(a.hungry < 100);
        assert_eq!(a.memories.len(), 32)
    }
}
#[test]
#[should_panic]
fn no_backdating() {
    let mut c = Clock::default();
    c.next_batch(10);
    c.schedule(5, 0)
}
#[test]
#[should_panic]
fn finite() {
    let mut s = Sim::new(42, 15);
    s.s.data.rooms[0].x = f64::NAN;
    s.check()
}
#[test]
fn island_roster() {
    let mut s = Sim::new(42, VILLAGE);
    assert_eq!(
        s.s.data
            .people
            .iter()
            .filter(|p| p.machine.is_some())
            .count(),
        4
    );
    for day in 1..=30 {
        s.advance(day * 1440);
        s.check();
    }
    for p in &s.s.data.people {
        let a = s.get(p.id);
        assert!(a.counts[&Work] > 0 && a.counts[&Talk] > 0);
        if p.machine.is_some() {
            assert!(
                a.counts[&Service] > 0
                    && !a.counts.contains_key(&Eat)
                    && !a.counts.contains_key(&Sleep)
            );
            assert!(a.bonds.keys().any(|&i| i < 50))
        } else {
            assert!(a.counts[&Eat] > 60 && a.counts[&Sleep] > 20)
        }
    }
    assert!(s.s.stats.reroutes > 0);
    assert!(s.s.stats.crossings > 0);
    assert!(s.s.stats.crafted > 0);
    assert!(s.s.stats.harvested.iter().all(|v| *v > 0));
    assert_eq!(
        s.s.data
            .people
            .iter()
            .filter(|p| s.s.data.district(p.home) == 1)
            .count(),
        28
    );
    for (j, r) in s.s.data.resources.iter().enumerate() {
        assert!(s.s.resources[j].source <= r.limit);
        if r.edible {
            assert!(s.s.resources[j].source >= r.limit / 4)
        }
    }
}
#[test]
fn wild_places_are_walked_out_to() {
    // The ridge, meadow and shores are rooms like any other: residents choose
    // them for the open-air hobbies and walk there along real legs.
    let mut s = Sim::new(42, VILLAGE);
    let wild: Vec<Id> = (0..s.s.data.rooms.len())
        .filter(|&j| {
            ["ridge-trail", "north-point", "upper-meadow", "strand"]
                .iter()
                .any(|k| s.s.data.rooms[j].key.ends_with(k))
        })
        .collect();
    assert_eq!(wild.len(), 4);
    let mut visits = vec![std::collections::BTreeSet::new(); wild.len()];
    let mut minutes = vec![0u32; wild.len()];
    for t in (60..=1440 * 21).step_by(10) {
        s.advance(t);
        for i in 0..VILLAGE {
            let a = s.get(i);
            if a.act == Act::Personal
                && let Some(k) = wild.iter().position(|&j| j == a.room)
            {
                visits[k].insert(i);
                minutes[k] += 10;
            }
        }
    }
    println!(
        "wild visitors {:?} minutes {:?}",
        visits.iter().map(|v| v.len()).collect::<Vec<_>>(),
        minutes
    );
    assert!(minutes.iter().all(|&m| m > 0), "{minutes:?}");
}
#[test]
fn berry_picker_works_on_the_meadow() {
    // Wild berries are gathered where they grow: the picker's job room is the
    // upper meadow, and the harvest is logged there rather than in the bakery.
    let mut s = Sim::new(42, VILLAGE);
    let meadow = (0..s.s.data.rooms.len())
        .find(|&j| s.s.data.rooms[j].key == "bay-upper-meadow")
        .unwrap();
    let picker = (0..VILLAGE)
        .find(|&i| s.s.data.people[i].role == "berry picker")
        .unwrap();
    assert_eq!(s.s.data.people[picker].job, meadow);
    let (mut worked, mut harvests, mut seen) = (0, 0, 0);
    for t in (60..=1440 * 14).step_by(10) {
        s.advance(t);
        if s.get(picker).act == Act::Work && s.get(picker).room == meadow {
            worked += 10;
        }
        harvests +=
            s.s.events
                .iter()
                .filter(|e| {
                    e.id >= seen && e.actor == picker && e.room == meadow && e.system == "resources"
                })
                .count();
        seen = s.s.events.back().map_or(seen, |e| e.id + 1);
    }
    println!("berry picker worked {worked} min on the meadow, {harvests} resource events");
    assert!(worked > 0 && harvests > 0);
}

#[test]
fn seed_42_cuts_basalt_only_at_basalt_cut() {
    // Nothing forced: the shift that would cut stone sends a Workshop hand
    // out along the road, and every kilogram of basalt is cut by someone
    // standing at the cut. Prints the first shift there for the preview.
    let mut s = Sim::new(42, VILLAGE);
    let field = room(&s.s.data, "reach-basalt-cut");
    let workshop = room(&s.s.data, "reach-workshop");
    let basalt = s.s.data.resources.iter().position(|r| r.key == "basalt").unwrap();
    let site = s.s.data.resources[basalt].site;
    let (mut seen, mut outings, mut cuts) = (0, 0, 0);
    let mut first: Option<(Id, Minute, Minute)> = None;
    for t in (10..=1440 * 14).step_by(10) {
        s.advance(t);
        for i in 0..VILLAGE {
            let a = s.get(i);
            if a.act == Work && a.room == field {
                assert_eq!(s.s.data.people[i].job, workshop);
                first.get_or_insert((i, a.start, a.end));
            }
        }
        for e in s.s.events.iter().filter(|e| e.id >= seen) {
            match &e.payload {
                Payload::Decision(p) if e.kind == "outing" => {
                    assert_eq!((p.act, p.to, e.room), (Work, field, workshop));
                    outings += 1;
                }
                Payload::Harvest { resource: Some(r), site: j, .. } if *r == basalt => {
                    assert_eq!(*j, site);
                    assert_eq!(e.room, field, "basalt cut away from the cut: {}", e.detail);
                    cuts += 1;
                }
                _ => {}
            }
        }
        seen = s.s.events.back().map_or(seen, |e| e.id + 1);
    }
    let (who, start, end) = first.expect("a shift at Basalt Cut in a fortnight");
    println!(
        "{outings} outings, {cuts} cuts; first shift at the cut: resident {who} ({}) minutes {start}..{end}",
        s.s.data.people[who].name
    );
    assert!(outings > 0 && cuts > 0);
    s.check();
}

#[test]
fn midnight_settles_idle_time_even_between_batches() {
    let mut sim = Sim::new(42, VILLAGE);
    sim.s.clock.queue.clear();
    sim.edit(0).practice[0] = 500;
    sim.edit(0).idle[0] = 480;
    sim.advance(1439);
    assert_eq!(sim.get(0).practice[0], 500);
    sim.advance(1440);
    assert_eq!(sim.get(0).practice[0], 380);
    sim.advance(2880);
    assert_eq!(sim.get(0).practice[0], 380);
}

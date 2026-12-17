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
    let mut agent = sim.edit(person);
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
    for r in &s.s.data.resources {
        assert!(r.kg <= r.limit);
        if r.edible {
            assert!(r.kg >= r.limit / 4)
        }
    }
}

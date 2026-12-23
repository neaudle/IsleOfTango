use super::*;
use crate::tests::{relocate, room};

#[test]
fn replacing_an_action_removes_its_old_wake_up() {
    let mut sim = Sim::new(13, VILLAGE);
    let &(old_end, resident) = sim.s.clock.queue.first().unwrap();
    let room = sim.get(resident).room;
    let new_end = old_end + 100;
    sim.start(resident, Rest, room, new_end - sim.s.clock.now);

    assert_eq!(sim.get(resident).end, new_end);
    assert!(sim.s.clock.queue.contains(&(new_end, resident)));
    assert!(!sim.s.clock.queue.contains(&(old_end, resident)));
}

#[test]
fn offshore_work_waits_when_no_vessel_is_ready() {
    let sim = Sim::new(42, VILLAGE);
    let (mut state, mut agents) = sim.snapshot();
    let sea = state
        .data
        .rooms
        .iter()
        .position(|r| r.key == "sea-south-shoals")
        .unwrap();
    let harbor = state.data.rooms[sea].parent;
    for thing in &mut state.things {
        if state.data.thing_kinds[thing.kind].class == "vessel" {
            thing.left = 0;
        }
    }
    agents[0].room = harbor;
    agents[0].target = harbor;
    agents[0].act = Wait;
    agents[0].plan = None;
    agents[0].seat = None;
    let mut sim = Sim::restore(state, agents).unwrap();
    sim.run_plan(
        0,
        Plan {
            why: None,
            packed: None,
            errand: None,
            chore: None,
            visit: None,
            act: Work,
            to: sea,
            peer: None,
            score: 1,
        },
    );
    assert_eq!(sim.get(0).act, Wait);
    assert_eq!(sim.get(0).room, harbor);
    assert!(sim.get(0).boat.is_none());
    assert_eq!(sim.s.events.back().unwrap().detail, "no boat ready");
}

#[test]
fn vertical_and_locked() {
    let mut sim = Sim::new(42, 15);
    let d = &sim.s.data;
    assert_eq!(d.route(12, 0, 12).unwrap(), [8, 0]);
    assert!(d.route(0, 10, 12).is_none());
    assert!(d.route(0, 13, 12).is_none());
    for m in 360..1440 {
        sim.advance(m);
        let pos = sim.position(14);
        if pos.xyz[2] > 0. && pos.xyz[2] < 4. {
            assert_eq!(pos.xyz[0], 260.125);
            return;
        }
    }
    panic!("no stair use")
}
#[test]
fn diners_keep_their_seats_after_departure_and_restore() {
    let mut sim = Sim::new(42, VILLAGE);
    for minute in 1..2880 {
        let prior: Vec<_> = (0..VILLAGE)
            .filter_map(|i| {
                let a = sim.get(i);
                a.seat.map(|slot| (i, a.room, slot, a.end))
            })
            .collect();
        sim.advance(minute);
        for &(i, room, slot, end) in &prior {
            if end > minute
                && prior
                    .iter()
                    .any(|&(_, r, s, t)| r == room && s < slot && t == minute)
            {
                assert_eq!(sim.get(i).seat, Some(slot));
                let (state, agents) = sim.snapshot();
                let copy = Sim::restore(state.clone(), agents.clone()).unwrap();
                assert_eq!(copy.get(i).seat, Some(slot));
                let mut invalid = agents;
                invalid[i].seat = Some(usize::MAX);
                assert!(Sim::restore(state, invalid).is_err());
                return;
            }
        }
    }
    panic!("no overlapping meals")
}

#[test]
fn crowded_counter_seats_the_line_in_order_and_releases_waiters() {
    let mut sim = Sim::new(42, VILLAGE);
    let cafe = room(&sim.s.data, "reach-cafe");
    let counter = sim.s.data.counter(cafe);
    let slots = sim.s.data.objects[counter].slots;
    let diners_needed = slots + COUNTER_QUEUE_PLACES;
    let diners: Vec<_> = sim
        .active_residents()
        .filter(|p| p.machine.is_none() && sim.s.data.can_enter(p.id, cafe))
        .take(diners_needed)
        .map(|p| p.id)
        .collect();
    assert_eq!(diners.len(), diners_needed);
    let others: Vec<_> = sim.active_residents().map(|p| p.id).collect();
    for i in others {
        let here = sim.get(i).room;
        sim.start(i, Wait, here, 100);
    }
    let order = Plan {
        act: Eat,
        to: cafe,
        peer: None,
        score: 0,
        packed: None,
        why: None,
        errand: None,
        chore: None,
        visit: None,
    };
    let followed = diners[slots];
    let (state, agents) = sim.snapshot();
    let mut open = Sim::restore(state, agents).unwrap();
    if open.get(followed).room != cafe {
        relocate(&mut open, followed, cafe);
    }
    open.run_plan(followed, order.clone());
    assert_eq!(open.get(followed).act, Eat);
    assert!(open.get(followed).seat.is_some());
    assert!(open.get(followed).counter_wait.is_none());

    let stock = sim.s.stock[counter];
    for &i in &diners {
        if sim.get(i).room != cafe {
            relocate(&mut sim, i, cafe);
        }
        sim.run_plan(i, order.clone());
    }
    assert_eq!(sim.seats[counter], slots);
    assert_eq!(sim.s.stock[counter], stock - slots);
    assert_eq!(sim.get(followed).act, Wait);
    let waiting = &diners[slots..];
    for &i in waiting {
        assert!(sim.get(i).counter_wait.is_some());
    }
    assert_eq!(sim.counter_queue(cafe).1, COUNTER_QUEUE_PLACES);

    // Only one diner finishes within the line's patience. The others are
    // still eating when the remaining places in line expire.
    let first_end = sim.get(diners[0]).end;
    for &i in &diners[1..slots] {
        sim.start(i, Eat, cafe, 70);
    }
    let (state, agents) = sim.snapshot();
    let mut invalid = agents.clone();
    invalid[waiting[0]].end = CounterWait::MAX_MINUTES + 1;
    assert!(Sim::restore(state.clone(), invalid).is_err());
    let mut sim = Sim::restore(state, agents).unwrap();
    sim.advance(first_end + 3);
    assert_eq!(sim.get(followed).act, Eat);
    assert!(sim.get(followed).seat.is_some());
    assert!(sim.get(followed).counter_wait.is_none());
    assert_eq!(sim.counter_queue(cafe).0, Some((0, waiting[1])));
    sim.advance(CounterWait::MAX_MINUTES);
    assert_eq!(sim.counter_queue(cafe), (None, 0));
    for &i in &waiting[1..] {
        assert!(sim.get(i).retry_meal[&counter] > sim.s.clock.now);
        assert!(sim.get(i).seat.is_none());
    }
    assert!(sim.audit().is_empty());
}

#[test]
fn takeaway_needs_surplus_space_and_an_empty_lunch_bag() {
    // A seed in which the resident is one who wraps a portion.
    let seed = (42..)
        .find(|&seed| Sim::new(seed, VILLAGE).lunch_habit(0) == LunchHabit::Packs)
        .unwrap();
    for (stock, loaded, expected) in [(100, false, 1), (1, false, 0), (100, true, 0)] {
        let mut s = Sim::new(seed, VILLAGE);
        let item = s.s.data.objects[0].resolved_meals[0];
        s.edit(0).inventory.fill(ItemStack::default());
        if loaded {
            s.edit(0).inventory[item].count = s.s.data.items[item].stack;
        }
        let before = s
            .get(0)
            .inventory
            .iter()
            .map(|slot| slot.count)
            .sum::<usize>();
        let home = s.get(0).room;
        s.present[home].remove(&0);
        s.present[1].insert(0);
        s.edit(0).room = 1;
        s.s.stock[0] = stock;
        s.s.reach_aged = stock;
        s.run_plan(
            0,
            Plan {
                why: None,
                packed: None,
                errand: None,
                chore: None,
                visit: None,
                act: Eat,
                to: 1,
                peer: None,
                score: 1,
            },
        );
        assert_eq!(s.get(0).act, Eat);
        s.s.clock.now = s.get(0).end;
        s.finish(0);
        assert_eq!(s.s.stock[0], stock - 1 - expected);
        assert_eq!(s.s.reach_aged, s.s.stock[0]);
        assert_eq!(
            s.get(0)
                .inventory
                .iter()
                .map(|slot| slot.count)
                .sum::<usize>(),
            before + expected
        );
    }
}
#[test]
fn compete_for_last_meal() {
    let mut s = Sim::new(42, 15);
    s.s.stock[0] = 1;
    for i in 0..2 {
        let end = s.get(i).end;
        s.s.clock.queue.remove(&(end, i));
        let home = s.get(i).room;
        s.present[home].remove(&i);
        s.present[1].insert(i);
        s.edit(i).room = 1;
        s.run_plan(
            i,
            Plan {
                why: None,
                packed: None,
                errand: None,
                chore: None,
                visit: None,
                act: Eat,
                to: 1,
                peer: None,
                score: 1,
            },
        );
    }
    s.check();
    assert_eq!(s.seats[0], 1);
    assert_eq!(s.s.stock[0], 0);
    assert_eq!(s.get(1).act, Wait)
}
#[test]
fn ferry_capacity_is_shared_restored_and_released() {
    let mut sim = Sim::new(42, VILLAGE);
    let ferry = room(&sim.s.data, "bay-ferry");
    let harbor = room(&sim.s.data, "reach-harbor");
    let pier = room(&sim.s.data, "bay-pier-walk");
    sim.s.data.rooms[ferry].ferry.as_mut().unwrap().capacity = 1;
    sim.s.data.rooms[ferry].ferry.as_mut().unwrap().max_wind_kmh = 62;
    relocate(&mut sim, 0, harbor);
    relocate(&mut sim, 1, ferry);
    sim.run_plan(
        0,
        Plan {
            why: None,
            packed: None,
            errand: None,
            chore: None,
            visit: None,
            act: Personal,
            to: pier,
            peer: None,
            score: 1,
        },
    );
    let arrival = sim.get(0).end;
    assert_eq!(sim.get(0).act, Travel);
    assert_eq!(sim.get(0).target, ferry);
    assert_eq!(sim.ferry_reserved[ferry], 1);
    sim.run_plan(
        1,
        Plan {
            why: None,
            packed: None,
            errand: None,
            chore: None,
            visit: None,
            act: Personal,
            to: harbor,
            peer: None,
            score: 1,
        },
    );
    assert_eq!(sim.get(1).act, Wait);
    assert_eq!(sim.s.events.back().unwrap().detail, "ferry at capacity");
    let wait = sim.get(1).crowd_wait.unwrap();
    assert_eq!(wait.next, harbor);
    assert_eq!(sim.get(1).end, arrival.min(wait.until));

    let (state, mut agents) = sim.snapshot();
    let restored = Sim::restore(state.clone(), agents.clone()).unwrap();
    assert_eq!(restored.ferry_reserved[ferry], 1);
    let restored_wait = restored.get(1).crowd_wait.unwrap();
    assert_eq!(
        (restored_wait.next, restored_wait.until),
        (wait.next, wait.until)
    );
    agents[1].crowd_wait = None;
    agents[1].act = Travel;
    agents[1].target = harbor;
    assert!(
        Sim::restore(state, agents)
            .err()
            .unwrap()
            .contains("ferry capacity")
    );

    let end = sim.get(1).end;
    assert!(sim.s.clock.queue.remove(&(end, 1)));
    sim.s.clock.schedule(arrival + 1, 1);
    {
        let agent = sim.edit(1);
        agent.start = 0;
        agent.end = arrival + 1;
        agent.crowd_wait = None;
        agent.plan = None;
        agent.target = ferry;
    }
    sim.advance(arrival);
    assert_eq!(sim.ferry_reserved[ferry], 0);
    sim.check();
}

#[test]
fn wind_suspends_departure_until_next_weather_sample() {
    let mut sim = Sim::new(42, VILLAGE);
    let ferry = room(&sim.s.data, "bay-ferry");
    let harbor = room(&sim.s.data, "reach-harbor");
    let pier = room(&sim.s.data, "bay-pier-walk");
    sim.s.data.rooms[ferry].ferry.as_mut().unwrap().max_wind_kmh = 0;
    relocate(&mut sim, 0, harbor);
    sim.run_plan(
        0,
        Plan {
            why: None,
            packed: None,
            errand: None,
            chore: None,
            visit: None,
            act: Personal,
            to: pier,
            peer: None,
            score: 1,
        },
    );
    assert_eq!(sim.get(0).act, Wait);
    assert_eq!(sim.get(0).end, 180);
    assert_eq!(sim.ferry_reserved[ferry], 0);
    assert_eq!(
        sim.s.events.back().unwrap().detail,
        "ferry suspended by wind"
    );
}

#[test]
fn fog_delay_is_fixed_when_a_ferry_trip_starts() {
    let seed = (0..100)
        .find(|&seed| Sim::new(seed, VILLAGE).weather().fog)
        .expect("a seeded sample with fog");
    let mut sim = Sim::new(seed, VILLAGE);
    let ferry = room(&sim.s.data, "bay-ferry");
    let harbor = room(&sim.s.data, "reach-harbor");
    let pier = room(&sim.s.data, "bay-pier-walk");
    let service = sim.s.data.rooms[ferry].ferry.as_mut().unwrap();
    service.max_wind_kmh = 62;
    service.fog_delay_minutes = 17;
    assert!(sim.weather().fog);
    relocate(&mut sim, 0, harbor);
    sim.run_plan(
        0,
        Plan {
            why: None,
            packed: None,
            errand: None,
            chore: None,
            visit: None,
            act: Personal,
            to: pier,
            peer: None,
            score: 1,
        },
    );
    assert_eq!(sim.get(0).act, Travel);
    assert_eq!(sim.get(0).end - sim.get(0).start, 53);
    let (state, agents) = sim.snapshot();
    let restored = Sim::restore(state, agents).unwrap();
    assert_eq!(restored.get(0).end - restored.get(0).start, 53);
}

#[test]
fn beer_hall_requires_staff_and_spends_stock_on_shared_supper() {
    let mut sim = Sim::new(42, VILLAGE);
    sim.s.clock.now = 18 * 60;
    let hall = room(&sim.s.data, BEER_HALL);
    let counter = sim.s.data.counter(hall);
    let keeper = sim.s.data.people.iter().find(|p| p.job == hall).unwrap().id;
    let diners: Vec<_> = sim
        .active_residents()
        .filter(|p| p.age >= 18 && p.machine.is_none() && p.id != keeper)
        .take(2)
        .map(|p| p.id)
        .collect();
    let [first, second] = diners[..] else {
        panic!("two adult diners")
    };

    sim.complete_work(keeper, hall);
    let stocked = sim.s.stock[counter];
    assert_eq!(stocked, 6);
    for i in [first, second, keeper] {
        relocate(&mut sim, i, hall);
    }
    let supper = Plan {
        why: None,
        packed: None,
        errand: None,
        chore: None,
        visit: None,
        act: Eat,
        to: hall,
        peer: None,
        score: 1,
    };
    sim.run_plan(first, supper.clone());
    assert_eq!(sim.get(first).seat, None);
    assert_eq!(sim.s.stock[counter], stocked);

    sim.start(keeper, Work, hall, 70);
    sim.run_plan(first, supper.clone());
    sim.run_plan(second, supper);
    assert_eq!(sim.get(first).seat, Some(0));
    assert_eq!(sim.get(second).seat, Some(1));
    assert_eq!(sim.s.stock[counter], stocked - 2);
    assert!(sim.s.events.iter().any(|e| {
        e.actor == second && e.peer == Some(first) && e.room == hall && e.kind == "shared supper"
    }));
}

#[test]
fn kittiwake_lookout_checks_a_live_crossing_and_leaves_when_wind_stops_it() {
    let mut sim = Sim::new(42, VILLAGE);
    let ferry = room(&sim.s.data, "kitt-ferry");
    let landing = room(&sim.s.data, "kitt-landing");
    let pier = sim.s.data.rooms[ferry].parent;
    let passenger = sim
        .active_residents()
        .find(|p| p.machine.is_none() && sim.s.data.can_enter(p.id, pier))
        .unwrap()
        .id;
    relocate(&mut sim, passenger, ferry);
    let trip = Plan {
        why: None,
        packed: None,
        errand: None,
        chore: None,
        visit: None,
        act: Personal,
        to: pier,
        peer: None,
        score: 1,
    };
    let service = sim.s.data.rooms[ferry].ferry.as_mut().unwrap();
    service.max_wind_kmh = 100;
    let (state, agents) = sim.snapshot();
    let mut unposted = Sim::restore(state.clone(), agents.clone()).unwrap();
    unposted.run_plan(passenger, trip.clone());
    assert_eq!(unposted.get(passenger).act, Travel);
    assert_eq!(unposted.get(passenger).target, pier);

    sim.s.kittiwake_posted_issue = Some(sim.bulletin_issued());
    sim.run_plan(passenger, trip.clone());
    assert_eq!(sim.get(passenger).act, Wait);
    assert_eq!(sim.get(passenger).crowd_wait.unwrap().next, pier);
    assert!(!sim.rain_exposed(ferry));

    let mut stopped = Sim::restore(state, agents).unwrap();
    stopped.s.kittiwake_posted_issue = Some(stopped.bulletin_issued());
    assert!(stopped.weather().wind_kmh > 0);
    stopped.s.data.rooms[ferry]
        .ferry
        .as_mut()
        .unwrap()
        .max_wind_kmh = 0;
    stopped.run_plan(passenger, trip);
    assert_eq!(stopped.get(passenger).act, Travel);
    assert_eq!(stopped.get(passenger).target, landing);
}

#[test]
fn island_hall_quiet_chairs_leave_dining_and_other_activities_free() {
    let mut sim = Sim::new(42, VILLAGE);
    crate::tests::jump_to(&mut sim, 17 * 60 + 47);
    let hall = room(&sim.s.data, ISLAND_HALL);
    let counter = sim.s.data.counter(hall);
    let quiet = || Plan {
        act: Rest,
        to: hall,
        why: Some(Reason {
            provider: "leisure".into(),
            room_choice: Some(HALL_BREAK.into()),
            ..Reason::default()
        }),
        score: 100,
        peer: None,
        visit: None,
        packed: None,
        errand: None,
        chore: None,
    };

    relocate(&mut sim, 0, hall);
    sim.run_plan(0, quiet());
    assert_eq!(sim.get(0).hall_chair(), Some(0));
    assert_eq!(sim.get(0).partner, None);
    assert_eq!(sim.get(0).session, None);

    for slot in 1..HALL_CHAIRS.len() {
        let i = slot;
        relocate(&mut sim, i, hall);
        sim.run_plan(i, quiet());
        assert_eq!(sim.get(i).hall_chair(), Some(slot));
    }
    assert_eq!(sim.seats[counter], 0);

    let waiting = (HALL_CHAIRS.len()..sim.agents.len())
        .find(|&i| {
            let home = sim.s.data.people[i].home;
            sim.s.data.rooms[home].key.starts_with("kitt-")
                && sim.access(i, hall, home, Some(Rest)).is_ok()
        })
        .unwrap();
    relocate(&mut sim, waiting, hall);
    sim.run_plan(waiting, quiet());
    assert_eq!(sim.get(waiting).hall_chair(), None);
    assert_eq!(sim.get(waiting).act, Travel);
    assert_eq!(
        sim.get(waiting).plan.as_ref().unwrap().to,
        sim.s.data.people[waiting].home
    );

    sim.start(0, Wait, hall, 5);
    assert_eq!(sim.free_hall_chair(waiting, hall), Some(0));

    // Meeting an available neighbour still starts a real conversation.
    // Pick a minute when the visitor's own seeded roll is to chat rather
    // than offer a hand, and settle any favour the visitor already owes:
    // a debt makes the meeting a repayment, which is help, not a chat.
    let visitor = 0;
    if let Some(bond) = sim.edit(visitor).bonds.get_mut(&1) {
        bond.owed = 0;
    }
    let now = sim.s.clock.now;
    let friends = sim.friends(visitor, 1);
    let minute = (now + 11..now + 71)
        .find(|&minute| !crate::social::offers_help(sim.s.seed, visitor, minute, friends))
        .unwrap();
    crate::tests::jump_to(&mut sim, minute);
    sim.edit(1).mood = 100;
    sim.talk(visitor, 1);
    assert_eq!(sim.get(visitor).act, Talk);
    assert_eq!(sim.get(visitor).partner, Some(1));
    assert_eq!(sim.get(1).hall_chair(), None);
}

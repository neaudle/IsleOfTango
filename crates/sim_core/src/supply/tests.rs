use super::*;

/// Make a container hold exactly `n` whole parts of one kind.
fn set_stock(sim: &mut Sim, container: Id, part: Id, n: usize) {
    for t in sim.things_at(Place::Stored(container)) {
        if sim.thing(t).is_some_and(|r| r.item == Some(part)) {
            sim.things.remove(t);
        }
    }
    for _ in 0..n {
        sim.spawn_object(part, Owner::Nobody, Place::Stored(container));
    }
}

/// The one observable thing this slice adds: the light's own shelf runs out
/// of the part its duties are named for, the bay depot is asked for one, a
/// keeper walks the cape road for it, and the depot's own lamp is carried
/// over and put on the shelf once. The order stays in the book closed.
#[test]
fn a_lit_lighthouse_halves_the_fog_delay_on_the_ferry() {
    let mut sim = Sim::new(42, VILLAGE);
    let run = sim.supply_run().unwrap();
    let ferry_room = crate::tests::room(&sim.s.data, "bay-ferry");
    let local = sim.s.data.district(ferry_room);
    let other = sim.s.data.index.towns[(local + 1) % 2].center;
    // Find a foggy minute and compare the leg with the shelf empty and stocked.
    let foggy = (0..90 * 1440)
        .step_by(60)
        .find(|&t| sim.weather_at(t).fog)
        .expect("fog in 90 days");
    sim.s.clock.now = foggy;
    set_stock(&mut sim, run.shelf, run.part, 0);
    assert!(!sim.lighthouse_lit());
    let dark = sim.leg_minutes(ferry_room, other);
    set_stock(&mut sim, run.shelf, run.part, 1);
    assert!(sim.lighthouse_lit());
    let lit = sim.leg_minutes(ferry_room, other);
    let delay = sim.s.data.ferry_fog_delay(ferry_room);
    assert!(delay >= 2, "authored ferry fog delay");
    assert_eq!(dark - lit, delay - delay / 2);
}

#[test]
fn the_light_asks_the_bay_for_a_lamp_and_carries_it_over_the_cape() {
    let mut sim = Sim::new(42, VILLAGE);
    let run = sim.supply_run().expect("the authored depot and shelf");
    assert_eq!(sim.s.data.rooms[run.depot].key, DEPOT);
    assert_eq!(sim.s.data.rooms[run.station].key, STATION_ROOM);
    assert_eq!(sim.s.data.items[run.part].key, PART);
    let lamp = |sim: &Sim, box_: Id| sim.stock(box_, run.part);
    // The world this needs: the light's own shelf has never held a spare,
    // and the bay's cabinet is the island's one shop that makes them. Both
    // counts are the island's own stock, read as the sim holds it.
    assert_eq!(lamp(&sim, run.shelf), 0, "the light starts with no spare");
    assert_eq!(
        sim.s.data.items[run.part].workplace.as_deref(),
        Some(DEPOT),
        "the part is made at the depot it is asked of"
    );
    let mut stock = vec![(0, lamp(&sim, run.shelf), lamp(&sim, run.cabinet))];
    // The month is walked an hour at a time and the island's own log is read
    // as it runs: the log is a ring of a few thousand events, so a count
    // taken at the end of a month would have lost the day it happened.
    let mut tale: Vec<(Minute, Supply)> = vec![];
    let mut told = 0u64;
    for hour in 1..=30 * 24 {
        sim.advance(60 * hour);
        if (60 * hour) % 1440 == 0 {
            sim.check();
        }
        stock.push((60 * hour, lamp(&sim, run.shelf), lamp(&sim, run.cabinet)));
        let newest = sim.s.events.iter().map(|e| e.id).max().unwrap_or(told);
        for e in sim.s.events.iter().filter(|e| e.id > told) {
            if let Payload::Supply { stage, .. } = e.payload {
                tale.push((e.time, stage));
            }
        }
        told = newest;
    }
    let told = |stage: Supply| tale.iter().filter(|t| t.1 == stage).count();
    let when = |stage: Supply| {
        tale.iter()
            .find(|(_, told)| *told == stage)
            .map(|(at, _)| *at)
            .expect("the island told of this stage")
    };
    // One part, asked once, carried once and put down once.
    assert_eq!(sim.s.orders.len(), 1, "one line in the order book");
    assert_eq!(sim.s.stats.supplied, 1, "the lamp is put down once");
    assert_eq!(told(Supply::Asked), 1, "the bay is asked once, not daily");
    assert_eq!(told(Supply::Reserved), 1, "the bay gives up its stock once");
    assert_eq!(told(Supply::Lifted), 1, "the part is taken up once");
    assert_eq!(
        told(Supply::Delivered),
        1,
        "the part is put on the shelf once"
    );
    assert_eq!(
        told(Supply::Deferred),
        0,
        "the walk was not given up on: {tale:?}"
    );
    let (order, spoke, landed) = (
        &sim.s.orders[0],
        when(Supply::Reserved),
        when(Supply::Delivered),
    );
    println!(
        "order #1, asked m{}, spoken for m{}, landed m{}, part {}, {} -> {}: supplied {} dark {}",
        order.asked,
        spoke,
        landed,
        sim.s.data.items[order.part].name,
        sim.s.data.rooms[order.depot].key,
        sim.s.data.rooms[order.station].key,
        sim.s.stats.supplied,
        sim.s.stats.dark
    );
    println!("  the island told of {tale:?}");
    // The consequence, read across the two minutes it happens at: the minute
    // the keeper is made the carrier, the depot's own cabinet holds one lamp
    // less than it held that hour; the minute the keeper walks in, the
    // station's shelf holds one lamp more. The depot's cabinet moves for
    // other reasons too (its own hands borrow the lamp for a shift), so it
    // is measured across the order's own minutes and nowhere else.
    let gave_up = stock
        .iter()
        .position(|s| s.0 > spoke)
        .expect("an hour to come");
    let came_in = stock
        .iter()
        .position(|s| s.0 > landed)
        .expect("an hour to come");
    let (store_before, store_after) = (stock[gave_up - 1].2, stock[gave_up].2);
    let (shelf_before, shelf_after) = (stock[came_in - 1].1, stock[came_in].1);
    println!(
        "  the bay held {store_before} lamp(s) before m{spoke} and {store_after} after; the light held {} before m{landed} and {shelf_after} after",
        stock[came_in - 1].1
    );
    assert_eq!(
        store_after + 1,
        store_before,
        "the depot's stock falls by its one spare when the walk is walked"
    );
    assert_eq!(
        shelf_after,
        shelf_before + 1,
        "the station's stock rises by that one spare when the keeper arrives"
    );
    assert!(
        landed > spoke,
        "the shelf is filled on the arrival, not before it: m{spoke} then m{landed}"
    );
    // And it is the only such move the order book makes in the month.
    let let_in: Vec<_> = stock
        .windows(2)
        .filter(|w| w[1].1 == w[0].1 + 1)
        .map(|w| w[1].0)
        .collect();
    println!("  the light took a lamp in at minute {let_in:?} of the month");
    assert_eq!(
        let_in,
        vec![stock[came_in].0],
        "the station's shelf rises once, on the hour the keeper came in, and rests"
    );
    assert_eq!(
        sim.s.stats.supplied,
        let_in.len() as u64,
        "one delivery, one putting down"
    );
    let (at, on_shelf, in_cabinet) = stock[stock.len() - 1];
    println!("  minute {at}: {on_shelf} on the shelf, {in_cabinet} at the depot");
    assert_eq!(on_shelf, 1, "the light ends the month with its spare");
    assert_eq!(
        order.reserved, None,
        "what the depot gave up is not held in two places"
    );
    assert_eq!(
        order.carrier, None,
        "the order is nobody's errand once it is filled"
    );
    assert!(order.filled.is_some(), "the order stands open: {order:?}");
    assert!(
        sim.s.stats.dark > 0,
        "the light was kept in the dark while its shelf was out"
    );
}

/// Set one resident down in a room as if they had walked in: a walk that is
/// given up on the road has to release its seat in the room it was heading
/// for first, or the island's own reservation book is left lying.
fn stand_in(sim: &mut Sim, i: Id, room: Id) {
    if sim.get(i).act == Travel {
        let target = sim.get(i).target;
        sim.reserved[target] -= 1;
    }
    crate::tests::relocate(sim, i, room);
}
/// One keeper with the depot's own lamp spoken for the walk: the light's
/// shelf has never held a spare, the bay's cabinet holds the island's one,
/// and the keeper posted to the light is the order's carrier with the lamp in
/// the order's keeping.
fn a_keeper_with_a_spoken_for_lamp() -> (Sim, Run, Id) {
    let mut sim = Sim::new(42, VILLAGE);
    let run = sim.supply_run().expect("the authored depot and shelf");
    assert_eq!(sim.stock(run.shelf, run.part), 0);
    assert_eq!(sim.stock(run.cabinet, run.part), 1);
    sim.write_orders();
    let keeper = sim
        .station_keeper(&run)
        .expect("a keeper posted to the light");
    assert!(
        sim.reserve_for_order(keeper),
        "the keeper is offered the walk"
    );
    assert_eq!(
        sim.stock(run.cabinet, run.part),
        0,
        "the depot has given its lamp up"
    );
    assert_eq!(sim.s.orders[0].carrier, Some(keeper));
    assert!(sim.s.orders[0].reserved.is_some());
    (sim, run, keeper)
}
#[test]
fn a_postcard_changes_hands_only_on_arrival_with_its_addressee_present() {
    for recipient_present in [false, true] {
        let mut sim = Sim::new(42, VILLAGE);
        let run = sim.supply_run().unwrap();
        let recipient = sim.station_keeper(&run).unwrap();
        sim.write_orders();
        let carrier = (0..sim.s.data.people.len())
            .find(|&id| id != recipient && sim.order_offer(id).is_some())
            .expect("another station resident can carry the part");
        assert!(sim.reserve_for_order(carrier));
        let sender = (0..sim.s.data.people.len())
            .find(|&id| id != carrier && id != recipient && sim.s.data.people[id].machine.is_none())
            .unwrap();
        for (id, room) in [
            (carrier, run.depot),
            (sender, run.depot),
            (
                recipient,
                if recipient_present {
                    run.station
                } else {
                    run.depot
                },
            ),
        ] {
            stand_in(&mut sim, id, room);
            if id != carrier {
                let end = sim.get(id).end;
                sim.s.clock.queue.remove(&(end, id));
                sim.start(id, Act::Rest, room, 400);
            }
        }
        sim.run_plan(
            carrier,
            Plan {
                why: None,
                act: Act::Supply,
                to: run.depot,
                packed: None,
                peer: None,
                score: 1,
                errand: None,
                chore: None,
                visit: None,
            },
        );
        let card = sim.get(carrier).postcard.expect("a postcard in hand");
        assert_eq!((card.sender, card.recipient), (sender, recipient));
        let arrival = loop {
            let a = sim.get(carrier);
            assert_eq!(a.act, Act::Travel);
            let (arrives, destination) = (a.end, a.target);
            assert!(arrives < 400);
            sim.advance(arrives - 1);
            let held = sim.thing(card.thing).unwrap();
            assert_eq!(
                (held.owner, held.place),
                (Owner::Person(sender), Place::Carried(carrier))
            );
            assert!(
                !sim.s
                    .events
                    .iter()
                    .any(|e| e.system == "postcard" && e.kind == "deliver")
            );
            sim.advance(arrives);
            if destination == run.station {
                break arrives;
            }
        };
        assert_eq!(sim.get(carrier).room, run.station);
        let held = sim.thing(card.thing).unwrap();
        let mut deliveries = sim
            .s
            .events
            .iter()
            .filter(|e| e.system == "postcard" && e.kind == "deliver");
        if recipient_present {
            assert_eq!(
                (held.owner, held.place),
                (Owner::Person(recipient), Place::Carried(recipient))
            );
            assert_eq!(sim.get(carrier).postcard, None);
            let delivered = deliveries.next().unwrap();
            assert_eq!(
                (
                    delivered.actor,
                    delivered.peer,
                    delivered.room,
                    delivered.time
                ),
                (carrier, Some(recipient), run.station, arrival)
            );
            assert!(delivered.parents.contains(&card.accepted));
            assert!(
                matches!(delivered.payload, Payload::Postcard { sender: from, recipient: to, thing }
                if (from, to, thing) == (sender, recipient, card.thing))
            );
        } else {
            assert_eq!(
                (held.owner, held.place),
                (Owner::Person(sender), Place::Carried(carrier))
            );
            assert_eq!(sim.get(carrier).postcard, Some(card));
        }
        assert!(deliveries.next().is_none());
    }
}

/// The lamp lying in one of the island's own holders, as keeper and wear, so
/// a part that was written over rather than transferred can be seen.
fn lamp(sim: &Sim, box_: Id, part: Id) -> (usize, i32) {
    let lying = sim.parts_in(box_, part);
    (
        lying.len(),
        lying.first().map_or(0, |&t| sim.thing(t).unwrap().left),
    )
}
/// What the island told of the station order, in the order it told it.
fn supply_told(sim: &Sim) -> Vec<String> {
    sim.s
        .events
        .iter()
        .filter(|e| e.system == "supply")
        .map(|e| e.kind.clone())
        .collect()
}
/// What a walk given up on owes the depot. The lamp came off the depot's own
/// shelf the minute the keeper committed, so turning aside has to put it
/// back: the order is read out of the book before the keeper's own record is
/// cleared, the lamp is transferred into the cabinet's own empty slot, and
/// the order stands open and unclaimed for the next walk.
#[test]
fn a_keeper_turned_aside_gives_the_depot_lamp_back() {
    let (mut sim, run, keeper) = a_keeper_with_a_spoken_for_lamp();
    let wears = sim.s.data.items[run.part].uses as i32;
    assert_eq!(lamp(&sim, run.cabinet, run.part), (0, 0));
    // The keeper is turned aside on the way: the walk to the depot is no
    // longer the plan, which is exactly what interrupts a reservation.
    let here = sim.get(keeper).room;
    sim.run_plan(
        keeper,
        Plan {
            why: None,
            packed: None,
            errand: None,
            act: Rest,
            to: here,
            peer: None,
            score: 1,
            chore: None,
            visit: None,
        },
    );
    sim.check();
    assert_eq!(
        lamp(&sim, run.cabinet, run.part),
        (1, wears),
        "the depot has its own lamp back, whole"
    );
    assert_eq!(
        sim.s.orders[0].reserved, None,
        "the order holds nothing in two places"
    );
    assert_eq!(
        sim.s.orders[0].carrier, None,
        "the order is nobody's errand"
    );
    assert!(
        sim.s.orders[0].filled.is_none(),
        "the order stands open: {:?}",
        sim.s.orders[0]
    );
    assert_eq!(sim.get(keeper).order, None, "the keeper carries nothing");
    assert!(
        sim.order_offer(keeper).is_some(),
        "the same keeper is offered the walk again"
    );
    assert_eq!(
        supply_told(&sim),
        vec!["ask", "reserve", "defer"],
        "the walk is told as far as it came"
    );
}

/// A keeper who walks in with the depot's lamp to a station that has found a
/// lamp of its own while they walked. The shelf's own slot is occupied then,
/// so nothing is put on top of it: the order is not filled, the station's own
/// lamp keeps its wear, and the carried lamp stays in the hands that lifted
/// it.
#[test]
fn a_station_shelf_that_is_full_keeps_the_lamp_in_hand() {
    let (mut sim, run, keeper) = a_keeper_with_a_spoken_for_lamp();
    let wears = sim.s.data.items[run.part].uses as i32;
    stand_in(&mut sim, keeper, run.depot);
    sim.lift_order(keeper);
    assert!(
        sim.get(keeper)
            .order
            .is_some_and(|line| line.lifted < Minute::MAX),
        "the lamp is in the keeper's hands"
    );
    assert!(
        sim.s.orders[0].reserved.is_some(),
        "and walked in the order's keeping"
    );
    set_stock(&mut sim, run.shelf, run.part, 1);
    let own = sim.parts_in(run.shelf, run.part)[0];
    sim.things
        .set::<crate::things::Durability>(own, |d| d.0 = 3);
    // The walk home is walked, not teleported: every leg is timed, the
    // keeper is travelling the whole way, and on the minute they stand in
    // the station they are still scheduled - the lamp that cannot be put
    // down must not cost them the rest of their day.
    let mut from = run.depot;
    for to in sim.s.data.route_for(keeper, from, run.station).unwrap() {
        assert!(
            sim.s.data.ferry_between(from, to).is_none(),
            "the lamp is carried over the cape, not by ferry"
        );
        assert!(
            !matches!(sim.s.data.rooms[to].portal, Portal::Sea),
            "and walked, not rowed"
        );
        from = to;
    }
    while sim.get(keeper).room != run.station {
        assert_eq!(sim.get(keeper).act, Travel, "walking all the way");
        sim.advance(sim.get(keeper).end);
    }
    assert!(
        sim.get(keeper).end > sim.s.clock.now,
        "the keeper who cannot put the lamp down keeps their clock"
    );
    sim.check();
    assert_eq!(
        lamp(&sim, run.shelf, run.part),
        (1, 3),
        "the station's own worn lamp is not written over"
    );
    let held = sim.s.orders[0]
        .reserved
        .expect("the lamp is still the order's");
    assert_eq!(
        (1, sim.thing(held).unwrap().left),
        (1, wears),
        "the lamp that could not be put down is still accounted for"
    );
    assert!(
        sim.s.orders[0].filled.is_none(),
        "a lamp that did not land fills nothing: {:?}",
        sim.s.orders[0]
    );
    assert_eq!(
        sim.s.orders[0].carrier,
        Some(keeper),
        "the keeper who lifted it is still the one carrying it"
    );
    assert_eq!(sim.s.stats.supplied, 0, "nothing was put down");
    assert!(
        sim.get(keeper)
            .order
            .is_some_and(|line| line.lifted < Minute::MAX),
        "the lamp stays in the hands that lifted it"
    );
    assert_eq!(
        supply_told(&sim),
        vec!["ask", "reserve", "carry", "defer"],
        "the walk is told as far as it came"
    );

    // Once the station's own lamp is gone from the shelf, the keeper can
    // put down the one they have been carrying. The order that opened on
    // the first arrival is the one that closes on the second.
    set_stock(&mut sim, run.shelf, run.part, 0);
    sim.edit(keeper).plan = Some(Plan {
        why: None,
        packed: None,
        errand: None,
        act: Act::Supply,
        to: run.station,
        peer: None,
        score: 1,
        chore: None,
        visit: None,
    });
    sim.advance(sim.get(keeper).end);
    sim.check();
    assert_eq!(sim.s.orders.len(), 1, "one ask, one line");
    assert!(
        sim.s.orders[0].filled.is_some(),
        "the order that opened is the one that closes: {:?}",
        sim.s.orders[0]
    );
    assert!(
        sim.s.orders[0].reserved.is_none(),
        "and nothing is left in the order's keeping"
    );
    assert_eq!(sim.s.stats.supplied, 1, "one lamp came down");
    assert_eq!(
        lamp(&sim, run.shelf, run.part),
        (1, wears),
        "the station's shelf has the carried lamp, whole"
    );
}

/// The month's one spare is a tool, and a tool is used up. The light's shelf
/// holds the lamp the keeper carried over, the lamp is spent by the keeper's
/// own shifts, and the island is asked again - with the filled order still
/// standing in the book exactly as it was written.
#[test]
fn a_light_that_runs_out_again_is_asked_for_again() {
    let mut sim = Sim::new(42, VILLAGE);
    let run = sim.supply_run().expect("the authored depot and shelf");
    let mut asked = 0;
    let mut told = 0u64;
    let mut history: Vec<Order> = vec![];
    let mut spent = None;
    for hour in 1..=30 * 24 {
        sim.advance(60 * hour);
        if (60 * hour) % 1440 == 0 {
            sim.check();
        }
        for e in sim.s.events.iter().filter(|e| e.id > told) {
            if matches!(
                e.payload,
                Payload::Supply {
                    stage: Supply::Asked,
                    ..
                }
            ) {
                asked += 1;
            }
        }
        told = sim.s.events.iter().map(|e| e.id).max().unwrap_or(told);
        // The lamp the keeper carried over is spent the hour it lands, which
        // is the depletion the second ask is written for. The depot has no
        // second spare to hand, so the book is what has to change.
        if spent.is_none() && sim.s.stats.supplied == 1 {
            spent = Some(60 * hour);
            history = sim.s.orders.clone();
            set_stock(&mut sim, run.shelf, run.part, 0);
        }
    }
    let spent = spent.expect("the lamp is carried over inside the month");
    assert_eq!(history.len(), 1, "the month's one ask: {history:?}");
    assert!(
        history[0].filled.is_some(),
        "the first ask was filled: {:?}",
        history[0]
    );
    assert_eq!(
        sim.s.orders.len(),
        2,
        "the light is asked for again: {:?}",
        sim.s.orders
    );
    assert_eq!(
        sim.s.orders[0], history[0],
        "the filled order stays in the book as it was written"
    );
    // The later depletion is a fresh ask and the filled line is kept: the
    // book grows, it is not written over.
    assert!(
        sim.s.orders.len() >= 2,
        "the light is asked for again: {:?}",
        sim.s.orders
    );
    assert!(
        sim.s.orders[1].asked > spent,
        "the second ask is written at a later depletion, not before it: {spent} then {}",
        sim.s.orders[1].asked
    );
    // One depletion is one ask: the book is not written again the next
    // midnight, and a filled line is history, never an open ask.
    assert_eq!(
        asked as usize,
        sim.s.orders.len(),
        "one ask written per real depletion, not one per day: {asked} asks, {:?}",
        sim.s.orders
    );
    assert!(
        sim.s
            .orders
            .iter()
            .filter(|line| line.filled.is_none())
            .count()
            <= 1,
        "one open line at a time: {:?}",
        sim.s.orders
    );
    // And the new line is a live order, not a written-down nothing: the bay
    // makes a second spare and it is walked over too.
    assert!(
        sim.s.orders[1].filled.is_some(),
        "the new line is a live order the depot answers: {:?}",
        sim.s.orders[1]
    );
    assert_eq!(
        sim.s.stats.supplied as usize,
        sim.s
            .orders
            .iter()
            .filter(|line| line.filled.is_some())
            .count(),
        "one delivery per filled line: {:?}, supplied {}",
        sim.s.orders,
        sim.s.stats.supplied
    );
    sim.check();
    println!(
        "  asked m{}, landed m{}, asked again m{}: {asked} asks, {} lines, {} deliveries",
        history[0].asked,
        history[0].filled.expect("the first ask was filled"),
        sim.s.orders[1].asked,
        sim.s.orders.len(),
        sim.s.stats.supplied
    );
}

/// The look a kept lamp shift takes: the condition told is the registry
/// thing's own, read off its shelf before the shift wears it by one use.
#[test]
fn the_keeper_tells_the_lamp_condition_seen_before_the_shift_wears_it() {
    let mut sim = Sim::new(42, VILLAGE);
    let run = sim.supply_run().expect("the authored depot and shelf");
    let made = sim.s.data.items[run.part].uses;
    set_stock(&mut sim, run.shelf, run.part, 1);
    let worn = made as i32 - made as i32 / 4;
    let own = sim.parts_in(run.shelf, run.part)[0];
    sim.things
        .set::<crate::things::Durability>(own, |d| d.0 = worn);
    let lamp_duty = (0..sim.s.data.duties.len())
        .find(|&k| sim.s.data.duties[k].needs == Some(run.part))
        .expect("the authored lamp duty");
    let tower = sim.s.data.duties[lamp_duty].room;
    let keeper = sim
        .s
        .data
        .people
        .iter()
        .find(|p| p.job == tower)
        .expect("a keeper posted to the tower")
        .id;
    let mut at = 0;
    for minute in (7 * 60..16 * 60).step_by(5) {
        sim.s.clock.now = minute;
        if sim.pick_duty(keeper, tower) == Some(lamp_duty) {
            at = minute;
            break;
        }
    }
    assert!(at > 0, "the lamp duty is never offered");
    sim.s.clock.now = at;
    stand_in(&mut sim, keeper, tower);
    sim.run_plan(
        keeper,
        Plan {
            why: None,
            packed: None,
            errand: None,
            chore: None,
            visit: None,
            act: Act::Work,
            to: tower,
            peer: None,
            score: 1,
        },
    );
    assert_eq!(sim.get(keeper).duty, Some(lamp_duty));
    let end = sim.get(keeper).end;
    sim.advance(end + 1);
    sim.check();
    let told: Vec<_> = sim
        .s
        .events
        .iter()
        .filter(|e| e.system == "work" && e.kind == "seen")
        .collect();
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].actor, keeper);
    assert_eq!(told[0].room, tower);
    let Payload::Seen {
        duty,
        part,
        room,
        container,
        uses,
        made: m,
    } = told[0].payload.clone()
    else {
        panic!("typed event expected");
    };
    assert_eq!(
        (duty, part, room, container),
        (lamp_duty, run.part, tower, run.shelf)
    );
    assert_eq!((uses, m), (worn, made), "seen before wear, from the thing");
    assert_eq!(
        lamp(&sim, run.shelf, run.part),
        (1, worn - 1),
        "one use worn, as always"
    );
    assert!(sim.s.orders.is_empty());
    assert_eq!((sim.s.stats.supplied, sim.s.stats.returned), (0, 0));
}

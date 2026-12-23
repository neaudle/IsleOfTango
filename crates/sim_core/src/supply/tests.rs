use super::*;

/// The lamp's own lines in the order book: the market's salt is kept in the
/// same book, and these tests are about the light.
fn lamp_lines(sim: &Sim, part: Id) -> Vec<Order> {
    sim.s
        .orders
        .iter()
        .filter(|o| o.part == part)
        .copied()
        .collect()
}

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

/// The lamp-in-fog first playable, as a matched pair on seed 42. The stocked
/// run is the island as it plays: the light asks, a keeper lifts the bay's
/// lamp and puts it on the station shelf, and the first fog after that costs
/// the bay ferry half its authored delay. The control is the same seed with
/// the bay's cabinet kept empty of lamps, so the ask is written but nothing
/// is ever lifted or delivered, and the same foggy minute costs the whole
/// delay. The weather is the seed's alone, so both runs meet the same fog.
#[test]
fn a_delivered_lamp_halves_the_ferry_fog_delay_and_a_missing_one_does_not() {
    let ferry = crate::tests::room(&Sim::new(42, VILLAGE).s.data, "bay-ferry");
    let deadline = 6 * 1440;

    // The stocked run: walked until the lamp is on the shelf, then hour by
    // hour to the first fog the light is still lit in.
    let mut lit = Sim::new(42, VILLAGE);
    let run = lit.supply_run().unwrap();
    // The depot's parcel round shares the order book and can post before the
    // light asks, so the lamp's line is found by its part, not by position.
    let lamp_line = |sim: &Sim| sim.s.orders.iter().position(|o| o.part == run.part);
    while lamp_line(&lit).is_none_or(|k| lit.s.orders[k].filled.is_none())
        && lit.s.clock.now < deadline
    {
        lit.advance(lit.s.clock.now + 1);
    }
    let k = lamp_line(&lit).expect("the light asks for a lamp");
    let number = OrderId::at(k).number();
    let order = lit.s.orders[k];
    let filled = order.filled.expect("the lamp lands");
    // A filled line lets its carrier go; the delivery itself names them.
    let carrier = lit
        .s
        .events
        .iter()
        .rev()
        .find(|e| {
            matches!(
                e.payload,
                Payload::Supply {
                    order,
                    stage: Supply::Delivered,
                    ..
                } if order == number
            )
        })
        .expect("the delivery is told")
        .actor;
    while !(lit.weather().fog && lit.lighthouse_lit()) && lit.s.clock.now < deadline {
        lit.advance(lit.s.clock.now + 60);
    }
    let foggy = lit.s.clock.now;
    assert!(
        lit.weather().fog && lit.lighthouse_lit(),
        "fog with the lamp lit after delivery at m{filled}; at m{foggy} fog={}, lamp stock={}",
        lit.weather().fog,
        lit.stock(run.shelf, run.part)
    );
    let (applied, unlit) = lit.ferry_fog_minutes(ferry);
    assert!(unlit >= 2, "authored ferry fog delay");
    assert_eq!(applied, unlit / 2, "the lit light halves the delay");

    // The control: the same seed and minutes, with the bay's cabinet never
    // holding a lamp to send.
    let mut dark = Sim::new(42, VILLAGE);
    while dark.s.clock.now < foggy {
        set_stock(&mut dark, run.cabinet, run.part, 0);
        dark.advance(dark.s.clock.now + 1);
    }
    let lines = lamp_lines(&dark, run.part);
    assert!(!lines.is_empty(), "the control still asks for a lamp");
    assert!(
        lines
            .iter()
            .all(|o| o.filled.is_none() && o.reserved.is_none()),
        "nothing is lifted or delivered in the control: {lines:?}"
    );
    assert_eq!(dark.stock(run.shelf, run.part), 0);
    assert!(dark.weather().fog && !dark.lighthouse_lit());
    assert_eq!(dark.ferry_fog_minutes(ferry), (unlit, unlit));
    println!(
        "seed 42: asked m{}, {} carried it, landed m{filled}; fog at m{foggy}: \
         stocked +{applied} min, control +{unlit} min",
        order.asked, lit.s.data.people[carrier].name
    );
}

#[test]
pub(crate) fn the_light_asks_the_bay_for_a_lamp_and_carries_it_over_the_cape() {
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
    let mut stock = vec![(0, lamp(&sim, run.shelf))];
    let mut cabinet = sim.parts_in(run.cabinet, run.part);
    let mut reserved_lamp = None;
    // Sample each minute through delivery so a Ferry shift borrowing a lamp
    // in the same hour cannot be mistaken for a second reservation. Keep
    // reading the bounded log hourly afterward to check for repeated orders.
    let mut tale: Vec<(Minute, Supply)> = vec![];
    let mut told = 0u64;
    let mut at = 0;
    while at < 30 * 1440 {
        if sim.s.stats.supplied == 0 {
            at += 1;
        } else {
            at = (at / 60 + 1) * 60;
        }
        sim.advance(at);
        if at % 1440 == 0 {
            sim.check();
        }
        stock.push((at, lamp(&sim, run.shelf)));
        let newest = sim.s.events.iter().map(|e| e.id).max().unwrap_or(told);
        for e in sim.s.events.iter().filter(|e| e.id > told) {
            if let Payload::Supply {
                order, stage, part, ..
            } = e.payload
                && part == run.part
            {
                match stage {
                    Supply::Reserved => {
                        let serial = sim.s.orders[(order - 1) as usize]
                            .reserved
                            .expect("the order claims an individual lamp");
                        assert!(
                            cabinet.contains(&serial),
                            "the lamp came from the depot cabinet"
                        );
                        assert!(
                            !sim.parts_in(run.cabinet, run.part).contains(&serial),
                            "the claimed lamp is no longer available at the depot"
                        );
                        reserved_lamp = Some(serial);
                    }
                    Supply::Delivered => {
                        let serial = reserved_lamp.expect("the lamp was reserved before delivery");
                        assert!(
                            sim.parts_in(run.shelf, run.part).contains(&serial),
                            "the same lamp reached the station's shelf"
                        );
                    }
                    _ => {}
                }
                tale.push((e.time, stage));
            }
        }
        told = newest;
        if reserved_lamp.is_none() {
            cabinet = sim.parts_in(run.cabinet, run.part);
        }
    }
    let told = |stage: Supply| tale.iter().filter(|t| t.1 == stage).count();
    let when = |stage: Supply| {
        tale.iter()
            .find(|(_, told)| *told == stage)
            .map(|(at, _)| *at)
            .expect("the island told of this stage")
    };
    // One part, asked once, carried once and put down once.
    let lines = lamp_lines(&sim, run.part);
    assert_eq!(lines.len(), 1, "one line in the order book");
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
    let (order, spoke, landed) = (&lines[0], when(Supply::Reserved), when(Supply::Delivered));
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
    // The cabinet can lose another lamp in the same minute that the keeper
    // reserves one. The serial checks above follow the order's own lamp.
    let came_in = stock
        .iter()
        .position(|s| s.0 == landed)
        .expect("stock sampled on the delivery minute");
    let (shelf_before, shelf_after) = (stock[came_in - 1].1, stock[came_in].1);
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
        "the station's shelf rises once, on the minute the keeper came in, and rests"
    );
    assert_eq!(
        sim.s.stats.supplied,
        let_in.len() as u64,
        "one delivery, one putting down"
    );
    let (at, on_shelf) = stock[stock.len() - 1];
    let in_cabinet = lamp(&sim, run.cabinet);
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
/// What the island told of the station's own order, in the order it told it.
/// Other shelves (the island store, the smokehouse bin) keep their own lines
/// in the same book and are counted the same midnight, so only this station's
/// lines are read.
fn supply_told(sim: &Sim, station: Id) -> Vec<String> {
    sim.s
        .events
        .iter()
        .filter(|e| {
            e.system == "supply" && matches!(e.payload, Payload::Supply { to, .. } if to == station)
        })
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
        supply_told(&sim, run.station),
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
        supply_told(&sim, run.station),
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
    // Other shelves (the island store, the smokehouse bin) write their own
    // lines into the same book while the keeper walks; this station's lamp
    // is asked for once, on the first line.
    let lines: Vec<usize> = (0..sim.s.orders.len())
        .filter(|&n| sim.s.orders[n].station == run.station && sim.s.orders[n].part == run.part)
        .collect();
    assert_eq!(lines, vec![0], "one ask, one line");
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
pub(crate) fn a_light_that_runs_out_again_is_asked_for_again() {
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
                    part,
                    ..
                } if part == run.part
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
            history = lamp_lines(&sim, run.part);
            set_stock(&mut sim, run.shelf, run.part, 0);
        }
    }
    let spent = spent.expect("the lamp is carried over inside the month");
    let lines = lamp_lines(&sim, run.part);
    assert_eq!(history.len(), 1, "the month's one ask: {history:?}");
    assert!(
        history[0].filled.is_some(),
        "the first ask was filled: {:?}",
        history[0]
    );
    assert_eq!(lines.len(), 2, "the light is asked for again: {:?}", lines);
    assert_eq!(
        lines[0], history[0],
        "the filled order stays in the book as it was written"
    );
    // The later depletion is a fresh ask and the filled line is kept: the
    // book grows, it is not written over.
    assert!(
        lines.len() >= 2,
        "the light is asked for again: {:?}",
        lines
    );
    assert!(
        lines[1].asked > spent,
        "the second ask is written at a later depletion, not before it: {spent} then {}",
        lines[1].asked
    );
    // One depletion is one ask: the book is not written again the next
    // midnight, and a filled line is history, never an open ask.
    assert_eq!(
        asked as usize,
        lines.len(),
        "one ask written per real depletion, not one per day: {asked} asks, {:?}",
        lines
    );
    assert!(
        lines.iter().filter(|line| line.filled.is_none()).count() <= 1,
        "one open line at a time: {:?}",
        lines
    );
    // And the new line is a live order, not a written-down nothing: the bay
    // makes a second spare and it is walked over too.
    assert!(
        lines[1].filled.is_some(),
        "the new line is a live order the depot answers: {:?}",
        lines[1]
    );
    assert_eq!(
        sim.s.stats.supplied as usize,
        lines.iter().filter(|line| line.filled.is_some()).count(),
        "one delivery per filled line: {:?}, supplied {}",
        lines,
        sim.s.stats.supplied
    );
    sim.check();
    println!(
        "  asked m{}, landed m{}, asked again m{}: {asked} asks, {} lines, {} deliveries",
        history[0].asked,
        history[0].filled.expect("the first ask was filled"),
        lines[1].asked,
        lines.len(),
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
    // Move the initial schedule with the clock so advance cannot process
    // a resident turn before the start of this fixture.
    sim.s.clock.queue = std::mem::take(&mut sim.s.clock.queue)
        .into_iter()
        .map(|(time, id)| (time + at, id))
        .collect();
    for &(_, id) in &sim.s.clock.queue {
        sim.agents[id].start += at;
        sim.agents[id].end += at;
    }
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

/// Set the counted units of one good in one container.
fn set_units(sim: &mut Sim, container: Id, good: Id, n: usize) {
    sim.s.container_inventory[container][good].count = n;
}

/// The Kittiwake island store also draws its salt from the bay depot's store,
/// by road and ferry, and the smokehouse fills its curing bin off that shelf
/// (`island_store_freight_keeps_its_tag_when_the_ferry_cannot_load` covers
/// that leg on the island map). The bay cases below count one finite pile
/// into the bay's own shops, so the island store's shelf is taken off the
/// map while they run: neither line is written, and nothing about the bay
/// changes. The shelf is renamed in the content itself and the index is
/// rebuilt the way a restore rebuilds it, so the change survives a resume.
/// A renamed container is no longer a shop shelf, so a batch recipe that
/// stocks it (the Kittiwake smoked fish) would no longer resolve; those
/// island-only recipes leave the map with it. This runs on a fresh sim,
/// before any event or fetch holds a recipe id.
fn bay_freight_only(sim: &mut Sim) {
    let Some(store) = sim.island_store_run() else {
        return;
    };
    let data = &mut sim.s.data;
    let old = std::mem::replace(
        &mut data.containers[store.shelf].key,
        "unused-test-island-store-shelf".into(),
    );
    data.recipes.retain(|r| r.container != old);
    data.resolve()
        .expect("the island resolves without its store shelf");
    assert_eq!(sim.shelf(store.station), None);
    assert!(sim.island_store_run().is_none());
    assert!(sim.smokehouse_salt_run().is_none());
}

/// These freight cases measure transfers out of a finite depot pile.
fn fixed_salt_depot() -> Sim {
    let mut sim = Sim::new(42, VILLAGE);
    bay_freight_only(&mut sim);
    let salt = sim.shop_run().unwrap();
    let fish = sim.fish_run().unwrap();
    // Both goods share storage, vehicles and the restocked counter. Keep
    // the measurements specific to the finite salt pile.
    for recipe in &mut sim.s.data.recipes {
        if recipe.output_container == salt.cabinet
            && [salt.part, fish.part].contains(&recipe.output_item)
        {
            recipe.stock_limit = Some(0);
        }
    }
    set_units(&mut sim, fish.cabinet, fish.part, 0);
    // This depot has no parcel packaging. The stock ledger for these cases
    // measures shop deliveries, separately from doorstep deliveries.
    let wrapper = sim
        .s
        .data
        .thing_kinds
        .iter_mut()
        .find(|kind| kind.key == "delivery-parcel")
        .expect("the authored parcel wrapper");
    wrapper.key = "unused-test-parcel-wrapper".into();
    sim
}

/// The market's salt events, in the order the island told them, read from the
/// log as it runs (the log is a ring, so it is read every step).
fn read_salt(sim: &Sim, good: Id, told: &mut u64, into: &mut Vec<Event>) {
    for e in sim.s.events.iter().filter(|e| e.id > *told) {
        if matches!(e.payload, Payload::Supply { part, to, .. } if part == good && sim.s.data.rooms[to].key == SHOP_ROOM)
        {
            into.push(e.clone());
        }
    }
    *told = sim.s.events.iter().map(|e| e.id).max().unwrap_or(*told);
}

/// A low market shelf sends one of the market's own hands to the bay depot.
/// The depot's store falls once, by one batch, on the minute the carrier lifts
/// it. The shelf rises by that batch only on the minute the carrier walks back
/// in. Each step is an event in the carrier's name.
#[test]
fn depot_shop_restock_walks_salt_from_the_depot_to_the_market() {
    let mut sim = fixed_salt_depot();
    let run = sim
        .shop_run()
        .expect("the bay depot's store and the market shelf");
    assert_eq!(sim.s.data.rooms[run.depot].key, DEPOT);
    assert_eq!(sim.s.data.rooms[run.station].key, SHOP_ROOM);
    assert_eq!(sim.s.data.items[run.part].key, SHOP_GOOD);
    assert_eq!(
        sim.s.data.district(run.depot),
        sim.s.data.district(run.station),
        "the walk stays on the island, inside one town"
    );
    // The shelf is low before the first midnight count.
    set_units(&mut sim, run.shelf, run.part, 1);
    let store0 = SHOP_BATCH;
    set_units(&mut sim, run.cabinet, run.part, store0);
    let mut tale: Vec<Event> = vec![];
    let mut told = 0u64;
    // (minute, shelf, store), sampled every minute.
    let mut seen = vec![(0, 1, store0)];
    let mut delivered = None;
    for minute in 1..=4 * 1440 {
        sim.advance(minute);
        read_salt(&sim, run.part, &mut told, &mut tale);
        seen.push((
            minute,
            sim.stock(run.shelf, run.part),
            sim.stock(run.cabinet, run.part),
        ));
        if delivered.is_none()
            && let Some(e) = tale.iter().find(|e| e.kind == "deliver")
        {
            delivered = Some(e.time);
        }
        if delivered.is_some_and(|at| minute > at + 60) {
            break;
        }
    }
    sim.check();
    for e in &tale {
        println!(
            "  m{} {} {}/{}: {}",
            e.time, sim.s.data.people[e.actor].name, e.system, e.kind, e.detail
        );
    }
    let delivered = delivered.expect("the salt reaches the market within four days");
    let stage = |s: Supply| {
        tale.iter()
            .filter(|e| matches!(e.payload, Payload::Supply { stage, .. } if stage == s))
            .collect::<Vec<_>>()
    };
    assert_eq!(stage(Supply::Asked).len(), 1, "the market asks once");
    assert_eq!(stage(Supply::Reserved).len(), 1, "one hand sets out");
    assert_eq!(stage(Supply::Lifted).len(), 1, "the salt is lifted once");
    assert_eq!(
        stage(Supply::Delivered).len(),
        1,
        "the salt is shelved once"
    );
    assert_eq!(
        stage(Supply::Deferred).len(),
        0,
        "the walk was not given up"
    );
    // A visible, named trip: the same market hand sets out, lifts and shelves.
    let carrier = stage(Supply::Reserved)[0].actor;
    assert_eq!(
        sim.s.data.people[carrier].job, run.station,
        "the market's own hands walk it"
    );
    assert!(!sim.s.data.people[carrier].name.is_empty());
    assert_eq!(stage(Supply::Lifted)[0].actor, carrier);
    assert_eq!(
        stage(Supply::Lifted)[0].room,
        run.depot,
        "lifted at the depot"
    );
    assert_eq!(stage(Supply::Delivered)[0].actor, carrier);
    assert!(
        stage(Supply::Delivered)[0].detail.contains("4 coarse salt"),
        "the trace names what came: {}",
        stage(Supply::Delivered)[0].detail
    );
    let lifted = stage(Supply::Lifted)[0].time;
    assert!(lifted < delivered, "lifted, then walked, then shelved");
    // The depot's store changes exactly once, by one batch, at the lift.
    let falls: Vec<_> = seen
        .windows(2)
        .filter(|w| w[1].2 != w[0].2)
        .map(|w| (w[1].0, w[0].2 as i64 - w[1].2 as i64))
        .collect();
    assert_eq!(
        falls,
        vec![(lifted, SHOP_BATCH as i64)],
        "the depot's stock falls exactly once, on the lift"
    );
    // The shelf never rises before the carrier walks in, and rises by the
    // batch on that minute (residents may still buy from it the same minute).
    let rises: Vec<_> = seen
        .windows(2)
        .filter(|w| w[1].1 > w[0].1)
        .map(|w| w[1].0)
        .collect();
    assert_eq!(rises, vec![delivered], "the shelf rises only on arrival");
    let at = seen.iter().position(|s| s.0 == delivered).unwrap();
    assert!(seen[at].1 <= seen[at - 1].1 + SHOP_BATCH);
    assert_eq!(sim.s.stats.restocked, SHOP_BATCH as u64);
    let line = sim
        .s
        .orders
        .iter()
        .find(|o| o.part == run.part)
        .expect("the market's line");
    assert_eq!(
        line.filled,
        Some(delivered),
        "the line is closed on arrival"
    );
    assert_eq!((line.batch, line.carrier), (0, None), "nothing held twice");
    assert_eq!(sim.get(carrier).order, None);
}

/// A depot store with nothing in it sends nobody, and the ask says why. A hand
/// who set out before the store was emptied comes away with nothing, the shelf
/// does not move, and the log says why.
#[test]
fn depot_shop_restock_from_an_empty_depot_brings_nothing_and_says_why() {
    let mut sim = fixed_salt_depot();
    let run = sim
        .shop_run()
        .expect("the bay depot's store and the market shelf");
    set_units(&mut sim, run.shelf, run.part, 0);
    set_units(&mut sim, run.cabinet, run.part, 0);
    let mut tale: Vec<Event> = vec![];
    let mut told = 0u64;
    for minute in 1..=2 * 1440 {
        sim.advance(minute);
        read_salt(&sim, run.part, &mut told, &mut tale);
        assert_eq!(sim.stock(run.shelf, run.part), 0, "no salt from nowhere");
    }
    sim.check();
    assert_eq!(tale.len(), 1, "one ask and no walk: {tale:?}");
    assert_eq!(tale[0].kind, "ask");
    println!("  {}", tale[0].detail);
    assert!(
        tale[0].detail.contains("store is empty, so nobody is sent"),
        "the ask says why nobody walks: {}",
        tale[0].detail
    );
    // Salt comes into the store, a hand sets out, and the store is emptied
    // again (another use, out of this slice) before they arrive.
    set_units(&mut sim, run.cabinet, run.part, 3);
    let mut carrier = None;
    let start = sim.s.clock.now;
    for minute in start + 1..=start + 2 * 1440 {
        sim.advance(minute);
        read_salt(&sim, run.part, &mut told, &mut tale);
        if carrier.is_none()
            && let Some(e) = tale.iter().find(|e| e.kind == "reserve")
        {
            carrier = Some(e.actor);
            set_units(&mut sim, run.cabinet, run.part, 0);
        }
        if tale.iter().any(|e| e.kind == "defer") {
            break;
        }
        assert_eq!(sim.stock(run.shelf, run.part), 0, "no salt from nowhere");
    }
    sim.check();
    for e in &tale {
        println!(
            "  m{} {} {}/{}: {}",
            e.time, sim.s.data.people[e.actor].name, e.system, e.kind, e.detail
        );
    }
    let carrier = carrier.expect("a market hand sets out once the store has salt");
    let defer = tale
        .iter()
        .find(|e| e.kind == "defer")
        .expect("the empty depot is told");
    assert_eq!(defer.actor, carrier);
    assert!(
        defer.detail.contains("came away with nothing") && defer.detail.contains("store is empty"),
        "the trace says why nothing came: {}",
        defer.detail
    );
    assert!(
        !tale
            .iter()
            .any(|e| e.kind == "carry" || e.kind == "deliver")
    );
    assert_eq!(sim.stock(run.shelf, run.part), 0);
    assert_eq!(sim.s.stats.restocked, 0);
    let line = sim.s.orders.iter().find(|o| o.part == run.part).unwrap();
    assert_eq!(
        (line.filled, line.carrier, line.batch),
        (None, None, 0),
        "the ask stands open for a later walk, holding nothing"
    );
    assert_eq!(sim.get(carrier).order, None);
}

#[test]
fn bay_truck_delivers_the_depot_load_and_returns_empty() {
    for unavailable in [false, true] {
        let mut sim = fixed_salt_depot();
        sim.s.freight_truck_unavailable = unavailable;
        let run = sim.shop_run().unwrap();
        set_units(&mut sim, run.shelf, run.part, 0);
        let opening = sim.stock(run.cabinet, run.part);
        assert_eq!(opening, freight::TRUCK_BATCH);
        if !unavailable {
            assert!(
                sim.freight_truck().is_some(),
                "the depot and pier share a road"
            );
        }
        let mut stages = Vec::new();
        let mut delivered = false;
        let mut driver = None;
        for minute in 1..=4 * 1440 {
            sim.advance(minute);
            if let Some(truck) = sim.freight_truck()
                && let Some(stage) = truck.stage
                && stages.last() != Some(&stage)
            {
                stages.push(stage);
                let i = truck.driver.unwrap();
                assert_eq!(*driver.get_or_insert(i), i);
                assert_eq!(sim.s.data.people[i].job, run.station);
                if stage == FreightStage::Outbound {
                    assert_eq!(sim.stock(run.cabinet, run.part), 0);
                    assert_eq!(truck.units, opening);
                    assert_eq!(sim.stock(run.shelf, run.part), 0);
                    assert_eq!(
                        (sim.get(i).room, sim.get(i).target),
                        (truck.depot, truck.pier)
                    );
                    // Resume during the drive with all the same goods in the same order.
                    let (state, agents) = sim.snapshot();
                    sim = Sim::restore(state, agents).unwrap();
                    assert_eq!(sim.freight_truck().unwrap().units, opening);
                }
                if stage == FreightStage::Returning {
                    assert_eq!(truck.units, 0);
                    assert_eq!(
                        (sim.get(i).room, sim.get(i).target),
                        (truck.pier, truck.depot)
                    );
                }
            }
            if !delivered
                && sim
                    .s
                    .orders
                    .iter()
                    .any(|o| o.part == run.part && o.station == run.station && o.filled.is_some())
            {
                delivered = true;
                let expected = if unavailable { SHOP_BATCH } else { opening };
                assert_eq!(sim.s.stats.restocked, expected as u64);
                assert_eq!(sim.stock(run.cabinet, run.part) + expected, opening);
                assert!(sim.stock(run.shelf, run.part) > 0);
            }
            if delivered && sim.s.freight_trips.is_empty() {
                break;
            }
        }
        assert!(delivered, "seed 42 reaches the market shelf");
        assert!(sim.s.freight_trips.is_empty(), "truck is back at the depot");
        if unavailable {
            assert!(stages.is_empty());
        } else {
            assert_eq!(
                stages,
                [
                    FreightStage::Loading,
                    FreightStage::Outbound,
                    FreightStage::AtPier,
                    FreightStage::Returning
                ]
            );
            assert_eq!(sim.get(driver.unwrap()).room, run.depot);
        }
        sim.check();
    }
}

#[test]
pub(crate) fn missed_market_load_changes_a_shift_and_reopens_from_the_same_order() {
    let mut delayed = fixed_salt_depot();
    let run = delayed.shop_run().unwrap();
    // Both runs begin with a sold-out counter so the midnight count requests
    // the same load. The residents still choose when to collect and serve it.
    set_units(&mut delayed, run.shelf, run.part, 0);
    let (state, agents) = delayed.snapshot();
    let mut on_time = Sim::restore(state, agents).unwrap();
    delayed.s.freight_truck_unavailable = true;
    let opening = delayed.stock(run.cabinet, run.part);

    let mut saw_shift = false;
    // Read the control each minute from the start so a completed shift
    // cannot fall out of the bounded event log before the delayed shift starts.
    let mut on_time_scanned = 0;
    let mut on_time_duties = Vec::new();
    // Allow time for a missed collection, an empty shift and the next day's retry.
    for minute in 1..=10 * 1440 {
        delayed.advance(minute);
        on_time.advance(minute);
        for event in on_time
            .s
            .events
            .iter()
            .rev()
            .take_while(|event| event.id > on_time_scanned)
        {
            if event.room == run.station
                && let Payload::Duty { duty, .. } = event.payload
            {
                on_time_duties.push((event.time, duty));
            }
        }
        if let Some(last) = on_time.s.events.back() {
            on_time_scanned = last.id;
        }
        let Some(miss) = delayed.s.missed_freight.clone() else {
            continue;
        };
        let line = (miss.order - 1) as usize;
        if let Some(delivery) = miss.delivery {
            let shift = miss.shift.expect("an empty counter cost a serving shift");
            assert!(saw_shift);
            assert!(delivery.time >= miss.retry_at);
            assert!(delivery.parents.contains(&shift.id));
            assert!(delivery.parents.contains(&miss.delay.id));
            assert!(matches!(delivery.payload, Payload::Supply {
                order, part, from, to, stage: Supply::Delivered,
            } if (order, part, from, to) == (miss.order, run.part, run.depot, run.station)));
            assert_eq!(delayed.s.orders[line].filled, Some(delivery.time));
            assert_eq!(delayed.s.orders[line].batch, 0);
            assert_eq!(delayed.stock(run.shelf, run.part), SHOP_BATCH);
            assert_eq!(delayed.stock(run.cabinet, run.part), opening - SHOP_BATCH);
            assert_eq!(delayed.s.stats.restocked, SHOP_BATCH as u64);

            let filled = on_time.s.orders[line].filled.unwrap();
            assert!(
                on_time_duties.iter().any(|&(time, duty)| {
                    time >= filled && on_time.s.data.duties[duty].key == SALT_COUNTER
                }),
                "no on-time counter shift between delivery at {filled} and retry at {minute}; Market duties: {:?}",
                on_time_duties
                    .iter()
                    .map(|&(time, duty)| (time, &on_time.s.data.duties[duty].key))
                    .collect::<Vec<_>>()
            );

            assert_eq!(
                delayed
                    .s
                    .orders
                    .iter()
                    .filter(|o| o.part == run.part)
                    .count(),
                1
            );
            let miss = delayed.s.missed_freight.as_ref().unwrap();
            let pickup = miss.pickup.as_ref().expect("salt was physically collected");
            assert!(pickup.time <= delivery.time && delivery.parents.contains(&pickup.id));
            assert!(miss.serving.is_none(), "stock alone does not start a shift");

            let (state, agents) = delayed.snapshot();
            delayed = Sim::restore(state, agents).unwrap();
            for next in (minute + 1)..=minute + 2 * 1440 {
                delayed.advance(next);
                if let Some(serving) = delayed.s.missed_freight.as_ref().unwrap().serving.as_ref() {
                    assert!(serving.parents.contains(&delivery.id));
                    let worker = delayed.get(serving.actor);
                    assert_eq!((worker.room, worker.act), (run.station, Work));
                    assert_eq!(
                        delayed.s.data.duties[worker.duty.unwrap()].key,
                        SALT_COUNTER
                    );
                    delayed.check();
                    return;
                }
            }
            panic!("the restocked salt counter never resumed service");
        }

        if saw_shift || miss.shift.is_some() {
            assert_eq!(
                delayed.stock(run.shelf, run.part),
                0,
                "the counter stays empty until the retry delivers"
            );
        }
        assert!(delayed.s.orders[line].filled.is_none());
        if !saw_shift && let Some(shift) = miss.shift {
            saw_shift = true;
            assert!(shift.parents.contains(&miss.delay.id));
            assert!(matches!(shift.payload, Payload::Freight { order, to }
                if (order, to) == (miss.order, run.station)));
            let worker = delayed.get(shift.actor);
            assert_eq!(worker.act, Work);
            assert_ne!(
                delayed.s.data.duties[worker.duty.unwrap()].key,
                SALT_COUNTER
            );
            assert_eq!(delayed.stock(run.cabinet, run.part), opening);

            let normal = on_time.s.orders[line];
            assert_eq!(
                (normal.asked, normal.part, normal.depot, normal.station),
                (
                    delayed.s.orders[line].asked,
                    run.part,
                    run.depot,
                    run.station
                )
            );
            assert!(normal.filled.is_some_and(|filled| filled < shift.time));
            assert_eq!(on_time.stock(run.cabinet, run.part), 0);
            assert_eq!(on_time.s.stats.restocked, opening as u64);
            assert!(!on_time.salt_counter_empty(run.station));
            assert!(on_time.s.missed_freight.is_none());

            // The closed counter and its causal link survive a save before collection.
            let (state, agents) = delayed.snapshot();
            delayed = Sim::restore(state, agents).unwrap();
            assert_eq!(
                delayed.s.missed_freight.as_ref().unwrap().delay.id,
                miss.delay.id
            );
        }
    }
    panic!(
        "market recovery: missed {:?}, shelf {}, depot {}, orders {:?}",
        delayed.s.missed_freight,
        delayed.stock(run.shelf, run.part),
        delayed.stock(run.cabinet, run.part),
        delayed
            .s
            .orders
            .iter()
            .filter(|o| o.part == run.part)
            .collect::<Vec<_>>()
    );
}

#[test]
fn kelp_curing_draws_down_shed_salt_and_reopens_freight_demand() {
    let mut sim = Sim::new(42, VILLAGE);
    let shed = sim.shed_run().unwrap();
    let recipe = sim
        .s
        .data
        .recipes
        .iter()
        .position(|r| r.key == "dried-kelp-bay")
        .unwrap();
    let output = sim.s.data.recipes[recipe].output_item;
    let pantry = sim.s.data.recipes[recipe].output_container;
    let batch = sim.s.data.recipes[recipe].count;
    let crew: Vec<_> = sim
        .s
        .data
        .people
        .iter()
        .filter(|p| p.job == shed.station)
        .map(|p| p.id)
        .take(2)
        .collect();
    assert_eq!(crew.len(), 2);

    set_units(&mut sim, shed.shelf, shed.part, shed.low);
    sim.write_orders();
    assert!(
        sim.order_line(&shed).is_none(),
        "adequate stock needs no trip"
    );
    for (worker, left) in crew.into_iter().zip([1, 0]) {
        set_units(&mut sim, pantry, output, 0);
        assert!(sim.recipe_ready(&sim.s.data.recipes[recipe]));
        sim.craft_recipe(worker, recipe);
        assert_eq!(sim.stock(pantry, output), batch);
        assert_eq!(sim.stock(shed.shelf, shed.part), left);
        sim.write_orders();
        assert!(sim.order_line(&shed).is_some());
    }

    set_units(&mut sim, pantry, output, 0);
    assert!(!sim.recipe_ready(&sim.s.data.recipes[recipe]));
    assert_eq!(
        sim.s
            .orders
            .iter()
            .filter(|o| o.station == shed.station && o.part == shed.part)
            .count(),
        1
    );
    set_units(&mut sim, shed.shelf, shed.part, 8);
    assert!(sim.recipe_ready(&sim.s.data.recipes[recipe]));
}

fn supply_plan(to: Id) -> Plan {
    Plan {
        why: None,
        packed: None,
        errand: None,
        act: Supply,
        to,
        peer: None,
        score: 1,
        chore: None,
        visit: None,
    }
}

/// One shop's own hand takes its open order and walks into the depot.
fn arrive_for_salt(sim: &mut Sim, run: &Run) -> Id {
    let hand = sim.station_keeper(run).expect("a hand posted to the shop");
    assert!(sim.reserve_for_order(hand), "the hand is offered the order");
    stand_in(sim, hand, run.depot);
    sim.run_plan(hand, supply_plan(run.depot));
    hand
}

/// Both shops empty, both asked, and the depot store as full as it holds.
fn two_shops_short() -> (Sim, Run, Run, usize) {
    let mut sim = Sim::new(42, VILLAGE);
    bay_freight_only(&mut sim);
    let market = sim.shop_run().unwrap();
    let shed = sim
        .shed_run()
        .expect("the kelp shed keeps salt in its own bin");
    set_units(&mut sim, market.shelf, market.part, 0);
    set_units(&mut sim, shed.shelf, shed.part, 0);
    set_units(&mut sim, market.cabinet, market.part, 0);
    let store = sim.s.data.containers[market.cabinet].capacity - sim.container_load(market.cabinet);
    assert!(store >= 13, "the depot store holds {store} bags at most");
    set_units(&mut sim, market.cabinet, market.part, store);
    if let Some(fish) = sim.fish_run() {
        set_units(&mut sim, fish.shelf, fish.part, fish.low + 4);
    }
    sim.write_orders();
    let routes = sim.freight_routes();
    assert_eq!(
        routes.iter().map(|r| r.shop).collect::<Vec<_>>(),
        [market.station, shed.station]
    );
    assert!(routes.iter().all(|r| r.waiting()), "both shops wait");
    (sim, market, shed, store)
}

fn freight_events(sim: &Sim, told: &mut u64, into: &mut Vec<Event>) {
    for e in sim.s.events.iter().filter(|e| e.id > *told) {
        if e.system == "freight" || matches!(e.payload, Payload::Supply { .. }) {
            into.push(e.clone());
        }
    }
    *told = sim.s.events.iter().map(|e| e.id).max().unwrap_or(*told);
}

/// Both shops' hands reach the depot together. The shed's hand takes the
/// utility cart, which holds the shed's whole order, and the market's hand
/// takes the truck with what is left. Both drive at once on their own roads,
/// a save in the middle of both drives changes nothing, and every bag that
/// left the store is on one of the two shelves.
#[test]
fn two_shops_send_the_truck_and_the_cart_out_on_their_own_roads() {
    let (mut sim, market, shed, store) = two_shops_short();
    let routes = sim.freight_routes();
    assert_ne!(routes[0].stop, routes[1].stop, "two roads leave the depot");
    assert_eq!(
        routes[1].stop, shed.station,
        "the shed lane ends at its door"
    );
    let cutter = arrive_for_salt(&mut sim, &shed);
    let clerk = arrive_for_salt(&mut sim, &market);
    let fleet = sim.freight_fleet();
    let of = |fleet: &[FreightTruck], v: Vehicle| *fleet.iter().find(|t| t.vehicle == v).unwrap();
    let (truck, cart) = (of(&fleet, Vehicle::Truck), of(&fleet, Vehicle::Cart));
    assert_eq!(
        (cart.driver, cart.market, cart.stage, cart.units),
        (Some(cutter), shed.station, Some(FreightStage::Loading), 8)
    );
    assert_eq!(
        (truck.driver, truck.market, truck.stage, truck.units),
        (
            Some(clerk),
            market.station,
            Some(FreightStage::Loading),
            store - 8
        )
    );
    assert_eq!(
        truck.then, None,
        "the shed's order already has its own cart"
    );
    assert_eq!(sim.stock(market.cabinet, market.part), 0);
    sim.check();

    let mut tale = vec![];
    let mut told = 0;
    let mut both_out = false;
    let mut cart_home = false;
    let start = sim.s.clock.now;
    for minute in start + 1..=start + 600 {
        sim.advance(minute);
        freight_events(&sim, &mut told, &mut tale);
        let fleet = sim.freight_fleet();
        if !both_out
            && fleet
                .iter()
                .all(|t| t.stage == Some(FreightStage::Outbound))
        {
            both_out = true;
            let (truck, cart) = (of(&fleet, Vehicle::Truck), of(&fleet, Vehicle::Cart));
            assert_ne!(truck.pier, cart.pier);
            assert_eq!(
                (sim.get(cutter).room, sim.get(cutter).target),
                (shed.depot, shed.station)
            );
            let (state, agents) = sim.snapshot();
            sim = Sim::restore(state, agents).expect("both drives resume");
            let fleet = sim.freight_fleet();
            assert_eq!(of(&fleet, Vehicle::Cart).units, 8);
            assert_eq!(of(&fleet, Vehicle::Truck).units, store - 8);
        }
        if both_out && !cart_home && of(&fleet, Vehicle::Cart).stage.is_none() {
            assert_eq!(
                sim.get(cutter).room,
                shed.depot,
                "the driver brings the cart to the depot before handing it back"
            );
            cart_home = true;
        }
        if sim.s.freight_trips.is_empty()
            && sim
                .s
                .orders
                .iter()
                .filter(|o| o.part == market.part)
                .all(|o| o.filled.is_some())
        {
            break;
        }
    }
    for e in &tale {
        println!(
            "  m{} {} {}/{}: {}",
            e.time, sim.s.data.people[e.actor].name, e.system, e.kind, e.detail
        );
    }
    assert!(both_out, "the truck and the cart are on the road at once");
    assert!(sim.s.freight_trips.is_empty(), "both vehicles are home");
    assert!(
        sim.s
            .orders
            .iter()
            .filter(|o| o.part == market.part)
            .all(|o| o.filled.is_some() && o.batch == 0)
    );
    assert_eq!(
        sim.stock(shed.shelf, shed.part),
        8,
        "the cart's 8 bags are in the bin"
    );
    assert_eq!(sim.stock(market.cabinet, market.part), 0);
    assert_eq!(
        sim.s.stats.restocked, store as u64,
        "no bag lost or doubled"
    );
    let delivered = |who: Id| {
        tale.iter()
            .find(|e| e.actor == who && e.kind == "deliver")
            .unwrap_or_else(|| panic!("{who} delivers"))
            .detail
            .clone()
    };
    assert!(delivered(cutter).contains("utility cart"));
    assert!(delivered(clerk).contains("depot truck"));
    assert!(cart_home, "the cart returned to the depot");
    sim.check();
}

/// Only the market's hand comes. The truck takes the market's whole order and
/// still has room, so the shed's waiting bags ride along: the truck serves the
/// market, comes back by the depot and drives on up the shed lane. The shed's
/// own hands are not sent while its bags are aboard, and a save on either
/// side of the depot keeps the shed's load with the truck.
#[test]
fn a_truck_with_room_takes_the_waiting_shed_order_on_by_the_depot() {
    let (mut sim, market, shed, store) = two_shops_short();
    let clerk = arrive_for_salt(&mut sim, &market);
    let truck = sim.freight_truck().unwrap();
    let spare = store - freight::TRUCK_BATCH;
    assert_eq!(
        (truck.driver, truck.market, truck.units),
        (Some(clerk), market.station, freight::TRUCK_BATCH)
    );
    let aboard = truck.then.expect("the shed's bags ride along");
    assert_eq!((aboard.shop, aboard.units), (shed.station, spare.min(8)));
    let routes = sim.freight_routes();
    assert_eq!(routes[0].serving, Some(Vehicle::Truck));
    assert_eq!(
        (routes[1].serving, routes[1].next),
        (None, Some(Vehicle::Truck))
    );
    assert!(routes[1].waiting(), "the shed still waits for its turn");
    assert!(
        sim.order_offer(sim.station_keeper(&shed).unwrap())
            .is_none(),
        "nobody walks for bags already on the truck"
    );
    sim.check();

    let mut tale = vec![];
    let mut told = 0;
    let (mut back_with_load, mut on_to_shed) = (false, false);
    let start = sim.s.clock.now;
    for minute in start + 1..=start + 600 {
        sim.advance(minute);
        freight_events(&sim, &mut told, &mut tale);
        let Some(truck) = sim.freight_truck() else {
            break;
        };
        if !back_with_load
            && truck.stage == Some(FreightStage::Returning)
            && truck.market == market.station
        {
            back_with_load = true;
            assert!(
                sim.stock(market.shelf, market.part) > 0,
                "the market was served first"
            );
            let (state, agents) = sim.snapshot();
            sim = Sim::restore(state, agents).expect("returning with the shed's bags");
            assert_eq!(
                sim.freight_truck().unwrap().then.map(|d| d.units),
                Some(aboard.units)
            );
        }
        if !on_to_shed
            && truck.stage == Some(FreightStage::Outbound)
            && truck.market == shed.station
        {
            on_to_shed = true;
            assert_eq!(truck.driver, Some(clerk), "the same driver goes on");
            assert_eq!(truck.units, aboard.units);
            assert_eq!(
                sim.stock(shed.shelf, shed.part),
                0,
                "nothing in the bin before the truck"
            );
            let (state, agents) = sim.snapshot();
            sim = Sim::restore(state, agents).expect("driving on to the shed");
            assert_eq!(sim.freight_truck().unwrap().units, aboard.units);
        }
        if on_to_shed && sim.s.freight_trips.is_empty() {
            break;
        }
    }
    for e in &tale {
        println!(
            "  m{} {} {}/{}: {}",
            e.time, sim.s.data.people[e.actor].name, e.system, e.kind, e.detail
        );
    }
    assert!(
        back_with_load && on_to_shed,
        "the truck detoured by the depot to the shed"
    );
    assert!(tale.iter().any(|e| e.kind == "shared"));
    assert!(tale.iter().any(|e| e.kind == "detour"));
    assert_eq!(sim.stock(shed.shelf, shed.part), aboard.units);
    assert!(
        sim.s
            .orders
            .iter()
            .filter(|o| o.part == market.part)
            .all(|o| o.filled.is_some() && o.batch == 0)
    );
    assert_eq!(
        sim.s.stats.restocked, store as u64,
        "every bag reached a shelf"
    );
    let shed_delivery = tale
        .iter()
        .find(|e| {
            e.kind == "deliver"
                && matches!(e.payload, Payload::Supply { to, .. } if to == shed.station)
        })
        .expect("the shed's bags are delivered");
    assert_eq!(shed_delivery.actor, clerk);
    assert!(sim.s.freight_trips.is_empty());
    sim.check();
}

#[test]
fn freight_preview_reaches_both_legs_of_the_shared_load() {
    let mut sim = Sim::freight_routes_scene(42);
    let mut saw_waiting = false;
    let mut returning_with_load = false;
    for minute in 1..=2 * 1440 {
        sim.advance(minute);
        let truck = sim.freight_truck().unwrap();
        if truck.stage == Some(FreightStage::Outbound) && truck.then.is_some() {
            saw_waiting |= sim.freight_routes().iter().any(FreightRoute::waiting);
        }
        if truck.stage == Some(FreightStage::Returning) && truck.then.is_some() {
            returning_with_load = true;
        }
        if returning_with_load
            && truck.stage == Some(FreightStage::Outbound)
            && truck.pier == truck.market
        {
            assert!(saw_waiting, "the first drive shows the other shop waiting");
            assert!(truck.units > 0, "the truck reaches the shed road loaded");
            return;
        }
    }
    panic!("the preview never reached the loaded truck on the shed road");
}

/// The same Market order survives a roadside stop and a save while its
/// responder is walking. The healthy branch fills the order without a story.
#[test]
fn worn_depot_truck_keeps_its_load_until_roadside_repair() {
    let (mut sim, market, shed, _) = two_shops_short();
    let cutter = arrive_for_salt(&mut sim, &shed);
    let clerk = arrive_for_salt(&mut sim, &market);
    let helper = sim
        .active_residents()
        .map(|p| p.id)
        .find(|&i| i != clerk && i != cutter && sim.s.data.people[i].machine.is_none())
        .unwrap();
    crate::tests::relocate(&mut sim, helper, market.depot);
    let end = sim.get(helper).end;
    sim.s.clock.queue.remove(&(end, helper));
    sim.start(helper, Rest, market.depot, 120);

    let truck = sim.freight_truck().unwrap();
    let order = truck.order.unwrap();
    let units = truck.units;
    let (state, agents) = sim.snapshot();
    let mut healthy = Sim::restore(state, agents).unwrap();
    sim.s.truck_wear = Some(48);
    let mut events = Vec::new();
    let mut told = 0;
    let mut restored = false;
    let start = sim.s.clock.now;
    for minute in start + 1..=start + 180 {
        healthy.advance(minute);
        sim.advance(minute);
        freight_events(&sim, &mut told, &mut events);
        let truck = sim.freight_truck().unwrap();
        if !restored && truck.stage == Some(FreightStage::Stalled) {
            assert_eq!(
                (truck.order, truck.driver, truck.units),
                (Some(order), Some(clerk), units)
            );
            assert!(
                sim.freight_routes()
                    .iter()
                    .any(|r| r.order == Some(order) && r.waiting())
            );
            assert_eq!(sim.stock(market.shelf, market.part), 0);
            let (state, agents) = sim.snapshot();
            sim = Sim::restore(state, agents).expect("restore roadside stop");
            restored = true;
        }
        if events.iter().any(|e| matches!(e.payload, Payload::Supply { order: n, stage: Supply::Delivered, .. } if n == order))
            && healthy.s.orders[order as usize - 1].filled.is_some()
        {
            break;
        }
    }
    assert!(restored);
    let outcome = sim.s.roadside_outcome.as_ref().expect("pinned delivery");
    assert!(matches!(outcome.payload, Payload::Supply {
        order: n, stage: Supply::Delivered, ..
    } if n == order));
    let recovery = events
        .iter()
        .find(|e| e.kind == "roadside recovery")
        .unwrap();
    assert!(outcome.parents.contains(&recovery.id));
    let (state, agents) = sim.snapshot();
    let resumed = Sim::restore(state, agents).unwrap();
    assert_eq!(resumed.s.roadside_outcome.as_ref().unwrap().id, outcome.id);
    assert!(healthy.s.roadside_outcome.is_none());
    for kind in ["breakdown", "roadside help", "roadside recovery"] {
        let event = events.iter().find(|e| e.kind == kind).expect(kind);
        println!(
            "m{} {} {}",
            event.time, sim.s.data.people[event.actor].name, event.detail
        );
    }
    assert!(sim.s.orders[order as usize - 1].filled.is_some());
    assert!(healthy.s.orders[order as usize - 1].filled.is_some());
    assert!(!healthy.s.events.iter().any(|e| e.kind == "breakdown"));
}

/// One iced lot of the market's smoked fish leaves the depot on the truck.
/// When the worn truck stalls, a free hand at the depot drives the utility
/// cart out, the driver and that hand lift the same crates across, and the
/// cart puts them in the market pantry. When help could only come after the
/// ice runs out, nothing is rescued: the lot is written off on the road and
/// the order stays open. Saves taken mid-transfer resume with the same crates,
/// and a healthy truck delivers the same lot with no roadside story.
#[test]
fn a_stalled_fish_lot_goes_on_by_cart_or_spoils_on_the_road() {
    for late in [false, true] {
        let mut sim = Sim::new(42, VILLAGE);
        // Count what leaves the depot: it makes no more fish during the test.
        sim.s
            .data
            .recipes
            .iter_mut()
            .find(|recipe| recipe.key == "smoked-fish-bay")
            .expect("the depot smokes the market's fish")
            .stock_limit = Some(0);
        let fish = sim
            .fish_run()
            .expect("the market's fish comes from the depot");
        assert!(sim.perishable(fish.part));
        set_units(&mut sim, fish.shelf, fish.part, 0);
        set_units(&mut sim, fish.cabinet, fish.part, 8);
        sim.write_order(fish);
        let clerk = arrive_for_salt(&mut sim, &fish);
        let helper = sim
            .active_residents()
            .map(|p| p.id)
            .find(|&i| i != clerk && sim.s.data.people[i].machine.is_none())
            .unwrap();
        crate::tests::relocate(&mut sim, helper, fish.depot);
        let end = sim.get(helper).end;
        sim.s.clock.queue.remove(&(end, helper));
        sim.start(helper, Rest, fish.depot, 240);

        let truck = sim.freight_truck().expect("the iced lot takes the truck");
        let order = truck.order.unwrap();
        let k = order as usize - 1;
        assert_eq!((truck.units, truck.cargo), (8, "crates of smoked fish"));
        assert_eq!(sim.stock(fish.cabinet, fish.part), 0);
        let spoils = sim.s.orders[k].spoils.expect("the lot has an ice deadline");
        assert_eq!(spoils, sim.s.clock.now + FRESH_MINUTES);
        let (state, agents) = sim.snapshot();
        let mut healthy = Sim::restore(state, agents).unwrap();
        healthy.s.truck_wear = Some(0);
        sim.s.truck_wear = Some(48);
        if late {
            // The ice is all but gone: no help can reach the road in time.
            sim.s.orders[k].spoils = Some(sim.s.clock.now + 2);
        }
        let mut events = Vec::new();
        let mut told = 0;
        let mut saves = 0;
        let start = sim.s.clock.now;
        for minute in start + 1..=start + 300 {
            healthy.advance(minute);
            sim.advance(minute);
            freight_events(&sim, &mut told, &mut events);
            let line = sim.s.orders[k];
            // The same crates are always in exactly one place.
            let aboard = line.batch;
            let shelved = if line.filled.is_some() { 8 } else { 0 };
            let lost = if events.iter().any(|e| e.kind == "spoiled") {
                8
            } else {
                0
            };
            assert_eq!(sim.stock(fish.cabinet, fish.part), 0);
            assert_eq!(aboard + shelved + lost, 8, "minute {minute}");
            let at = |kind: &str| events.iter().any(|e| e.kind == kind);
            if saves == 0 && (at("roadside transfer") || at("spoiled")) {
                let (state, agents) = sim.snapshot();
                sim = Sim::restore(state, agents).expect("restore during the transfer");
                saves += 1;
            }
            if saves == 1 && at("transfer") {
                let cart = sim
                    .freight_fleet()
                    .into_iter()
                    .find(|t| t.vehicle == Vehicle::Cart)
                    .unwrap();
                assert_eq!((cart.order, cart.units), (Some(order), 8));
                let stranded = sim.freight_truck().unwrap();
                assert_eq!(
                    (stranded.stage, stranded.units),
                    (Some(FreightStage::Stalled), 0)
                );
                let (state, agents) = sim.snapshot();
                sim = Sim::restore(state, agents).expect("restore after the handoff");
                saves += 1;
            }
            if sim.s.road_recovery.is_none() && (line.filled.is_some() || at("spoiled")) {
                break;
            }
        }
        for event in &events {
            println!(
                "late={late} m{} {} {}: {}",
                event.time, sim.s.data.people[event.actor].name, event.kind, event.detail
            );
        }
        let kinds: Vec<&str> = events.iter().map(|e| e.kind.as_str()).collect();
        assert!(kinds.contains(&"breakdown"));
        assert!(
            kinds.contains(&"truck recovered"),
            "the empty truck comes back"
        );
        assert!(sim.s.road_recovery.is_none());
        let line = sim.s.orders[k];
        if late {
            assert!(!kinds.contains(&"roadside transfer"));
            assert!(!kinds.contains(&"transfer"));
            assert!(line.filled.is_none() && line.carrier.is_none());
            assert_eq!((line.batch, line.spoils), (0, None));
            assert_eq!(
                sim.stock(fish.shelf, fish.part),
                0,
                "the market stays short"
            );
            let outcome = sim.s.roadside_outcome.as_ref().unwrap();
            assert_eq!(outcome.kind, "spoiled");
        } else {
            let response = events
                .iter()
                .find(|e| e.kind == "roadside response")
                .unwrap();
            let handoff = events.iter().find(|e| e.kind == "transfer").unwrap();
            assert_eq!(handoff.actor, response.actor);
            assert_ne!(handoff.actor, clerk);
            assert!(line.filled.is_some());
            let delivery = events
                .iter()
                .find(|e| matches!(e.payload, Payload::Supply { order: n, stage: Supply::Delivered, .. } if n == order))
                .unwrap();
            assert_eq!(delivery.actor, handoff.actor);
            assert!(delivery.parents.contains(&handoff.id));
            assert!(delivery.detail.contains("8 crates of smoked fish"));
            assert_eq!(saves, 2);
        }
        assert!(
            healthy.s.orders[k].filled.is_some(),
            "a healthy truck delivers"
        );
        assert!(
            !healthy
                .s
                .events
                .iter()
                .any(|e| e.kind == "breakdown" || e.kind == "transfer")
        );
        sim.check();
    }
}

#[test]
fn default_island_roadside_recovery() {
    let seed = 26;
    let mut sim = Sim::new(seed, ISLAND);
    let salt = sim.shop_run().unwrap();
    let fish = sim.fish_run().unwrap();
    // Seed 26's truck starts at the end of its service interval, so its
    // first loaded leg stalls. Natural salt sales drift with every change to
    // the shoppers' day: after the shared ATVs and the Tern move, the Market
    // sold out only at the fourth midnight count, the last minute of the
    // test. Start with the shelf empty so the first count asks for salt and
    // the four days are spent on the breakdown, the help and the delivery.
    set_units(&mut sim, salt.shelf, salt.part, 0);
    let mut events = Vec::new();
    let mut told = 0;
    let mut control = None;
    let days = 4;
    for minute in 1..=days * 1440 {
        sim.advance(minute);
        freight_events(&sim, &mut told, &mut events);
        // The control needs the departure that will actually stall. An
        // earlier load can finish and add the last unit of wear.
        if control.is_none() && sim.next_truck_stall() != Minute::MAX {
            let truck = sim.freight_truck().expect("a truck is about to stall");
            let (state, agents) = sim.snapshot();
            let mut healthy = Sim::restore(state, agents).unwrap();
            healthy.s.truck_wear = Some(0);
            control = Some((truck.order.unwrap(), healthy));
        }
        let Some(Payload::Freight { order, to }) = events
            .iter()
            .find(|e| e.kind == "breakdown")
            .map(|e| &e.payload)
        else {
            continue;
        };
        let belongs = |event: &Event| {
            matches!(event.payload,
            Payload::Freight { order: n, .. } | Payload::Supply { order: n, .. } if n == *order)
        };
        if !events
            .iter()
            .filter(|e| belongs(e))
            .any(|e| e.kind == "deliver")
        {
            continue;
        }
        println!(
            "seed {seed}, order {order}, destination {}",
            sim.s.data.rooms[*to].name
        );
        for event in events.iter().filter(|e| belongs(e)) {
            println!(
                "m{} {} {}: {}",
                event.time, sim.s.data.people[event.actor].name, event.kind, event.detail
            );
        }
        assert!(
            events
                .iter()
                .filter(|e| belongs(e))
                .any(|e| e.kind == "roadside help")
        );
        let (control_order, mut healthy) = control.expect("control begins on the same loaded leg");
        assert_eq!(control_order, *order);
        let mut control_tale = Vec::new();
        let mut control_told = 0;
        let start = healthy.s.clock.now;
        for at in start + 1..=minute {
            healthy.advance(at);
            freight_events(&healthy, &mut control_told, &mut control_tale);
        }
        assert!(!control_tale.iter().any(|e| e.kind == "breakdown"));
        let delivery = control_tale
            .iter()
            .filter(|e| belongs(e))
            .find(|e| e.kind == "deliver")
            .expect("healthy truck delivers the same order");
        println!("healthy control m{}: {}", delivery.time, delivery.detail);
        return;
    }
    let trace: Vec<_> = events
        .iter()
        .filter(|e| {
            e.system == "freight"
                || matches!(e.payload, Payload::Supply { part, .. }
                    if part == salt.part || part == fish.part)
        })
        .map(|e| (e.time, e.kind.as_str(), e.detail.as_str()))
        .collect();
    panic!(
        "Expected a recovered default-island truck within {days} days. Depot salt: {}, \
         market salt: {}, depot fish: {}, market fish: {}. Freight events: {trace:?}",
        sim.stock(salt.cabinet, salt.part),
        sim.stock(salt.shelf, salt.part),
        sim.stock(fish.cabinet, fish.part),
        sim.stock(fish.shelf, fish.part),
    );
}

#[test]
fn market_salt_load_changes_sill_house_supper() {
    for missed in [false, true] {
        let mut sim = Sim::new(42, VILLAGE);
        let run = sim.shop_run().unwrap();
        let opening = sim.stock(run.cabinet, run.part);
        set_units(&mut sim, run.shelf, run.part, 0);
        sim.s.freight_truck_unavailable = missed;
        sim.write_orders();
        let order = sim.order_line(&run).unwrap().0;
        let clerk = arrive_for_salt(&mut sim, &run);
        if missed {
            assert_eq!(sim.s.missed_freight.as_ref().unwrap().order, order.number());
            assert_eq!(sim.stock(run.cabinet, run.part), opening);
        } else {
            let aboard = sim.s.orders[order.0].batch;
            assert_eq!(aboard + sim.stock(run.cabinet, run.part), opening);
            assert!(aboard > SHOP_BATCH);
            let start = sim.s.clock.now;
            for minute in start + 1..=start + 180 {
                sim.advance(minute);
                if sim.s.orders[order.0].filled.is_some() {
                    break;
                }
            }
            assert!(
                sim.s.orders[order.0].filled.is_some(),
                "truck driven by {clerk} arrives"
            );
            assert_eq!(sim.s.orders[order.0].batch, 0);
            assert_eq!(sim.stock(run.shelf, run.part), aboard);
        }

        let i = sim
            .s
            .data
            .people
            .iter()
            .position(|p| p.name == "Nessa Sill")
            .unwrap();
        let home = sim.s.data.people[i].home;
        let recipe = |sim: &Sim, key| sim.s.data.chores.iter().position(|c| c.key == key).unwrap();
        let shop = recipe(&sim, "buy-groceries");
        let store = recipe(&sim, "put-away-shopping");
        let pottage = recipe(&sim, "cook-kelp-pottage");
        let porridge = recipe(&sim, "cook-fish-porridge");
        for bin in [sim.larder(home), sim.cupboard(home)].into_iter().flatten() {
            for stock in &mut sim.s.container_inventory[bin] {
                stock.count = 0;
            }
        }
        for key in ["smoked-fish", "rye-flour", "dried-kelp", "stove-wood"] {
            let item = sim.s.data.item_id(key).unwrap();
            assert_eq!(sim.stow_stores(home, item, 1), 0);
        }
        // Isolate the consumer step at supper time following the freight replay.
        sim.s.clock.now = if missed { 17 * 60 } else { 5 * 1440 + 17 * 60 };
        sim.edit(i).money = 100;
        sim.edit(i).hunger = 100;
        sim.edit(i).fatigue = 100;
        let run_chore = |sim: &mut Sim, at, chore| {
            sim.begin_chore(
                i,
                Plan {
                    act: Personal,
                    chore: Some(chore),
                    ..supply_plan(at)
                },
            );
            sim.progress_chore(i, chore, 60);
        };
        stand_in(&mut sim, i, run.station);
        let shelf = sim.stock(run.shelf, run.part);
        run_chore(&mut sim, run.station, shop);
        let sold = usize::from(!missed);
        assert_eq!(sim.stock(run.shelf, run.part) + sold, shelf);
        assert_eq!(sim.carried_count(i, run.part), sold);
        stand_in(&mut sim, i, home);
        if sold > 0 {
            run_chore(&mut sim, home, store);
        }
        assert_eq!(sim.stores_of(home, run.part), sold);
        let expected = if missed { porridge } else { pottage };
        assert_eq!(
            sim.chore_offers(i)
                .into_iter()
                .find(|offer| sim.s.data.chores[offer.chore].kind == "cook")
                .map(|offer| offer.chore),
            Some(expected)
        );
        run_chore(&mut sim, home, expected);
        assert_eq!(sim.stores_of(home, run.part), 0);
        let dish = sim.s.data.chores[expected].produces[0].item_id;
        assert_eq!(sim.stores_of(home, dish), 3);
        if missed {
            let supper = sim
                .s
                .missed_freight
                .as_ref()
                .unwrap()
                .supper
                .as_ref()
                .unwrap();
            assert_eq!(supper.actor, i);
            assert_eq!(supper.kind, "supper cooked");
        }
    }
}

/// The Preview scene `--freight-supper`, left to run on its own clock: the
/// same Market salt order either reaches the shelf or misses, and Nessa's
/// afternoon shop and Sill House supper follow from that alone. Nothing here
/// moves her or picks her dish; the test only watches.
#[test]
fn freight_supper_scene_runs_each_arm_to_its_own_dish() {
    for missed in [false, true] {
        let mut sim = Sim::freight_supper_scene(42, missed);
        let run = sim.shop_run().unwrap();
        let data = &sim.s.data;
        let nessa = data
            .people
            .iter()
            .position(|p| p.name == "Nessa Sill")
            .unwrap();
        let home = data.people[nessa].home;
        let dish = |key| {
            let chore = data.chores.iter().find(|c| c.key == key).unwrap();
            chore.produces[0].item_id
        };
        let (pottage, porridge) = (dish("cook-kelp-pottage"), dish("cook-fish-porridge"));
        let order = sim.order_line(&run).map(|(id, _)| id.0).unwrap();
        let start = sim.s.clock.now;
        let mut bought = false;
        let mut left_market = None;
        let mut home_at = None;
        let mut cooked = None;
        let mut timeline = Vec::new();
        let mut last_room = sim.get(nessa).room;
        for minute in start + 1..=start + 10 * 60 {
            sim.advance(minute);
            bought |= sim.s.events.iter().any(|e| {
                e.actor == nessa
                    && matches!(e.payload, Payload::Trade { buyer, item, .. }
                        if buyer == nessa && item == run.part)
            });
            let room = sim.get(nessa).room;
            if room != last_room {
                timeline.push(format!("m{minute} {}", sim.s.data.rooms[room].key));
                if last_room == run.station {
                    left_market.get_or_insert(minute);
                }
                last_room = room;
            }
            if left_market.is_some() && room == home {
                home_at.get_or_insert(minute);
            }
            if cooked.is_none() {
                cooked = [pottage, porridge]
                    .into_iter()
                    .find(|&d| sim.stores_of(home, d) > 0)
                    .map(|d| (minute, d));
            }
            if cooked.is_some() {
                break;
            }
        }
        let filled = sim.s.orders[order].filled.is_some();
        let shelf = sim.stock(run.shelf, run.part);
        let story = format!(
            "missed={missed} filled={filled} shelf={shelf} bought={bought} left={left_market:?} \
             home={home_at:?} cooked={cooked:?} miss={:?} rooms={timeline:?}",
            sim.s.missed_freight.as_ref().map(|m| (
                m.shift.is_some(),
                m.delivery.is_some(),
                m.supper.as_ref().map(|e| e.kind.clone())
            )),
        );
        assert!(left_market.is_some() && home_at.is_some(), "{story}");
        if missed {
            assert!(!filled && !bought, "{story}");
            assert_eq!(cooked.map(|c| c.1), Some(porridge), "{story}");
            let miss = sim.s.missed_freight.as_ref().unwrap();
            assert_eq!(
                miss.supper.as_ref().map(|e| (e.actor, e.kind.as_str())),
                Some((nessa, "supper cooked")),
                "{story}"
            );
        } else {
            assert!(filled && bought, "{story}");
            assert_eq!(cooked.map(|c| c.1), Some(pottage), "{story}");
        }
    }
}

#[test]
fn island_store_freight_keeps_its_tag_when_the_ferry_cannot_load() {
    let mut sim = Sim::new(42, ISLAND);
    let run = sim.island_store_run().unwrap();
    let ferry = crate::tests::room(&sim.s.data, "kitt-ferry");
    let berth = crate::tests::room(&sim.s.data, "bay-isle-pier");
    let mut control = None;
    for minute in (1..=7 * 1440).step_by(2) {
        sim.advance(minute);
        if let Some(truck) = sim.freight_fleet().into_iter().find(|truck| {
            truck.market == run.station && truck.stage == Some(FreightStage::Outbound)
        }) {
            let (state, agents) = sim.snapshot();
            let mut held = Sim::restore(state, agents).unwrap();
            held.s.data.rooms[ferry].ferry.as_mut().unwrap().capacity = 0;
            control = Some((held, truck.order.unwrap(), truck.units, minute));
            break;
        }
    }
    let (mut held, tag, units, departure) = control.expect("ordinary work sends a loaded vehicle");
    let order = tag as usize - 1;
    let mut boarded = false;
    let mut waiting = false;
    for minute in departure + 1..=departure + 1440 {
        sim.advance(minute);
        held.advance(minute);
        boarded |= sim.s.events.iter().any(|e| {
            e.kind == "ferry-boarding"
                && matches!(e.payload, Payload::Freight { order, .. } if order == tag)
        });
        if let Some(carrier) = held.s.orders[order].carrier
            && held.get(carrier).room == berth
            && held.get(carrier).act == Wait
        {
            waiting = true;
            assert_eq!(held.s.orders[order].batch, units);
            assert_eq!(held.stock(run.shelf, run.part), 0);
        }
        if boarded && waiting && sim.s.orders[order].filled.is_some() {
            break;
        }
    }
    assert!(boarded && waiting);
    assert!(sim.s.orders[order].filled.is_some());
    assert!(held.s.orders[order].filled.is_none());
}

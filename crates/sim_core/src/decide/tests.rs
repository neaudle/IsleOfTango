use super::*;

#[test]
fn shift_window_follows_hours() {
    let mut sim = Sim::new(42, VILLAGE);
    let resident = |name: &str| {
        sim.s
            .data
            .people
            .iter()
            .position(|p| p.name == name)
            .unwrap()
    };
    let keeper = resident("Ned Crane");
    let plain = resident("Bo Vale");
    let baker = resident("Hal Rice");
    assert_eq!(sim.s.data.people[plain].hours, [0; 3]);

    sim.s.clock.now = 2 * 60;
    assert!(sim.context(keeper).work > 0);
    assert_eq!(sim.workday(plain), (480, 480));
    assert!(!sim.on_shift(plain));
    sim.s.clock.now = 269;
    assert!(!sim.on_shift(baker));
    sim.s.clock.now = 270;
    assert!(sim.on_shift(baker));

    sim.s.clock.now = 10 * 60;
    assert!(sim.context(keeper).work <= 0);
    assert!(sim.context(plain).work > 0);
    sim.s.clock.now = 16 * 60;
    assert!(!sim.on_shift(plain));
    for day in [5, 6] {
        sim.s.clock.now = day * 1440 + 10 * 60;
        assert!(!sim.context(plain).workday);
        assert!(!sim.on_shift(plain));
        assert_eq!(sim.workday(plain), (540, 180));
    }
}

/// A resident due for bed, standing in the town's gathering room, whose
/// home has just been closed to them: bed at home is the best option and
/// has no permitted route. The decision takes the next best option it can
/// reach, sinks the closed home below everything, and says so.
#[test]
fn an_unroutable_best_option_gives_way_to_the_next_best_reachable_one() {
    let mut sim = Sim::new(42, VILLAGE);
    // Ten at night: past the hours a pastime may outbid bed.
    sim.advance(22 * 60);
    let home = sim.s.data.people[0].home;
    let gather = sim.s.data.index.towns[sim.s.data.district(home)].gather;
    assert_ne!(home, gather);
    crate::tests::relocate(&mut sim, 0, gather);
    {
        let a = sim.edit(0);
        a.plan = None;
        a.workshop_task = None;
        a.hunger = 0;
        a.fatigue = 1100;
    }
    sim.s.data.rooms[home].restricted = Some(true);
    assert!(sim.s.data.route_for(0, gather, home).is_none());
    // Without the check, the closed home is the pick: the failure this fixes.
    sim.skip_unroutable = false;
    let blind = sim.choose(0).0;
    assert_eq!(blind.to, home, "bed at home is the best-scoring option");
    sim.skip_unroutable = true;
    let (plan, _, weighed, _) = sim.choose(0);
    assert_ne!(plan.to, home);
    assert!(plan.to == gather || sim.s.data.route_for(0, gather, plan.to).is_some());
    // It is the best of what is left: first among the options weighed.
    assert_eq!((weighed[0].act, weighed[0].to), (plan.act, plan.to));
    let why = plan.why.as_ref().unwrap().explain();
    let name = &sim.s.data.rooms[home].name;
    assert!(
        why.contains("unroutable: passed over") && why.contains(name.as_str()),
        "{why}"
    );
    // Sim::why reads the taken option back with the skip named.
    sim.edit(0).weighed = weighed;
    assert!(sim.why(0).unwrap().contains("unroutable"));
    // The passed-over option keeps its own account of why it lost, and
    // sinks below the option taken instead.
    let option = |act, to, score| Plan {
        why: Some(Reason::default()),
        packed: None,
        errand: None,
        chore: None,
        visit: None,
        act,
        to,
        peer: None,
        score,
    };
    let mut options = [option(Sleep, home, 300), option(Personal, gather, 50)];
    assert_eq!(sim.pass_over_unroutable(0, &mut options, 0), 1);
    assert!(options[0].score < options[1].score);
    let lost = options[0].why.as_ref().unwrap();
    assert!(
        lost.factors.iter().any(|f| f.0 == UNROUTABLE && f.1 < 0),
        "{lost:?}"
    );
    assert!(
        options[1]
            .why
            .as_ref()
            .unwrap()
            .explain()
            .contains("passed over sleep at")
    );
}

/// Diagnosis of "no permitted route", the island's most common failure:
/// the seed-42 village for two days, each failure traced back to the
/// decision that sent the resident (the `utility/choose` event logged at
/// the same minute) and keyed by provider, act, destination and the
/// destination's entry rule; a failure with no decision that minute came
/// from a standing order (a workshop job or a queued step).
///
/// What the code shows: the `stormwatch` provider, on the day before a
/// storm or during a cold snap, sends a third of the able residents to
/// look in on an old, young or ill neighbour by walking to that
/// neighbour's home. Homes are private to their household
/// (`Entry::Household`), so that walk never had a permitted route, and
/// the resident retried it after each failure pause for as long as it
/// stayed their best option. Stormwatch now aims at the doorstep (the
/// home's parent room), as lending does. Any other provider that offers
/// a place the resident cannot reach is passed over by `choose`.
///
/// The run prints its breakdown (`-- --nocapture`) for both runs. The
/// counts were not recorded here: this change was written without being
/// able to run the suite, so the assertion compares the two runs, not
/// fixed numbers.
#[test]
fn unroutable_failures_on_seed_42_fall_by_nine_tenths() {
    use std::collections::BTreeMap;
    let run = |skip: bool| {
        let mut sim = Sim::new(42, VILLAGE);
        sim.skip_unroutable = skip;
        let mut seen = 0;
        let mut last: Vec<Option<(Minute, Plan)>> = vec![None; sim.agents.len()];
        let mut causes: BTreeMap<String, usize> = BTreeMap::new();
        let mut failures = 0;
        for step in 1..=2 * 48 {
            sim.advance(step * 30);
            let d = &sim.s.data;
            let fresh: Vec<_> = sim.s.events.iter().filter(|e| e.id > seen).collect();
            if let Some(e) = fresh.first() {
                assert_eq!(e.id, seen + 1, "events fell out of the log unread");
            }
            for e in fresh {
                match (e.system.as_str(), e.kind.as_str(), &e.payload) {
                    ("utility", "choose", Payload::Decision(plan)) => {
                        last[e.actor] = Some((e.time, plan.clone()));
                    }
                    ("activity", "failed", _) if e.detail == "no permitted route" => {
                        failures += 1;
                        let from = if d.can_enter(e.actor, e.room) {
                            ""
                        } else {
                            ", from a room they may not enter"
                        };
                        let key = match &last[e.actor] {
                            Some((t, plan)) if *t == e.time => format!(
                                "{} {:?} -> {} ({:?}){from}",
                                plan.why.as_ref().map_or("?", |w| w.provider.as_str()),
                                plan.act,
                                d.rooms[plan.to].key,
                                d.rooms[plan.to].rule()
                            ),
                            _ => format!("standing order{from}"),
                        };
                        *causes.entry(key).or_default() += 1;
                    }
                    _ => {}
                }
            }
            seen = sim.s.stats.events;
        }
        (failures, causes)
    };
    let (before, without) = run(false);
    let (after, with) = run(true);
    println!("without the fallback: {before} 'no permitted route' failures");
    for (k, n) in &without {
        println!("  {n:5}  {k}");
    }
    println!("with the fallback: {after}");
    for (k, n) in &with {
        println!("  {n:5}  {k}");
    }
    assert!(
        before > 0,
        "the diagnosis found nothing to fix: {without:?}"
    );
    assert!(
        after * 10 <= before,
        "{before} failures fell only to {after}; left: {with:?}"
    );
}
#[test]
fn every_option_explains_itself_and_an_intention_is_carried_on_or_dropped() {
    let mut sim = Sim::new(42, VILLAGE);
    sim.advance(9 * 60);
    // Someone weighing the shift afresh: a resident already walking a
    // queued step towards it carries a standing order, not a choice.
    let i = (0..sim.agents.len())
        .find(|&i| sim.get(i).plan.is_none() && sim.choose(i).0.act == Work)
        .expect("someone works at nine");
    let (plan, _, weighed, _) = sim.choose(i);
    let why = plan.why.clone().unwrap();
    assert_eq!((why.provider.as_str(), why.need), ("work", Need::Purpose));
    assert!(weighed.iter().all(|o| o.why.is_some()));
    assert!(why.explain().starts_with("purpose"), "{}", why.explain());
    // Held as an intention, the same shift is carried on and worth more.
    sim.edit(i).intention = None;
    let bare = sim.choose(i).0.score;
    sim.intend(i, &plan);
    let held = sim.get(i).intention.unwrap();
    let again = sim.choose(i).0;
    let w = again.why.unwrap();
    assert!(w.committed && w.interrupted.is_none());
    assert_eq!(again.score, bare + held.commitment);
    // Hunger overrules it, and the reason says what was dropped.
    sim.edit(i).hunger = 420;
    let meal = sim.choose(i).0;
    assert_eq!(meal.act, Eat);
    assert_eq!(meal.why.unwrap().interrupted, Some(Need::Purpose));
}
#[test]
fn kittiwake_weather_shift_changes_the_walk_to_the_ferry() {
    let mut staffed = Sim::new(42, VILLAGE);
    let mut closed = Sim::new(42, VILLAGE);
    let d = &staffed.s.data;
    let hut = crate::tests::room(d, "kitt-weather-hut");
    let landing = crate::tests::room(d, "kitt-landing");
    let ferry = crate::tests::room(d, "kitt-ferry");
    let bay = crate::tests::room(d, "bay-isle-pier");
    let observer = d.people.iter().find(|p| p.job == hut).unwrap().id;
    let passenger = d
        .people
        .iter()
        .find(|p| {
            p.machine.is_none()
                && p.job != hut
                && d.district(p.home) == d.district(landing)
                && !staffed.ignores_bulletin(p.id)
        })
        .unwrap()
        .id;
    let plan = |act, to, score| Plan {
        act,
        to,
        score,
        why: None,
        packed: None,
        peer: None,
        errand: None,
        chore: None,
        visit: None,
    };

    crate::tests::relocate(&mut staffed, observer, hut);
    staffed.run_plan(observer, plan(Work, hut, 0));
    let report_time = staffed.get(observer).end;
    staffed.advance(report_time - 1);
    assert!(!staffed.kittiwake_outlook_current());
    staffed.advance(report_time);
    closed.advance(report_time);
    assert!(staffed.kittiwake_outlook_current());
    assert!(!closed.kittiwake_outlook_current());
    assert!(staffed.s.events.iter().any(|e| e.actor == observer
        && e.room == hut
        && e.time == report_time
        && matches!(e.payload, Payload::FerryOutlookPosted)));

    for sim in [&mut staffed, &mut closed] {
        sim.s.data.climate.wind_min = 90;
        sim.s.data.climate.wind_max = 90;
        sim.s.data.rooms[ferry].ferry.as_mut().unwrap().max_wind_kmh = 0;
        crate::tests::relocate(sim, passenger, landing);
        let mut options = [plan(Personal, bay, 50), plan(Rest, landing, 10)];
        sim.heed_bulletin(passenger, &mut options);
        let chosen = options.into_iter().max_by_key(|p| p.score).unwrap();
        sim.run_plan(passenger, chosen);
    }
    assert_eq!(staffed.get(passenger).act, Rest);
    assert_eq!(staffed.get(passenger).room, landing);
    assert_eq!(closed.get(passenger).act, Travel);
    assert_eq!(closed.get(passenger).target, ferry);
}

#[test]
fn a_forecast_gale_keeps_a_resident_ashore_and_sends_a_visitor_home() {
    let mut sim = Sim::new(42, VILLAGE);
    let ferry = crate::tests::room(&sim.s.data, "bay-ferry");
    sim.s.data.rooms[ferry].ferry.as_mut().unwrap().max_wind_kmh = 0;
    let home = sim.s.data.people[0].home;
    let local = sim.s.data.district(home);
    let away = sim
        .s
        .data
        .index
        .towns
        .iter()
        .position(|t| sim.s.data.district(t.gather) != local)
        .map(|k| sim.s.data.index.towns[k].gather)
        .unwrap();
    crate::tests::relocate(&mut sim, 0, away);
    {
        let a = sim.edit(0);
        a.hunger = 0;
        a.fatigue = 700;
        a.mood = 200;
    }
    // The bulletin cannot promise calm against a ferry that sails in no wind.
    let option = |act, to| Plan {
        why: None,
        packed: None,
        errand: None,
        chore: None,
        visit: None,
        act,
        to,
        peer: None,
        score: 0,
    };
    let mut options = [option(Rest, home), option(Personal, away)];
    let (wind, limit) = sim.heed_bulletin(0, &mut options).unwrap();
    assert!(wind > limit);
    assert_eq!(
        options[0].score, 60,
        "the one at the far shore hurries home"
    );
    // A resident ashore at home does not cross for pleasure.
    let mut ashore = Sim::new(42, VILLAGE);
    ashore.s.data.rooms[ferry]
        .ferry
        .as_mut()
        .unwrap()
        .max_wind_kmh = 0;
    let mut options = [option(Personal, away), option(Rest, home)];
    assert!(ashore.heed_bulletin(0, &mut options).is_some());
    assert_eq!(options[0].score, -70);
    assert_eq!(options[1].score, 0);
    // A hungry visitor is not sent home by the same bulletin.
    sim.edit(0).hunger = 400;
    let mut options = [option(Rest, home)];
    assert!(sim.heed_bulletin(0, &mut options).is_none());
    // Where the ferry sails in any wind the bulletin changes nothing.
    let mut calm = Sim::new(42, VILLAGE);
    crate::tests::relocate(&mut calm, 0, away);
    calm.edit(0).hunger = 0;
    assert!(calm.choose(0).3.is_none());
}
#[test]
fn favorite_meal_changes_the_real_portion_and_falls_back_if_it_is_gone() {
    fn stocked() -> (Sim, Id, Id, Id, Id) {
        let mut sim = Sim::new(42, VILLAGE);
        let ada = sim
            .s
            .data
            .people
            .iter()
            .position(|p| p.name == "Ada Cho")
            .unwrap();
        let home = sim.s.data.people[ada].home;
        let larder = sim.larder(home).unwrap();
        let favorite = sim.s.data.item_id("berry-flatbread").unwrap();
        let other = sim.s.data.item_id("fish-porridge").unwrap();
        assert!(sim.s.data.items[other].hunger > sim.s.data.items[favorite].hunger);
        sim.s.container_inventory[larder][favorite].count = 1;
        sim.s.container_inventory[larder][other].count = 1;
        crate::tests::relocate(&mut sim, ada, home);
        sim.edit(ada).hunger = 430;
        (sim, ada, larder, favorite, other)
    }

    let (mut sim, ada, larder, favorite, other) = stocked();
    let plan = sim.choose(ada).0;
    assert_eq!((plan.act, plan.packed), (Eat, Some(favorite)));
    sim.run_plan(ada, plan);
    assert_eq!(sim.s.container_inventory[larder][favorite].count, 0);
    sim.advance(sim.get(ada).end);
    assert!(sim.state().events.iter().any(|e| e.actor == ada
            && matches!(e.payload, Payload::Item { item, quantity: 1, used: true, .. } if item == favorite)
            && e.detail.contains("favorite")));

    let (mut control, ada, _, favorite, other_control) = stocked();
    control.s.data.people[ada].favorite_meal = None;
    assert_eq!(control.choose(ada).0.packed, Some(other_control));

    let (mut depleted, ada, larder, _, _) = stocked();
    let plan = depleted.choose(ada).0;
    depleted.s.container_inventory[larder][favorite].count = 0;
    assert_eq!(depleted.choose(ada).0.packed, Some(other));
    // The last favorite was eaten while Ada was still heading to the table.
    depleted.run_plan(ada, plan);
    assert_eq!(depleted.s.container_inventory[larder][favorite].count, 0);
    assert_eq!(depleted.s.container_inventory[larder][other].count, 0);
    depleted.advance(depleted.get(ada).end);
    assert!(depleted.state().events.iter().any(|e| e.actor == ada
        && matches!(e.payload, Payload::Item { item, quantity: 1, used: true, .. } if item == other)
        && !e.detail.contains("favorite")));
}

#[test]
fn packed_food_does_not_pull_a_hungry_visitor_across_the_ferry() {
    let mut sim = Sim::new(42, VILLAGE);
    let data = &sim.s.data;
    let local = data.index.towns[data.district(data.people[0].home)].visit;
    let room = data.index.towns[local].gather;
    let meal = data
        .items
        .iter()
        .position(|m| m.category == "meal")
        .unwrap();
    crate::tests::relocate(&mut sim, 0, room);
    let a = sim.edit(0);
    a.inventory[meal].count = 1;
    a.hunger = 390;
    let plan = sim.choose(0).0;
    assert_eq!(plan.act, Eat);
    assert_eq!(plan.to, room);
    assert_eq!(plan.packed, Some(meal));
    sim.run_plan(0, plan);
    let end = sim.get(0).end;
    sim.advance(end);
    assert_eq!(sim.get(0).inventory[meal].count, 0);
    assert!(
        sim.state()
            .events
            .iter()
            .any(|e| e.actor == 0 && e.room == room && e.kind == "use")
    );
}
#[test]
fn a_portion_in_hand_is_the_only_meal_its_carrier_is_offered() {
    // Don't send a resident to the counter while they already hold a meal.
    let mut sim = Sim::new(42, VILLAGE);
    let (meal, relief, overnight) = {
        let data = &sim.s.data;
        let meal = data
            .items
            .iter()
            .enumerate()
            .filter(|(_, m)| m.category == "meal")
            .max_by_key(|(_, m)| m.hunger)
            .unwrap()
            .0;
        let body = &data.bodies[data.people[0].body];
        let town = &data.index.towns[data.district(data.people[0].home)];
        (
            meal,
            data.items[meal].hunger,
            (body.sleep / 3 + data.objects[town.primary].minutes) as i64,
        )
    };
    // An evening that already owes a breakfast: the full portion in hand is
    // a minute short of being due, while a counter meal across the night is.
    let hunger = (0..relief)
        .rev()
        .find(|&h| i64::from(h) + overnight > 430)
        .expect("an evening that owes a breakfast");
    let room = sim.get(0).room;
    {
        let a = sim.edit(0);
        a.inventory.fill(ItemStack::default());
        a.inventory[meal].count = 1;
        (a.hunger, a.fatigue, a.strain, a.cold, a.mood) = (hunger, 0, 0, 0, 0);
    }
    let (plan, trace, _, _) = sim.choose(0);
    assert_eq!(
        (plan.act, plan.packed, plan.to),
        (Eat, Some(meal), room),
        "{trace}"
    );
    assert_eq!(
        trace.matches("act: Eat").count(),
        1,
        "a portion in hand leaves the counter off the offer: {trace}"
    );
    // Empty the same hands and the breakfast the evening owes is offered.
    sim.edit(0).inventory.fill(ItemStack::default());
    let (plan, trace, _, _) = sim.choose(0);
    assert_eq!((plan.act, plan.packed), (Eat, None), "{trace}");
    assert_ne!(plan.to, room, "{trace}");
    assert_eq!(trace.matches("act: Eat").count(), 1, "{trace}");
}
#[test]
fn lunch_from_an_owned_bag_uses_no_service_even_at_an_empty_counter() {
    let (mut s, mut people) = Sim::initial_state(42, VILLAGE);
    let counter = s.data.index.towns[0].primary;
    let room = s.data.objects[counter].room;
    s.stock[counter] = 0;
    let bag = s
        .data
        .containers
        .iter()
        .position(|c| c.owner == Some(0))
        .unwrap();
    let meal = s
        .data
        .items
        .iter()
        .position(|m| m.key == "pantry-bread")
        .unwrap();
    let relief = s.data.items[meal].hunger;
    s.container_inventory[bag][meal].count = 1;
    people[0].room = room;
    people[0].target = room;
    people[0].hunger = 390;
    let mut sim = Sim::restore(s, people).unwrap();
    let plan = sim.choose(0).0;
    assert_eq!(plan.packed, Some(meal));
    assert!(sim.reason(0, &plan).is_empty());
    sim.run_plan(0, plan);
    assert_eq!(sim.container_item_count(bag, meal), Some(0));
    assert_eq!(sim.get(0).seat, None);
    let (s, people) = sim.snapshot();
    let mut sim = Sim::restore(s, people).unwrap();
    assert_eq!(sim.occupied_seats()[counter], 0);
    sim.advance(25);
    assert_eq!(sim.get(0).inventory[meal].count, 0);
    assert_eq!(sim.get(0).hunger, 390 + 25 - relief);
    assert_eq!(sim.state().stock[counter], 0);
    assert!(sim.state().events.iter().any(|e| e.actor == 0
        && matches!(
            e.payload,
            Payload::Activity {
                act: Eat,
                object: None,
                ..
            }
        )));
    sim.check();
}
#[test]
fn distant_stock_does_not_change_a_private_meal_decision() {
    let mut sim = Sim::new(42, VILLAGE);
    sim.edit(0).hunger = 390;
    let first = sim.choose(0).0;
    let counter = sim.s.data.counter(first.to);
    sim.s.stock[counter] = 0;
    assert_eq!(sim.choose(0).0.to, first.to);
    crate::tests::relocate(&mut sim, 0, first.to);
    assert_ne!(sim.choose(0).0.to, first.to);
}
/// Every room the resident may stand in away from home, with the minutes
/// home and the minutes to the farther of the two counters of its town.
fn home_meal_rooms(sim: &Sim, i: Id) -> Vec<(Id, Minute, Minute)> {
    let d = &sim.s.data;
    let home = d.people[i].home;
    (0..d.rooms.len())
        .filter(|&r| {
            r != home
                && d.can_enter(i, r)
                && !matches!(d.rooms[r].portal, Portal::Sea)
                && d.route_for(i, r, home).is_some()
        })
        .filter_map(|r| {
            let town = &d.index.towns[d.district(r)];
            let mut counter = 0;
            for k in [town.primary, town.backup] {
                d.route_for(i, r, d.objects[k].room)?;
                counter = counter.max(sim.travel_minutes(i, r, d.objects[k].room));
            }
            Some((r, sim.travel_minutes(i, r, home), counter))
        })
        .collect()
}

/// The room nearest the resident's home, a short walk from the door.
fn home_meal_near(sim: &Sim, i: Id) -> Id {
    home_meal_rooms(sim, i)
        .into_iter()
        .filter(|&(_, home, _)| home <= 30)
        .min_by_key(|&(r, home, _)| (home, r))
        .expect("a room a short walk from home")
        .0
}

/// A room far from home with both counters much nearer: the resident's own
/// workplace where it lies that far out, else the room that is farthest.
fn home_meal_far(sim: &Sim, i: Id) -> Id {
    let rooms = home_meal_rooms(sim, i);
    let job = sim.s.data.people[i].job;
    let far = |x: &&(Id, Minute, Minute)| x.1 >= x.2 + 90;
    rooms
        .iter()
        .find(|x| x.0 == job && far(x))
        .or_else(|| {
            rooms
                .iter()
                .filter(far)
                .max_by_key(|x| (x.1 - x.2, std::cmp::Reverse(x.0)))
        })
        .expect("a room far from home with a counter near")
        .0
}

/// Seed 42 with the first resident who keeps a larder stood in the room
/// `pick` finds for them: hungry enough that a meal is due, otherwise at
/// ease, empty-handed, and with one cooked dish in the larder if `stocked`.
fn home_meal_scene(stocked: bool, pick: fn(&Sim, Id) -> Id) -> (Sim, Id, Id) {
    let scout = Sim::new(42, VILLAGE);
    let i = (0..scout.agents.len())
        .find(|&i| {
            let p = &scout.s.data.people[i];
            p.machine.is_none() && scout.larder(p.home).is_some()
        })
        .expect("a resident who keeps a larder");
    let room = pick(&scout, i);
    let (mut s, mut people) = Sim::initial_state(42, VILLAGE);
    let larder = s.data.index.larders[s.data.people[i].home].unwrap();
    let meal = s
        .data
        .items
        .iter()
        .position(|m| m.category == "meal")
        .unwrap();
    s.container_inventory[larder][meal].count = usize::from(stocked);
    let a = &mut people[i];
    a.room = room;
    a.target = room;
    a.inventory.fill(ItemStack::default());
    (a.hunger, a.fatigue, a.strain, a.cold, a.mood) = (390, 0, 0, 0, 0);
    (Sim::restore(s, people).unwrap(), i, meal)
}

/// What a named factor moved an option by, or 0 where it is not listed.
fn home_meal_factor(o: &Plan, name: &str) -> i32 {
    let why = o.why.as_ref().unwrap();
    why.factors
        .iter()
        .filter(|f| f.0 == name)
        .map(|f| f.1)
        .sum()
}

#[test]
fn home_meal_close_to_home_beats_the_cafe_at_supper() {
    let (mut sim, i, meal) = home_meal_scene(true, home_meal_near);
    sim.s.clock.now = 18 * 60 + 30;
    let home = sim.s.data.people[i].home;
    let (plan, trace, weighed, _) = sim.choose(i);
    assert_eq!(
        (plan.act, plan.to, plan.packed),
        (Eat, home, Some(meal)),
        "{trace}"
    );
    assert!(home_meal_factor(&plan, WALK_HOME) < 0, "{trace}");
    // The counter was weighed beside it, and lost by eating out at supper.
    let counter = weighed
        .iter()
        .find(|o| o.act == Eat && o.packed.is_none())
        .unwrap_or_else(|| panic!("the counter is still offered: {trace}"));
    assert!(sim.s.data.index.counters[counter.to].is_some(), "{trace}");
    assert_eq!(home_meal_factor(counter, EATING_OUT), -22, "{trace}");
    assert_eq!(trace.matches("act: Eat").count(), 2, "{trace}");
    // Someone of the household at the table is worth a little more.
    let family =
        sim.s.data.people.iter().any(|q| {
            q.id != i && q.home == home && q.machine.is_none() && sim.get(q.id).room == home
        });
    assert_eq!(
        home_meal_factor(&plan, FAMILY_TABLE),
        if family { FAMILY } else { 0 },
        "{trace}"
    );
    // Named on the reason a reader is shown.
    let told = plan.why.as_ref().unwrap().explain();
    assert!(told.contains(WALK_HOME), "{told}");
}

#[test]
fn home_meal_workday_lunch_near_work_goes_to_the_counter() {
    let (mut sim, i, meal) = home_meal_scene(true, home_meal_far);
    sim.s.clock.now = 12 * 60 + 30;
    assert!(sim.s.clock.now / 1440 % 7 < 5, "a workday");
    let home = sim.s.data.people[i].home;
    let (plan, trace, weighed, _) = sim.choose(i);
    assert_eq!((plan.act, plan.packed), (Eat, None), "{trace}");
    assert_ne!(plan.to, home, "{trace}");
    assert!(sim.s.data.index.counters[plan.to].is_some(), "{trace}");
    // A meal near work at midday is the habit: eating out costs least.
    assert_eq!(home_meal_factor(&plan, EATING_OUT), -4, "{trace}");
    // The larder was weighed too, and lost by the long walk to it.
    let larder = weighed
        .iter()
        .find(|o| o.act == Eat && o.to == home)
        .unwrap_or_else(|| panic!("the home meal is offered: {trace}"));
    assert_eq!(larder.packed, Some(meal), "{trace}");
    assert!(
        home_meal_factor(larder, WALK_HOME) < home_meal_factor(&plan, WALK) - 4,
        "{trace}"
    );
}

#[test]
fn home_meal_empty_larder_still_offers_the_counter() {
    let (mut sim, i, _) = home_meal_scene(false, home_meal_near);
    sim.s.clock.now = 18 * 60 + 30;
    let (plan, trace, _, _) = sim.choose(i);
    assert_eq!((plan.act, plan.packed), (Eat, None), "{trace}");
    assert!(sim.s.data.index.counters[plan.to].is_some(), "{trace}");
    assert_eq!(trace.matches("act: Eat").count(), 1, "{trace}");
    // With nothing at home to weigh it against, the counter is worth what
    // it always was: its costs are named, and appetite carries them.
    assert_eq!(home_meal_factor(&plan, EATING_OUT), -22, "{trace}");
    let flat = if sim.get(i).room == plan.to { 0 } else { -6 };
    assert_eq!(
        [WALK, EATING_OUT, APPETITE]
            .iter()
            .map(|name| home_meal_factor(&plan, name))
            .sum::<i32>(),
        flat,
        "{trace}"
    );
    // A meal that is due still beats everything else on offer.
    assert!(plan.why.as_ref().unwrap().base >= 390 / 2 + 250, "{trace}");
}

/// A resident at home on a workday at `hour`, the larder empty, the
/// groceries for every cook chore in the cupboard, the house clean.
fn home_meal_cook_scene(hour: u64, hunger: i32) -> (Sim, Id) {
    let (mut sim, i, _) = home_meal_scene(false, |sim, i| sim.s.data.people[i].home);
    let home = sim.s.data.people[i].home;
    let cupboard = sim.cupboard(home).expect("a cupboard for the groceries");
    let wanted: Vec<(Id, usize)> = sim
        .s
        .data
        .chores
        .iter()
        .filter(|c| c.kind == "cook")
        .flat_map(|c| c.consumes.iter().map(|x| (x.item_id, x.count)))
        .collect();
    for (item, count) in wanted {
        let slot = &mut sim.s.container_inventory[cupboard][item];
        slot.count = slot.count.max(count + 2);
    }
    sim.s.upkeep.remove(&home);
    sim.s.clock.now = hour * 60;
    sim.edit(i).hunger = hunger;
    (sim, i)
}

#[test]
fn home_meal_cook_before_supper_with_empty_larder() {
    let (sim, i) = home_meal_cook_scene(17, 200);
    assert!(sim.s.clock.now / 1440 % 7 < 5, "a workday");
    let home = sim.s.data.people[i].home;
    assert_eq!(sim.meals_ready(home), 0);
    let (plan, trace, _, _) = sim.choose(i);
    let k = plan
        .chore
        .unwrap_or_else(|| panic!("a chore was chosen: {trace}"));
    assert_eq!(sim.s.data.chores[k].kind, "cook", "{trace}");
    assert_eq!(plan.to, home, "{trace}");
}

#[test]
fn repeated_satisfying_meals_tip_cooking_only_when_supplied() {
    let (mut sim, i) = home_meal_cook_scene(17, 200);
    sim.s.data.people[i].favorite_meal = None;
    let home = sim.s.data.people[i].home;
    let dish = sim.s.data.item_id("berry-flatbread").unwrap();
    let score = |sim: &Sim| {
        sim.chore_offers(i)
            .into_iter()
            .find(|offer| sim.s.data.chores[offer.chore].key == "cook-berry-flatbread")
            .map(|offer| offer.score)
    };
    let baseline = score(&sim).expect("flatbread is cookable without a favorite");
    let supper = sim.s.clock.now;
    sim.edit(i).hunger = 50;
    sim.appreciate_meal(i, dish);
    sim.edit(i).hunger = 200;
    for day in 0..3 {
        sim.s.clock.now = supper + day * 1440;
        sim.appreciate_meal(i, dish);
        sim.appreciate_meal(i, dish);
        assert_eq!(sim.favorite_meal(i), (day == 2).then_some(dish));
    }
    sim.s.clock.now = supper + 7 * 1440;
    assert!(score(&sim).is_some_and(|learned| learned > baseline));
    let other = sim.s.data.item_id("fish-porridge").unwrap();
    for day in 7..11 {
        sim.s.clock.now = supper + day * 1440;
        sim.appreciate_meal(i, other);
    }
    assert_eq!(sim.favorite_meal(i), Some(dish));

    sim.s.clock.now = supper + 7 * 1440;
    let preserve = sim.s.data.item_id("berry-preserve").unwrap();
    for container in [sim.larder(home).unwrap(), sim.cupboard(home).unwrap()] {
        sim.s.container_inventory[container][preserve].count = 0;
    }
    assert_eq!(score(&sim), None);
    assert!(
        sim.chore_offers(i)
            .iter()
            .any(|offer| { sim.s.data.chores[offer.chore].key == "cook-fish-porridge" })
    );
}

#[test]
fn home_meal_cook_does_not_beat_a_due_meal() {
    let (sim, i) = home_meal_cook_scene(17, 420);
    let (plan, trace, _, _) = sim.choose(i);
    assert_eq!(plan.act, Eat, "{trace}");
    assert!(plan.chore.is_none(), "{trace}");
}

#[test]
fn home_meal_walked_home_is_taken_from_the_larder() {
    let (mut sim, i, meal) = home_meal_scene(true, home_meal_near);
    let home = sim.s.data.people[i].home;
    let larder = sim.larder(home).unwrap();
    let (plan, trace, _, _) = sim.choose(i);
    assert_eq!(
        (plan.act, plan.to, plan.packed),
        (Eat, home, Some(meal)),
        "{trace}"
    );
    sim.run_plan(i, plan);
    // The walk home, leg by leg, then the meal itself.
    for _ in 0..40 {
        if sim.get(i).hunger < 390 {
            break;
        }
        let end = sim.get(i).end;
        sim.advance(end);
    }
    assert_eq!(sim.get(i).room, home);
    assert_eq!(sim.container_item_count(larder, meal), Some(0));
    assert_eq!(sim.get(i).inventory[meal].count, 0);
    assert!(sim.get(i).hunger < 390, "the meal was eaten at home");
}

#[test]
fn home_meal_is_available_during_counter_cooldowns() {
    let (mut sim, i, meal) = home_meal_scene(true, home_meal_near);
    let home = sim.s.data.people[i].home;
    let local = sim.s.data.district(sim.get(i).room);
    let town = &sim.s.data.index.towns[local];
    let counters = [town.primary, town.backup];
    let until = sim.s.clock.now + 100;
    for counter in counters {
        sim.edit(i).retry_meal.insert(counter, until);
    }

    let (plan, trace, _, _) = sim.choose(i);
    assert_eq!(
        (plan.act, plan.to, plan.packed),
        (Eat, home, Some(meal)),
        "{trace}"
    );
    assert_eq!(trace.matches("act: Eat").count(), 1, "{trace}");
}

#[test]
fn a_counter_meal_can_win_against_sleep_to_cover_a_long_morning_walk() {
    // Recreate a choice the year-scale experiment produced at the Reach counter.
    let mut sim = Sim::new(42, VILLAGE);
    let resident = 65;
    let room = sim
        .s
        .data
        .objects
        .iter()
        .find(|counter| counter.key == "reach-main")
        .unwrap()
        .room;
    sim.s.clock.now = 4363;
    crate::tests::relocate(&mut sim, resident, room);
    let agent = sim.edit(resident);
    agent.inventory.fill(ItemStack::default());
    agent.fatigue = 1039;
    agent.hunger = 165;
    let (plan, trace, _, _) = sim.choose(resident);
    assert_eq!(
        (plan.act, plan.to, plan.packed),
        (Eat, room, None),
        "{trace}"
    );

    sim.edit(resident).hunger = 0;
    assert_eq!(sim.choose(resident).0.act, Sleep);

    // A longer sleep can make supper due at a lower current hunger.
    // The meal must beat bedtime when waiting would leave them hungry.
    let body = sim.s.data.people[resident].body;
    sim.s.data.bodies[body].sleep += 90;
    sim.edit(resident).hunger = 145;
    let (plan, trace, _, _) = sim.choose(resident);
    assert_eq!((plan.act, plan.to), (Eat, room), "{trace}");
}

#[test]
fn missed_counters_are_private_and_expire() {
    let mut sim = Sim::new(42, VILLAGE);
    let town = &sim.s.data.index.towns[0];
    let (main, backup) = (town.primary, town.backup);
    let now = sim.s.clock.now;
    sim.edit(0).hunger = 900;
    sim.edit(0).inventory.fill(ItemStack::default());
    for k in [main, backup] {
        sim.edit(0).retry_meal.insert(k, now + 100);
    }
    assert_ne!(sim.choose(0).0.act, Eat);
    assert!(sim.get(1).retry_meal.is_empty());
    sim.s.clock.now += 100;
    assert_eq!(sim.choose(0).0.act, Eat);
}

#[test]
fn an_overdue_diner_recovers_when_the_counter_reopens() {
    let mut sim = Sim::new(42, VILLAGE);
    let town = &sim.s.data.index.towns[0];
    let (primary, backup) = (town.primary, town.backup);
    let room = sim.s.data.objects[backup].room;
    crate::tests::relocate(&mut sim, 0, room);
    let until = sim.s.clock.now + 100;
    let hunger = 460;
    let agent = sim.edit(0);
    agent.hunger = hunger;
    agent.inventory.fill(ItemStack::default());
    for counter in [primary, backup] {
        agent.retry_meal.insert(counter, until);
    }

    sim.s.stock[backup] = 0;
    assert_ne!(sim.choose(0).0.act, Eat);

    sim.s.stock[backup] = 1;
    let (meal, trace, _, _) = sim.choose(0);
    assert_eq!(
        (meal.act, meal.to, meal.packed),
        (Eat, room, None),
        "{trace}"
    );
    sim.run_plan(0, meal);
    assert_eq!(sim.s.stock[backup], 0);
    sim.advance(sim.get(0).end);
    assert!(sim.get(0).hunger < hunger);
}

#[test]
fn meal_and_work_plans_respond_to_local_supply() {
    let mut sim = Sim::new(42, VILLAGE);
    let town = &sim.s.data.index.towns[0];
    let primary = town.primary;
    let backup = town.backup;
    let sim_room = sim.s.data.objects[primary].room;
    crate::tests::relocate(&mut sim, 0, sim_room);
    sim.s.stock[primary] = 0;
    sim.s.stock[backup] = 1;
    sim.edit(0).hunger = 430;
    let (meal, _, _, _) = sim.choose(0);
    assert_eq!(meal.act, Eat);
    assert_eq!(meal.to, sim.s.data.objects[backup].room);
    sim.s.stock[primary] = 20;
    sim.s.stock[backup] = 100;
    let (meal, _, _, _) = sim.choose(0);
    assert_eq!(meal.act, Eat);
    assert_eq!(meal.to, sim.s.data.objects[backup].room);

    let fish = sim
        .s
        .data
        .resources
        .iter()
        .position(|r| r.name == "groundfish")
        .unwrap();
    let work = sim.s.data.resources[fish].work;
    sim.s.data.people[0].job = work;
    sim.s.data.resolve().unwrap();
    sim.s.clock.now = 600;
    sim.s.stock[primary] = 0;
    {
        let agent = sim.edit(0);
        agent.hunger = 0;
        agent.fatigue = 0;
        agent.strain = 0;
        agent.cold = 0;
        agent.mood = 0;
    }
    assert_eq!(sim.choose(0).0.act, Work);
    sim.s.resources[fish].source = sim.s.data.resources[fish].limit / 4;
    assert_ne!(sim.choose(0).0.act, Work);

    let water = sim
        .s
        .data
        .resources
        .iter()
        .position(|r| r.name == "spring water")
        .unwrap();
    let water_work = sim.s.data.resources[water].work;
    sim.s.data.people[0].job = water_work;
    sim.s.data.resolve().unwrap();
    sim.s.resources[water].stored = sim.s.data.resources[water].storage_capacity.unwrap();
    assert_ne!(sim.choose(0).0.act, Work);
}

/// Put resident 0 on the job that harvests `key` and weigh a shift there
/// with the `Restraint` bias alone.
fn scarcity_work_nudge(sim: &mut Sim, key: &str) -> i32 {
    let job = sim
        .s
        .data
        .resources
        .iter()
        .find(|r| r.key == key)
        .unwrap()
        .work;
    sim.s.data.people[0].job = job;
    sim.s.data.resolve().unwrap();
    let cx = sim.context(0);
    assert!(cx.p.machine.is_none());
    let shift = Plan {
        why: None,
        packed: None,
        errand: None,
        chore: None,
        visit: None,
        act: Work,
        to: job,
        peer: None,
        score: 0,
    };
    Restraint.nudge(&*sim, &cx, &shift)
}

fn scarcity_talk_nudge(sim: &Sim) -> i32 {
    let cx = sim.context(0);
    let why = Reason {
        need: Need::Company,
        ..Reason::default()
    };
    let talk = Plan {
        why: Some(why),
        packed: None,
        errand: None,
        chore: None,
        visit: None,
        act: Talk,
        to: cx.a.room,
        peer: Some(1),
        score: 0,
    };
    Restraint.nudge(sim, &cx, &talk)
}

#[test]
fn scarcity_of_fish_does_not_penalise_gardening() {
    let mut sim = Sim::new(42, VILLAGE);
    sim.s.ecology.counts = [400, 80, 50, 700]; // shoals all but gone, shellfish fine
    for crop in ["wild-berries", "sea-beet"] {
        let nudge = scarcity_work_nudge(&mut sim, crop);
        assert_eq!(nudge, 0, "{crop} is not harvested from the shoals");
    }
    // Shore gathering lives on the shellfish, which are doing well.
    assert_eq!(scarcity_work_nudge(&mut sim, "shellfish"), 0);
    // The thin shoals are still worth talking about.
    assert!(scarcity_talk_nudge(&sim) > 0);
}

#[test]
fn scarcity_of_fish_penalises_fishing_until_the_shoals_recover() {
    let mut sim = Sim::new(42, VILLAGE);
    sim.s.ecology.counts = [400, 80, 50, 700];
    let scarce = scarcity_work_nudge(&mut sim, "groundfish");
    assert!(
        scarce < 0,
        "fishing on thin shoals should be worth less, got {scarce}"
    );
    assert!(scarcity_talk_nudge(&sim) > 0);

    sim.s.ecology.counts[2] = 700; // the shoals are back
    assert_eq!(scarcity_work_nudge(&mut sim, "groundfish"), 0);
    assert_eq!(scarcity_talk_nudge(&sim), 0);
}

#[test]
fn seasonal_abundance_leaves_fishing_unpenalised_on_a_fresh_winter_day() {
    let mut sim = Sim::new(42, VILLAGE);
    assert_eq!(sim.ecology_doy(), 0, "day 0 is deep winter");
    sim.ecology_day(0); // first day seeds each stock at 3/4 of its season's capacity
    assert_eq!(scarcity_work_nudge(&mut sim, "groundfish"), 0);
    assert_eq!(scarcity_work_nudge(&mut sim, "shellfish"), 0);
}

#[test]
fn scarcity_of_shellfish_penalises_shore_gathering_not_fishing() {
    let mut sim = Sim::new(42, VILLAGE);
    sim.s.ecology.counts = [400, 80, 700, 50];
    assert!(scarcity_work_nudge(&mut sim, "shellfish") < 0);
    assert_eq!(scarcity_work_nudge(&mut sim, "groundfish"), 0);
}

#[test]
fn cooled_quarrel_offers_a_walk_to_make_amends() {
    let mut sim = Sim::new(42, VILLAGE);
    sim.s.clock.now = 14 * 1440 + 10 * 60;
    let (actor, peer) = sim
        .active_residents()
        .filter(|actor| actor.machine.is_none())
        .find_map(|actor| {
            sim.active_residents()
                .find(|peer| {
                    let job = peer.job;
                    actor.id != peer.id
                        && job != sim.get(actor.id).room
                        && sim.s.data.rooms[job].rule() == Entry::Public
                        && sim.s.data.district(job) == sim.context(actor.id).local
                        && sim.on_shift(peer.id)
                        && sim
                            .walk_estimate(actor.id, sim.get(actor.id).room, job)
                            .is_some_and(|walk| {
                                let (start, duration) = sim.workday(peer.id);
                                walk < duration.saturating_sub((600 + 1440 - start % 1440) % 1440)
                            })
                })
                .map(|peer| (actor.id, peer.id))
        })
        .expect("a neighbor with a reachable public workplace");
    let offers_visit = |sim: &Sim| {
        let cx = sim.context(actor);
        let provider = VisitToMakeAmends;
        let mut out = Offers {
            cx: &cx,
            provider: provider.name(),
            options: Vec::new(),
        };
        provider.offer(sim, &cx, &mut out);
        out.options.iter().any(|plan| {
            plan.is_amends_visit()
                && plan.peer == Some(peer)
                && plan.to == sim.s.data.people[peer].job
        })
    };
    sim.edit(actor).hunger = 0;
    sim.edit(actor).fatigue = 0;
    assert!(!offers_visit(&sim));
    let now = sim.s.clock.now;
    sim.edit(actor).bonds.entry(peer).or_default().rift = Some(Rift {
        event: 1,
        since: now,
        blame: actor,
        mediator: None,
    });
    assert!(!offers_visit(&sim));
    sim.edit(actor)
        .bonds
        .get_mut(&peer)
        .unwrap()
        .rift
        .as_mut()
        .unwrap()
        .since = 0;
    assert!(offers_visit(&sim));
}

#[test]
fn falling_snow_makes_north_cottage_a_leisure_choice() {
    for (seed, snow) in [(26, true), (7, false)] {
        let mut sim = Sim::new(seed, ISLAND);
        let resident = sim
            .active_residents()
            .find(|p| p.name == "Pell Fell")
            .unwrap()
            .id;
        let home = sim.s.data.people[resident].home;
        // The same evening on both seeds. Weather comes from the normal clock.
        sim.s.clock.now = 1440 + 19 * 60;
        assert_eq!(sim.snowed_in(resident), snow);
        let cx = sim.context(resident);
        let mut offers = Offers {
            cx: &cx,
            provider: "leisure",
            options: vec![],
        };
        leisure::Leisure.offer(&sim, &cx, &mut offers);
        assert_eq!(
            offers.options.iter().any(|o| {
                o.act == Personal && o.to == home && SnowAtHome.nudge(&sim, &cx, o) > 0
            }),
            snow
        );
        if snow {
            assert!(
                sim.errand_offers(resident)
                    .iter()
                    .all(|&(_, to, _)| to == home)
            );
        }
    }
}

#[test]
fn ada_can_walk_to_work_and_meals_and_passes_over_a_stepped_entrance() {
    let mut sim = Sim::new(42, VILLAGE);
    let d = &sim.s.data;
    let ada = d.people.iter().find(|p| p.name == "Ada Cho").unwrap();
    let (i, home, job) = (ada.id, ada.home, ada.job);
    assert!(ada.needs_step_free_path);
    let counter = d.objects[d.index.towns[d.district(home)].primary].room;
    assert_ne!(job, counter);
    let walk = |sim: &Sim, to| sim.walk_estimate(i, home, to).unwrap();
    let (work_walk, meal_walk) = (walk(&sim, job), walk(&sim, counter));
    sim.s.data.people[i].needs_step_free_path = false;
    assert!(work_walk > walk(&sim, job));
    assert!(meal_walk > walk(&sim, counter));
    sim.s.data.people[i].needs_step_free_path = true;

    crate::tests::relocate(&mut sim, i, home);
    let option = |act, to, score| Plan {
        why: Some(Reason::default()),
        packed: None,
        errand: None,
        chore: None,
        visit: None,
        act,
        to,
        peer: None,
        score,
    };
    let options = [option(Work, job, 300), option(Eat, counter, 100)];
    assert_eq!(sim.pass_over_unroutable(i, &mut options.clone(), 0), 0);

    sim.s.data.rooms[job].portal = Portal::Stairs;
    let mut blocked = options.clone();
    assert_eq!(sim.pass_over_unroutable(i, &mut blocked, 0), 1);
    assert_eq!(
        blocked[1].why.as_ref().unwrap().route_barrier,
        Some(Blocked::Steps { room: job })
    );
    assert_eq!(
        sim.access(i, job, home, None).unwrap_err(),
        Blocked::Steps { room: job }
    );
    sim.s.data.people[i].needs_step_free_path = false;
    assert_eq!(sim.pass_over_unroutable(i, &mut options.clone(), 0), 0);
}

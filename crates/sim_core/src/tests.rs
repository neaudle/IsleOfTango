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

/// Move the clock without running the days between. Anyone whose activity
/// would already have ended stands a minute where they are, so the world
/// still saves and restores as a real one at that time would.
pub(super) fn jump_to(sim: &mut Sim, t: Minute) {
    sim.s.clock.now = t;
    let stale: Vec<Id> = (0..sim.s.data.people.len())
        .filter(|&i| sim.s.data.people[i].is_active() && sim.get(i).end <= t)
        .collect();
    for i in stale {
        let room = sim.get(i).room;
        sim.start(i, Wait, room, 1);
    }
}

/// Every individual object of an item, in serial order.
pub(super) fn things_of(sim: &Sim, item: Id) -> Vec<u32> {
    sim.things
        .serials()
        .into_iter()
        .filter(|&t| sim.thing_item(t) == Some(item))
        .collect()
}
/// How many of an item hang in a container.
pub(super) fn stored_count(sim: &Sim, container: Id, item: Id) -> usize {
    sim.things_at(Place::Stored(container))
        .into_iter()
        .filter(|&t| sim.thing_item(t) == Some(item))
        .count()
}
/// Wear left on the one example of an item in a container (0 when none).
pub(super) fn stored_uses(sim: &Sim, container: Id, item: Id) -> i32 {
    sim.things_at(Place::Stored(container))
        .into_iter()
        .filter(|&t| sim.thing_item(t) == Some(item))
        .map(|t| sim.thing(t).unwrap().left)
        .sum()
}
/// Hang a worn example of an item in a container, replacing any there.
pub(super) fn hang(sim: &mut Sim, container: Id, item: Id, uses: i32) -> u32 {
    for t in sim.things_at(Place::Stored(container)) {
        if sim.thing_item(t) == Some(item) {
            sim.things.remove(t);
        }
    }
    let owner = match sim.s.data.items[item].work_room {
        Some(room) => Owner::Workplace(room),
        None => Owner::Nobody,
    };
    let t = sim.spawn_object(item, owner, Place::Stored(container));
    sim.things
        .set::<crate::things::Durability>(t, |d| d.0 = uses);
    t
}
/// Remove every tool and piece of equipment from the island.
pub(super) fn remove_tools(sim: &mut Sim) {
    for t in sim.things.serials() {
        if sim.thing_item(t).is_some() {
            sim.things.remove(t);
        }
    }
}

pub(super) fn room(data: &Content, key: &str) -> Id {
    data.rooms.iter().position(|r| r.key == key).unwrap()
}

/// Runs `people` residents of seed 42 to `end` one batch at a time, so the size of
/// every batch is seen, and returns the final snapshot and the largest batch.
/// Both the parallel and the sequential run are cut the same way.
fn parallel_batch_run(people: usize, end: Minute, parallel: bool) -> (String, usize, BatchShape) {
    let mut sim = Sim::new(42, people);
    sim.parallel = parallel;
    let mut largest = 0;
    while sim.s.clock.now < end {
        let next = sim.s.clock.queue.first().map_or(end, |&(t, _)| t.min(end));
        let due = sim
            .s
            .clock
            .queue
            .iter()
            .take_while(|&&(t, _)| t == next)
            .count();
        largest = largest.max(due);
        sim.advance(next);
    }
    (format!("{:?}", sim.snapshot()), largest, sim.batches)
}

/// The same run on a 4-thread pool with `parallel` set and on the calling thread
/// without it must end in the same world.
fn parallel_batch_parity(people: usize, end: Minute) -> usize {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .unwrap();
    let (parallel, largest, wide) = pool.install(|| parallel_batch_run(people, end, true));
    let (sequential, _, narrow) = parallel_batch_run(people, end, false);
    assert!(
        parallel == sequential,
        "{people} residents to minute {end}: parallel and sequential runs diverged"
    );
    // The batches themselves, ties included, must not depend on the threads.
    assert_eq!(wide, narrow, "{people} residents: batch shapes diverged");
    assert!(
        wide.largest <= largest && wide.residents > 0,
        "{wide:?} against a largest due batch of {largest}"
    );
    largest
}

/// Road-network figures that must not depend on the thread count.
fn derived_geography_roads(sim: &Sim) -> (usize, u64, usize, Vec<(String, String, u64)>) {
    let n = &sim.network;
    (
        n.routes.len(),
        n.total_km().to_bits(),
        n.bridge_count(),
        n.routes
            .iter()
            .map(|r| (r.from.clone(), r.to.clone(), r.length_m.to_bits()))
            .collect(),
    )
}

fn derived_geography_in_pool(threads: usize) -> Sim {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .unwrap();
    pool.install(|| Sim::new(42, VILLAGE))
}

#[test]
fn hall_pastimes_are_indoor() {
    macro_rules! hobby {
        ($file:literal) => {
            include_str!(concat!("../../../content/craft/hobbies/", $file, ".toml"))
        };
    }

    for (name, source) in [
        ("tango", hobby!("0036-tango")),
        ("dancing", hobby!("0010-dancing")),
        ("singing", hobby!("0033-singing")),
        ("theater", hobby!("0037-theater")),
        ("fiddling", hobby!("0013-fiddling")),
        ("drumming", hobby!("0011-drumming")),
        ("drums", hobby!("0012-drums")),
        ("jazz", hobby!("0018-jazz")),
    ] {
        assert!(
            source.lines().any(|line| line.trim() == "indoor = true"),
            "{name} should be indoors"
        );
    }
    assert!(
        hobby!("0001-billiards")
            .lines()
            .any(|line| line.trim() == r#"venue = "gather""#)
    );
}

#[test]
fn derived_geography_matches_across_thread_counts() {
    let wide = derived_geography_in_pool(4);
    let narrow = derived_geography_in_pool(1);
    assert!(!wide.network.routes.is_empty());
    assert_eq!(
        derived_geography_roads(&wide),
        derived_geography_roads(&narrow)
    );
    assert_eq!(wide.fetch, narrow.fetch);
    assert_eq!(wide.fetch.len(), wide.s.data.landmarks.len());
    // Landmark order: each entry is the fetch of the landmark at the same index.
    for (i, site) in wide.s.data.landmarks.iter().enumerate() {
        assert_eq!(wide.fetch[i], geography::fetch(42, site), "landmark {i}");
    }
}

#[test]
fn derived_geography_survives_restore() {
    let sim = derived_geography_in_pool(4);
    let (state, agents) = sim.snapshot();
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .unwrap();
    let restored = pool.install(|| Sim::restore(state, agents)).unwrap();
    assert_eq!(
        derived_geography_roads(&sim),
        derived_geography_roads(&restored)
    );
    assert_eq!(sim.fetch, restored.fetch);
}

#[test]
fn parallel_batch_village_matches_sequential() {
    parallel_batch_parity(VILLAGE, 2 * 1440);
}

#[test]
fn parallel_batch_large_roster_matches_sequential() {
    let largest = parallel_batch_parity(300, 720);
    assert!(
        largest >= MIN_PARALLEL_BATCH,
        "largest batch {largest} never reached MIN_PARALLEL_BATCH, so the parallel path did not run"
    );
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
        assert!(a.hungry < 100, "resident {i} hungry {}", a.hungry);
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
pub(crate) fn island_roster() {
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
    // Visitors from the mainland come and go on the boat without a trade or
    // a home here; the roster is the island's own people.
    let residents = || s.s.data.people.iter().filter(|p| !p.is_tourist());
    for p in residents() {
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
        residents()
            .filter(|p| s.s.data.district(p.home) == 1)
            .count(),
        // Needle Cove's net mender and baker live on the Bay side.
        30
    );
    for (j, r) in s.s.data.resources.iter().enumerate() {
        assert!(s.s.resources[j].source <= r.limit);
        if r.edible {
            assert!(
                s.s.resources[j].source >= r.limit / 4,
                "{}: {} below reserve {}",
                r.key,
                s.s.resources[j].source,
                r.limit / 4
            )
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
                && ["reach", "bay"].contains(&s.s.data.rooms[j].town.as_str())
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
/// How a run is cut into `advance` calls must not show in the world: the day
/// turns at midnight whether or not the caller stopped there, so the events
/// the daily systems log (storms, wildlife, colds, orders) carry the same
/// minute and reckon the same deadlines either way.
#[test]
fn a_run_cut_into_chunks_ends_as_the_unbroken_run_does() {
    let mut whole = Sim::new(42, 15);
    whole.advance(6 * 1440);
    let want = format!("{:?}", whole.save_view());
    for chunk in [360, 1440, 100] {
        let mut cut = Sim::new(42, 15);
        while cut.s.clock.now < 6 * 1440 {
            let until = (6 * 1440).min(cut.s.clock.now + chunk);
            cut.advance(until);
        }
        // Name the first event that differs, so a failure is an event trace.
        for (a, b) in whole.s.events.iter().zip(&cut.s.events) {
            assert_eq!(
                (a.id, a.time, &a.system, &a.kind, a.actor),
                (b.id, b.time, &b.system, &b.kind, b.actor),
                "chunk {chunk}: {} / {}",
                a.detail,
                b.detail
            );
        }
        assert!(
            want == format!("{:?}", cut.save_view()),
            "a run advanced {chunk} minutes at a time diverged from the unbroken one"
        );
    }
}
/// Two runs from the same seed must log the same events, in the same order,
/// with the same payloads. This covers the decision core (decide.rs) and the
/// social fabric (fabric.rs), whose choices and feuds ride on those events.
#[test]
fn decide_fabric_replay_determinism() {
    let run = |seed: u64| {
        let mut sim = Sim::new(seed, VILLAGE);
        sim.advance(7 * 1440);
        sim.s
            .events
            .iter()
            .map(|e| format!("{e:?}"))
            .collect::<Vec<_>>()
    };
    for seed in [42, 7] {
        let (a, b) = (run(seed), run(seed));
        assert!(!a.is_empty(), "seed {seed}: no events were logged");
        assert_eq!(a.len(), b.len(), "seed {seed}: event counts differ");
        for (n, (x, y)) in a.iter().zip(&b).enumerate() {
            assert_eq!(x, y, "seed {seed}: event {n} differs between runs");
        }
    }
}
/// Completions and the midnight systems are timed, and the timers stay out of
/// the saved world: a run that reads them ends exactly as one that never does.
#[test]
fn phase_timers_cover_completions_and_daily_systems_without_saving() {
    let mut timed = Sim::new(42, 15);
    assert_eq!((timed.finish_ns, timed.daily_ns), (0, 0));
    timed.advance(1440 + 360);
    assert!(timed.finish_ns > 0, "completions were not timed");
    assert!(timed.daily_ns > 0, "daily systems were not timed");
    let mut untimed = Sim::new(42, 15);
    untimed.advance(1440 + 360);
    assert!(
        format!("{:?}", timed.snapshot()) == format!("{:?}", untimed.snapshot()),
        "reading the phase timers changed the saved state"
    );
}
/// The day's own news is stamped with the midnight it belongs to, not with the
/// minute the next resident happened to come due.
#[test]
fn the_days_own_events_are_stamped_at_midnight() {
    let mut sim = Sim::new(42, 15);
    let mut seen = 0;
    for step in 1..=30 * 4 {
        sim.advance(step * 360);
        for e in sim.s.events.iter().filter(|e| e.id > seen) {
            let daily = matches!(
                (e.system.as_str(), e.kind.as_str()),
                ("weather", "forecast" | "damage" | "aftermath") | ("nature", _)
            );
            assert!(
                !daily || e.time % 1440 == 0,
                "{}/{} at minute {}: {}",
                e.system,
                e.kind,
                e.time,
                e.detail
            );
        }
        seen = sim.s.stats.events;
    }
}
#[test]
fn residents_are_found_out_on_the_island_between_towns() {
    // Far landmarks are rooms joined by regional trails, so a walker can be
    // anywhere along the way, not only inside a settlement.
    let mut s = Sim::new(42, VILLAGE);
    let trails: Vec<Id> = (0..s.s.data.rooms.len())
        .filter(|&j| matches!(s.s.data.rooms[j].portal, Portal::Trail))
        .collect();
    assert!(trails.len() >= 5, "{} outposts", trails.len());
    let centres: Vec<[f64; 2]> = s.s.data.town_sites().iter().map(|t| t.at).collect();
    let mut remote = 0;
    let mut at_outpost = 0;
    let mut farthest = 0f64;
    for t in (60..=1440 * 28).step_by(10) {
        s.advance(t);
        for i in 0..VILLAGE {
            let p = s.position(i);
            let near = centres
                .iter()
                .map(|c| (c[0] - p.xyz[0]).hypot(c[1] - p.xyz[1]))
                .fold(f64::MAX, f64::min);
            if near > 1500. {
                remote += 1;
                farthest = farthest.max(near);
            }
            if trails.contains(&s.get(i).room) {
                at_outpost += 1;
            }
        }
    }
    println!("remote samples {remote}, at outposts {at_outpost}, farthest {farthest:.0} m");
    assert!(remote > 0 && at_outpost > 0);
    // The trail is worn like any street.
    let worn =
        s.s.data
            .streets()
            .iter()
            .zip(&s.s.surfaces)
            .filter(|(street, surface)| {
                surface.passes > 0
                    && centres
                        .iter()
                        .all(|c| (c[0] - street.a[0]).hypot(c[1] - street.a[1]) > 1500.)
            })
            .count();
    assert!(worn > 0, "no trail segment was walked");
}
#[test]
fn basalt_is_cut_at_the_cut() {
    // The workshop's harvest is a real trip: the worker walks the trail to the
    // outpost room, works there, and the stone is gathered from that shift.
    let mut s = Sim::new(42, VILLAGE);
    let basalt =
        s.s.data
            .resources
            .iter()
            .position(|r| r.key == "basalt")
            .unwrap();
    let field = s.s.data.resources[basalt]
        .field
        .expect("Basalt Cut is an outpost");
    let (mut shifts, mut minutes) = (0, 0u64);
    for t in (60..=1440 * 14).step_by(10) {
        s.advance(t);
        for i in 0..VILLAGE {
            let a = s.get(i);
            if a.room == field && a.act == Act::Work {
                shifts += 1;
                minutes += 10;
            }
        }
    }
    let harvested = s.s.stats.harvested[basalt];
    println!("basalt: {shifts} samples at the cut ({minutes} min), {harvested} kg harvested");
    assert!(shifts > 0 && harvested > 0);
}

#[test]
fn basalt_cut_is_worked_most_weeks() {
    // The trip to the Cut is part of the workshop week, not a one-off: in a
    // month on seed 42 someone works there in most of the four full weeks.
    let mut s = Sim::new(42, VILLAGE);
    let basalt =
        s.s.data
            .resources
            .iter()
            .position(|r| r.key == "basalt")
            .unwrap();
    let field = s.s.data.resources[basalt].field.unwrap();
    let mut weeks = [0u32; 5];
    for t in (60..=1440 * 30).step_by(10) {
        s.advance(t);
        if (0..VILLAGE).any(|i| {
            let a = s.get(i);
            a.room == field && a.act == Act::Work
        }) {
            weeks[(t / (1440 * 7)) as usize] += 1;
        }
    }
    println!("samples at the Basalt Cut by week: {weeks:?}");
    let worked = weeks[..4].iter().filter(|&&w| w > 0).count();
    assert!(worked >= 3, "the Cut was worked in {worked} of 4 weeks");
}

#[test]
fn hub_residents_visit_the_small_settlements() {
    let mut sim = Sim::new(42, VILLAGE);
    let data = &sim.s.data;
    let bay = data
        .settlements
        .iter()
        .position(|t| t.key == "bay")
        .unwrap();
    let destinations: Vec<_> = ["light", "kittiwake"]
        .iter()
        .map(|key| data.settlements.iter().position(|t| t.key == *key).unwrap())
        .collect();
    let mut visited = [false; 2];
    for t in (15..=30 * 1440).step_by(15) {
        sim.advance(t);
        for i in 0..VILLAGE {
            if sim.s.data.district(sim.s.data.people[i].home) != bay {
                continue;
            }
            for (k, &destination) in destinations.iter().enumerate() {
                if sim.get(i).room == sim.s.data.index.towns[destination].gather {
                    visited[k] = true;
                }
            }
        }
        if visited == [true, true] {
            break;
        }
    }
    assert_eq!(
        visited,
        [true, true],
        "Bay residents should visit both small settlements"
    );
}

pub(super) fn sail_to_fishing_ground(sim: &mut Sim, crew: Id, resource: Id) -> (Id, Id) {
    let water = sim.s.data.resources[resource].field.unwrap();
    let harbor = sim.s.data.rooms[water].parent;
    relocate(sim, crew, harbor);
    sim.board(crew, harbor, false)
        .expect("a ready fishing boat");
    relocate(sim, crew, water);
    sim.arrive_by_boat(crew, water, 1);
    (water, harbor)
}

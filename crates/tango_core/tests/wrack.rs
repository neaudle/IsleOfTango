// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Gales: that they are seen coming, what they do to a rover, and what comes of
//! the glass floats they leave.

use crate::new_game;
use tango_core::cargo::{ADRIFT, Item, ItemKind};
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::homes;
use tango_core::pasts::{Event, Hand};
use tango_core::island::START;
use tango_core::rover::Controls;
use tango_core::weather::{Gale, Sky};

const IDLE: Controls = Controls::IDLE;

fn run(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&IDLE, 1.0 / 60.0);
    }
}

fn first(game: &Game) -> Gale {
    game.weather.gale_next(game.clock).expect("there is always another")
}

/// Put the clock to some time, with everybody where that has them.
fn at(game: &mut Game, clock: f64) {
    game.clock = clock;
    game.look_up();
    game.gather();
}

fn ashore(game: &Game) -> Vec<usize> {
    (0..game.items.len()).filter(|&i| game.items[i].kind == ItemKind::GlassFloat && game.items[i].pos != ADRIFT).collect()
}

#[test]
fn a_gale_is_seen_coming_and_there_is_time_between_two() {
    let game = new_game();
    let mut from = game.clock;
    for k in 0..12 {
        let gale = game.weather.gale_next(from).unwrap();
        assert!(gale.from - from > 4.0 * 3600.0, "gale {k} comes out of nowhere");
        assert_eq!(game.weather.signal(gale.from - 5.2 * 3600.0), 0.0);
        assert_eq!(game.weather.signal(gale.from - 4.0 * 3600.0), 1.0);
        let middle = (gale.from + gale.to) * 0.5;
        assert_eq!((game.weather.signal(middle), game.weather.gale(middle)), (1.0, 1.0));
        assert_eq!(game.weather.at(middle, START, 20.0).word(), Some("GALE"));
        assert!(game.weather.gale(gale.from + 60.0) < 0.01 && game.weather.gale(gale.to - 60.0) < 0.01);
        assert_eq!(game.weather.signal(gale.to + 3600.0), 0.0);
        from = gale.to;
    }
}

#[test]
fn it_shoves_a_rover_in_the_open_and_leaves_a_parked_one_where_it_is() {
    let mut game = new_game();
    game.place_rover(Vec2::new(2597.0, 2380.0), 0.0);
    let gale = first(&game);
    at(&mut game, (gale.from + gale.to) * 0.5);
    let was = game.rover.pos;
    run(&mut game, 20.0);
    let went = game.rover.pos.distance(was);
    assert!(went < 0.6 && !game.rover.tipped(), "it went {went} m by itself");
    // Straight ahead at a fair pace, hands off the wheel.
    let drift = |game: &mut Game| {
        game.place_rover(Vec2::new(2597.0, 2384.0), 0.0);
        run(game, 1.0);
        let from = game.rover.pos.x;
        for _ in 0..150 {
            game.tick(&Controls { throttle: 0.6, ..IDLE }, 1.0 / 60.0);
        }
        (game.rover.pos.x - from).abs()
    };
    let blown = drift(&mut game);
    at(&mut game, gale.from - 3600.0);
    let still = drift(&mut game);
    println!("parked {went}, blown {blown}, still {still}");
    assert!(blown > still + 0.15 && blown < 5.0, "{blown} m off its line in a gale and {still} m before it");
}

#[test]
fn nobody_stays_out_in_one() {
    let mut game = new_game();
    let gale = first(&game);
    at(&mut game, gale.from);
    run(&mut game, 330.0);
    let out: Vec<_> = game.people.iter().filter(|p| p.outdoors()).map(|p| (p.name, p.doing)).collect();
    assert!(out.is_empty(), "{out:?}");
}

#[test]
fn it_leaves_floats_on_the_shore() {
    let mut game = new_game();
    let gale = first(&game);
    at(&mut game, gale.to + 1.0);
    run(&mut game, 0.5);
    let lie = ashore(&game);
    assert!(lie.len() >= 5, "{} came in", lie.len());
    let near = |i: &&usize| game.items[**i].pos.xz().distance(START) < 1420.0;
    assert!(lie.iter().filter(near).count() >= 3);
    for &i in &lie {
        let at = game.items[i].pos;
        let first = game.pasts.of_item(i).next().unwrap();
        assert_eq!(first.event, Event::WashedUp);
        assert!(first.at.distance(at.xz()) < 1.0);
        assert!((0.1..1.2).contains(&(at.y - 0.13)) && game.world.dry(at.x, at.z), "one at {at}");
    }
}

#[test]
fn somebody_goes_down_for_one() {
    let mut game = new_game();
    let mut gale = first(&game);
    // The fifth leaves a float within walking distance. In the first a float
    // simply drifts back out to sea, which used to count as somebody fetching it.
    for _ in 1..5 {
        gale = game.weather.gale_next(gale.to).unwrap();
    }
    at(&mut game, gale.to + 1.0);
    run(&mut game, 0.5);
    let lie = ashore(&game);
    // The first dry light after it.
    let mut morning = gale.to;
    while !(400.0..700.0).contains(&((morning / 60.0) % 1440.0)) || game.weather.at(morning, START, 5.0).rain > 0.0 {
        morning += 600.0;
    }
    at(&mut game, morning);
    run(&mut game, 240.0);
    let mut fetched = 0;
    for i in lie {
        let mut history = game.pasts.of_item(i);
        let shore = history.next().unwrap();
        assert_eq!(shore.event, Event::WashedUp);
        if game.wrack.has(i) {
            let trip = history.next().unwrap();
            assert!(matches!(trip.by, Hand::Person(_)));
            assert!(matches!(trip.event, Event::Carried { from, metres }
                if from.distance(shore.at) < 2.0 && metres > 50.0));
            assert!(trip.at.distance(game.items[i].pos.xz()) < 1.0);
            fetched += 1;
        }
        assert!(history.next().is_none(), "tidal drift is not a delivery");
    }
    assert!((1..=2).contains(&fetched));
}

#[test]
fn the_beach_belongs_to_the_float_even_when_stock_is_reordered() {
    use crate::save::reopen;
    use tango_core::game::save::snapshot;
    let mut game = new_game();
    game.wash_up(1, Vec2::X);
    let floats = ashore(&game);
    let (i, j) = (floats[0], floats[1]);
    let first = *game.pasts.of_item(i).next().unwrap();
    let saved = snapshot(&game).unwrap();
    let (same, exact) = reopen(&saved).unwrap();
    assert!(exact);
    assert_eq!(same.pasts.of_item(i).next(), Some(&first));

    // Exchange the tags in the old stock list, leaving its indices intact.
    let mut old = same;
    (old.items[i].tag, old.items[j].tag) = (old.items[j].tag.clone(), old.items[i].tag.clone());
    let saved = snapshot(&old).unwrap();
    let (live, exact) = reopen(&saved).unwrap();
    assert!(exact && snapshot(&live).unwrap() == saved);
    // A separate schema change still has to remap the history by tag.
    let changed = crate::save::body(&saved).replace(",works_timer:", ",obsolete:true,works_timer:");
    let (moved, exact) = reopen(&crate::save::sealed(&changed)).unwrap();
    assert!(!exact);
    assert_eq!(moved.pasts.of_item(j).next(), Some(&first));
    assert_ne!(moved.pasts.of_item(i).next(), Some(&first));

    game.clock += 86400.0;
    game.wash_up(2, Vec2::Y);
    let mut next = game.pasts.of_item(i);
    assert_eq!(next.next().unwrap().when, game.clock);
    assert!(next.next().is_none());
}

#[test]
fn one_brought_to_a_door_is_hung_up_and_stays_there() {
    let mut game = new_game();
    game.force_sky(Some(Sky::FAIR));
    let i = game.items.iter().position(|it| it.tag == "float-3").unwrap();
    // Brought to the door of a house on the flat, where a float lies where it is put.
    let yard = |p: &tango_core::people::Resident| p.house.map(|h| homes::out(&game.world.obstacles[h], Vec2::new(1.5, game.world.obstacles[h].half.z + 4.0), 0.0));
    let flat = |p: &tango_core::people::Resident| yard(p).is_some_and(|at| game.world.slope_at(at.x, at.z) < 0.08);
    let who = game.people.iter().position(|p| !p.young && !p.outdoors() && flat(p)).unwrap();
    let door = game.people[who].door;
    let out = yard(&game.people[who]).unwrap();
    let lies = Item::on_ground(ItemKind::GlassFloat, &game.world, out.x, out.z, 0.0);
    game.items[i].stand(lies.pos, lies.rot);
    game.items[i].carried = false;
    for _ in 0..90 {
        run(&mut game, 1.0);
        if game.wrack.has(i) {
            break;
        }
    }
    let up = game.items[i].pos;
    assert!(game.wrack.has(i) && up.xz().distance(door) < 9.0, "at {up}, {:?}", game.people[who].doing);
    run(&mut game, 5.0);
    assert_eq!(game.items[i].pos, up);
    // Still there when the island is opened again, by this build or by another.
    let saved = tango_core::game::save::snapshot(&game).unwrap();
    let old = crate::save::body(&saved).replace(",works_timer:", ",dances:[1,2],works_timer:");
    for (data, same) in [(saved.clone(), true), (crate::save::sealed(&old), false)] {
        let (mut open, exactly) = crate::save::reopen(&data).unwrap();
        assert_eq!(exactly, same);
        run(&mut open, 1.0);
        assert!(open.wrack.has(i) && open.items[i].pos == up, "at {}", open.items[i].pos);
    }
}

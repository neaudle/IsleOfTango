// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Things people are making out of doors (`makings.rs`), and the table by the Quay that is one.

use crate::new_game;
use tango_core::cargo::ItemKind;
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island::plans::PLANS;
use tango_core::people::news::Deed;
use tango_core::people::{Doing, heading_to};
use tango_core::rover::Controls;
use tango_core::weather::Sky;

/// A dry day at this hour, with the rover somewhere out of it.
fn at_hour(hour: f64) -> Game {
    let mut game = new_game();
    game.place_rover(Vec2::new(2300.0, 2300.0), 0.0);
    game.force_sky(Some(Sky::FAIR));
    game.clock = (3.0 * 24.0 + hour) * 3600.0;
    game.gather();
    game.look_up();
    game
}

fn until(game: &mut Game, most: f32, what: &str, so: impl Fn(&Game) -> bool) {
    for _ in 0..(most * 2.0) as usize {
        if so(game) {
            return;
        }
        for _ in 0..10 {
            game.tick(&Controls::default(), 0.05);
        }
    }
    panic!("not {what} after {most} s: {:?} {:?}", game.makings.all[0].pieces, game.asking.now);
}

fn on(game: &Game) -> usize {
    game.makings.all[0].pieces.iter().flatten().count()
}

fn maker(game: &Game) -> usize {
    game.people.iter().position(|p| p.name == "Marit").unwrap()
}

#[test]
fn she_nails_on_what_she_has_and_asks_a_rover_for_the_rest() {
    let mut game = at_hour(10.0);
    // Or she stops for a sit down on her way home.
    game.sitting.places.iter_mut().for_each(|p| p.seats.clear());
    until(&mut game, 150.0, "begun", |g| on(g) == 1);
    let first = game.makings.all[0].pieces[0].unwrap();
    assert_eq!(game.items[first].tag, "timber-a");
    let top = game.items[first].pos;
    // It is there to run into, and what is still to come is not.
    let solid = |g: &Game, at: Vec3| g.world.solids_near(at.x, at.z).any(|o| o.centre.distance(at) < 0.01);
    assert!(solid(&game, top) && !solid(&game, top + Vec3::Z * 0.285));
    until(&mut game, 90.0, "home", |g| !g.people[maker(g)].outdoors());
    assert_eq!(on(&game), 1);

    let who = maker(&game);
    let (door, by) = (game.people[who].door, game.waits_at(game.people[who].house.unwrap()));
    let at = by + (by - door).normalize() * 3.0;
    game.place_rover(at, heading_to(door - at));
    // There may be a board off her house as well, and that is nothing to do with this.
    game.siding.gaps.clear();
    crate::asking::ask(&mut game, who);
    until(&mut game, 60.0, "asking", |g| g.people.iter().any(|p| matches!(p.doing, Doing::Asking(_))));
    let plea = game.people[game.asking.now.unwrap().who].plea.unwrap();
    assert_eq!(plea.what, ItemKind::Timber);
    assert!(plea.goes.xz().distance(PLANS[0].at) < 0.1);
    let seen = plea.seen.expect("she knows where there is more");
    assert!(game.items.iter().any(|it| it.kind == ItemKind::Timber && it.pos.distance(seen) < 1.0));
}

#[test]
fn a_trailer_load_brought_to_it_is_a_table_by_the_end_of_the_morning() {
    let mut game = at_hour(9.0);
    // Backed on to the grass beside it.
    let at = PLANS[0].at + Vec2::new(-4.6, 0.0);
    game.place_rover(at, 0.0);
    let trailer = tango_core::trailer::Trailer::behind(&game.world, &game.rover);
    let bed = trailer.body.pos;
    game.trailer = Some(trailer);
    let more: Vec<usize> = (0..game.items.len()).filter(|&i| game.items[i].kind == ItemKind::Timber && game.items[i].tag != "timber-a").take(4).collect();
    let across = tango_core::glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    for (k, &i) in more.iter().enumerate() {
        game.items[i].stand(bed + Vec3::Y * (0.32 + 0.07 * k as f32), across);
        game.items[i].favour = 1.0;
    }
    until(&mut game, 6.0, "loaded", |g| more.iter().all(|&i| g.on_trailer(i)));
    until(&mut game, 420.0, "done", |g| g.makings.all[0].done());
    assert!(game.people.iter().any(|p| p.news.iter().any(|n| n.deed == Deed::Finished)));
}

/// An empty trailer standing by is a lift home, unless the next piece is there on the rover.
#[test]
fn she_does_not_ride_off_on_what_brought_the_next_one() {
    let rides = |with: bool| {
        let mut game = at_hour(10.0);
        // Too far off for her to help herself to what is on it.
        let at = PLANS[0].at + Vec2::new(8.0, 4.0);
        game.place_rover(at, 0.0);
        game.trailer = Some(tango_core::trailer::Trailer::behind(&game.world, &game.rover));
        if with {
            let i = game.items.iter().position(|it| it.tag == "timber-b").unwrap();
            let bed = tango_core::cargo::on_rack(&game.rover, game.items[i].half);
            game.items[i].stand(bed, game.rover.rot * tango_core::glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
        }
        until(&mut game, 150.0, "begun", |g| on(g) == 1);
        let who = maker(&game);
        (0..160).any(|_| {
            (0..10).for_each(|_| game.tick(&Controls::default(), 0.05));
            matches!(game.people[who].doing, Doing::Boarding | Doing::Riding)
        })
    };
    assert!(rides(false), "it is a long enough way home to want a lift");
    assert!(!rides(true));
}

/// Three of them, driven up to nose on and picked up one after another, and away with them round a bend.
#[test]
fn chompy_loads_them_and_they_ride() {
    use std::sync::Arc;
    use tango_core::cargo::Item;
    use tango_core::chompy::{Task, cannot_reach};
    use tango_core::world::{Surface, World};
    let mut game = Game::in_world(Arc::new(World::bench(Surface::Grass, 0.0, 0.0)), Vec2::splat(1000.0), 0.0);
    game.trailer = Some(tango_core::trailer::Trailer::behind(&game.world, &game.rover));
    let run = |g: &mut Game, throttle: f32, steer: f32, s: f32| {
        let input = Controls { throttle, steer, handbrake: throttle == 0.0, ..Controls::IDLE };
        (0..(s * 60.0) as usize).for_each(|_| g.tick(&input, 1.0 / 60.0));
    };
    run(&mut game, 1.0, 0.0, 1.0);
    run(&mut game, 0.0, 0.0, 4.0);
    for k in 0..3 {
        let by = game.rover.pos + game.rover.rot * Vec3::new(0.0, 0.0, -0.85);
        game.items.insert(k, Item::on_ground(ItemKind::Timber, &game.world, by.x, by.z, game.rover.heading() + std::f32::consts::FRAC_PI_2));
        run(&mut game, 0.0, 0.0, 0.5);
        game.arm.chompy.start(Task::Fetch(k));
        run(&mut game, 0.0, 0.0, 7.0);
        assert_eq!(game.arm.chompy.task, Task::Carry, "number {k} is at {}", game.items[k].pos - game.rover.pos);
        let bed = game.trailer.as_ref().unwrap().body.clone();
        let rack = tango_core::cargo::rack_centre(&bed);
        let spots = (0..8).map(|n| rack + bed.rot * Vec3::new(0.0, 0.14 + 0.06 * k as f32, -0.1 - 0.05 * n as f32));
        let spot = spots.into_iter().find(|&s| cannot_reach(&game.arm, &game.world, &game.rover, &game.items, Some(k), s).is_none());
        game.arm.chompy.start(Task::Lay(spot.expect("somewhere on it is near enough")));
        run(&mut game, 0.0, 0.0, 7.0);
        assert!(game.arm.held.is_none() && game.on_trailer(k), "number {k} is at {}, and the bed at {rack}", game.items[k].pos);
    }
    let from = game.rover.pos;
    for steer in [0.0, 0.35, -0.35] {
        run(&mut game, 0.5, steer, 2.0);
    }
    assert!(game.rover.pos.distance(from) > 6.0 && (0..3).all(|i| game.on_trailer(i)), "{} on it", (0..3).filter(|&i| game.on_trailer(i)).count());
}

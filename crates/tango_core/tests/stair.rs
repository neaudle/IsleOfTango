// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Stair: the east island's flight of steps, the ways up and down it, and
//! the hay that is left out on the treads.

use tango_core::cargo::ItemKind;
use tango_core::flock::{Flock, WALK};
use tango_core::game::events::FlockEvent::Fed;
use tango_core::game::{Driver, Event, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island::{self, stair};
use tango_core::people;
use tango_core::rover::Controls;
use tango_core::weather::Sky;

fn path(road: &str) -> Vec<Vec2> {
    let world = crate::shared_island();
    world.roads.iter().find(|r| r.name == road).expect(road).pts.iter().map(|p| p.xz()).collect()
}

fn hay(game: &Game, tag: &str) -> usize {
    island::tagged(&game.items, tag).expect("the hay")
}

/// A rover as it comes from the depot, along a road: did it get there?
fn drives(path: Vec<Vec2>, limit: f32) -> Result<Game, String> {
    let d = path[3] - path[0];
    let mut game = Game::in_world(crate::shared_island(), path[1], d.x.atan2(-d.y));
    game.force_sky(Some(Sky::FAIR));
    game.truck = None;
    // It starts on the second point: the first is behind it.
    let mut driver = Driver::along(path[2..].to_vec(), 3.0);
    for _ in 0..(limit * 60.0) as usize {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
        if driver.arrived() {
            return Ok(game);
        }
    }
    Err(format!("it got no further than {}", game.rover.pos))
}

#[test]
fn it_is_a_flight_of_steps_with_level_ground_between() {
    let world = crate::shared_island();
    // Runs of steep and level, in points of the road 4 m apart.
    let mut runs: Vec<(bool, usize)> = Vec::new();
    for w in path(stair::STAIR).windows(2) {
        let grade = (world.height(w[1].x, w[1].y) - world.height(w[0].x, w[0].y)) / w[0].distance(w[1]);
        let steep = grade < -0.25;
        match runs.last_mut() {
            Some((was, n)) if *was == steep => *n += 1,
            _ => runs.push((steep, 1)),
        }
    }
    let count = |steep: bool| runs.iter().filter(|(s, n)| *s == steep && *n >= 5).count();
    assert!(count(true) >= 4 && count(false) >= 4, "not much of a stair: {runs:?}");
}

#[test]
fn a_plain_rover_goes_down_the_stair_and_out_to_the_edge_and_back() {
    let edge = path("Edge Track");
    let back: Vec<Vec2> = edge.iter().rev().copied().collect();
    std::thread::scope(|s| {
        let runs = [("down the Stair", path(stair::STAIR)), ("out to Far Edge", edge), ("home from Far Edge", back)].map(|(what, way)| (what, s.spawn(|| drives(way, 420.0))));
        for (what, run) in runs {
            let end = run.join().unwrap().unwrap_or_else(|e| panic!("{what}: {e}"));
            assert!((end.rover.rot * Vec3::Y).y > 0.7, "{what}: it ended on its side");
        }
    });
}

#[test]
fn far_edge_looks_over_a_drop() {
    let world = crate::shared_island();
    let at = world.places.iter().find(|p| p.name == stair::FAR_EDGE).unwrap().pos;
    let top = world.height(at.x, at.y);
    let low = (0..32).map(|k| at + Vec2::from_angle(k as f32 * 0.196) * 75.0).map(|p| world.height(p.x, p.y)).fold(f32::MAX, f32::min);
    assert!(top - low > 60.0, "it only falls {:.0} m", top - low);
}

#[test]
fn hay_waits_on_the_brink_and_one_push_sends_it() {
    let road = path(stair::STAIR);
    let mut game = Game::in_world(crate::shared_island(), road[20], 1.6);
    game.force_sky(Some(Sky::FAIR));
    let i = hay(&game, "hay-first-step");
    let seat = game.items[i].pos;
    let from = road.iter().copied().rfind(|p| p.x < seat.x - 4.0).unwrap();
    let way = seat.xz() - from;
    game.place_rover(from, way.x.atan2(-way.y));
    game.items[i].wake();
    for _ in 0..60 * 5 {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
    assert!(game.items[i].pos.distance(seat) < 0.6, "it would not wait: {} from {seat}", game.items[i].pos);
    // Straight at it, and stop short of going down after it.
    let mut there = false;
    for _ in 0..60 * 60 {
        there |= game.rover.pos.x > seat.x + 5.0 ||game.items[i].pos.y < seat.y - 1.0;
        let aim = Driver::along(vec![game.items[i].pos.xz(), game.items[i].pos.xz() + way], 1.6).controls(&game.rover);
        let push = Controls { handbrake: true, ..Controls::default() };
        game.tick(if there { &push } else { &aim }, 1.0 / 60.0);
    }
    let at = game.items[i].pos;
    assert!(at.y < seat.y - 20.0, "it went from {seat} to {at}, the rover is at {}", game.rover.pos);
}

#[test]
fn sheep_come_to_hay_that_is_brought_and_go_home_all_the_same() {
    let mut game = Game::in_world(crate::shared_island(), Vec2::new(2300.0, 2500.0), 0.0);
    let world = game.world.clone();
    let mut herd = game.flock.take().unwrap();
    let at_hour = |game: &mut Game, hour: f64| {
        game.clock = 3.0 * 86_400.0 + hour * 3600.0;
        people::settle(&mut game.people, &game.world, game.clock);
        game.minute_of_day()
    };
    // The hour stands still while they make up their minds.
    let pass = |game: &mut Game, herd: &mut Flock, minute: f32, seconds: usize| {
        let mut seen: Vec<Event> = Vec::new();
        for _ in 0..seconds * 4 {
            herd.step(&world, &mut [&mut game.rover], &game.people, &game.items, minute, 0.25, &mut seen);
        }
        seen
    };
    let near = |herd: &Flock, at: Vec2| herd.sheep.iter().filter(|s| s.at().distance(at) < 4.5).count();
    let morning = at_hour(&mut game, 10.0);
    herd.settle(&world, morning);
    let i = hay(&game, "hay-ramsfold");
    // Where it is left, it is nothing to them.
    assert!(pass(&mut game, &mut herd, morning, 60).is_empty());
    assert_eq!(near(&herd, game.items[i].pos.xz()), 0, "they are at it already");
    let to = WALK + Vec2::new(24.0, 4.0);
    game.items[i].pos = Vec3::new(to.x, world.height(to.x, to.y) + ItemKind::Hay.build().0.y, to.y);
    let seen = pass(&mut game, &mut herd, morning, 90);
    assert!(near(&herd, to) >= 8, "only {} came", near(&herd, to));
    assert_eq!(seen, [Event::Flock(Fed)]);
    // It does not keep them out at night.
    let night = at_hour(&mut game, 22.0);
    pass(&mut game, &mut herd, night, 240);
    assert_eq!(herd.penned(), herd.sheep.len());
}

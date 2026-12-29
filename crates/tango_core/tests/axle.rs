// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The trailing axle: found below the Goat Track, bolted on at a post, and
//! what two more wheels buy and cost.

use std::sync::{Arc, OnceLock};
use tango_core::cargo::{rack_centre, Item, ItemKind};
use tango_core::game::Game;
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::kit::{Fitting, Mount, Spot, Turn};
use tango_core::rover::{Controls, GRAVITY};
use tango_core::world::{Surface, World};

const GO: Controls = Controls { throttle: 1.0, steer: 0.0, handbrake: false, right: false, reach: 0.0, wrist: 0.0 };
const IDLE: Controls = Controls { throttle: 0.0, ..GO };

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

fn bench(on: Surface, grade: f32, six: bool) -> Game {
    let mut game = crate::all_wheels(Game::in_world(Arc::new(World::bench(on, 0.0, grade)), Vec2::splat(1000.0), 0.0));
    if six {
        game.items.push(Item::at(ItemKind::Axle, game.rover.pos + Vec3::X * 3.0, game.rover.rot).tagged("kit-axle"));
        game.fit(Fitting::Axle);
        assert!(game.rover.spec.axle && game.rover.wheels.len() == 6);
    }
    run(&mut game, IDLE, 1.5);
    game
}

fn island_game() -> Game {
    static WORLD: OnceLock<Arc<World>> = OnceLock::new();
    Game::in_world(WORLD.get_or_init(|| Arc::new(World::new(42))).clone(), island::START, island::START_HEADING)
}

#[test]
fn it_stands_level_on_all_six() {
    let game = bench(Surface::Asphalt, 0.0, true);
    let r = &game.rover;
    assert_eq!(r.grounded_wheels(), 6);
    assert!(r.up().y > 0.999, "leaning: {}", r.up());
    let held: f32 = r.wheels.iter().map(|w| w.load).sum();
    assert!((held - r.spec.mass * GRAVITY).abs() < 4.0, "{held} N under {} kg", r.spec.mass);
    assert!(r.wheels.iter().all(|w| w.load > 25.0), "a wheel is only along for the ride: {:?}", r.wheels.iter().map(|w| w.load).collect::<Vec<_>>());
    assert!(r.vel.length() < 0.01);
}

#[test]
fn it_climbs_what_four_wheels_cannot_and_pays_for_it_in_the_corners() {
    // From a standstill with a heavy load, up a track as steep as the easier
    // half of the Goat Track.
    let climbed = |six: bool| {
        let mut game = bench(Surface::Dirt, -0.25, six);
        let mut load = Item::at(ItemKind::Parcel, game.rover.pos + game.rover.rot * Vec3::new(0.0, 0.25, 0.1), game.rover.rot);
        load.mass = 14.0;
        game.items.push(load);
        run(&mut game, IDLE, 1.0);
        let from = game.rover.pos;
        run(&mut game, GO, 5.0);
        (game.rover.pos.y - from.y) / 0.25
    };
    let turned = |six: bool| {
        let mut game = bench(Surface::Asphalt, 0.0, six);
        let turn = Controls { throttle: 0.3, steer: 1.0, ..GO };
        run(&mut game, turn, 2.0);
        let (from, was) = (game.rover.heading(), game.rover.odometer);
        run(&mut game, turn, 0.5);
        let by = (game.rover.heading() - from).rem_euclid(std::f32::consts::TAU);
        (game.rover.odometer - was) / by
    };
    let drawn = |six: bool| {
        let mut game = bench(Surface::Grass, 0.0, six);
        run(&mut game, GO, 2.0);
        let was = (game.rover.battery_wh, game.rover.odometer);
        run(&mut game, GO, 4.0);
        ((was.0 - game.rover.battery_wh) / (game.rover.odometer - was.1), game.rover.speed())
    };
    let (four, six) = (climbed(false), climbed(true));
    let (tight, wide) = (turned(false), turned(true));
    let (little, much) = (drawn(false), drawn(true));
    assert!(four < 1.0 && six > 4.0, "climb: {four} -> {six}");
    assert!(wide > tight * 1.2 && wide < tight * 3.0, "turning radius: {tight} -> {wide}");
    assert!(much.0 > little.0 * 1.1, "Wh/m: {little:?} -> {much:?}");
}

#[test]
fn the_deck_behind_carries_a_load_the_lid_has_no_room_for() {
    let mut game = bench(Surface::Grass, 0.0, true);
    let (front, back) = game.rover.spec.rack();
    assert!(back - front > 0.75, "{front}..{back}");
    // One over the lid, one wholly on the deck over the trailing wheels.
    let r = &game.rover;
    let top = r.spec.body_offset.y + r.spec.body_half.y;
    let stand = |z: f32| {
        let mut it = Item::at(ItemKind::Parcel, Vec3::ZERO, r.rot);
        it.pos = r.pos + r.rot * Vec3::new(0.0, top + it.half.y + 0.01, z);
        it
    };
    let (a, b) = (stand(0.05), stand(0.47));
    let first = game.items.len();
    game.items.extend([a, b]);
    run(&mut game, IDLE, 1.0);
    run(&mut game, Controls { throttle: 0.6, ..GO }, 4.0);
    run(&mut game, Controls { throttle: 0.4, steer: 0.7, ..GO }, 3.0);
    run(&mut game, IDLE, 2.0);
    for i in first..first + 2 {
        assert!(game.aboard(i), "{} fell off", i - first);
        let at = game.rover.rot.inverse() * (game.items[i].pos - game.rover.pos);
        assert!((at.y - top - game.items[i].half.y).abs() < 0.02, "it sank or floats: {at}");
    }
}

#[test]
fn only_the_spanners_put_it_on() {
    let mut game = island_game();
    let i = island::tagged(&game.items, "kit-axle").unwrap();
    assert!(!game.kit.has(Fitting::Axle) && game.rover.wheels.len() == 4);
    // Set down on the lid it rides there like any other load.
    game.items[i].pos = game.rover.pos + game.rover.rot * Vec3::new(0.0, 0.29, 0.06);
    game.items[i].rot = game.rover.rot;
    run(&mut game, IDLE, 2.0);
    assert!(game.aboard(i) && !game.kit.has(Fitting::Axle));
    // At the depot's post it goes on, and comes off again beside the rover.
    game.place_rover(game.world.places[0].pos, 2.0);
    game.items[i].pos = game.rover.pos + Vec3::new(1.5, 0.2, 0.0);
    run(&mut game, IDLE, 2.0);
    assert!(game.at_post(), "not parked at the depot");
    game.bench_put(i, Spot::On).unwrap();
    run(&mut game, IDLE, 1.0);
    assert_eq!((game.rover.wheels.len(), game.rover.grounded_wheels()), (6, 6));
    // The crane can stand right out at the end of it.
    let crane = game.item_of(ItemKind::Crane).unwrap();
    game.bench_put(crane, Spot::At(Mount::new(0, 28, Turn::Tail))).unwrap();
    run(&mut game, IDLE, 1.0);
    assert!(game.arm.spec.base.z > 0.5);
    game.bench_put(i, Spot::Ground).unwrap();
    run(&mut game, IDLE, 1.0);
    assert!(!game.items[i].carried && game.rover.wheels.len() == 4 && game.arm.spec.base.z < 0.3);
    assert_eq!(game.rover.grounded_wheels(), 4);
}

#[test]
fn the_crane_lifts_it_onto_the_lid_from_behind_or_from_the_end() {
    for turn in [0.0, std::f32::consts::FRAC_PI_2] {
        let mut game = bench(Surface::Asphalt, 0.0, false);
        let rot = game.rover.rot * Quat::from_rotation_y(turn);
        game.items.push(Item::at(ItemKind::Axle, game.rover.pos + game.rover.rot * Vec3::new(0.0, 0.0, -0.95), rot).tagged("kit-axle"));
        let i = game.items.len() - 1;
        run(&mut game, IDLE, 1.0);
        let work = |game: &mut Game, to_lid: bool| {
            for _ in 0..360 {
                let r = &game.rover;
                let to = if to_lid { rack_centre(r) + r.up() * 0.17 } else { game.items[i].pos };
                let reach = game.arm.steer_to(&game.rover, to).expect("out of reach");
                game.tick(&Controls { reach, ..IDLE }, 1.0 / 60.0);
            }
        };
        work(&mut game, false);
        assert_eq!(game.claw_close(), Some(i), "turned {turn}");
        work(&mut game, true);
        game.claw_open();
        run(&mut game, IDLE, 2.0);
        assert!(game.aboard(i) && !game.rover.tipped(), "turned {turn}: at {}", game.rover.rot.inverse() * (game.items[i].pos - game.rover.pos));
        // And it stays there on the way to a post.
        run(&mut game, Controls { throttle: 0.5, ..GO }, 4.0);
        assert!(game.aboard(i), "turned {turn}: lost on the road");
    }
}

#[test]
fn unlocking_the_tail_tightens_a_yard_turn() {
    let turn = |spot| {
        let mut game = island_game();
        game.fit(Fitting::Axle);
        run(&mut game, IDLE, 1.5);
        let i = island::tagged(&game.items, "kit-axle").unwrap();
        game.bench_put(i, spot).unwrap();
        let r = &game.rover;
        let tail = |r: &tango_core::rover::Rover| r.pos - r.forward() * 0.6;
        let (start, right) = (tail(r), r.rot * Vec3::X);
        let input = Controls { throttle: 0.3, steer: 1.0, ..GO };
        run(&mut game, input, 0.8);
        let swing = (start - tail(&game.rover)).dot(right);
        let (heading, distance) = (game.rover.heading(), game.rover.odometer);
        run(&mut game, input, 1.0);
        let r = &game.rover;
        let radius = (r.odometer - distance) / (r.heading() - heading).rem_euclid(std::f32::consts::TAU);
        assert!(!r.tipped());
        (radius, swing)
    };
    let (wide, pinned) = turn(Spot::On);
    let (tight, free) = turn(Spot::Steer);
    assert!(tight < wide * 0.85 && free > pinned + 0.03, "{wide} -> {tight}, {pinned} -> {free}");
}

#[test]
fn a_save_keeps_the_sixth_wheel_turning() {
    let mut game = island_game();
    game.fit(Fitting::Axle);
    run(&mut game, IDLE, 1.0);
    let axle = island::tagged(&game.items, "kit-axle").unwrap();
    game.bench_put(axle, Spot::Steer).unwrap();
    run(&mut game, Controls { throttle: 0.5, steer: 0.5, ..GO }, 1.0);
    let text = game.save();
    let mut back = island_game();
    back.load(&text).unwrap();
    assert_eq!(back.rover.wheels.len(), 6);
    assert_eq!(back.rover.wheels[5].spin, game.rover.wheels[5].spin);
    assert_eq!(back.rover.spec.mass, game.rover.spec.mass);
    let i = island::tagged(&back.items, "kit-axle").unwrap();
    assert!(back.items[i].carried);
    assert_eq!(back.spot_of(i), Spot::Steer);
    assert!(back.rover.spec.wheels[5].steers);
}

#[test]
fn it_lies_below_the_steep_of_the_goat_track_and_stays_there() {
    let mut game = island_game();
    let i = island::tagged(&game.items, "kit-axle").unwrap();
    let from = game.items[i].pos;
    let hut = game.world.places.iter().find(|p| p.name == island::HUT).unwrap().pos;
    assert!((60.0..160.0).contains(&from.xz().distance(hut)));
    game.place_rover(from.xz() + Vec2::new(-1.5, 0.0), 0.0);
    run(&mut game, IDLE, 4.0);
    assert!(game.items[i].pos.distance(from) < 0.15, "it slid from {from} to {}", game.items[i].pos);
}

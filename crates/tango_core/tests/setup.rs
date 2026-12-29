// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's setup: what a spanner can change at a charging post, and
//! what each change costs on the drive. None of the costs is written
//! down anywhere: they are measured here on the same physics the player
//! drives.

use crate::shared_island as island;
use tango_core::game::events::ServiceEvent::Tuned;
use std::sync::Arc;
use tango_core::game::{Event, Game};
use tango_core::glam::Vec2;
use tango_core::island;
use tango_core::ledger::Deed;
use tango_core::rover::Controls;
use tango_core::frame::Frame;
use tango_core::setup::{Dial, Setup};
use tango_core::world::{Surface, World};

fn fit(game: &mut Game, setup: Setup, at: Vec2, heading: f32) {
    game.setup = setup;
    game.rover.spec = setup.spec();
    game.place_rover(at, heading);
}

fn bench(surface: Surface, grade_x: f32, grade_z: f32, setup: Setup) -> Game {
    let mut game = crate::all_wheels(Game::in_world(Arc::new(World::bench(surface, grade_x, grade_z)), Vec2::new(1000.0, 1000.0), 0.0));
    fit(&mut game, setup, Vec2::new(1000.0, 1000.0), 0.0);
    game
}

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

const GO: Controls = Controls { throttle: 1.0, steer: 0.0, handbrake: false, right: false, reach: 0.0, wrist: 0.0 };
const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, right: false, reach: 0.0, wrist: 0.0 };
const STOCK: Setup = Setup { ride: 0, springs: 0, wheelbase: 0, gearing: 0, width: 0, diameter: 0, frame: Frame::STOCK };

#[test]
fn the_spanners_only_come_out_at_a_post_and_the_rover_rises_on_its_struts() {
    let mut game = Game::in_world(island(), island::START, island::START_HEADING);
    run(&mut game, IDLE, 2.0);
    assert!(game.at_post(), "the depot yard has a post");
    let (was, stood) = (game.rover.pos.y, game.rover.pos);
    assert!(game.turn_dial(Dial::Ride, 1) && game.turn_dial(Dial::Ride, 1), "two holes up");
    assert!(!game.turn_dial(Dial::Ride, 1), "there are only two holes above stock");
    assert!(game.events.contains(&Event::Service(Tuned(Dial::Ride))));
    // It does not jump: the struts wind out over a few seconds.
    run(&mut game, IDLE, 1.0);
    let part = game.rover.pos.y - was;
    assert!(game.fitting && part > 0.008 && part < 0.04, "a second in it has risen {part} m");
    run(&mut game, IDLE, 5.0);
    let rise = game.rover.pos.y - was;
    assert!(!game.fitting && (0.05..0.07).contains(&rise), "rose {rise} m in all");
    assert!(game.rover.pos.distance(stood) < 0.1 && game.parked(), "it stays where it was parked while it rises");
    // Nothing is in the book until the rover drives off on it.
    assert_eq!(game.ledger.count(|d| matches!(d, Deed::Tuned(_))), 0);
    run(&mut game, GO, 3.0);
    assert_eq!(game.ledger.count(|d| matches!(d, Deed::Tuned(s) if s.ride == 2)), 1);
    // Out on the road the setup is what it is.
    let setup = game.setup;
    fit(&mut game, setup, Vec2::new(2700.0, 2300.0), 0.0);
    run(&mut game, IDLE, 2.0);
    assert!(game.parked() && !game.at_post());
    assert!(!game.turn_dial(Dial::Ride, -1), "no spanners out here");
    assert_eq!(game.setup.ride, 2);
    // It is still set up that way after a save.
    let saved = game.save();
    let mut later = Game::in_world(island(), island::START, island::START_HEADING);
    later.load(&saved).unwrap();
    assert_eq!(later.setup, game.setup);
    assert!((later.rover.spec.strut - game.rover.spec.strut).abs() < 1e-6, "and stands as tall");
}

#[test]
fn putting_a_setting_back_before_driving_off_leaves_nothing_in_the_book() {
    let mut game = Game::in_world(island(), island::START, island::START_HEADING);
    run(&mut game, IDLE, 2.0);
    assert!(game.turn_dial(Dial::Gearing, -1) && game.turn_dial(Dial::Gearing, 1));
    run(&mut game, GO, 3.0);
    assert_eq!(game.ledger.count(|d| matches!(d, Deed::Tuned(_))), 0);
}

#[test]
fn a_tall_rover_wades_deeper_and_rolls_in_a_swerve_the_stock_one_only_slides_through() {
    let swerve = |setup: Setup, surface| {
        let mut game = bench(surface, 0.0, 0.0, setup);
        run(&mut game, IDLE, 1.0);
        run(&mut game, GO, 4.0);
        // A flat machine that goes over can roll right round onto its wheels.
        (0..120).any(|_| {
            game.tick(&Controls { steer: 1.0, ..GO }, 1.0 / 60.0);
            game.rover.tipped()
        })
    };
    let tall = Setup { ride: 2, ..STOCK };
    assert!(!swerve(STOCK, Surface::Asphalt), "the stock cooler stays up");
    assert!(swerve(tall, Surface::Asphalt), "jacked right up, it goes over at 20 km/h on dry asphalt");
    assert!(!swerve(tall, Surface::Gravel), "on gravel the tyres let go first");
    // Out from the black sand of Cinder Strand until the water gets in.
    let world = island();
    let from = island::FLOAT_AT;
    let drop = |a: &f32| -world.height(from.x + a.sin() * 25.0, from.y - a.cos() * 25.0);
    let seaward = (0..16).map(|k| k as f32 * std::f32::consts::TAU / 16.0).max_by(|a, b| drop(a).total_cmp(&drop(b))).unwrap();
    let wade = |setup: Setup| {
        let mut game = Game::in_world(world.clone(), from, seaward);
        fit(&mut game, setup, from, seaward);
        let mut deep = 0.0f32;
        for _ in 0..(90 * 60) {
            game.tick(&Controls { throttle: 0.4, ..IDLE }, 1.0 / 60.0);
            let ground = game.world.ground(game.rover.pos.x, game.rover.pos.z);
            if let Some(level) = ground.water {
                deep = deep.max(level - ground.hard);
            }
            if game.rover.flooded {
                break;
            }
        }
        assert!(game.rover.flooded, "the sea gets in sooner or later");
        deep
    };
    let (low, stock, high) = (wade(Setup { ride: -2, ..STOCK }), wade(STOCK), wade(tall));
    assert!(high > stock + 0.04 && stock > low + 0.04, "wading depth low {low}, stock {stock}, tall {high}");
}

#[test]
fn a_lowered_rover_drags_its_belly_through_mud_and_snow() {
    for surface in [Surface::Mud, Surface::Snow] {
        let far = |setup: Setup| {
            let mut game = bench(surface, 0.0, 0.0, setup);
            run(&mut game, IDLE, 1.0);
            let start = game.rover.pos;
            run(&mut game, GO, 6.0);
            game.rover.pos.distance(start)
        };
        let (low, stock) = (far(Setup { ride: -2, ..STOCK }), far(STOCK));
        assert!(low < stock * 0.8, "{surface:?}: slammed {low} m, stock {stock} m");
    }
}

#[test]
fn gearing_trades_the_hill_for_the_straight() {
    let top = |setup: Setup| {
        let mut game = bench(Surface::Asphalt, 0.0, 0.0, setup);
        run(&mut game, IDLE, 1.0);
        run(&mut game, GO, 8.0);
        game.rover.speed() * 3.6
    };
    let climb = |setup: Setup| {
        // 45 %, nose uphill.
        let mut game = bench(Surface::Asphalt, 0.0, -0.45, setup);
        run(&mut game, IDLE, 1.0);
        let start = game.rover.pos.y;
        run(&mut game, GO, 6.0);
        game.rover.pos.y - start
    };
    let (pull, speed) = (Setup { gearing: -2, ..STOCK }, Setup { gearing: 2, ..STOCK });
    assert!(top(speed) > top(pull) + 8.0, "top speed: pull {}, speed {}", top(pull), top(speed));
    assert!(climb(pull) > 2.0, "geared for pull it walks up: {} m", climb(pull));
    assert!(climb(speed) < 0.0, "geared for speed it is dragged back down: {} m", climb(speed));
}

#[test]
fn a_short_wheelbase_turns_tighter_and_goes_over_backwards_on_a_wall_of_rock() {
    let circle = |setup: Setup| {
        let mut game = bench(Surface::Asphalt, 0.0, 0.0, setup);
        run(&mut game, IDLE, 1.0);
        let (mut west, mut east) = (f32::MAX, f32::MIN);
        for _ in 0..(20 * 60) {
            game.tick(&Controls { throttle: 0.25, steer: 1.0, ..IDLE }, 1.0 / 60.0);
            west = west.min(game.rover.pos.x);
            east = east.max(game.rover.pos.x);
        }
        east - west
    };
    let over = |setup: Setup| {
        // 70 %, nose uphill, on rock that grips.
        let mut game = bench(Surface::Rock, 0.0, -0.7, setup);
        run(&mut game, IDLE, 1.0);
        run(&mut game, GO, 5.0);
        game.rover.tipped()
    };
    let (short, long) = (Setup { wheelbase: -2, ..STOCK }, Setup { wheelbase: 2, ..STOCK });
    assert!(circle(short) < circle(long) - 0.3, "turning circle: short {} m, long {} m", circle(short), circle(long));
    assert!(over(short), "short, it lifts its nose and goes over");
    assert!(!over(STOCK) && !over(long), "stock and long only slide back");
}

#[test]
fn soft_springs_sit_lower_and_every_setting_still_parks_level() {
    let sag = |setup: Setup| {
        let mut game = bench(Surface::Asphalt, 0.0, 0.0, setup);
        run(&mut game, IDLE, 3.0);
        assert!(game.parked() && game.rover.up().y > 0.99, "{setup:?} does not sit square");
        game.rover.wheels[0].compression
    };
    assert!(sag(Setup { springs: -2, ..STOCK }) > sag(STOCK) + 0.015 && sag(STOCK) > sag(Setup { springs: 2, ..STOCK }) + 0.008);
    // The worst the holes allow is still a machine that stands up.
    for ride in [-2, 2] {
        for springs in [-2, 2] {
            for wheelbase in [-2, 2] {
                sag(Setup { ride, springs, wheelbase, ..STOCK });
            }
        }
    }
    assert_eq!(STOCK.line(), "as it left the depot");
    assert_eq!(Setup { ride: 2, gearing: -1, ..STOCK }.line(), "riding very tall, geared for pull");
}

#[test]
fn flotation_tyres_trade_road_range_for_a_muddy_climb() {
    let drive = |width, surface, grade: f32| {
        let mut game = bench(surface, 0.0, -grade, Setup { width, ..STOCK });
        run(&mut game, IDLE, 1.0);
        let start = game.rover.pos;
        let charge = game.rover.battery_wh;
        run(&mut game, GO, 6.0);
        let distance = start.z - game.rover.pos.z;
        (distance, (charge - game.rover.battery_wh) / distance)
    };
    let road = [-2, 0, 2].map(|width| drive(width, Surface::Asphalt, 0.0));
    let mud = [-2, 0, 2].map(|width| drive(width, Surface::Mud, 0.22));
    let snow = [-2, 0, 2].map(|width| drive(width, Surface::Snow, 0.22));
    assert!(snow[2].0 > snow[0].0 + 1.0, "{snow:?}");
    assert!(road[0].1 < road[1].1 && road[1].1 < road[2].1, "{road:?}");
    assert!(mud[0].0 < 1.0 && mud[2].0 > 3.0, "{mud:?}");
}

#[test]
fn bigger_wheels_raise_the_belly_and_need_lower_gears_uphill() {
    let drive = |diameter, gearing, grade: f32| {
        let mut game = bench(Surface::Asphalt, 0.0, -grade, Setup { diameter, gearing, ..STOCK });
        run(&mut game, IDLE, 1.0);
        let start = game.rover.pos;
        run(&mut game, GO, 8.0);
        (start.y, game.rover.speed() * 3.6, game.rover.pos.y - start.y)
    };
    let road = [-2, 0, 2].map(|size| drive(size, 0, 0.0));
    let hill = [(-2, 0), (2, 0), (2, -2)].map(|(size, gear)| drive(size, gear, 0.45).2);
    assert!(road[2].0 > road[0].0 + 0.045);
    assert!(road[2].1 > road[0].1 + 5.0);
    assert!(hill[0] > 2.0 && hill[1] < 0.0 && hill[2] > 1.0, "{hill:?}");
}

#[test]
fn the_middle_axle_makes_room_for_oversize_steering_tyres() {
    use tango_core::kit::{Fitting, Spot};
    let mut game = Game::in_world(island(), island::START, island::START_HEADING);
    run(&mut game, IDLE, 2.0);
    game.fit(Fitting::Axle);
    let axle = island::tagged(&game.items, "kit-axle").unwrap();
    game.bench_put(axle, Spot::Steer).unwrap();
    for dial in [Dial::Wheelbase, Dial::Width, Dial::Diameter] {
        assert!(game.turn_dial(dial, 2));
    }
    run(&mut game, IDLE, 3.0);
    assert!(!game.fitting && game.at_post());
    let saved = game.save();
    game.load(&saved).unwrap();
    let spec = &game.rover.spec;
    assert!((spec.wheel_radius - 0.135).abs() < 1e-5);
    let gap = spec.wheels[4].attach.z - spec.wheels[2].attach.z;
    assert!(gap > spec.wheel_radius + spec.wheel_radius.hypot(spec.tyre_half()));
    game.bench_put(axle, Spot::Ground).unwrap();
    run(&mut game, IDLE, 0.5);
    let wheels = &game.rover.spec.wheels;
    assert_eq!(wheels.len(), 4);
    assert_eq!(wheels[2].attach.z, -wheels[0].attach.z);
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How the rover drives, through the same controls the player has. The bench
//! is one surface on one slope for ever; the island tests make real trips.
//! `examples/feel.rs` prints the numbers behind these.

use crate::shared_island as island;
use std::sync::Arc;
use tango_core::game::{Driver, Game, sun_height};
use tango_core::glam::{Quat, Vec2, Vec3};
use tango_core::island;
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

const IDLE: Controls = Controls::IDLE;
const GO: Controls = Controls { throttle: 1.0, ..IDLE };
const STOP: Controls = Controls { throttle: -1.0, ..IDLE };
const LEVER: Controls = Controls { handbrake: true, ..IDLE };

/// Heading 0 faces north: a negative `grade_z` rises ahead of the nose.
fn bench(surface: Surface, grade_x: f32, grade_z: f32) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(surface, grade_x, grade_z)), Vec2::splat(1000.0), 0.0);
    run(&mut game, IDLE, 1.0);
    game
}

fn at_the_depot() -> Game {
    let mut game = Game::in_world(island(), island::START, island::START_HEADING);
    run(&mut game, IDLE, 1.0);
    game
}

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

/// Foot down until it is going this fast.
fn up_to(game: &mut Game, speed: f32) {
    for _ in 0..600 {
        if game.rover.speed() >= speed {
            return;
        }
        game.tick(&GO, 1.0 / 60.0);
    }
    panic!("it only got to {} m/s", game.rover.speed());
}

/// How far the nose is from the way it is going, degrees.
fn slide(game: &Game) -> f32 {
    let r = &game.rover;
    if r.vel.length() < 1.0 { 0.0 } else { r.vel.angle_between(r.forward()).to_degrees() }
}

#[test]
fn left_alone_it_stays_where_it_was_left() {
    let mut yard = at_the_depot();
    let mut bank = bench(Surface::Grass, 0.25, 0.0);
    let mut hill = bench(Surface::Gravel, 0.0, -0.3);
    for game in [&mut yard, &mut bank, &mut hill] {
        run(game, IDLE, 1.0);
        let settled = game.rover.pos;
        run(game, IDLE, 6.0);
        assert_eq!(game.rover.grounded_wheels(), 4);
        assert!(game.rover.pos.distance(settled) < 0.03, "crept {} m", game.rover.pos.distance(settled));
    }
}

#[test]
fn runabout_accelerates_gently_runs_straight_and_stops_short() {
    let mut game = bench(Surface::Asphalt, 0.0, 0.0);
    let from = game.rover.pos;
    run(&mut game, GO, 1.0);
    assert!((2.0..4.0).contains(&game.rover.speed()), "a second gets it to {} m/s", game.rover.speed());
    run(&mut game, GO, 6.0);
    assert!((5.25..5.85).contains(&game.rover.speed()), "flat out is {} m/s", game.rover.speed());
    assert!((game.rover.pos.x - from.x).abs() < 0.3, "it wandered off sideways");
    let from = game.rover.pos;
    run(&mut game, Controls { throttle: -1.0, ..IDLE }, 1.6);
    let stopped = game.rover.pos.distance(from);
    assert!(stopped < 4.0, "it took {stopped} m to stop");
    // The same pedal, held, is reverse.
    run(&mut game, STOP, 2.5);
    assert!((-2.5..-2.0).contains(&game.rover.speed()), "backwards at {} m/s", game.rover.speed());
    run(&mut game, IDLE, 5.0);
    assert!(game.rover.vel.length() < 0.05, "still rolling at {}", game.rover.vel.length());
}

#[test]
fn runabout_cruises_up_a_ten_percent_grade() {
    let mut game = bench(Surface::Asphalt, 0.0, -0.1);
    run(&mut game, GO, 10.0);
    let pace = game.rover.speed() * 3.6;
    assert!((14.0..16.0).contains(&pace), "climbing at {pace} km/h");
}

#[test]
fn the_runabout_crosses_a_sill_off_centre_in_a_ninety_cm_door() {
    use tango_core::world::{Look, Obstacle};

    let mut world = World::bench(Surface::Deck, 0., 0.);
    let floor = world.height(1000., 999.);
    for (x, width, height) in [(-0.55, 0.1, 1.), (0.55, 0.1, 1.), (0., 0.45, 0.018)] {
        world.add_obstacle(Obstacle {
            look: Look::FieldBench, centre: Vec3::new(1000. + x, floor + height * 0.5, 999.),
            half: Vec3::new(width, height * 0.5, 0.08), yaw: 0., tint: 0,
        });
    }
    let mut game = Game::in_world(Arc::new(world), Vec2::new(1000.12, 1000.), 0.);
    run(&mut game, Controls { throttle: 0.35, ..IDLE }, 2.);
    assert!(game.rover.pos.z < 998.4 && !game.rover.tipped());
    assert!((game.rover.pos.x - 1000.12).abs() < 0.03);
}

#[test]
fn the_runabout_can_turn_around_in_a_small_room() {
    for steer in [-1., 1.] {
        let mut game = bench(Surface::Deck, 0., 0.);
        let from = game.rover.pos;
        let nose = game.rover.forward();
        let turn = Controls { throttle: 0.25, steer, ..IDLE };
        for _ in 0..240 {
            game.tick(&turn, 1. / 60.);
            assert!(game.rover.pos.distance(from) < 1.4, "swung wide at {}", game.rover.pos);
            if nose.dot(game.rover.forward()) < -0.99 {
                break;
            }
        }
        assert!(nose.dot(game.rover.forward()) < -0.99);
    }
}

#[test]
fn a_dab_of_the_pedal_is_a_small_move() {
    for sign in [1.0, -1.0] {
        let mut game = bench(Surface::Gravel, 0.0, 0.0);
        let from = game.rover.pos;
        run(&mut game, Controls { throttle: sign, ..IDLE }, 0.15);
        run(&mut game, IDLE, 2.0);
        let moved = (from.z - game.rover.pos.z) * sign;
        assert!((0.03..0.6).contains(&moved), "a dab moved it {moved} m");
    }
}

#[test]
fn letting_go_on_a_descent_brings_it_to_rest_in_either_gear() {
    for sign in [1.0, -1.0] {
        let mut game = bench(Surface::Gravel, 0.08, sign * 0.30);
        run(&mut game, Controls { throttle: sign, ..IDLE }, 0.25);
        let from = game.rover.pos;
        let speed = game.rover.speed() * sign;
        assert!(speed > 1.0);
        run(&mut game, IDLE, 3.0);
        let stopped = game.rover.pos;
        let distance = stopped.distance(from);
        assert!((0.25..4.0).contains(&distance), "released at {speed} m/s, travelled {distance} m");
        run(&mut game, IDLE, 5.0);
        assert!(game.rover.pos.distance(stopped) < 0.03);
        run(&mut game, Controls { throttle: sign, ..IDLE }, 0.3);
        assert!(game.rover.speed() * sign > 1.0);
    }
}

#[test]
fn the_lever_still_helps_on_a_descent_and_neither_brake_defies_grip() {
    let descent = |surface, brake| {
        let mut game = bench(surface, 0.0, 0.45);
        run(&mut game, GO, 0.25);
        let from = game.rover.pos;
        run(&mut game, brake, 4.0);
        game.rover.pos.distance(from)
    };
    let coast = descent(Surface::Gravel, IDLE);
    let stop = descent(Surface::Gravel, LEVER);
    assert!(stop < coast && coast < 6.0, "coast {coast} m, lever {stop} m");
    for brake in [IDLE, LEVER] {
        assert!(descent(Surface::Snow, brake) > 8.0);
    }
}

#[test]
fn hard_round_at_full_speed_it_keeps_its_wheels_down() {
    for surface in [Surface::Asphalt, Surface::Gravel, Surface::Dirt, Surface::Grass] {
        for steer in [1.0, -1.0] {
            let mut game = bench(surface, 0.0, 0.0);
            run(&mut game, GO, 5.0);
            let before = game.rover.forward();
            let (mut lean, mut out) = (1.0f32, 0.0f32);
            for _ in 0..90 {
                game.tick(&Controls { steer, ..GO }, 1.0 / 60.0);
                lean = lean.min(game.rover.up().y);
                out = out.max(slide(&game));
            }
            let turned = before.angle_between(game.rover.forward()).to_degrees();
            assert!(lean > 0.95, "{surface:?}: it leant to {lean}");
            assert!(turned > 35.0, "{surface:?}: it only came round {turned} degrees");
            assert!(out < 30.0, "{surface:?}: it spun, {out} degrees");
            // And from one lock to the other.
            for _ in 0..90 {
                game.tick(&Controls { steer: -steer, ..GO }, 1.0 / 60.0);
                assert!(game.rover.up().y > 0.95, "{surface:?}: over on the way back");
            }
        }
    }
}

#[test]
fn steering_off_the_edge_of_a_span_is_the_same_on_either_side() {
    use tango_core::world::{Look, Obstacle};

    let turn = |side: f32| {
        let mut world = World::bench(Surface::Grass, 0.0, 0.0);
        // One track on the boards, the other just off them.
        world.add_obstacle(Obstacle {
            look: Look::Span,
            centre: Vec3::new(1000.0 + 0.9 * side, 49.91, 995.0),
            half: Vec3::new(1.0, 0.1, 10.0),
            yaw: 0.0,
            tint: 0,
        });
        let mut game = Game::in_world(Arc::new(world), Vec2::splat(1000.0), 0.0);
        run(&mut game, IDLE, 1.0);
        run(&mut game, Controls { throttle: 0.4, ..IDLE }, 1.8);
        run(&mut game, Controls { steer: -side, ..GO }, 0.1);
        let r = &game.rover;
        assert_eq!(r.wheels[0].surface == Surface::Deck, side < 0.0);
        assert_eq!(r.wheels[1].surface == Surface::Deck, side > 0.0);
        r.steer
    };
    let (left, right) = (turn(-1.0), turn(1.0));
    assert!((left + right).abs() < 0.002, "{left} vs {right}");
}

/// Turned hard, the nose comes round at once and goes on coming round: it does
/// not plough on wide with the front wheels scrubbing.
#[test]
fn it_turns_in_at_once_and_does_not_run_wide() {
    for (surface, speed, soon, widest) in [
        (Surface::Asphalt, 5.0, 14.0, 8.0),
        (Surface::Gravel, 3.0, 14.0, 6.0),
        (Surface::Dirt, 3.0, 12.0, 7.0),
        (Surface::Dirt, 4.5, 8.5, 10.0),
        (Surface::Grass, 4.5, 7.5, 12.0),
    ] {
        let mut game = bench(surface, 0.0, 0.0);
        up_to(&mut game, speed);
        let input = Controls { steer: 1.0, throttle: 0.6, ..IDLE };
        let before = game.rover.forward();
        run(&mut game, input, 0.25);
        let round = before.angle_between(game.rover.forward()).to_degrees();
        assert!(round > soon, "{surface:?} at {speed}: only {round} degrees in a quarter of a second");
        run(&mut game, input, 0.75);
        let radius = game.rover.vel.length() / game.rover.ang.y.abs();
        assert!(radius < widest, "{surface:?} at {speed}: it runs {radius} m wide");
    }
}

#[test]
fn it_goes_where_it_is_pointed_again_as_soon_as_the_wheel_is_let_go() {
    // Snow is another matter: there it takes a hand on the wheel.
    for surface in [Surface::Asphalt, Surface::Gravel, Surface::Dirt] {
        let mut game = bench(surface, 0.0, 0.0);
        up_to(&mut game, 4.5);
        run(&mut game, Controls { steer: 1.0, throttle: 0.7, ..IDLE }, 1.0);
        run(&mut game, Controls { throttle: 0.5, ..IDLE }, 0.6);
        let heading = game.rover.forward();
        run(&mut game, Controls { throttle: 0.5, ..IDLE }, 1.0);
        let wandered = heading.angle_between(game.rover.forward()).to_degrees();
        assert!(wandered < 8.0 && slide(&game) < 6.0, "{surface:?}: {wandered} degrees on, {} sideways", slide(&game));
    }
}

#[test]
fn the_lever_brings_the_tail_round_and_the_pedal_gathers_it_up() {
    for surface in [Surface::Asphalt, Surface::Gravel, Surface::Dirt] {
        let mut game = bench(surface, 0.0, 0.0);
        game.outfit(&[tango_core::cargo::ItemKind::RallyMotor]);
        up_to(&mut game, 8.0);
        let mut out = 0.0f32;
        for _ in 0..30 {
            game.tick(&Controls { steer: 1.0, ..LEVER }, 1.0 / 60.0);
            out = out.max(slide(&game));
        }
        for _ in 0..90 {
            game.tick(&Controls { throttle: 0.5, ..IDLE }, 1.0 / 60.0);
            out = out.max(slide(&game));
        }
        assert!((35.0..100.0).contains(&out), "{surface:?}: the tail came out {out} degrees");
        assert!(slide(&game) < 6.0, "{surface:?}: still {} degrees sideways", slide(&game));
        assert!(!game.rover.tipped());
    }
    // Pulled with the wheel straight, it is only a brake.
    let mut game = bench(Surface::Asphalt, 0.08, 0.0);
    game.outfit(&[tango_core::cargo::ItemKind::RallyMotor]);
    up_to(&mut game, 8.0);
    let (from, nose) = (game.rover.pos, game.rover.forward());
    run(&mut game, LEVER, 3.0);
    assert!(game.rover.vel.length() < 0.1 && game.rover.pos.distance(from) < 9.0);
    assert!(nose.angle_between(game.rover.forward()).to_degrees() < 10.0, "it swapped ends on a camber");
}

#[test]
fn opposite_lock_catches_a_fast_slide_without_scrubbing_off_the_run() {
    for surface in [Surface::Gravel, Surface::Dirt] {
        for side in [-1.0, 1.0] {
            let mut game = bench(surface, 0.0, 0.0);
            game.outfit(&[tango_core::cargo::ItemKind::RallyMotor]);
            up_to(&mut game, 9.0);
            run(&mut game, Controls { steer: side, ..LEVER }, 1.0 / 3.0);
            assert!(slide(&game) > 18.0);
            // Catch it under power, then unwind before it swings back.
            run(&mut game, Controls { steer: -side, ..GO }, 0.4);
            run(&mut game, GO, 0.2);
            let out = slide(&game);
            let pace = game.rover.speed();
            assert!(out < 15.0 && pace > 7.2, "{surface:?} turn {side}: still {out} degrees out at {pace} m/s");
            run(&mut game, GO, 0.4);
            assert!(slide(&game) < 3.0 && !game.rover.tipped());
        }
    }
}

#[test]
fn soft_ground_is_slower_and_a_steep_bank_of_it_is_too_much() {
    let far = |surface, grade: f32| {
        let mut game = bench(surface, 0.0, -grade);
        let from = game.rover.pos;
        run(&mut game, GO, 4.0);
        assert!(!game.rover.tipped());
        ((from.z - game.rover.pos.z).max(0.0), game.rover.wheels.iter().map(|w| w.slip).fold(0.0, f32::max))
    };
    let (road, mud, snow) = (far(Surface::Asphalt, 0.0), far(Surface::Mud, 0.0), far(Surface::Snow, 0.0));
    assert!(mud.0 < road.0 * 0.5 && snow.0 < road.0 * 0.5, "road {road:?}, mud {mud:?}, snow {snow:?}");
    assert!(mud.0 > 3.0 && snow.0 > 3.0, "slower, but it gets there: mud {mud:?}, snow {snow:?}");
    assert!(road.1 < 0.5 && mud.1 > 2.0, "it is grip that runs out: road {road:?}, mud {mud:?}");
    assert!(far(Surface::Asphalt, 0.2).0 > 7.0 && far(Surface::Dirt, 0.15).0 > 5.0);
    let (mud, snow) = (far(Surface::Mud, 0.35), far(Surface::Snow, 0.35));
    assert!(mud.0 < 2.0 && snow.0 < 2.0, "up a bank: mud {mud:?}, snow {snow:?}");
}

#[test]
fn lying_on_its_side_or_its_back_only_chompy_pushes_it_up() {
    for over in [1.6, -1.6, std::f32::consts::PI] {
        let mut game = bench(Surface::Grass, 0.0, 0.0);
        game.rover.rot = Quat::from_rotation_z(over) * game.rover.rot;
        game.rover.pos.y += 0.2;
        run(&mut game, IDLE, 2.0);
        run(&mut game, Controls { steer: 1.0, ..GO }, 2.5);
        assert!(game.rover.tipped(), "the pedal and the wheel do not pick it up");
        game.brace();
        run(&mut game, IDLE, 4.0);
        assert!(game.rover.up().y > 0.95 && game.rover.grounded_wheels() == 4, "from {over}, up.y {}", game.rover.up().y);
    }
}

#[test]
fn in_deep_water_it_floats_and_paddles_and_a_tow_brings_it_home() {
    let mut game = at_the_depot();
    let home = game.rover.pos;
    // Off the end of the jetty, well out in the bay.
    game.rover.pos = Vec3::new(2646.0, 0.5, 2640.0);
    run(&mut game, IDLE, 6.0);
    assert!(game.rover.swimming() && game.rover.up().y > 0.8, "at {} and {}", game.rover.pos.y, game.rover.up().y);
    let from = game.rover.pos;
    run(&mut game, GO, 6.0);
    assert!(game.rover.pos.distance(from) > 2.0, "it paddled {} m", game.rover.pos.distance(from));
    assert!(game.rover.swimming());
    game.recover();
    run(&mut game, IDLE, 2.0);
    assert!(!game.rover.swimming() && game.rover.pos.distance(home) < 1.0, "towed to {}", game.rover.pos);
    run(&mut game, GO, 1.0);
    assert!(game.rover.speed() > 3.0, "none the worse for it");
}

#[test]
fn it_runs_up_the_saddle_road_and_down_to_the_jetty() {
    let trip = |to: &str, cruise: f32| {
        let mut game = at_the_depot();
        let place = game.world.place_named(to).unwrap();
        let mut driver = Driver::to(&game.world, &game.rover, game.world.places[place].pos, cruise);
        let mut seconds = 0.0;
        while !driver.arrived() && seconds < 400.0 {
            let input = driver.controls(&game.rover);
            game.tick(&input, 1.0 / 60.0);
            seconds += 1.0 / 60.0;
            assert!(!game.rover.tipped(), "over at {}", game.rover.pos);
        }
        assert!(driver.arrived(), "stopped at {} after {seconds} s", game.rover.pos);
        game
    };
    let top = trip(island::SHOULDER, 8.0);
    assert!(top.rover.pos.y - island().height(island::START.x, island::START.y) > 25.0, "the shoulder is a real climb");
}

#[test]
fn the_lamps_say_what_it_is_doing() {
    let (dark, noon) = (sun_height(0.0), sun_height(780.0));
    let mut game = bench(Surface::Asphalt, 0.0, 0.0);
    assert_eq!((game.rover.lamps(dark), game.rover.lamps(noon)), ((true, false), (false, false)));
    run(&mut game, GO, 2.0);
    assert!(!game.rover.braking);
    run(&mut game, STOP, 0.2);
    assert!(game.rover.braking && !game.rover.lamps(noon).1, "slowing down");
    run(&mut game, STOP, 2.5);
    assert!(!game.rover.braking && game.rover.lamps(noon).1, "backing up");
    run(&mut game, LEVER, 0.1);
    assert!(game.rover.braking);
    run(&mut game, LEVER, 3.0);
    assert!(!game.rover.braking, "parked is not braking");
}

#[test]
fn bush_tyres_can_climb_from_eider_bight_to_the_plume() {
    climb_on_bush_tyres(Vec2::new(1160.0, 2048.0), -std::f32::consts::FRAC_PI_2, "The Plume");
}

#[test]
fn bush_tyres_can_climb_from_wrack_sands_to_the_choir() {
    climb_on_bush_tyres(Vec2::new(2924.0, 2544.0), std::f32::consts::FRAC_PI_2, "The Choir");
}

#[test]
fn bush_tyres_can_take_the_shortcut_from_the_yoke_to_the_collar() {
    climb_on_bush_tyres(Vec2::new(3128.0, 1738.0), std::f32::consts::PI, "The Collar");
}

fn climb_on_bush_tyres(at: Vec2, heading: f32, destination: &str) {
    use tango_core::{cargo::ItemKind, glam::Vec3Swizzles, weather::Sky};

    let mut game = crate::new_game();
    game.force_sky(Some(Sky::FAIR));
    game.outfit(&[ItemKind::BushWheel]);
    game.place_rover(at, heading);
    let top = game.world.places[game.world.place_named(destination).unwrap()].pos;
    let start = game.rover.pos.xz();
    let line = (0..=35).map(|i| start.lerp(top, i as f32 / 35.0)).collect();
    let mut driver = Driver::along(line, 8.0);
    for _ in 0..45 * 60 {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
        assert!(!game.rover.tipped(), "rolled at {}", game.rover.pos);
        if game.rover.pos.xz().distance(top) < 3.0 {
            return;
        }
    }
    panic!("lost grip at {}", game.rover.pos);
}

#[test]
fn raising_a_loaded_rover_frees_its_belly_but_costs_it_stability() {
    use tango_core::cargo::{Item, ItemKind, rack_centre};
    use tango_core::rover::Ride;
    use tango_core::world::{Look, Obstacle};

    let loaded = |surface, grade: f32, ride| {
        let mut world = World::bench(surface, 0., -grade);
        world.add_obstacle(Obstacle {
            look: Look::FieldBench, centre: Vec3::new(1002., 50., 1000.),
            half: Vec3::splat(0.4), yaw: 0., tint: 0,
        });
        let mut game = Game::in_world(Arc::new(world), Vec2::splat(1000.), 0.);
        let kind = ItemKind::StockMotor;
        let at = rack_centre(&game.rover) + Vec3::Y * (kind.build().0.y + 0.01);
        let mut parcel = Item::at(kind, at, game.rover.rot);
        parcel.mass = 12.;
        game.items.push(parcel);
        run(&mut game, IDLE, 1.5);
        game.fit_build(&tango_core::rover::build::Build { ride, ..game.current_build() }).unwrap();
        run(&mut game, IDLE, 1.);
        run(&mut game, GO, 5.);
        assert!(game.on_rover(game.items.len() - 1));
        game
    };
    let climb = |ride| 1000. - loaded(Surface::Snow, 0.1, ride).rover.pos.z;
    let (low, high) = (climb(Ride::Low), climb(Ride::High));
    assert!(high > low + 2., "snow climb low {low}, high {high}");

    let lean = |ride| {
        let mut game = loaded(Surface::Asphalt, 0., ride);
        let mut peak = 0f32;
        for _ in 0..90 {
            game.tick(&Controls { steer: 1., ..GO }, 1. / 60.);
            peak = peak.max(game.rover.up().angle_between(Vec3::Y).to_degrees());
        }
        peak
    };
    let (low, high) = (lean(Ride::Low), lean(Ride::High));
    assert!(low < 10. && high > low + 5., "lean low {low}, high {high}");
}

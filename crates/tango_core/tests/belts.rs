// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rubber tracks: what they can cross, how they turn, and what they cost.

use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::kit::{Fitting, Spot};
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };
const GO: Controls = Controls { throttle: 1.0, ..IDLE };
const RIGHT: Controls = Controls { steer: 1.0, ..IDLE };

fn bench(surface: Surface, grade: f32, belts: bool) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(surface, 0.0, -grade)), Vec2::splat(1000.0), 0.0);
    if belts {
        game.items.push(Item::at(ItemKind::Tracks, game.rover.pos + Vec3::X * 3.0, game.rover.rot).tagged("kit-tracks"));
        game.fit(Fitting::Tracks);
        assert!(game.rover.spec.belted());
    }
    run(&mut game, IDLE, 1.0);
    game
}

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

/// How far it gets with the throttle open, and what that takes, Wh.
fn go(surface: Surface, grade: f32, belts: bool, seconds: f32) -> (f32, f32) {
    let mut game = bench(surface, grade, belts);
    let (from, full) = (game.rover.pos, game.rover.battery_wh);
    run(&mut game, GO, seconds);
    (game.rover.pos.distance(from), full - game.rover.battery_wh)
}

#[test]
fn belts_go_up_soft_banks_that_stop_the_wheels() {
    let up = |surface, grade, belts| {
        let mut game = bench(surface, grade, belts);
        let from = game.rover.pos.y;
        run(&mut game, GO, 5.0);
        (game.rover.pos.y - from) / grade
    };
    for (surface, grade) in [(Surface::Mud, 0.16), (Surface::Snow, 0.14), (Surface::Sand, 0.25), (Surface::Grass, 0.3)] {
        let (wheels, belts) = (up(surface, grade, false), up(surface, grade, true));
        println!("{surface:?} at {grade}: wheels {wheels:.1} m, belts {belts:.1} m");
        assert!(belts > 4.0 && belts > wheels * 2.0, "{surface:?}: wheels {wheels}, belts {belts}");
    }
}

#[test]
fn on_a_road_they_are_slower_and_take_more_out_of_the_battery() {
    let (wheels, belts) = (go(Surface::Asphalt, 0.0, false, 10.0), go(Surface::Asphalt, 0.0, true, 10.0));
    println!("wheels {wheels:?}, belts {belts:?}");
    assert!(belts.0 < wheels.0 * 0.85 && belts.0 > wheels.0 * 0.5);
    assert!(belts.1 / belts.0 > wheels.1 / wheels.0 * 1.3, "for each metre");
}

#[test]
fn belts_turn_it_where_it_stands_and_wheels_do_not() {
    for surface in [Surface::Asphalt, Surface::Grass, Surface::Mud] {
        for steer in [1.0, -1.0] {
            let mut game = bench(surface, 0.0, true);
            let (from, facing) = (game.rover.pos, game.rover.heading());
            let mut watts = 0.0f32;
            for _ in 0..60 {
                run(&mut game, Controls { steer, ..RIGHT }, 1.0 / 60.0);
                watts = watts.max(game.rover.power_w);
            }
            let turned = (game.rover.heading() - facing) * steer;
            println!("{surface:?} {steer}: {turned:.2} rad, {watts:.0} W, moved {:.2}", game.rover.pos.distance(from));
            assert!(turned > 0.8 && turned < 2.4, "{surface:?}: {turned}");
            assert!(game.rover.pos.distance(from) < 0.25);
            assert!(watts > 25.0, "and it is work: {watts} W");
            // It stops when the driver lets go.
            run(&mut game, IDLE, 0.7);
            let (ang, vel) = (game.rover.ang.length(), game.rover.vel.length());
            assert!(ang < 0.05 && vel < 0.05, "still going: {ang} rad/s, {vel} m/s");
            // And does not work itself down into the ground, standing there.
            let stood = game.rover.pos.y;
            run(&mut game, IDLE, 4.0);
            assert!((game.rover.pos.y - stood).abs() < 0.003, "{surface:?}: it sank {}", stood - game.rover.pos.y);
        }
    }
    let mut game = bench(Surface::Grass, 0.0, false);
    let facing = game.rover.heading();
    run(&mut game, RIGHT, 1.0);
    assert!((game.rover.heading() - facing).abs() < 0.02);
}

#[test]
fn steering_means_the_same_as_on_wheels() {
    for (belts, throttle) in [(false, 0.6), (true, 0.6), (false, -0.6), (true, -0.6)] {
        let mut game = bench(Surface::Dirt, 0.0, belts);
        run(&mut game, Controls { throttle, ..IDLE }, 1.0);
        let facing = game.rover.heading();
        run(&mut game, Controls { throttle, steer: 0.5, ..IDLE }, 0.8);
        let turned = game.rover.heading() - facing;
        println!("belts {belts} throttle {throttle}: {turned:.2}");
        assert!(turned * throttle > 0.05, "belts {belts}, throttle {throttle}: {turned}");
    }
}

#[test]
fn it_stands_still_on_a_bank_and_can_turn_there() {
    let mut game = bench(Surface::Grass, 0.3, true);
    let from = game.rover.pos;
    run(&mut game, IDLE, 4.0);
    assert!(game.rover.pos.distance(from) < 0.03, "{}", game.rover.pos.distance(from));
    let facing = game.rover.heading();
    run(&mut game, RIGHT, 1.0);
    println!("turned {:.2}, slid {:.2}", game.rover.heading() - facing, game.rover.pos.distance(from));
    assert!(game.rover.heading() - facing > 0.4);
    assert!(game.rover.pos.distance(from) < 0.6 && !game.rover.tipped());
}

#[test]
fn a_dead_battery_cannot_turn_them() {
    let mut game = bench(Surface::Grass, 0.0, true);
    game.rover.battery_wh = 0.0;
    game.rover.flooded = true;
    game.rover.damp = 1.0;
    let facing = game.rover.heading();
    run(&mut game, RIGHT, 1.0);
    assert!((game.rover.heading() - facing).abs() < 0.02);
}

/// Found past where the standard drive gives out, put on at the nearest post
/// and kept in the save.
#[test]
fn they_lie_on_gannet_neck_and_go_on_at_the_long_sound() {
    let mut game = crate::new_game();
    let i = island::tagged(&game.items, "kit-tracks").unwrap();
    let neck = game.world.places.iter().find(|p| p.name == island::GANNET_NECK).unwrap().pos;
    let lay = game.items[i].pos;
    assert!(lay.xz().distance(neck) < 60.0 && game.owing(i).is_none());
    // Where they were left is level enough for them to stay.
    game.place_rover(lay.xz() + Vec2::new(6.0, -1.5), 0.0);
    run(&mut game, IDLE, 20.0);
    assert!(game.items[i].pos.distance(lay) < 0.3, "slid from {lay} to {}", game.items[i].pos);
    let sound = game.world.places.iter().find(|p| p.name == island::SOUND).unwrap().pos;
    game.place_rover(sound, 0.0);
    run(&mut game, IDLE, 1.5);
    assert!(game.at_post(), "{} from it at {}", game.rover.pos.xz() - sound, game.rover.speed());
    let beside = game.rover.pos + Vec3::new(1.5, 0.3, 0.0);
    game.items[i].pos = beside;
    let kg = game.rover.spec.mass;
    game.bench_put(i, Spot::On).unwrap();
    assert!(game.rover.spec.belted() && (game.rover.spec.mass - kg - 7.0).abs() < 0.01);
    // The wheels cannot come out from inside them.
    let axle = island::tagged(&game.items, "kit-front").unwrap();
    assert!(game.bench_put(axle, Spot::Ground).is_err());
    let saved = game.save();
    let mut back = crate::new_game();
    back.load(&saved).unwrap();
    assert!(back.rover.spec.belted());
    game.bench_put(i, Spot::Ground).unwrap();
    assert!(!game.rover.spec.belted() && (game.rover.spec.mass - kg).abs() < 0.01);
    game.bench_put(axle, Spot::Ground).unwrap();
    assert!(game.bench_put(i, Spot::On).is_err(), "nothing to go round");
}

/// The crane gets them onto the lid, for the way back to the spanners.
#[test]
fn the_crane_loads_them_and_they_ride_there() {
    let mut game = bench(Surface::Dirt, 0.0, false);
    let spot = game.rover.pos + game.rover.rot * Vec3::new(0.55, 0.0, -0.1);
    game.items.push(Item::on_ground(ItemKind::Tracks, &game.world, spot.x, spot.z, 0.3));
    let i = game.items.len() - 1;
    run(&mut game, IDLE, 1.0);
    let reach = |game: &mut Game, target: Vec3| {
        (0..60 * 20).any(|_| {
            let boom = game.arm.steer_to(&game.rover, target).expect("within reach");
            game.tick(&Controls { reach: boom, ..IDLE }, 1.0 / 60.0);
            game.arm.at(&game.rover, target, 0.02)
        })
    };
    let on_it = game.items[i].pos;
    assert!(reach(&mut game, on_it));
    assert_eq!(game.claw_close(), Some(i));
    // Up first, clear of the rails, as anybody would with something this long.
    assert!(reach(&mut game, on_it + Vec3::Y * 0.32), "off the ground");
    assert_eq!(game.arm.held.map(|h| h.item), Some(i), "it slipped on the way up");
    let above = tango_core::cargo::rack_centre(&game.rover) + Vec3::Y * 0.2;
    assert!(reach(&mut game, above), "up over the lid");
    assert_eq!(game.claw_open(), Some(i));
    run(&mut game, IDLE, 2.0);
    run(&mut game, Controls { throttle: 0.6, ..IDLE }, 4.0);
    run(&mut game, Controls { throttle: 0.4, steer: 0.5, ..IDLE }, 2.0);
    assert!(game.aboard(i));
}

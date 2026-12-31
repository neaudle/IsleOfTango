// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Chompy with a hold on the island: up off its back and its sides, and along by his teeth.

use std::sync::Arc;
use tango_core::chompy::Task;
use tango_core::game::Game;
use tango_core::glam::{Quat, Vec2, Vec3};
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

const HERE: Vec2 = Vec2::new(1000.0, 1000.0);

fn on(world: World) -> Game {
    let mut game = Game::in_world(Arc::new(world), HERE, 0.0);
    run(&mut game, 0.0, 1.0);
    game
}

fn run(game: &mut Game, throttle: f32, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls { throttle, ..Default::default() }, 1.0 / 60.0);
    }
}

#[test]
fn it_rights_itself_on_any_ground_and_any_way_over() {
    let mut failed = Vec::new();
    for surface in [Surface::Asphalt, Surface::Grass, Surface::Sand, Surface::Snow] {
        for grade in [0.0, 0.25] {
            for heading in [0.0, 1.6, 3.1, 4.7] {
                for over in [1.6, -1.6, 3.1] {
                    let mut game = on(World::bench(surface, 0.0, grade));
                    game.rover.rot = Quat::from_rotation_y(heading) * Quat::from_rotation_z(over);
                    game.rover.pos.y += 0.25;
                    run(&mut game, 0.0, 2.0);
                    let mut goes = 0;
                    while game.rover.toppled() && goes < 2 {
                        game.brace();
                        run(&mut game, 0.0, 3.5);
                        goes += 1;
                    }
                    if game.rover.up().y < 0.85 {
                        failed.push(format!("{surface:?} {grade} {heading} {over}: up {:.2} after {goes}, {:?}", game.rover.up().y, game.arm.chompy.task));
                    }
                }
            }
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn it_is_quick_about_it() {
    let most = 1.8;
    for over in [1.57, -1.57, 3.1, -3.1] {
        let mut game = on(World::bench(Surface::Asphalt, 0.0, 0.0));
        game.rover.rot = Quat::from_rotation_z(over);
        game.rover.pos.y += 0.25;
        run(&mut game, 0.0, 2.0);
        assert!(game.rover.toppled());
        game.brace();
        let mut trace = Vec::new();
        let took = (0..60 * 6).find(|k| {
            run(&mut game, 0.0, 1.01 / 60.0);
            if k % 6 == 0 {
                trace.push(format!("{:.1}s up {:.2} turning {:.1} strain {:.2} {:?}", *k as f32 / 60.0, game.rover.up().y, game.rover.ang.length(), game.arm.strain, game.arm.plant.map(|p| p.firm)));
            }
            game.rover.up().y > 0.95 && game.rover.grounded_wheels() == 4
        });
        assert!(took.is_some_and(|k| k as f32 / 60.0 < most), "from {over}: {took:?} frames {trace:#?}");
    }
}

/// Slopes, walls, porches and stones to be up against, all round the village.
#[test]
fn it_rights_itself_nearly_anywhere_in_the_village() {
    let mut game = crate::new_game();
    let world = game.world.clone();
    let spots: Vec<Vec2> = (0..90).map(|k| Vec2::new(2520.0 + (k * 37 % 171) as f32, 2310.0 + (k * 53 % 131) as f32)).collect();
    let (mut down, mut stuck) = (0, Vec::new());
    for (k, at) in spots.into_iter().enumerate() {
        if world.solids_near(at.x, at.y).any(|o| o.to_local(Vec3::new(at.x, o.centre.y, at.y)).abs().cmplt(o.half + 0.5).all()) || !world.dry(at.x, at.y) {
            continue;
        }
        game.place_rover(at, k as f32);
        // Start each fall with the arm at rest, free of the previous brace.
        game.arm = tango_core::arm::Arm::stock(&game.rover);
        game.rover.rot = Quat::from_axis_angle(game.rover.forward(), [1.6, -1.6, 3.1][k % 3]) * game.rover.rot;
        game.rover.pos.y += 0.25;
        run(&mut game, 0.0, 1.2);
        if !game.rover.toppled() {
            continue;
        }
        down += 1;
        for _ in 0..3 {
            game.brace();
            run(&mut game, 0.0, 1.5);
        }
        if game.rover.toppled() {
            stuck.push((at, game.rover.up().y));
        }
    }
    assert!(down > 10 && stuck.len() * 12 <= down, "{} of {down}: {stuck:?}", stuck.len());
}

const NORTH: Vec3 = Vec3::NEG_Z;

/// Hold his button for so long, with this much pedal. How far along that got it.
fn hauled(game: &mut Game, way: Vec3, throttle: f32, seconds: f32) -> f32 {
    let from = game.rover.pos;
    game.haul(way, true);
    run(game, throttle, seconds);
    (game.rover.pos - from).dot(way)
}

#[test]
fn it_hauls_the_rover_up_what_the_wheels_only_dig_at() {
    for (surface, grade) in [(Surface::Mud, 0.3), (Surface::Grass, 0.5), (Surface::Sand, 0.4), (Surface::Snow, 0.3)] {
        let mut game = on(World::bench(surface, 0.0, -grade));
        let from = game.rover.pos.z;
        run(&mut game, 1.0, 5.0);
        let alone = from - game.rover.pos.z;
        let with = hauled(&mut game, NORTH, 1.0, 8.0);
        println!("{surface:?} {grade}: {alone:.2} alone, {with:.2} hauled, {:?}", game.arm.chompy.task);
        assert!(alone < 1.0 && with > 1.5 && game.rover.up().y > 0.6, "{surface:?} {grade}: {alone} alone, {with} hauled");
    }
}

#[test]
fn it_hauls_forwards_and_shoves_back_and_not_on_paving() {
    for surface in [Surface::Grass, Surface::Mud] {
        for way in [NORTH, -NORTH] {
            let mut game = on(World::bench(surface, 0.0, 0.0));
            let went = hauled(&mut game, way, 0.0, 5.0);
            println!("{surface:?} {way}: {went:.2}");
            assert!(went > 0.8, "{surface:?} {way}: {went}");
        }
    }
    let mut game = on(World::bench(Surface::Asphalt, 0.0, 0.0));
    game.haul(NORTH, true);
    run(&mut game, 0.0, 0.1);
    assert!(game.arm.chompy.balked && matches!(game.arm.chompy.task, Task::Miss(_)));
}

#[test]
fn one_bite_and_then_he_folds_up() {
    let mut game = on(World::bench(Surface::Grass, 0.0, 0.0));
    let from = game.rover.pos;
    game.haul(NORTH, false);
    run(&mut game, 0.0, 4.0);
    let went = from.z - game.rover.pos.z;
    assert!((0.3..1.1).contains(&went), "{went}");
    assert!(game.arm.chompy.task == Task::Rest && game.arm.plant.is_none());
}

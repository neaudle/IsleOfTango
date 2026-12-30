// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Chompy with a hold on the island: up off its back, up a bank the wheels
//! will not climb, and along by a post.

use std::sync::Arc;
use tango_core::chompy::Task;
use tango_core::game::Game;
use tango_core::glam::{Quat, Vec2, Vec3};
use tango_core::rover::Controls;
use tango_core::world::{Look, Obstacle, Surface, World};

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

/// How far up a slope it gets, straight ahead, with a foot down or without.
fn hauled(surface: Surface, grade: f32, throttle: f32, haul: bool) -> f32 {
    let mut game = on(World::bench(surface, 0.0, -grade));
    let from = game.rover.pos.z;
    if haul {
        game.arm.chompy.start(Task::Haul(0.0));
    }
    run(&mut game, throttle, 5.0);
    assert!(!game.rover.tipped());
    from - game.rover.pos.z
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
    let spots: Vec<Vec2> = (0..30).map(|k| Vec2::new(2520.0 + (k * 37 % 170) as f32, 2310.0 + (k * 53 % 130) as f32)).collect();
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

#[test]
fn it_hauls_the_rover_where_the_wheels_only_spin() {
    for surface in [Surface::Mud, Surface::Snow] {
        let (spun, both) = (hauled(surface, 0.4, 1.0, false), hauled(surface, 0.4, 1.0, true));
        assert!(spun < 1.0 && both > 2.0, "{surface:?}: {spun} m on the wheels, {both} m with a hand");
    }
    assert!(hauled(Surface::Grass, 0.0, 0.0, true) > 2.0, "hand over hand on the flat");
    assert!(hauled(Surface::Asphalt, 0.0, 0.0, true) < 0.2, "nothing to bite on");
}

#[test]
fn a_post_is_something_to_pull_on() {
    let mut world = World::bench(Surface::Asphalt, 0.0, 0.0);
    let floor = world.height(HERE.x, HERE.y);
    let half = Vec3::new(0.05, 0.5, 0.05);
    world.add_obstacle(Obstacle { look: Look::Post, centre: Vec3::new(HERE.x, floor + 0.5, HERE.y - 1.15), half, yaw: 0.0, tint: 0 });
    let mut game = on(world);
    let from = game.rover.pos.z;
    game.arm.chompy.start(Task::Haul(0.0));
    run(&mut game, 0.0, 1.5);
    let moved = from - game.rover.pos.z;
    assert!((0.2..1.0).contains(&moved), "{moved} m, {:?}", game.arm.plant);
    assert!(game.rover.up().y > 0.95);
}

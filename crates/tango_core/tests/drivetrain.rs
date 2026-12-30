// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which wheels the motor turns, and how the differentials share it out.

use std::sync::Arc;
use tango_core::game::{Driver, Game};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::island;
use tango_core::rover::{Controls, DriveMode};
use tango_core::weather::Sky;
use tango_core::world::{Surface, World};

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };

fn bench(surface: Surface, grade: f32, all_four: bool) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(surface, 0.0, -grade)), Vec2::splat(1000.0), 0.0);
    if all_four {
        game = crate::all_wheels(game);
    }
    run(&mut game, IDLE, 1.0);
    game
}

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

#[test]
fn the_standard_rover_pulls_with_its_front_wheels_alone() {
    let game = crate::new_game();
    let pulls = |g: &Game| (0..4).map(|i| g.rover.spec.pull(i) > 0.0).collect::<Vec<_>>();
    assert_eq!(pulls(&game), [true, true, false, false]);
    let mut both = crate::all_wheels(crate::new_game());
    run(&mut both, IDLE, 0.1);
    assert_eq!(pulls(&both), [true; 4]);
    // The same motor, shared out: no more of it altogether than a third.
    let all = |g: &Game| (0..4).map(|i| g.rover.spec.pull(i)).sum::<f32>();
    assert!(all(&both) < all(&game) * 1.35);
}

/// The weight comes off the front going up: the driven wheels spin on a bank
/// four of them walk up.
#[test]
fn four_driven_wheels_go_up_what_the_front_pair_only_scratches_at() {
    let climb = |all_four: bool| {
        let mut game = bench(Surface::Grass, 0.2, all_four);
        let from = game.rover.pos.y;
        let mut spun = 0;
        for _ in 0..360 {
            game.tick(&Controls { throttle: 0.7, ..IDLE }, 1.0 / 60.0);
            spun += (game.rover.wheels[0].slip > 0.5) as usize;
        }
        (game.rover.pos.y - from, spun)
    };
    let (front, both) = (climb(false), climb(true));
    println!("front {front:?}, both {both:?}");
    assert!(front.0 < 0.3 && both.0 > front.0 * 2.5, "{front:?} against {both:?}");
    assert!(front.1 > both.1, "and it can be seen to spin");
}

#[test]
fn the_modes_go_up_one_at_a_time() {
    let mut drive = crate::new_game().rover.drive;
    drive.mode = DriveMode::Crawl;
    let mut seen = Vec::new();
    for _ in 0..3 {
        drive.cycle();
        seen.push(drive.mode);
    }
    assert_eq!(seen, [DriveMode::Normal, DriveMode::Boost, DriveMode::Crawl]);
}

/// The way up to the spring wants more than one driven pair.
#[test]
fn the_spring_track_turns_the_standard_rover_back() {
    let road = crate::shared_island().roads.iter().find(|r| r.name == island::SPRING_TRACK).unwrap().pts.clone();
    let path: Vec<Vec2> = road.iter().map(|p| p.xz()).collect();
    let way = path[3] - path[0];
    let mut game = Game::in_world(crate::shared_island(), path[1], way.x.atan2(-way.y));
    game.force_sky(Some(Sky::FAIR));
    let mut driver = Driver::along(path.clone(), 3.0);
    for _ in 0..60 * 20 {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
    }
    assert!(game.rover.pos.xz().distance(path[0]) < 40.0, "it got {:?}", game.rover.pos.xz() - path[0]);
    assert!(!game.rover.tipped());
}

/// Rovers used to be put together out of parts. One from then is the
/// standard rover now, whatever was on it.
#[test]
fn an_old_save_with_parts_on_it_is_the_standard_rover() {
    let old = include_str!("saves/v5-jetty-evening.json");
    let mut game = crate::new_game();
    let stock = game.rover.spec.pull(0);
    game.load(old).unwrap();
    assert!(!game.rover.spec.all_driven() && game.rover.wheels.len() == 4);
    assert_eq!(game.rover.spec.pull(0), stock);
    assert!((0.0..=1.0).contains(&game.rover.charge()));
    run(&mut game, IDLE, 1.0);
}

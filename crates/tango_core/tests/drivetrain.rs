// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which wheels the motor turns, and how the differentials share it out.

use std::sync::Arc;
use tango_core::game::{Driver, Game};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::island;
use tango_core::rover::{Controls, Frame, RoverSpec};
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
fn the_standard_rover_pushes_with_its_back_wheels_alone() {
    let game = crate::new_game();
    let pulls = |g: &Game| (0..4).map(|i| g.rover.spec.pull(i) > 0.0).collect::<Vec<_>>();
    assert_eq!(pulls(&game), [false, false, true, true]);
    let mut both = crate::all_wheels(crate::new_game());
    run(&mut both, IDLE, 0.1);
    assert_eq!(pulls(&both), [true; 4]);
    // The same motor, shared out: no more of it altogether than a third.
    let all = |g: &Game| (0..4).map(|i| g.rover.spec.pull(i)).sum::<f32>();
    assert!(all(&both) < all(&game) * 1.35);
}

/// The back pair runs out of grip on a bank four of them walk up.
#[test]
fn four_driven_wheels_go_up_what_the_back_pair_only_scratches_at() {
    let climb = |all_four: bool| {
        let mut game = bench(Surface::Grass, 0.25, all_four);
        let from = game.rover.pos.y;
        let mut spun = 0;
        for _ in 0..360 {
            game.tick(&Controls { throttle: 0.7, ..IDLE }, 1.0 / 60.0);
            spun += (game.rover.wheels[2].slip > 0.5) as usize;
        }
        (game.rover.pos.y - from, spun)
    };
    let (back, both) = (climb(false), climb(true));
    println!("back {back:?}, both {both:?}");
    assert!(back.0 < 0.9 &&both.0 > back.0 * 2.5, "{back:?} against {both:?}");
    assert!(back.1 > both.1, "and it can be seen to spin");
}

#[test]
fn the_pedal_asks_for_a_speed_and_holds_it_on_a_hill() {
    for grade in [0.0, 0.12] {
        let mut game = bench(Surface::Asphalt, grade, false);
        let mut last = 0.0;
        for throttle in [0.1, 0.3, 0.6] {
            run(&mut game, Controls { throttle, ..IDLE }, 3.0);
            let kmh = game.rover.speed() * 3.6;
            let asked = throttle * game.rover.spec.free_speed * game.rover.spec.wheel_radius * 3.6;
            assert!(kmh > last && (0.55..1.05).contains(&(kmh / asked)), "{throttle} up {grade}: {kmh} km/h of {asked}");
            last = kmh;
        }
    }
}

/// A longer frame is a longer rover, and everything else follows from that.
#[test]
fn a_longer_frame_with_both_pairs_driven_drives_off_the_same() {
    let long = RoverSpec::on(&Frame { length: 0.86, wheelbase: 0.66, driven: [true, true], ..Default::default() });
    let stock = RoverSpec::starter();
    assert!(long.mass > stock.mass && long.all_driven() && long.rack().1 > stock.rack().1);
    let mut game = bench(Surface::Asphalt, 0.0, false);
    game.rover.spec = long;
    run(&mut game, IDLE, 1.0);
    let from = game.rover.pos;
    run(&mut game, Controls { throttle: 1.0, ..IDLE }, 2.0);
    assert!(game.rover.pos.distance(from) > 6.0 && !game.rover.tipped());
}

/// The way up to the spring is slow going with one driven pair, but it goes.
#[test]
fn the_standard_rover_digs_its_way_up_the_spring_track() {
    let road = crate::shared_island().roads.iter().find(|r| r.name == island::SPRING_TRACK).unwrap().pts.clone();
    let path: Vec<Vec2> = road.iter().map(|p| p.xz()).collect();
    let way = path[3] - path[0];
    let mut game = Game::in_world(crate::shared_island(), path[1], way.x.atan2(-way.y));
    game.force_sky(Some(Sky::FAIR));
    let mut driver = Driver::along(path.clone(), 3.0);
    let mut ticks = 0;
    while !driver.arrived() && ticks < 60 * 240 {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
        ticks += 1;
    }
    let top = path[path.len() - 1];
    assert!(game.rover.pos.xz().distance(top) < 5.0, "after {} s it is {:.0} m short", ticks / 60, game.rover.pos.xz().distance(top));
    assert!(!game.rover.tipped());
}

/// Rovers used to be put together out of parts. One from then is the
/// standard rover now, whatever was on it.
#[test]
fn an_old_save_with_parts_on_it_is_the_standard_rover() {
    let old = include_str!("saves/v5-jetty-evening.json");
    let mut game = crate::new_game();
    let stock = game.rover.spec.pull(2);
    game.load(old).unwrap();
    assert!(!game.rover.spec.all_driven() && game.rover.wheels.len() == 4);
    assert_eq!(game.rover.spec.pull(2), stock);
    assert!((0.0..=1.0).contains(&game.rover.charge()));
    run(&mut game, IDLE, 1.0);
}

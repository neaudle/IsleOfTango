// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Boards, for whatever wants them (`works.rs`): picked up, stacked and driven home.

use crate::new_game;
use tango_core::cargo::{Item, ItemKind, on_rack};
use tango_core::chompy::Task;
use tango_core::game::{Driver, Game};
use tango_core::glam::{Quat, Vec2, Vec3Swizzles};
use tango_core::island::tagged;
use tango_core::rover::Controls;

fn wait(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
}

#[test]
fn chompy_can_lift_one_and_a_stack_of_three_rides_home() {
    let mut game = new_game();
    let boards = ["board-f", "board-g", "board-h"].map(|t| tagged(&game.items, t).unwrap());
    game.place_rover(Vec2::new(2600.0, 2404.0), 1.57);
    wait(&mut game, 0.5);
    // Lying across the way, not lined up for it.
    let at = game.rover.pos.xz() + game.rover.forward().xz() * 0.85;
    let laid = Item::on_ground(ItemKind::Plank, &game.world, at.x, at.y, game.rover.heading() + 1.4);
    game.items[boards[0]].stand(laid.pos, laid.rot);
    wait(&mut game, 0.3);
    game.arm.chompy.start(Task::Fetch(boards[0]));
    wait(&mut game, 2.2);
    assert!(game.arm.held.is_some_and(|h| h.item == boards[0]), "{:?}", game.arm.chompy);
    game.claw_open();
    for (n, &i) in boards.iter().enumerate() {
        let at = on_rack(&game.rover, game.items[i].half) + game.rover.up() * (0.034 * n as f32);
        let rot = game.rover.rot * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        game.items[i].stand(at, rot);
    }
    wait(&mut game, 1.0);
    // Home the ordinary way: along the road, at a sensible pace, and not up against the house at the end of it.
    let mut driver = Driver::to(&game.world, &game.rover, Vec2::new(2675.0, 2407.7), 5.0);
    for _ in 0..40 * 60 {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
        if driver.arrived() {
            break;
        }
    }
    assert!(driver.arrived());
    assert!(boards.iter().all(|&i| game.aboard(i)), "shed on a gentle drive");
}

#[test]
fn one_left_in_mid_air_comes_down() {
    let mut game = new_game();
    let board = tagged(&game.items, "board-d").unwrap();
    let at = game.items[board].pos;
    game.items[board].stand(at + tango_core::glam::Vec3::Y * 2.0, Quat::IDENTITY);
    game.items[board].carried = true;
    wait(&mut game, 3.0);
    assert!(!game.items[board].carried && game.items[board].pos.y < at.y + 0.3);
}

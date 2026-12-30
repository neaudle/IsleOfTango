// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The roof over the evening fire (`works.rs`): boards brought, nailed up, and
//! sat under in the rain.

use crate::new_game;
use tango_core::cargo::{Item, ItemKind, on_rack};
use tango_core::chompy::Task;
use tango_core::game::{Driver, Game};
use tango_core::glam::{Quat, Vec2, Vec3Swizzles};
use tango_core::island::tagged;
use tango_core::people::{self, Doing};
use tango_core::rover::Controls;
use tango_core::weather::Sky;

fn wait(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
}

/// With people sat at the fire.
fn evening() -> Game {
    let mut game = new_game();
    game.force_sky(Some(Sky::FAIR));
    game.clock = 5.0 * 86_400.0 + 18.0 * 3600.0;
    game.gather();
    game
}

fn up(game: &Game) -> usize {
    game.works[0].up(&game.items)
}

/// Go on until this many are up.
fn until_up(game: &mut Game, boards: usize, most: f32) {
    for _ in 0..most as usize {
        if up(game) == boards {
            return;
        }
        wait(game, 1.0);
    }
    let busy: Vec<_> = game.people.iter().filter(|p| p.after().is_some()).map(|p| (p.name, p.doing, p.at())).collect();
    panic!("{} up after {most} s, not {boards}: {busy:?}", up(game));
}

/// Put every board up, by magic.
fn finish(game: &mut Game) {
    let boards: Vec<usize> = (0..game.items.len()).filter(|&i| game.items[i].kind == ItemKind::Plank).collect();
    assert!(boards.len() >= game.works[0].places.len() + 9, "not enough for the bridge as well");
    for (k, i) in boards.into_iter().take(game.works[0].places.len()).enumerate() {
        let put = game.works[0].places[k];
        game.items[i].stand(put.at, put.lie);
        game.items[i].carried = true;
    }
}

#[test]
fn a_board_brought_on_the_rover_goes_up_and_it_is_the_same_one() {
    let mut game = evening();
    // What was lying by it whoever is at the fire sees to, and then they are out of boards.
    assert_eq!(up(&game), 3);
    until_up(&mut game, 5, 180.0);
    wait(&mut game, 20.0);
    assert_eq!(up(&game), 5);
    let board = tagged(&game.items, "board-f").unwrap();
    // Within sight of the sweeping, on the yard's edge.
    game.place_rover(Vec2::new(2602.5, 2374.5), 0.0);
    wait(&mut game, 0.5);
    let (at, rot) = (on_rack(&game.rover, ItemKind::Plank.build().0), game.rover.rot);
    game.items[board].stand(at, rot);
    until_up(&mut game, 6, 180.0);
    assert_eq!(game.works[0].board(5, &game.items), Some(board));
    // It stays there, and there is nothing in anybody's hands.
    wait(&mut game, 30.0);
    assert_eq!(game.works[0].board(5, &game.items), Some(board));
    assert!(game.people.iter().all(|p| p.carrying != Some(board)));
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
    // Home the ordinary way: along the road, at a sensible pace.
    let mut driver = Driver::to(&game.world, &game.rover, Vec2::new(2680.0, 2415.0), 5.0);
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

/// How many are sat at the fire on a wet evening, after a while of it.
fn at_a_wet_fire(roof: bool) -> usize {
    let mut game = new_game();
    if roof {
        finish(&mut game);
    }
    game.clock = 5.0 * 86_400.0 + 18.0 * 3600.0;
    people::settle(&mut game.people, &game.world);
    game.force_sky(Some(Sky { cover: 1.0, rain: 0.45, wet: 0.8, ..Sky::FAIR }));
    wait(&mut game, 120.0);
    let fire = game.works[0].centre;
    game.people.iter().filter(|p| p.at_fire(fire) && game.roofed(p.at())).count()
}

#[test]
fn a_finished_roof_keeps_the_fire_in_company_in_the_rain() {
    let (bare, roofed) = (at_a_wet_fire(false), at_a_wet_fire(true));
    assert!(bare <= 1, "{bare} sat out in the rain");
    assert!(roofed >= 2, "only {roofed} under the new roof");
}

#[test]
fn one_dropped_half_way_comes_down_and_goes_up_after_all() {
    let mut game = evening();
    let board = tagged(&game.items, "board-d").unwrap();
    game.items[board].stand((game.works[0].places[4].stand.extend(0.0).xzy()) + tango_core::glam::Vec3::Y * 26.0, Quat::IDENTITY);
    game.items[board].carried = true;
    wait(&mut game, 0.3);
    assert!(!game.items[board].carried);
    until_up(&mut game, 5, 240.0);
    assert!(!game.people.iter().any(|p| matches!(p.doing, Doing::Carrying)));
}

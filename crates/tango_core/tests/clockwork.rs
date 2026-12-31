// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A motor with a spring in it (`rover/clockwork.rs`). `examples/windup.rs`
//! prints the numbers behind these.

use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::Game;
use tango_core::glam::Vec2;
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

const GO: Controls = Controls { throttle: 1.0, steer: 0.0, handbrake: false, jets: false };
const BACK: Controls = Controls { throttle: -1.0, ..GO };
const IDLE: Controls = Controls { throttle: 0.0, ..GO };

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

fn put_on(game: &mut Game, kind: ItemKind) {
    game.items.push(Item::on_ground(kind, &game.world, 900.0, 900.0, 0.0));
    if let Some(old) = game.fit(game.items.len() - 1) {
        game.items[old].pos.x -= 50.0;
    }
}

/// On the level, or with a hill that rises this steeply ahead.
fn bench(rise: f32, kind: ItemKind) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(Surface::Asphalt, 0.0, -rise)), Vec2::splat(1000.0), 0.0);
    put_on(&mut game, kind);
    run(&mut game, IDLE, 1.0);
    game
}

fn after(game: &mut Game, seconds: f32) -> f32 {
    let from = game.rover.pos;
    run(game, GO, seconds);
    game.rover.pos.distance(from)
}

#[test]
fn backing_up_winds_it_and_it_keeps_until_the_pedal_lets_it_go() {
    let mut game = bench(0.0, ItemKind::Clockwork);
    let slack = after(&mut bench(0.0, ItemKind::Clockwork), 3.0);
    let ordinary = after(&mut bench(0.0, ItemKind::StockMotor), 3.0);
    run(&mut game, BACK, 5.0);
    assert_eq!(game.rover.tightness(), 1.0);
    // It stands there wound, asleep, without creeping off or running down.
    run(&mut game, IDLE, 4.0);
    let stood = game.rover.pos;
    run(&mut game, IDLE, 4.0);
    assert!(game.rover.pos.distance(stood) < 0.02 && game.rover.at_rest());
    assert_eq!(game.rover.tightness(), 1.0);
    let sprung = after(&mut game, 3.0);
    assert!(sprung > ordinary * 1.1 && slack < ordinary * 1.02, "{sprung} m wound, {slack} m slack, {ordinary} m with its own motor");
    run(&mut game, GO, 2.0);
    assert_eq!(game.rover.tightness(), 0.0);
}

#[test]
fn a_gentle_foot_and_a_held_lever_make_it_last() {
    let mut game = bench(0.0, ItemKind::Clockwork);
    game.rover.wind();
    run(&mut game, Controls { handbrake: true, ..GO }, 1.5);
    assert_eq!(game.rover.tightness(), 1.0, "the lever holds it");
    run(&mut game, Controls { throttle: 0.3, ..GO }, 1.5);
    let gently = game.rover.tightness();
    game.rover.wind();
    run(&mut game, GO, 1.5);
    assert!(gently > game.rover.tightness() + 0.1, "{gently} against {}", game.rover.tightness());
}

#[test]
fn a_hill_behind_it_does_some_of_the_winding() {
    let seconds = |rise: f32| {
        let mut game = bench(rise, ItemKind::Clockwork);
        let mut t = 0.0;
        while game.rover.tightness() < 1.0 && t < 12.0 {
            run(&mut game, BACK, 0.1);
            t += 0.1;
        }
        assert!(!game.rover.tipped());
        t
    };
    let (flat, down) = (seconds(0.0), seconds(0.15));
    assert!(flat < 6.0 && down < flat - 0.3, "{flat} s on the level, {down} s down a hill");
}

#[test]
fn only_that_motor_has_a_spring_and_it_comes_off_slack() {
    let mut game = bench(0.0, ItemKind::RallyMotor);
    run(&mut game, BACK, 3.0);
    assert_eq!(game.rover.tightness(), 0.0);
    put_on(&mut game, ItemKind::Clockwork);
    game.rover.wind();
    // Other parts do not touch it.
    put_on(&mut game, ItemKind::HardHat);
    assert_eq!(game.rover.tightness(), 1.0);
    put_on(&mut game, ItemKind::StockMotor);
    put_on(&mut game, ItemKind::Clockwork);
    assert_eq!(game.rover.tightness(), 0.0);
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Pulsejets (`rover/jets.rs`). `examples/jets.rs` prints the numbers behind these.

use crate::new_game;
use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::people::{Doing, balance};
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, jets: false };
const BURN: Controls = Controls { jets: true, ..IDLE };

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

fn put_on(game: &mut Game, kind: ItemKind) {
    game.items.push(Item::on_ground(kind, &game.world, 900.0, 900.0, 0.0));
    game.fit(game.items.len() - 1);
}

/// On grass, facing -Z, with the jets on it.
fn bench() -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(Surface::Grass, 0.0, 0.0)), Vec2::splat(1000.0), 0.0);
    put_on(&mut game, ItemKind::PulseJets);
    run(&mut game, IDLE, 1.0);
    game
}

#[test]
fn they_push_until_they_are_too_hot_and_light_again_once_cool() {
    let mut game = bench();
    // From asleep, with no foot on the pedal.
    run(&mut game, IDLE, 1.0);
    assert!(game.rover.at_rest());
    run(&mut game, BURN, 3.0);
    assert!(game.rover.speed() > 12.0 && !game.rover.choked(), "{} m/s", game.rover.speed());
    run(&mut game, BURN, 2.0);
    assert!(game.rover.choked() && game.rover.alight() == 0.0);
    // Holding on does not light them, and they do not flicker on and off.
    run(&mut game, BURN, 1.0);
    assert_eq!(game.rover.alight(), 0.0);
    run(&mut game, IDLE, 10.0);
    assert!(!game.rover.choked() && game.rover.heat() < 0.35);
    run(&mut game, BURN, 0.5);
    assert_eq!(game.rover.alight(), 1.0);
    // Off the rover there is nothing left of any of it.
    put_on(&mut game, ItemKind::StepBoards);
    run(&mut game, BURN, 0.5);
    assert_eq!((game.rover.heat(), game.rover.alight()), (0.0, 0.0));
}

#[test]
fn off_the_ground_they_carry_it_on_with_its_nose_where_it_was() {
    let far = |input: Controls| {
        let mut game = bench();
        game.rover.pos.y += 6.0;
        game.rover.vel = game.rover.forward() * 5.0;
        let from = game.rover.pos;
        run(&mut game, input, 0.9);
        assert_eq!(game.rover.grounded_wheels(), 0);
        (from.distance(game.rover.pos.with_y(from.y)), game.rover.up().y, game.rover.heading())
    };
    let (thrown, flown, turned) = (far(IDLE), far(BURN), far(Controls { steer: 1.0, ..BURN }));
    assert!(flown.0 > thrown.0 + 1.5, "{} m against {}", flown.0, thrown.0);
    assert!(flown.1 > 0.98 && flown.2.abs() < 0.05, "it does not pitch over: {flown:?}");
    assert!(turned.2 > 0.25, "and the wheel brings it round: {turned:?}");
}

#[test]
fn a_ball_behind_goes_flying_and_one_in_front_does_not() {
    let mut game = bench();
    let from = game.rover.pos;
    for z in [1.6, -1.6] {
        game.items.push(Item::on_ground(ItemKind::Ball, &game.world, from.x + 0.4, from.z + z, 0.0));
    }
    run(&mut game, IDLE, 0.5);
    let (behind, before) = (game.items.len() - 2, game.items.len() - 1);
    let was = [behind, before].map(|i| game.items[i].pos);
    run(&mut game, Controls { handbrake: true, ..BURN }, 0.5);
    // Before the rover has rolled on into it.
    assert!(game.items[before].pos.distance(was[1]) < 0.05);
    run(&mut game, IDLE, 1.0);
    let went = game.items[behind].pos;
    assert!(went.xz().distance(was[0].xz()) > 2.0 && went.z > was[0].z, "{went:?}");
}

#[test]
fn whoever_is_behind_is_off_their_feet_and_up_again() {
    // Behind one of them, and behind the middle of the rover.
    for between in [0.0, 0.5] {
        bowled_over(between);
    }
}

fn bowled_over(between: f32) {
    let mut game = new_game();
    put_on(&mut game, ItemKind::PulseJets);
    game.place_rover(Vec2::new(2596.0, 2372.0), 0.0);
    let who = island::MARO;
    let [left, right] = game.rover.mouths();
    let at = (right.0.lerp(left.0, between) + right.1 * 1.3).xz();
    let p = &mut game.people[who];
    p.doing = Doing::Pause(5.0);
    p.pos = Vec3::new(at.x, game.world.height(at.x, at.y), at.y);
    game.tick(&IDLE, 1.0 / 60.0);
    assert!(!balance::loose(&game.people[who]));
    run(&mut game, Controls { handbrake: true, ..BURN }, 0.4);
    let p = &game.people[who];
    assert!(balance::loose(p) && p.body.is_some_and(|b| b.run_down()), "{:?}", p.doing);
    run(&mut game, IDLE, 12.0);
    assert!(!balance::loose(&game.people[who]));
}

#[test]
fn whoever_is_used_to_the_rover_looks_round_when_they_light() {
    let mut game = new_game();
    put_on(&mut game, ItemKind::PulseJets);
    game.place_rover(Vec2::new(2596.0, 2372.0), 0.0);
    let who = island::MARO;
    // Well off to one side of what comes out.
    let at = game.rover.pos.xz() + Vec2::new(5.0, 0.0);
    let stood = |game: &mut Game| {
        let y = game.world.height(at.x, at.y);
        let p = &mut game.people[who];
        (p.doing, p.pos) = (Doing::Pause(9.0), Vec3::new(at.x, y, at.y));
    };
    stood(&mut game);
    run(&mut game, IDLE, 5.0);
    stood(&mut game);
    run(&mut game, IDLE, 0.2);
    assert!(game.people[who].gaze.is_none(), "it has only been standing there");
    run(&mut game, Controls { handbrake: true, ..BURN }, 0.5);
    let p = &game.people[who];
    assert!(p.gaze.is_some_and(|g| g.distance(game.rover.pos) < 1.0), "{:?}", p.gaze);
}

#[test]
fn under_water_they_go_out() {
    let mut game = bench();
    run(&mut game, BURN, 1.0);
    game.rover.afloat = 0.0;
    let hot = game.rover.heat();
    assert!(hot > 0.2);
    let mut sea = new_game();
    put_on(&mut sea, ItemKind::PulseJets);
    sea.place_rover(Vec2::new(2620.0, 2800.0), 0.0);
    run(&mut sea, IDLE, 3.0);
    assert!(sea.rover.swimming(), "{:?}", sea.rover.pos);
    run(&mut sea, BURN, 0.5);
    assert_eq!(sea.rover.alight(), 0.0);
}

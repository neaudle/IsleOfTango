// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Holding things up to people (`showing.rs`): what they make of them.

use crate::new_game;
use tango_core::chompy::Task;
use tango_core::game::Game;
use tango_core::glam::{Quat, Vec2, Vec3Swizzles};
use tango_core::island::{START, tagged};
use tango_core::people::ask::{Beat, Sense};
use tango_core::people::brolly::Keeping;
use tango_core::people::{Doing, heading_to};
use tango_core::rover::Controls;
use tango_core::weather::Sky;

fn wait(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
}

/// A fine morning with every wall sound, and the rover nose on to somebody's door with this in Chompy's mouth.
fn holding(tag: &str, name: &str) -> (Game, usize) {
    holding_off(tag, name, 3.0)
}

/// The same, this much further from the door than where people wait at it.
fn holding_off(tag: &str, name: &str, off: f32) -> (Game, usize) {
    let mut game = new_game();
    game.force_sky(Some(Sky::FAIR));
    game.clock = 5.0 * 86_400.0 + 10.0 * 3600.0;
    game.siding.gaps.clear();
    game.gather();
    let who = game.people.iter().position(|p| p.name == name).unwrap();
    let (door, by) = (game.people[who].door, game.waits_at(game.people[who].house.unwrap()));
    let at = by + (by - door).normalize() * off;
    game.place_rover(at, heading_to(door - at));
    let i = tagged(&game.items, tag).unwrap();
    // Umbrellas are only put out by the doors once it is running.
    wait(&mut game, 0.5);
    if let Some(stray) = game.umbrellas.all.iter_mut().find(|u| u.item == Some(i)) {
        stray.at = Keeping::Loose;
        // Shut, and lying down.
        game.items[i].half = game.items[tagged(&game.items, tango_core::canopy::TAG).unwrap()].half;
    }
    let lies = game.rover.pos + game.rover.forward() * 0.9;
    let y = game.world.height(lies.x, lies.z) + 0.1;
    // Long things across its nose.
    let across = Quat::from_rotation_y(-game.rover.heading() + std::f32::consts::FRAC_PI_2);
    game.items[i].stand(lies.with_y(y), across);
    game.items[i].carried = false;
    wait(&mut game, 0.3);
    game.arm.chompy.start(Task::Fetch(i));
    (game, who)
}

/// Everything anybody shows it in this long: what they made of it, and where they pointed.
fn answers(game: &mut Game, seconds: f32) -> Vec<(usize, Sense, Option<Vec2>)> {
    let mut all: Vec<(usize, Sense, Option<Vec2>)> = Vec::new();
    let mut looked = false;
    let mut busy = false;
    for _ in 0..(seconds * 10.0) as usize {
        wait(game, 0.1);
        let who = game.people.iter().position(|p| matches!(p.doing, Doing::Asking(_)) && p.plea.is_some_and(|plea| plea.shown.is_some()));
        if let Some(who) = who {
            let p = &game.people[who];
            if !busy {
                all.push((who, p.plea.unwrap().shown.unwrap().sense, None));
            }
            looked |= p.beat() == Some(Beat::Look);
            if p.beat() == Some(Beat::Goes) {
                assert!(looked, "pointed before looking");
                all.last_mut().unwrap().2 = p.points().map(|at| at.xz());
            }
        }
        busy = who.is_some();
    }
    all
}

#[test]
fn a_part_held_up_to_a_door_gets_shown_the_way_to_the_depot() {
    let (mut game, who) = holding("bush-tyres", "Greta");
    let all = answers(&mut game, 35.0);
    // Once, and by somebody from there.
    assert_eq!(all.len(), 1, "{all:?}, {:?}", game.arm.chompy);
    assert_eq!(game.people[all[0].0].house, game.people[who].house);
    assert_eq!(all[0].1, Sense::Goes);
    assert!(all[0].2.unwrap().distance(START) < 0.1);
    assert!(game.asking.now.is_none());
}

#[test]
fn a_hat_gets_a_laugh() {
    let (mut game, _) = holding("sombrero", "Greta");
    let mut laughed = false;
    for _ in 0..250 {
        wait(&mut game, 0.1);
        laughed |= game.people.iter().any(|p| matches!(p.doing, Doing::Asking(_)) && p.laughs().is_some());
    }
    assert!(laughed);
}

#[test]
fn the_ball_goes_to_its_own_green() {
    let (mut game, _) = holding("saltgrass-ball", "Greta");
    let green = tango_core::island::pitches(&game.world)[0].centre;
    // Whoever is there may want it for themselves first, and point the same way.
    let mut pointed = None;
    for _ in 0..350 {
        wait(&mut game, 0.1);
        pointed = pointed.or(game.people.iter().filter(|p| p.beat() == Some(Beat::Goes)).find_map(|p| p.points()));
    }
    assert!(pointed.expect("nobody pointed").xz().distance(green) < 0.1);
}

#[test]
fn a_neighbours_umbrella_goes_back_to_their_door() {
    // Lying on their step they would take it in. In Chompy's mouth it is not for taking.
    let (mut game, who) = holding_off("umbrella-a", "Greta", 8.0);
    wait(&mut game, 4.0);
    assert_eq!(game.arm.chompy.task, Task::Carry);
    let from = game.rover.pos;
    while game.rover.pos.distance(from) < 5.0 {
        game.rover.vel = game.rover.forward() * 2.0;
        wait(&mut game, 0.1);
    }
    let item = tagged(&game.items, "umbrella-a").unwrap();
    let of = game.umbrellas.of(item).unwrap().house;
    let door = game.people.iter().find(|p| p.house == Some(of)).unwrap().door;
    assert_ne!(game.people[who].house, Some(of));
    let all = answers(&mut game, 25.0);
    let (_, sense, at) = *all.first().unwrap_or_else(|| panic!("nobody looked: {:?}", game.arm.chompy));
    assert_eq!(sense, Sense::Goes);
    assert!(at.unwrap().distance(door) < 0.1, "pointed to {at:?}, not {door}");
}

#[test]
fn driving_past_with_something_brings_nobody_out() {
    let (mut game, _) = holding("bush-tyres", "Greta");
    // Kept rolling to and fro, slowly, in front of the door.
    for k in 0..200 {
        game.rover.vel = game.rover.forward() * if k % 20 < 10 { 0.9 } else { -0.9 };
        wait(&mut game, 0.1);
        assert!(game.people.iter().all(|p| p.plea.is_none_or(|plea| plea.shown.is_none())));
    }
}

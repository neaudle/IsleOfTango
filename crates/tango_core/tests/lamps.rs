// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Cells (`island/hulks.rs`): hauled in from where the old carriers stopped,
//! and spent on a surge or on a street lamp (`lamps.rs`).

use crate::new_game;
use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind};
use tango_core::chompy::{Task, would_balk};
use tango_core::game::Game;
use tango_core::game::save::{resume, snapshot};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island::{pitches, tagged};
use tango_core::people::Act;
use tango_core::rover::Controls;
use tango_core::weather::Sky;
use tango_core::world::{Surface, World};

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, surge: false };
const GO: Controls = Controls { throttle: 1.0, ..IDLE };

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

/// The lamps with no cell in them, each by its place among the works.
fn dark(game: &Game) -> Vec<usize> {
    let lamps = game.works.iter().enumerate().filter(|(_, w)| w.wants == ItemKind::Cell);
    lamps.filter(|(_, w)| w.up(&game.items) == 0).map(|(k, _)| k).collect()
}

/// Parked nose on to a lamp's pole on the road side, far enough off to work.
fn beside(game: &mut Game, lamp: usize) {
    let put = game.works[lamp].places[0];
    let out = (put.at.xz() - game.works[lamp].centre).normalize();
    let at = put.at.xz() + out * 1.0;
    game.place_rover(at, (-out.x).atan2(out.y));
    run(game, IDLE, 0.6);
}

fn at(game: &mut Game, hour: f64) {
    game.clock = 5.0 * 86_400.0 + hour * 3600.0;
    game.force_sky(Some(Sky::FAIR));
    game.gather();
}

fn on_bench(cells: usize) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(Surface::Asphalt, 0.0, 0.0)), Vec2::splat(1000.0), 0.0);
    for k in 0..cells {
        game.items.push(Item::on_ground(ItemKind::Cell, &game.world, 900.0 + k as f32, 900.0, 0.0));
        assert_eq!(game.fit(k), None);
    }
    run(&mut game, IDLE, 0.5);
    game
}

#[test]
fn there_is_a_cell_for_every_lamp_and_two_for_the_rover_each_where_chompy_can_have_it() {
    let mut game = new_game();
    let loose: Vec<usize> = (0..game.items.len()).filter(|&i| game.items[i].kind == ItemKind::Cell && !game.items[i].carried).collect();
    assert_eq!(loose.len(), dark(&game).len() + 2);
    for i in loose {
        let (lay, turn) = (game.items[i].pos, game.items[i].rot);
        let had = (0..8).filter(|k| {
            game.items[i].stand(lay, turn);
            let heading = *k as f32 * std::f32::consts::FRAC_PI_4;
            game.place_rover(lay.xz() - Vec2::new(heading.sin(), -heading.cos()) * 0.95, heading);
            run(&mut game, IDLE, 0.5);
            let balk = would_balk(&game.arm, &game.world, &game.rover, &game.items, i);
            game.arm.chompy.start(Task::Fetch(i));
            run(&mut game, IDLE, 1.5);
            let had = game.arm.held.is_some_and(|h| h.item == i);
            game.claw_open();
            balk.is_none() && had
        });
        assert!(had.count() >= 5, "{} at {lay}", game.items[i].tag);
    }
}

/// Nobody finds one that rolled down the mountain before they came, and there
/// is one of each thing.
#[test]
fn the_cells_stay_where_they_were_left_and_every_tag_is_one_thing() {
    let mut game = new_game();
    let mut tags: Vec<&str> = game.items.iter().map(|it| it.tag).filter(|t| !t.is_empty()).collect();
    let all = tags.len();
    tags.sort_unstable();
    tags.dedup();
    assert_eq!(tags.len(), all);
    let lay: Vec<Vec3> = game.items.iter().map(|it| it.pos).collect();
    run(&mut game, IDLE, 20.0);
    for (it, lay) in game.items.iter().zip(lay).filter(|(it, _)| it.kind == ItemKind::Cell) {
        assert!(it.pos.distance(lay) < 0.15, "{} went from {lay} to {}", it.tag, it.pos);
    }
}

#[test]
fn a_surge_is_worth_having_while_it_lasts_and_braking_wins_some_back() {
    let after = |cells: usize, surge: bool| {
        let mut game = on_bench(cells);
        run(&mut game, Controls { surge, ..GO }, 2.0);
        game
    };
    let (bare, laden, surged) = (after(0, true), after(2, false), after(2, true));
    let speed = |g: &Game| g.rover.speed();
    assert!(speed(&laden) < speed(&bare), "carrying them costs nothing");
    assert!(speed(&surged) > speed(&bare) * 1.25, "{} m/s with, {} without", speed(&surged), speed(&bare));
    let mut game = surged;
    run(&mut game, Controls { surge: true, ..GO }, 5.0);
    assert!(game.rover.charge < 0.25 && game.rover.surging < 0.5, "it never ran out: {}", game.rover.charge);
    let left = game.rover.charge;
    run(&mut game, Controls { throttle: -1.0, ..IDLE }, 1.0);
    assert!(game.rover.charge > left + 0.12, "{left} to {}", game.rover.charge);
    // Stood in the yard they fill by themselves.
    run(&mut game, Controls { handbrake: true, ..IDLE }, 65.0);
    assert_eq!(game.rover.charge, 2.0);
}

#[test]
fn a_surge_goes_up_a_bank_that_the_rover_will_not() {
    let climbed = |cells: usize| {
        let mut game = Game::in_world(Arc::new(World::bench(Surface::Grass, 0.0, 0.45)), Vec2::splat(1000.0), std::f32::consts::PI);
        for k in 0..cells {
            game.items.push(Item::on_ground(ItemKind::Cell, &game.world, 900.0 + k as f32, 900.0, 0.0));
            game.fit(k);
        }
        run(&mut game, Controls { handbrake: true, ..IDLE }, 0.5);
        let from = game.rover.pos.y;
        run(&mut game, Controls { surge: true, ..GO }, 2.5);
        game.rover.pos.y - from
    };
    let (bare, one) = (climbed(0), climbed(1));
    assert!(bare < 0.6 && one > 1.5, "{bare} m up without, {one} with");
}

#[test]
fn chompy_clips_two_on_anywhere_and_a_third_stays_in_his_mouth() {
    let mut game = new_game();
    game.place_rover(Vec2::new(2700.0, 2360.0), 0.0);
    let cells = ["cell-a", "cell-b", "cell-c"].map(|t| tagged(&game.items, t).unwrap());
    for (n, i) in cells.into_iter().enumerate() {
        run(&mut game, IDLE, 0.6);
        let to = game.rover.pos.xz() + game.rover.forward().xz() * 0.85;
        let laid = Item::on_ground(ItemKind::Cell, &game.world, to.x, to.y, 0.0);
        game.items[i].stand(laid.pos, laid.rot);
        run(&mut game, IDLE, 0.3);
        game.arm.chompy.start(Task::Fetch(i));
        run(&mut game, IDLE, 1.8);
        assert_eq!(game.arm.chompy.eager, n < 2, "cell {n}: {:?}", game.arm.chompy);
        if n < 2 {
            game.arm.chompy.start(Task::Fit);
            run(&mut game, IDLE, 1.5);
        }
        assert_eq!(game.rover.spec.cells, (n + 1).min(2) as f32);
    }
    // Towed home, it has what it had.
    let had = game.rover.charge;
    game.place_rover(Vec2::new(2700.0, 2350.0), 0.0);
    assert!(had > 0.5 && game.rover.charge == had);
    let again = resume(&snapshot(&game).unwrap()).unwrap();
    assert!(again.rover.charge == game.rover.charge && again.rover.spec.cells == 2.0);
}

/// Every pole can be got at from the road, and what Chompy lets go of there goes in.
#[test]
fn chompy_puts_a_cell_in_a_dark_lamp_and_can_spare_the_rovers_own() {
    let mut game = new_game();
    at(&mut game, 12.0);
    let cell = tagged(&game.items, "cell-a").unwrap();
    let lamp = dark(&game)[0];
    game.fit(cell);
    beside(&mut game, lamp);
    assert!(game.place_near(ItemKind::Cell).is_some(), "{} m off", game.works[lamp].places[0].at.distance(game.rover.pos));
    let r = game.rover.clone();
    assert!(game.spare_a_cell(), "parked {} held {:?} up {} vel {}", game.parked(), game.arm.held, r.up(), r.vel);
    assert_eq!(game.rover.spec.cells, 0.0);
    run(&mut game, IDLE, 1.0);
    assert!(!game.arm.chompy.eager);
    let put = game.works[lamp].places[0].at;
    game.arm.chompy.start(Task::Lay(put + Vec3::Y * 0.12));
    run(&mut game, IDLE, 2.5);
    assert_eq!(game.works[lamp].board(0, &game.items), Some(cell), "{:?} at {}, not {put}", game.arm.chompy, game.items[cell].pos);
    let there = game.works[lamp].centre;
    assert!(!game.lamplit(there));
    at(&mut game, 21.0);
    assert!(game.lamplit(there));
}

#[test]
fn one_left_by_a_lamp_is_put_in_and_one_on_the_rack_is_let_alone() {
    let mut game = new_game();
    at(&mut game, 12.0);
    let cell = tagged(&game.items, "cell-a").unwrap();
    // The one by the green, with houses about.
    let green = pitches(&game.world)[0].centre;
    let lamp = dark(&game).into_iter().min_by(|a, b| game.works[*a].centre.distance(green).total_cmp(&game.works[*b].centre.distance(green))).unwrap();
    let put = game.works[lamp].places[0];
    let near = put.stand + (put.stand - put.at.xz()).normalize() * 2.0;
    game.place_rover(near, 0.0);
    run(&mut game, IDLE, 0.5);
    let rack = tango_core::cargo::on_rack(&game.rover, game.items[cell].half);
    game.items[cell].stand(rack, game.rover.rot);
    run(&mut game, IDLE, 25.0);
    let chore = game.chores.iter().find(|c| c.item == cell);
    assert!(game.aboard(cell) && chore.is_none(), "{chore:?}: it is at {}, the rover at {}, the lamp at {}", game.items[cell].pos, game.rover.pos, put.at);
    let down = Item::on_ground(ItemKind::Cell, &game.world, near.x + 1.2, near.y, 0.0);
    game.items[cell].stand(down.pos, down.rot);
    let up = (0..150).any(|_| {
        run(&mut game, IDLE, 1.0);
        game.works[lamp].board(0, &game.items) == Some(cell) && game.people.iter().all(|p| p.carrying != Some(cell))
    });
    assert!(up, "it is still at {}", game.items[cell].pos);
}

#[test]
fn a_lamp_by_the_green_keeps_the_football_going_after_dark() {
    let playing = |lit: bool, hour: f64| {
        let mut game = new_game();
        let green = pitches(&game.world)[0].centre;
        if lit {
            let lamp = dark(&game).into_iter().min_by(|a, b| game.works[*a].centre.distance(green).total_cmp(&game.works[*b].centre.distance(green))).unwrap();
            let (cell, put) = (tagged(&game.items, "cell-a").unwrap(), game.works[lamp].places[0]);
            game.items[cell].stand(put.at, put.lie);
            game.items[cell].carried = true;
        }
        at(&mut game, hour);
        run(&mut game, IDLE, 2.0);
        game.people.iter().filter(|p| p.drawn.is_some_and(|s| s.act == Act::Football)).count()
    };
    assert_eq!((playing(false, 20.7), playing(true, 22.0)), (0, 0));
    assert!(playing(true, 20.7) >= 2 && playing(false, 12.0) >= 2);
}

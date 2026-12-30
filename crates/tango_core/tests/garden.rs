// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The cabbage patch (`garden.rs`): what grows, what makes it, and what
//! becomes of it by whoever's hands or claw.

use crate::new_game;
use tango_core::cargo::{ItemKind, on_rack};
use tango_core::chompy::{Task, would_balk};
use tango_core::game::Game;
use tango_core::game::save::{resume, snapshot};
use tango_core::garden::{PLANTS, PRIZE, RIPE, Site};
use tango_core::glam::{Quat, Vec3, Vec3Swizzles};
use tango_core::people::heading_to;
use tango_core::rover::Controls;
use tango_core::weather::Sky;

fn at_hour(hour: f64) -> Game {
    let mut game = new_game();
    game.force_sky(Some(Sky::FAIR));
    game.clock = (3.0 * 24.0 + hour) * 3600.0;
    // Plenty by every house, so nobody is off down the shore for their own.
    game.woodpiles.piles.iter_mut().for_each(|p| p.wood = 5.0);
    game.gather();
    game
}

fn site(game: &Game) -> std::sync::Arc<Site> {
    game.garden.site.clone().unwrap()
}

fn all(game: &Game, kind: ItemKind) -> Vec<usize> {
    (0..game.items.len()).filter(|&i| game.items[i].kind == kind).collect()
}

fn wait(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 20.0) as usize {
        game.tick(&Controls::default(), 0.05);
    }
}

fn until(game: &mut Game, most: f32, what: &str, so: impl Fn(&Game) -> bool) {
    for _ in 0..(most * 4.0) as usize {
        if so(game) {
            return;
        }
        wait(game, 0.25);
    }
    let busy: Vec<_> = game.people.iter().filter(|p| p.after().is_some()).map(|p| (p.name, p.doing, p.at())).collect();
    panic!("not {what} after {most} s: {busy:?}");
}

/// In the lane between the beds, side on to the second plant of the back row.
fn between_the_beds(game: &mut Game) -> usize {
    let site = site(game);
    let (a, b) = (site.places[1], site.places[PLANTS / 2 + 1]);
    let along = (site.places[1] - site.places[0]).xz();
    game.place_rover(b.xz() + (a - b).xz().normalize() * 0.74, heading_to(along));
    wait(game, 0.5);
    PLANTS / 2 + 1
}

#[test]
fn kelp_dropped_on_a_bed_brings_it_on_and_goes_back_to_the_sea() {
    let mut game = at_hour(1.0);
    let site = site(&game);
    let hank = all(&game, ItemKind::Kelp)[0];
    game.items[hank].stand(site.feeds[0].at + Vec3::Y * 0.25, Quat::from_rotation_y(0.4));
    let before: Vec<f32> = game.garden.plants.iter().map(|p| p.size).collect();
    wait(&mut game, 20.0);
    let grew = |k: usize| game.garden.plants[k].size - before[k];
    assert!(game.items[hank].pos.y < -20.0, "it is still lying there at {}", game.items[hank].pos);
    assert!(grew(1) > 3.0 * grew(3) && grew(3) > 0.0, "fed {} and not {}", grew(1), grew(3));
    // Ripe and fed it goes on. Ripe and not, it has done.
    assert!(grew(0) > 0.0, "the ripe one stopped");
    for (plant, place) in game.garden.plants.iter().zip(&site.places) {
        let it = &game.items[plant.item.unwrap()];
        assert_eq!(it.half.y, plant.size);
        assert!(it.pos.xz().distance(place.xz()) < 0.05 && it.carried == (plant.size < RIPE));
    }
}

#[test]
fn chompy_can_pull_a_ripe_one_the_biggest_there_is_but_not_a_seedling() {
    let mut game = at_hour(1.0);
    let k = between_the_beds(&mut game);
    let i = game.garden.plants[k].item.unwrap();
    assert!(game.items[i].carried, "a seedling is loose");
    // As big as they come.
    (game.garden.plants[k].size, game.garden.plants[k].feed) = (PRIZE - 0.0005, 10.0);
    game.items[i].carried = false;
    game.items[i].asleep = true;
    wait(&mut game, 2.0);
    assert_eq!(would_balk(&game.arm, &game.world, &game.rover, &game.items, i), None, "size {}", game.items[i].half.y);
    game.arm.chompy.start(Task::Fetch(i));
    until(&mut game, 3.0, "in the claw", |g| g.arm.held.is_some_and(|h| h.item == i));
    wait(&mut game, 1.0);
    assert!(game.garden.plants[k].item.is_none() && !game.garden.growing(i));
    assert!(game.rover.up().y > 0.9, "it pulled the rover over");
    let size = game.items[i].half.y;
    wait(&mut game, 2.0);
    assert_eq!(game.items[i].half.y, size, "it grew in the claw");
}

#[test]
fn a_neighbour_takes_kelp_off_a_rover_that_brings_it_and_says_so() {
    // Before anybody has set off for the shore.
    let mut game = at_hour(5.0);
    let k = between_the_beds(&mut game);
    game.clock += 5.0 * 3600.0;
    let hank = all(&game, ItemKind::Kelp)[2];
    let (at, lie) = (on_rack(&game.rover, game.items[hank].half), game.rover.rot);
    game.items[hank].stand(at, lie);
    until(&mut game, 240.0, "in somebody's hands", |g| g.people.iter().any(|p| p.carrying == Some(hank)));
    until(&mut game, 1.0, "said so", |g| g.people.iter().any(|p| p.carrying == Some(hank) && p.wave > 0.0));
    until(&mut game, 240.0, "dug in", |g| g.garden.plants.iter().any(|p| p.feed > 0.0));
    assert!(game.items[hank].pos.y < -20.0);
    assert!(game.garden.plants[k].item.is_some());
}

#[test]
fn a_gap_on_the_stall_is_filled_from_the_ground_and_one_found_goes_first() {
    let mut game = at_hour(7.0);
    let site = site(&game);
    let gone = all(&game, ItemKind::Cabbage).into_iter().find(|&i| site.on_stall(&game.items[i]) == Some(1)).unwrap();
    // Off the stall, and left on the ground behind it.
    let at = site.found(&game.world, 9);
    game.items[gone].carried = false;
    game.items[gone].stand(at, Quat::IDENTITY);
    until(&mut game, 200.0, "back on the stall", |g| site.on_stall(&g.items[gone]).is_some() && !g.people.iter().any(|p| p.carrying == Some(gone)));
    // This time there is only what is in the ground.
    let ripe = game.garden.plants[0].item.unwrap();
    game.items[gone].carried = false;
    game.items[gone].stand(Vec3::new(2400.0, game.world.height(2400.0, 2500.0) + 0.12, 2500.0), Quat::IDENTITY);
    until(&mut game, 200.0, "on the stall", |g| site.on_stall(&g.items[ripe]).is_some());
    assert!(!game.garden.growing(ripe) && game.items[ripe].half.y >= RIPE);
}

#[test]
fn what_is_eaten_or_lost_comes_up_again() {
    let mut game = at_hour(12.0);
    // One home, and one lost a day ago on the far side of the hill.
    let pulled: Vec<usize> = [0, 7].map(|k| game.garden.plants[k].item.unwrap()).to_vec();
    game.garden.plants[7].size = RIPE + 0.001;
    wait(&mut game, 0.3);
    game.items[pulled[0]].stand(Vec3::new(2400.0, game.world.height(2400.0, 2500.0) + 0.12, 2500.0), Quat::IDENTITY);
    wait(&mut game, 0.3);
    assert!(!game.garden.growing(pulled[0]));
    game.clock += 21.0 * 3600.0;
    wait(&mut game, 1.0);
    let plant = game.garden.plants.iter().find(|p| p.item == Some(pulled[0])).expect("sown again");
    assert!(plant.size < 0.03);
    // Every cabbage is somewhere, once.
    let site = site(&game);
    let cabbages = all(&game, ItemKind::Cabbage);
    let kept = cabbages.iter().filter(|&&i| game.garden.growing(i) || site.on_stall(&game.items[i]).is_some() || game.shopping.minds(i) || game.items[i].pos.y > 0.0).count();
    assert_eq!(kept, cabbages.len());
}

#[test]
fn the_patch_is_the_same_after_a_save() {
    let mut game = at_hour(10.0);
    let hank = all(&game, ItemKind::Kelp)[1];
    let at = site(&game).feeds[2].at + Vec3::Y * 0.1;
    game.items[hank].stand(at, Quat::IDENTITY);
    wait(&mut game, 5.0);
    let mut again = resume(&snapshot(&game).unwrap()).unwrap();
    wait(&mut game, 3.0);
    wait(&mut again, 3.0);
    assert!(snapshot(&game).unwrap() == snapshot(&again).unwrap());
}

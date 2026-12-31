// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The boards on the houses (`siding.rs`): what has one off, and who puts one back.

use crate::new_game;
use super::save::resume;
use tango_core::cargo::{ItemKind, on_rack};
use tango_core::chompy::Task;
use tango_core::game::Game;
use tango_core::game::save::snapshot;
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::people::news::Deed;
use tango_core::rover::Controls;
use tango_core::weather::Sky;

fn wait(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
}

/// Mid morning on a dry day, with every wall sound.
fn morning() -> Game {
    let mut game = new_game();
    game.force_sky(Some(Sky::FAIR));
    game.clock = 5.0 * 86_400.0 + 10.0 * 3600.0;
    game.siding.gaps.clear();
    game.gather();
    game
}

/// Low boards with a clear run at them, of houses with somebody grown up at home.
fn targets(game: &Game) -> Vec<usize> {
    let clear = |at: Vec2| {
        game.world.slope_at(at.x, at.y) < 0.2
            && game.world.obstacles_near(at.x, at.y).all(|o| {
                let q = o.to_local(Vec3::new(at.x, o.centre.y, at.y)).abs();
                q.x > o.half.x + 0.45 || q.z > o.half.z + 0.45
            })
    };
    let fits = |k: &usize| {
        let bay = &game.siding.bays[*k];
        let ground = game.world.height(bay.put.stand.x, bay.put.stand.y);
        bay.put.at.y - ground < 0.45
            && game.people.iter().any(|p| p.house == Some(bay.house) && !p.young && !p.outdoors())
            && (2..8).all(|m| clear(bay.put.at.xz() + bay.out.xz() * m as f32 * 0.5))
    };
    (0..game.siding.bays.len()).filter(fits).collect()
}

/// Run straight at one, this fast.
fn ram(game: &mut Game, k: usize, speed: f32) {
    let (at, way) = (game.siding.bays[k].put.at, game.siding.bays[k].out);
    game.place_rover(at.xz() + way.xz() * 1.5, (-way.x).atan2(way.z));
    wait(game, 0.3);
    game.rover.vel = -way * speed;
    wait(game, 1.0);
}

fn off(game: &Game) -> usize {
    game.siding.open().count()
}

/// Whether there is nothing left to mend within five minutes.
fn mended(game: &mut Game) -> bool {
    (0..300).any(|_| {
        wait(game, 1.0);
        off(game) == 0
    })
}

/// Everything that has come off, carted well out of the way.
fn cart_off(game: &mut Game) {
    let loose: Vec<usize> = (0..game.items.len()).filter(|&i| !game.items[i].carried && game.siding.coat(i).is_some()).collect();
    for (n, i) in loose.into_iter().enumerate() {
        let at = Vec2::new(2907.0 + n as f32, 2560.0);
        game.items[i].stand(Vec3::new(at.x, game.world.height(at.x, at.y) + 0.1, at.y), Default::default());
    }
}

#[test]
fn a_new_island_has_a_little_to_mend() {
    let game = new_game();
    let houses: std::collections::BTreeSet<usize> = game.siding.bays.iter().map(|b| b.house).collect();
    let all = game.world.plots.all.len();
    assert!(houses.len() * 4 > all * 3, "only {} houses of {all} with a board to lose", houses.len());
    assert_eq!(off(&game), 3);
}

#[test]
fn a_nudge_holds_and_a_run_at_it_does_not() {
    let mut game = morning();
    let all = targets(&game);
    assert!(all.len() >= 8, "only {} to try", all.len());
    let mut held = Vec::new();
    for &k in all.iter().step_by(all.len() / 8) {
        ram(&mut game, k, 2.0);
        assert_eq!(off(&game), 0, "a nudge had one off");
        ram(&mut game, k, 9.0);
        assert!(game.rover.pos.is_finite() && game.rover.vel.length() < 9.0, "thrown at {:?}", game.rover.vel);
        // Not in through the wall after it.
        assert!((game.rover.pos - game.siding.bays[k].put.at).dot(game.siding.bays[k].out) > 0.0);
        if !(1..=3).contains(&off(&game)) {
            held.push((off(&game), game.siding.bays[k].put.at));
        }
        cart_off(&mut game);
        game.siding.gaps.clear();
    }
    assert!(held.is_empty(), "at 9 m/s: {held:?}");
}

#[test]
fn what_the_rover_broke_stays_broken_until_it_takes_the_board_up() {
    let mut game = morning();
    let k = targets(&game)[0];
    let house = game.siding.bays[k].house;
    ram(&mut game, k, 9.0);
    let broken = off(&game);
    assert!(broken > 0);
    let minds = |game: &Game| game.people.iter().any(|p| p.house == Some(house) && p.news.rover() == Some(false));
    assert!(minds(&game), "nobody at home heard it");
    // Whether it goes or stays, with the boards lying under the hole.
    wait(&mut game, 60.0);
    game.place_rover(tango_core::island::START, 0.0);
    wait(&mut game, 120.0);
    assert_eq!(off(&game), broken, "somebody put it right for us");
    // Back for one of them, and it need only be let go of there.
    let (at, way) = (game.siding.bays[k].put.stand, game.siding.bays[k].out.xz());
    let i = (0..game.items.len())
        .filter(|&i| !game.items[i].carried && game.siding.coat(i).is_some())
        .min_by(|&a, &b| game.items[a].pos.distance(game.siding.bays[k].put.at).total_cmp(&game.items[b].pos.distance(game.siding.bays[k].put.at)))
        .unwrap();
    game.place_rover(at + way * 2.0, (-way.x).atan2(way.y));
    let lies = game.rover.pos + game.rover.forward() * 0.9;
    let across = tango_core::glam::Quat::from_rotation_y(-game.rover.heading() + std::f32::consts::FRAC_PI_2);
    game.items[i].stand(lies.with_y(game.world.height(lies.x, lies.z) + 0.1), across);
    wait(&mut game, 0.3);
    game.arm.chompy.start(Task::Fetch(i));
    assert!((0..200).any(|_| {
        wait(&mut game, 0.1);
        game.arm.held.is_some_and(|h| h.item == i)
    }), "Chompy never had it: {:?}", game.arm.chompy);
    game.arm.open();
    assert!((0..300).any(|_| {
        wait(&mut game, 1.0);
        game.siding.has(i)
    }), "not put up");
    assert_eq!(game.siding.state(&game.world, house), (broken - 1, 0), "its own board is no patch");
}

#[test]
fn a_board_goes_from_the_grass_to_the_wall_without_a_jump() {
    const DT: f32 = 1.0 / 60.0;
    let mut game = morning();
    let k = targets(&game)[0];
    let i = game.board_off(k, Vec3::ZERO).unwrap();
    game.items[i].brought = true;
    game.place_rover(tango_core::island::START, 0.0);
    let (mut carried, mut nailed) = (0, 0);
    for _ in 0..(300.0 / DT) as usize {
        let (was, turned) = (game.items[i].pos, game.items[i].rot);
        game.tick(&Controls::default(), DT);
        let Some(p) = game.people.iter().find(|p| p.carrying == Some(i)) else {
            if nailed > 0 {
                break;
            }
            continue;
        };
        let it = &game.items[i];
        let (went, spun) = (it.pos.distance(was), it.rot.angle_between(turned));
        assert!(went < 0.12 && spun < 0.35, "{:?}: {went} m and {spun} rad in a frame", p.doing);
        carried += 1;
        if p.nailing().is_some() {
            nailed += 1;
            let nail = p.reach.unwrap();
            assert!(nail.distance(it.pos) < it.half.length(), "a nail {} m from the middle of it", nail.distance(it.pos));
        }
    }
    assert!(nailed > 100 && carried > nailed, "{carried} frames with it, {nailed} of them nailing");
    wait(&mut game, 1.0);
    assert_eq!(off(&game), 0);
}

#[test]
fn a_board_brought_on_the_rover_goes_up_and_makes_up_for_it() {
    let mut game = morning();
    let k = targets(&game)[0];
    let (house, put, way) = (game.siding.bays[k].house, game.siding.bays[k].put, game.siding.bays[k].out.xz());
    game.board_off(k, Vec3::ZERO).unwrap();
    cart_off(&mut game);
    game.place_rover(tango_core::island::START, 0.0);
    wait(&mut game, 40.0);
    assert_eq!(off(&game), 1, "mended with nothing");
    game.place_rover(put.stand + way * 2.0, (-way.x).atan2(way.y));
    wait(&mut game, 0.5);
    let other = tango_core::island::tagged(&game.items, "board-i").unwrap();
    let (at, rot) = (on_rack(&game.rover, ItemKind::Plank.build().0), game.rover.rot);
    game.items[other].stand(at, rot);
    assert!(mended(&mut game), "not mended with it");
    assert!(game.siding.has(other));
    assert_eq!(game.siding.state(&game.world, house), (0, 1), "it does not show");
    assert!(game.people.iter().any(|p| p.house == Some(house) && p.news.iter().any(|n| n.deed == Deed::Helped)), "no thanks for the board");
}

#[test]
fn a_load_that_is_only_passing_is_left_alone() {
    let mut game = morning();
    let far = |game: &Game, k: usize| {
        let (put, way) = (game.siding.bays[k].put, game.siding.bays[k].out.xz());
        put.stand + way * 11.0
    };
    // Somewhere flat to stop across the way from it, in reach of anybody after a loose one.
    let fits = |k: &usize| {
        let at = far(&game, *k);
        game.world.slope_at(at.x, at.y) < 0.15 && game.world.obstacles_near(at.x, at.y).all(|o| o.centre.xz().distance(at) > o.half.xz().length() + 1.5)
    };
    let k = targets(&game).into_iter().find(fits).expect("nowhere to stop");
    game.board_off(k, Vec3::ZERO).unwrap();
    cart_off(&mut game);
    game.place_rover(far(&game, k), 0.0);
    wait(&mut game, 0.5);
    let load = tango_core::island::tagged(&game.items, "board-i").unwrap();
    let (at, rot) = (on_rack(&game.rover, ItemKind::Plank.build().0), game.rover.rot);
    game.items[load].stand(at, rot);
    wait(&mut game, 60.0);
    assert!(game.aboard(load), "helped themselves to it");
    assert_eq!(off(&game), 1);
}

#[test]
fn only_a_gale_has_them_off_and_nobody_blames_the_rover() {
    let mut game = morning();
    wait(&mut game, 60.0);
    assert_eq!(off(&game), 0, "in a breeze");
    // Rain keeps everybody in, so that what comes off stays off.
    game.force_sky(Some(Sky { wind: Vec2::new(14.0, -4.0), rain: 0.9, ..Sky::FAIR }));
    let blown = (0..900).any(|_| {
        wait(&mut game, 1.0);
        off(&game) > 0
    });
    assert!(blown, "nothing in fifteen minutes of it");
    assert!(!game.people.iter().any(|p| p.news.iter().any(|n| n.deed == Deed::Broken)));
}

#[test]
fn there_are_always_boards_enough() {
    let mut game = morning();
    for k in 0..tango_core::siding::SPARE + 10 {
        let Some(i) = game.board_off(k, Vec3::ZERO) else { break };
        // Straight back up, by nobody.
        let put = game.siding.bays[k].put;
        game.items[i].stand(put.at, put.lie);
        game.items[i].carried = true;
        wait(&mut game, 0.15);
        assert_eq!(off(&game), 0, "at the {k}th");
    }
    assert!(game.siding.gaps.len() <= tango_core::siding::SPARE);
    assert!(game.board_off(tango_core::siding::SPARE + 12, Vec3::ZERO).is_some());
}

#[test]
fn a_saved_hole_is_still_a_hole() {
    let mut game = morning();
    let k = targets(&game)[0];
    ram(&mut game, k, 9.0);
    let holes = off(&game);
    assert!(holes > 0);
    let mut again = resume(&snapshot(&game).unwrap()).unwrap();
    assert_eq!(off(&again), holes);
    wait(&mut game, 6.0);
    wait(&mut again, 6.0);
    assert!(snapshot(&game).unwrap() == snapshot(&again).unwrap());
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Garden fences (`fences.rs`): what has a board off, and who puts it back.

use crate::{new_game, shared_island};
use tango_core::cargo::{ItemKind, on_rack};
use tango_core::game::Game;
use tango_core::game::save::{resume, snapshot};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::people::news::Deed;
use tango_core::rover::Controls;
use tango_core::weather::Sky;
use tango_core::world::Look;

fn wait(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
}

/// Mid morning on a dry day.
fn morning() -> Game {
    let mut game = new_game();
    game.force_sky(Some(Sky::FAIR));
    game.clock = 5.0 * 86_400.0 + 10.0 * 3600.0;
    game.gather();
    game
}

/// Out of the garden, square to the board.
fn out(game: &Game, k: usize) -> Vec3 {
    let put = game.fences.bays[k].put;
    let way = (put.stand - put.at.xz()).normalize();
    Vec3::new(way.x, 0.0, way.y)
}

/// Lower rails with a clear run at them from outside, of houses with somebody grown up at home.
fn targets(game: &Game) -> Vec<usize> {
    let clear = |at: Vec2| {
        game.world.slope_at(at.x, at.y) < 0.2
            && game.world.obstacles_near(at.x, at.y).all(|o| {
                let q = o.to_local(Vec3::new(at.x, o.centre.y, at.y)).abs();
                q.x > o.half.x + 0.45 || q.z > o.half.z + 0.45
            })
    };
    let fits = |k: &usize| {
        let bay = &game.fences.bays[*k];
        let way = out(game, *k).xz();
        game.world.obstacles[bay.ob].tint == 0
            && game.people.iter().any(|p| p.house == Some(bay.house) && !p.young && !p.outdoors())
            && (2..6).all(|m| clear(bay.put.at.xz() + way * m as f32 * 0.5))
    };
    (0..game.fences.bays.len()).filter(fits).collect()
}

/// Run at the middle of one from outside, this fast.
fn ram(game: &mut Game, k: usize, speed: f32) {
    let (at, way) = (game.fences.bays[k].put.at, out(game, k));
    game.place_rover(at.xz() + way.xz() * 1.3, (-way.x).atan2(way.z));
    wait(game, 0.3);
    game.rover.vel = -way * speed;
    wait(game, 1.0);
}

/// How far outside the fence the rover is.
fn outside(game: &Game, k: usize) -> f32 {
    (game.rover.pos - game.fences.bays[k].put.at).dot(out(game, k))
}

fn up(game: &Game, k: usize) -> bool {
    game.fences.rails[k].board.is_some()
}

/// Whether it is mended within four minutes, and whether anybody there has the rover to thank.
fn mended(game: &mut Game, k: usize) -> (bool, bool) {
    let house = game.fences.bays[k].house;
    let done = (0..240).any(|_| {
        wait(game, 1.0);
        up(game, k)
    });
    let thanked = game.people.iter().any(|p| p.house == Some(house) && p.news.iter().any(|n| n.deed == Deed::Helped));
    (done, thanked)
}

#[test]
fn gardens_are_fenced() {
    let world = shared_island();
    let game = new_game();
    let rails = world.obstacles.iter().filter(|o| o.look == Look::Rail).count();
    let houses: std::collections::BTreeSet<usize> = game.fences.bays.iter().map(|b| b.house).collect();
    assert!((60..320).contains(&rails), "{rails} rails round {} houses", houses.len());
    assert!(houses.len() >= 6, "only {} gardens", houses.len());
    assert_eq!(game.fences.gaps(), 0);
    for (bay, rail) in game.fences.bays.iter().zip(&game.fences.rails) {
        let it = &game.items[rail.board.unwrap()];
        assert!(it.pos.distance(bay.put.at) < 1e-4 && it.carried);
    }
}

#[test]
fn a_bump_holds_and_a_run_at_it_does_not() {
    let mut game = morning();
    let k = targets(&game)[0];
    game.fences.rails[k].nails = 1.0;
    ram(&mut game, k, 1.0);
    assert!(up(&game, k), "a nudge had it off");
    assert!(outside(&game, k) > 0.2, "the rover went through a board that is still up");

    game.fences.rails[k].nails = 1.0;
    ram(&mut game, k, 6.0);
    assert!(!up(&game, k), "it held at 6 m/s");
    assert!(outside(&game, k) < 0.2, "the board is off and the rover never got as far: {}", outside(&game, k));
}

#[test]
fn every_fence_can_be_run_through() {
    let mut game = morning();
    let all = targets(&game);
    assert!(all.len() >= 8, "only {} to try", all.len());
    let mut held = Vec::new();
    for &k in all.iter().step_by(all.len() / 8) {
        ram(&mut game, k, 7.0);
        assert!(game.rover.pos.is_finite() && game.rover.vel.length() < 9.0, "thrown at {:?}", game.rover.vel);
        if up(&game, k) {
            held.push((game.fences.bays[k].put.at, outside(&game, k), game.rover.pos, game.rover.up()));
        }
    }
    assert!(held.is_empty(), "held at 7 m/s: {held:?}");
}

#[test]
fn whoever_lives_there_comes_out_and_puts_it_back() {
    let mut game = morning();
    let k = targets(&game)[0];
    let house = game.fences.bays[k].house;
    ram(&mut game, k, 6.0);
    assert!(!up(&game, k));
    assert!(game.people.iter().any(|p| p.house == Some(house) && p.news.iter().any(|n| n.deed == Deed::Broken)), "nobody at home heard it");
    let (done, thanked) = mended(&mut game, k);
    let family: Vec<_> = game.people.iter().filter(|p| p.house == Some(house)).map(|p| (p.name, p.doing, p.at())).collect();
    assert!(done, "still off: {family:?}");
    assert!(game.fences.rails[k].nails > 0.99);
    // They may well wave to a neighbour while they are out.
    assert!(!thanked, "thanked for breaking the fence");
}

#[test]
fn a_gap_stays_until_there_is_a_board_for_it() {
    let mut game = morning();
    let k = targets(&game)[0];
    ram(&mut game, k, 6.0);
    // Off with it to somewhere else.
    let taken = (0..game.items.len()).find(|&i| !game.items[i].carried && game.items[i].tag.starts_with("rail-")).unwrap();
    let put = |game: &mut Game, i: usize, at: Vec2| {
        let y = game.world.height(at.x, at.y) + 0.1;
        game.items[i].stand(Vec3::new(at.x, y, at.y), Default::default());
    };
    put(&mut game, taken, Vec2::new(2907.0, 2560.0));
    game.place_rover(tango_core::island::START, 0.0);
    wait(&mut game, 40.0);
    assert!(!up(&game, k));
    // Any other will do as well.
    let other = tango_core::island::tagged(&game.items, "board-i").unwrap();
    let at = game.fences.bays[k].put.stand;
    put(&mut game, other, at);
    assert!(mended(&mut game, k).0);
    assert_eq!(game.fences.rails[k].board, Some(other));
}

#[test]
fn a_board_brought_on_the_rover_makes_up_for_it() {
    let mut game = morning();
    let k = targets(&game)[0];
    let house = game.fences.bays[k].house;
    let minds = |game: &Game| game.people.iter().any(|p| p.house == Some(house) && p.news.rover() == Some(false));
    ram(&mut game, k, 6.0);
    assert!(minds(&game));
    // Its own board is out of the way, so that it has to be the one off the rover.
    let taken = (0..game.items.len()).find(|&i| !game.items[i].carried && game.items[i].tag.starts_with("rail-")).unwrap();
    game.items[taken].stand(Vec3::new(2907.0, game.world.height(2907.0, 2560.0) + 0.1, 2560.0), Default::default());
    let way = out(&game, k).xz();
    game.place_rover(game.fences.bays[k].put.stand + way * 2.0, (-way.x).atan2(way.y));
    wait(&mut game, 0.5);
    let other = tango_core::island::tagged(&game.items, "board-i").unwrap();
    let (at, rot) = (on_rack(&game.rover, ItemKind::Plank.build().0), game.rover.rot);
    game.items[other].stand(at, rot);
    let (done, thanked) = mended(&mut game, k);
    assert!(done && game.fences.rails[k].board == Some(other), "not mended with it");
    assert!(thanked, "no thanks for the board");
}

#[test]
fn a_long_gale_has_some_of_them_off() {
    let mut game = morning();
    wait(&mut game, 5.0);
    assert_eq!(game.fences.gaps(), 0, "in a breeze");
    game.force_sky(Some(Sky { wind: Vec2::new(12.0, -4.0), rain: 0.6, ..Sky::FAIR }));
    for rail in game.fences.rails.iter_mut().take(3) {
        rail.nails = 0.002;
    }
    wait(&mut game, 60.0);
    let off = game.fences.gaps();
    assert!(off >= 3 && off < game.fences.rails.len() / 4, "{off} off");
    assert!(!game.people.iter().any(|p| p.news.iter().any(|n| n.deed == Deed::Broken)), "the rover was blamed for the weather");
}

#[test]
fn a_saved_gap_is_still_a_gap() {
    let mut game = morning();
    let k = targets(&game)[0];
    ram(&mut game, k, 6.0);
    let mut again = resume(&snapshot(&game).unwrap()).unwrap();
    assert!(!up(&again, k));
    wait(&mut game, 1.0);
    wait(&mut again, 1.0);
    assert!(snapshot(&game).unwrap() == snapshot(&again).unwrap());
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Chompy at the lever, and where things come down (`fling.rs`, `island/fling.rs`).

use super::save::resume;
use super::shared_island;
use tango_core::fling::{NOTCHES, Stage};
use tango_core::game::Game;
use tango_core::game::save::snapshot;
use tango_core::glam::{Quat, Vec3, Vec3Swizzles};
use tango_core::island::fling::{FACES, MIDDLE, TURNS};
use tango_core::island::tagged;
use tango_core::rover::Controls;

fn wait(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
}

fn ahead(bearing: f32) -> Vec3 {
    Vec3::new(bearing.sin(), 0.0, -bearing.cos())
}

fn clear(game: &mut Game) {
    for it in game.items.iter_mut().filter(|it| !it.carried && it.pos.xz().distance(MIDDLE) < 4.0) {
        it.pos += Vec3::new(-25.0, 3.0, 0.0);
    }
}

/// The rover at the lever, with only `tag` on the platform.
fn at_the_lever(tag: &str) -> (Game, usize) {
    let mut game = Game::in_world(shared_island(), MIDDLE, FACES);
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    let rig = game.fling.rig.unwrap();
    clear(&mut game);
    let i = tagged(&game.items, tag).unwrap();
    let up = game.items[i].half.y;
    game.items[i].stand(rig.floor + Vec3::Y * (up + 0.01), Quat::IDENTITY);
    game.place_rover(rig.post().xz() - ahead(FACES).xz() * 0.85, FACES);
    wait(&mut game, 0.5);
    (game, i)
}

fn wind(game: &mut Game, notches: u32, bearing: f32) {
    for _ in 0..600 {
        if game.fling.notches >= notches {
            return;
        }
        game.work_the_fling(bearing);
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
    panic!("only {} notches: {:?}", game.fling.notches, game.arm.chompy);
}

/// How far off it comes down.
fn thrown(game: &mut Game, i: usize) -> f32 {
    assert!(game.let_fly());
    wait(game, 10.0);
    game.items[i].pos.xz().distance(MIDDLE)
}

#[test]
fn every_notch_throws_further_and_a_light_thing_soon_stops() {
    let far = |tag: &str, notches: u32| {
        let (mut game, i) = at_the_lever(tag);
        wind(&mut game, notches, FACES);
        thrown(&mut game, i)
    };
    let bag = [1, 4, NOTCHES].map(|n| far("sandbag-a", n));
    assert!(bag[0] > 8.0 && bag[1] > bag[0] + 25.0 && bag[2] > bag[1] + 25.0, "{bag:?}");
    let light = far("sombrero", NOTCHES);
    assert!(light < bag[2] * 0.4, "{light} against {bag:?}");
}

#[test]
fn it_turns_to_where_the_driver_looks_and_no_further_than_its_rail() {
    let (mut game, i) = at_the_lever("sandbag-a");
    let look = |game: &mut Game, bearing: f32| {
        for _ in 0..300 {
            game.work_the_fling(bearing);
            game.tick(&Controls::default(), 1.0 / 60.0);
        }
    };
    look(&mut game, FACES - 0.6);
    assert!((game.fling.yaw + 0.6).abs() < 0.02, "{}", game.fling.yaw);
    assert!(game.items[i].pos.distance(game.fling.rig.unwrap().floor) < 0.4, "it stays where it was put");
    thrown(&mut game, i);
    let went = (game.items[i].pos.xz() - MIDDLE).normalize();
    assert!(went.dot(ahead(FACES - 0.6).xz()) > 0.98, "{went}");
    look(&mut game, FACES + 2.5);
    assert!((game.fling.yaw - TURNS).abs() < 0.02, "{}", game.fling.yaw);
}

#[test]
fn the_rover_can_go_itself_and_is_none_the_worse() {
    let mut game = Game::in_world(shared_island(), MIDDLE, FACES);
    clear(&mut game);
    wait(&mut game, 0.5);
    assert!(game.on_the_fling());
    wind(&mut game, NOTCHES, FACES);
    assert!(game.let_fly());
    wait(&mut game, 12.0);
    let r = &game.rover;
    assert!(r.pos.xz().distance(MIDDLE) > 60.0, "{}", r.pos);
    assert!(r.pos.is_finite() && r.vel.length() < 1.0, "{} {}", r.pos, r.vel);
    assert!(r.pos.y > game.world.height(r.pos.x, r.pos.z) - 0.1, "it is in the ground");
    let leap = game.leaps.last.expect("nobody counted that");
    assert!(leap.long > 60.0 && leap.air > 3.0, "a bounce is not the leap: {leap:?}");
    if game.rover.tipped() {
        game.brace();
        wait(&mut game, 4.0);
    }
    assert!(!game.rover.tipped(), "it cannot get up again");
}

#[test]
fn a_tin_of_paint_bursts_where_it_comes_down() {
    let (mut game, i) = at_the_lever("paint-white");
    wind(&mut game, 6, FACES);
    assert!(game.let_fly());
    wait(&mut game, 1.0);
    assert!(tango_core::paint::inside(&game.items[i]) > 0.5, "it never left the platform");
    wait(&mut game, 9.0);
    // An empty one is not left lying: a full one is back where it stands by now.
    let far = game.paint.puddles.iter().map(|p| p.at.distance(MIDDLE)).fold(0.0, f32::max);
    assert!(far > 30.0, "{far}");
    assert!(game.paint.puddles.iter().all(|p| p.at.distance(MIDDLE) > 3.0), "some of it got out on the platform");
}

/// Nobody lines up with care: up on to it until it stops, and that has to do.
#[test]
fn driven_on_until_it_stops_he_can_reach_the_bar() {
    for (aside, throttle) in [(0.0, 0.35), (0.15, 0.6), (-0.15, 0.35)] {
        let mut game = Game::in_world(shared_island(), MIDDLE, FACES);
        clear(&mut game);
        let out = ahead(FACES).xz();
        game.place_rover(MIDDLE - out * 3.0 + out.perp() * aside, FACES);
        for _ in 0..240 {
            game.tick(&Controls { throttle, ..Default::default() }, 1.0 / 60.0);
        }
        wait(&mut game, 1.0);
        let at = (game.rover.pos - game.fling.rig.unwrap().floor).with_y(0.0).dot(ahead(FACES));
        assert!(game.on_the_fling(), "it went {at} past the middle");
        wind(&mut game, 2, FACES);
        assert!(game.let_fly());
        wait(&mut game, 1.0);
        assert!(game.rover.pos.xz().distance(MIDDLE) > 5.0);
    }
}

#[test]
fn it_is_not_wound_with_somebody_on_it() {
    let (mut game, _) = at_the_lever("sandbag-a");
    let world = shared_island();
    for _ in 0..90 {
        game.people[0].stand_at(&world, MIDDLE);
        game.work_the_fling(FACES);
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
    assert_eq!(game.fling.notches, 0);
    assert!(!game.let_fly());
}

/// Nobody waits for the platform to be down before they press again.
#[test]
fn pressed_too_soon_he_takes_hold_and_waits() {
    let (mut game, _) = at_the_lever("sandbag-a");
    wind(&mut game, 2, FACES);
    assert!(game.let_fly());
    wait(&mut game, 1.0);
    assert_eq!(game.fling.stage, Stage::Sinking);
    let from = game.rover.pos;
    let eye = from + Vec3::Y - ahead(FACES) * 2.4;
    assert!(game.fling_ahead(eye, ahead(FACES)).is_some(), "the lever is still a lever");
    wind(&mut game, 2, FACES);
    assert_eq!(game.fling.stage, Stage::Down);
    assert!(game.rover.pos.distance(from) < 0.1, "{from} to {}", game.rover.pos);
}

#[test]
fn a_save_has_it_as_it_was() {
    let (mut game, i) = at_the_lever("sandbag-a");
    wind(&mut game, 3, FACES + 0.2);
    let half = resume(&snapshot(&game).unwrap()).unwrap();
    assert_eq!((half.fling.notches, half.fling.yaw), (3, game.fling.yaw));
    assert!(half.fling.rig.is_some());
    game.let_fly();
    wait(&mut game, 0.1);
    assert_eq!(game.fling.stage, Stage::Up);
    let mut other = resume(&snapshot(&game).unwrap()).unwrap();
    wait(&mut game, 2.0);
    wait(&mut other, 2.0);
    assert!(game.items[i].pos.distance(other.items[i].pos) < 0.01, "{} and {}", game.items[i].pos, other.items[i].pos);
}

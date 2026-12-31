// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An umbrella in Chompy's mouth.

use tango_core::canopy::{TAG, furled};
use tango_core::cargo::{self, ItemKind};
use tango_core::chompy::Task;
use tango_core::game::{Game, save};
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::rover::{Controls, RoverSpec};
use tango_core::weather::Sky;

fn go(game: &mut Game, seconds: f32, throttle: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls { throttle, ..Default::default() }, 1.0 / 60.0);
    }
}

/// Go on until something is so: a gust comes when it comes.
fn until(game: &mut Game, most: f32, what: &str, so: impl Fn(&Game) -> bool) {
    for _ in 0..(most * 10.0) as usize {
        if so(game) {
            return;
        }
        go(game, 0.1, 0.0);
    }
    panic!("{most} s and still not: {what}");
}

fn blow(game: &mut Game, x: f32) {
    game.force_sky(Some(Sky { wind: Vec2::new(x, 0.0), ..Sky::FAIR }));
}

/// The rover with its umbrella in its mouth, shut.
fn with_it(wind: f32) -> (Game, usize) {
    let mut game = crate::new_game();
    blow(&mut game, wind);
    go(&mut game, 0.5, 0.0);
    let i = island::tagged(&game.items, TAG).unwrap();
    let at = game.rover.pos + game.rover.forward() * 0.9;
    let y = game.world.height(at.x, at.z) + 0.06;
    game.items[i].stand(at.with_y(y), Quat::from_rotation_y(0.6));
    go(&mut game, 0.3, 0.0);
    game.arm.chompy.start(Task::Fetch(i));
    go(&mut game, 3.0, 0.0);
    assert_eq!(game.arm.held.map(|h| h.item), Some(i));
    assert_eq!(game.arm.chompy.task, Task::Carry);
    assert!(furled(&game.items[i]));
    (game, i)
}

/// Put somewhere else along with what is in its mouth, going at `vel`.
fn moved(game: &mut Game, by: Vec3, vel: Vec3) {
    let i = game.arm.held.unwrap().item;
    (game.rover.pos, game.rover.vel) = (game.rover.pos + by, vel);
    game.items[i].pos += by;
    game.items[i].vel = vel;
}

#[test]
fn opening_an_older_island_keeps_the_umbrella_up_until_asked() {
    let (mut game, i) = with_it(0.0);
    game.canopy.open = true;
    go(&mut game, 1.0, 0.0);
    let duck = island::tagged(&game.items, "duck").unwrap();
    game.items[duck].tag = "old-duck".into();
    let (mut open, exact) = crate::save::reopen(&save::snapshot(&game).unwrap()).unwrap();
    assert!(!exact && open.canopy.open);
    assert_eq!(open.arm.chompy.task, Task::Carry);
    assert_eq!(open.canopy.cloth(), game.canopy.cloth());
    go(&mut open, 1.0, 0.4);
    assert_eq!(open.has_umbrella(), Some(i));
    open.canopy.open = false;
    go(&mut open, 1.0, 0.0);
    assert!(furled(&open.items[i]));

    // The saved grip alone cannot pull a distant object back into the claw.
    game.items[i].pos.x += 3.0;
    let (open, _) = crate::save::reopen(&save::snapshot(&game).unwrap()).unwrap();
    assert!(open.arm.held.is_none() && !open.canopy.open);
}

#[test]
fn it_goes_up_and_comes_down_and_is_put_away() {
    let (mut game, i) = with_it(0.0);
    game.canopy.open = true;
    go(&mut game, 1.0, 0.0);
    let it = &game.items[i];
    assert!(game.canopy.cloth().0 == 1.0 && !furled(it));
    assert!((it.rot * Vec3::Y).y > 0.97, "held at a slant: {}", it.rot * Vec3::Y);
    assert!(it.pos.y > game.rover.pos.y + 0.6);
    game.canopy.open = false;
    go(&mut game, 1.0, 0.0);
    assert!(furled(&game.items[i]) && (game.items[i].rot * Vec3::Z).y.abs() < 0.2);
    let rack = cargo::on_rack(&game.rover, game.items[i].half) + Vec3::Y * 0.03;
    game.arm.chompy.start(Task::Lay(rack));
    go(&mut game, 3.0, 0.0);
    assert!(game.arm.held.is_none() && game.on_rover(i), "{:?} at {}", game.arm.chompy, game.items[i].pos - game.rover.pos);
    go(&mut game, 2.0, 0.6);
    assert!(game.on_rover(i), "it fell off");
}

#[test]
fn it_lets_the_rover_down_gently() {
    let fall = |open: bool| {
        let (mut game, _) = with_it(0.0);
        game.canopy.open = open;
        go(&mut game, 1.0, 0.0);
        moved(&mut game, Vec3::Y * 12.0, Vec3::ZERO);
        go(&mut game, 1.3, 0.0);
        -game.rover.vel.y
    };
    let (under, bare) = (fall(true), fall(false));
    assert!(under < bare - 2.0, "{under} m/s under it, {bare} without");
}

#[test]
fn it_is_a_brake() {
    let left = |open: bool| {
        let (mut game, _) = with_it(0.0);
        let ahead = game.rover.forward() * 9.0;
        moved(&mut game, Vec3::ZERO, ahead);
        game.canopy.open = open;
        go(&mut game, 1.2, 0.0);
        game.rover.vel.length()
    };
    let (under, bare) = (left(true), left(false));
    assert!(under < bare - 1.2, "{under} m/s with it, {bare} without");
}

#[test]
fn too_much_air_turns_it_out_and_shutting_it_puts_it_right() {
    let (mut game, _) = with_it(0.0);
    game.canopy.open = true;
    go(&mut game, 2.0, 0.0);
    assert_eq!(game.canopy.cloth().1, 0.0);
    // As hard as it ever blows.
    blow(&mut game, 13.0);
    until(&mut game, 60.0, "inside out", |g| g.canopy.cloth().1 == 1.0);
    assert!(game.rover.up().y > 0.8, "the wind had it over");
    blow(&mut game, 0.0);
    for open in [false, true] {
        game.canopy.open = open;
        go(&mut game, 1.0, 0.0);
    }
    assert_eq!(game.canopy.cloth(), (1.0, 0.0));
}

#[test]
fn a_rover_on_floats_sails() {
    let sail = |open: bool| {
        let (mut game, _) = with_it(7.0);
        // The boards along its sides come off for them.
        for (kind, on) in [(ItemKind::StepBoards, false), (ItemKind::Floats, true)] {
            let k = game.item_of(kind).unwrap();
            (game.items[k].fitted, game.items[k].carried) = (on, true);
        }
        game.rover.spec = RoverSpec::with([ItemKind::Floats]);
        game.canopy.open = open;
        go(&mut game, 1.0, 0.0);
        // Out in the bay.
        let out = Vec3::new(2620.0, game.world.tide() + 0.25, 2900.0) - game.rover.pos;
        moved(&mut game, out, Vec3::ZERO);
        go(&mut game, 1.0, 0.0);
        let from = game.rover.pos.x;
        go(&mut game, 12.0, 0.0);
        assert!(game.rover.up().y > 0.8, "it went over");
        game.rover.pos.x - from
    };
    let (under, bare) = (sail(true), sail(false));
    assert!(under > bare + 5.0, "{under} m with it up, {bare} without");
}

#[test]
fn let_go_of_while_it_is_up_it_goes_with_the_wind() {
    let (mut game, i) = with_it(9.0);
    game.canopy.open = true;
    go(&mut game, 1.0, 0.0);
    game.claw_open();
    let from = game.items[i].pos.xz();
    until(&mut game, 90.0, "blown away", |g| g.items[i].pos.xz().distance(from) > 3.0);
}


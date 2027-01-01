// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tins of paint, and where it all goes.

use tango_core::chompy::Task;
use tango_core::game::{Game, save};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::paint::{POTS, inside};
use tango_core::people::Doing;
use tango_core::rover::Controls;
use tango_core::weather::Sky;

fn go(game: &mut Game, seconds: f32, throttle: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls { throttle, ..Default::default() }, 1.0 / 60.0);
    }
}

fn start() -> (Game, usize) {
    let mut game = crate::new_game();
    game.force_sky(Some(Sky::FAIR));
    let i = island::tagged(&game.items, POTS[0].tag).unwrap();
    go(&mut game, 0.5, 0.0);
    (game, i)
}

fn ahead(game: &Game, far: f32) -> Vec3 {
    let at = game.rover.pos + game.rover.forward() * far;
    at.with_y(game.world.height(at.x, at.z))
}

#[test]
fn a_tin_keeps_its_paint_in_chompys_mouth_and_loses_it_when_dropped() {
    let (mut game, i) = start();
    let at = ahead(&game, 0.95);
    game.items[i].stand(at + Vec3::Y * 0.09, Default::default());
    go(&mut game, 0.5, 0.0);
    game.arm.chompy.start(Task::Fetch(i));
    go(&mut game, 3.0, 0.0);
    assert_eq!(game.arm.held.map(|h| h.item), Some(i));
    game.arm.chompy.start(Task::Lay(at));
    go(&mut game, 4.0, 0.0);
    assert!(game.arm.held.is_none());
    assert_eq!(inside(&game.items[i]), 1.0);
    assert!(game.paint.puddles.is_empty());
    let at = ahead(&game, 2.0);
    game.items[i].stand(at + Vec3::Y * 1.5, Default::default());
    go(&mut game, 2.0, 0.0);
    assert!(inside(&game.items[i]) < 0.8);
    assert_eq!(game.world.marks.paint_at(at.xz()).map(|p| p.0), Some(1));
}

#[test]
fn a_rover_takes_it_down_the_road_and_the_water_has_it_off() {
    let (mut game, _) = start();
    let at = ahead(&game, 3.0);
    game.splash(2, 1.0, at + Vec3::Y * 0.1, Vec3::ZERO);
    let from = game.rover.pos.xz();
    go(&mut game, 2.2, 1.0);
    let way = (game.rover.pos.xz() - from).normalize();
    let far = game.rover.pos.xz().distance(from);
    assert!(far > 6.5, "{far}");
    let side = Vec2::new(-way.y, way.x);
    let printed = (0..40).filter(|k| game.world.marks.paint_at(from + way * 5.2 + side * (*k as f32 - 20.0) * 0.03).is_some_and(|p| p.0 == 2)).count();
    assert!(printed > 2, "{printed}");
    assert!(!game.paint.blots[0].is_empty(), "at that pace it goes up the sides");
    // The same island again, with all of it still there.
    let (again, same) = save::reopen(&save::snapshot(&game).unwrap()).unwrap();
    assert!(same);
    assert_eq!(again.paint.blots, game.paint.blots);
    assert_eq!(again.world.marks.paint_at(at.xz()), game.world.marks.paint_at(at.xz()));
    let deep = |p: &Vec2| game.world.water_level(p.x, p.y) - game.world.height(p.x, p.y) > 0.6;
    let sea = (0..400).map(|k| Vec2::new(2620.0, 2500.0 + k as f32)).find(deep).unwrap();
    game.place_rover(sea, 0.0);
    go(&mut game, 12.0, 0.0);
    assert!(game.paint.blots[0].is_empty());
}

#[test]
fn flecks_off_the_road_do_not_have_a_tinful_off_the_bonnet() {
    let (mut game, _) = start();
    let body = &game.rover;
    let (at, side) = (body.pos, body.rot * Vec3::X);
    game.splash(3, 1.0, at + Vec3::Y * 0.3, Vec3::ZERO);
    let big = game.paint.blots[0][0];
    let along = game.rover.forward();
    for k in 0..60 {
        game.splash(2, 0.01, at + side * 0.4 + along * (k as f32 * 0.17 % 1.0 - 0.5) + Vec3::Y * (k as f32 * 0.031 % 0.3), Vec3::ZERO);
    }
    assert!(game.paint.blots[0].len() > 4);
    assert!(game.paint.blots[0].contains(&big));
}

#[test]
fn whoever_is_stood_by_it_wears_it_until_they_are_home() {
    let (mut game, _) = start();
    let at = ahead(&game, 3.0);
    let who = game.people.iter().position(|p| !p.young).unwrap();
    game.people[who].pos = at;
    game.people[who].doing = Doing::Walking;
    game.splash(3, 0.8, at + Vec3::new(0.4, 0.3, 0.0), Vec3::ZERO);
    assert_eq!(game.paint.worn[&who].hue, 3);
    assert!(game.people[who].laughs().is_some());
    game.people[who].doing = Doing::Indoors;
    go(&mut game, 0.5, 0.0);
    assert!(game.paint.worn.is_empty());
}

#[test]
fn an_empty_tin_is_full_again_where_it_came_from() {
    let (mut game, i) = start();
    let home = POTS[0].at;
    game.items[i].mass = 0.5;
    game.place_rover(home + Vec2::new(0.0, -200.0), 0.0);
    go(&mut game, 1.0, 0.0);
    assert_eq!(inside(&game.items[i]), 1.0);
    assert!(game.items[i].pos.xz().distance(home) < 0.2);
}

#[test]
fn weather_wears_it_off_the_ground() {
    let (mut game, _) = start();
    go(&mut game, 1.5, 0.0);
    let (world, at) = (&game.world, ahead(&game, 4.0).xz());
    world.marks.daub(at, 0.3, 4, |_| 1.0);
    let after = |hours: f64, wet: f32| {
        // Everything has its turn in a minute of calls.
        (0..90).for_each(|_| world.marks.tend(world, game.clock + hours * 3600.0, |_| wet));
        world.marks.paint_at(at).map_or(0.0, |p| p.1)
    };
    let day = after(24.0, 0.0);
    assert!((0.6..0.95).contains(&day), "{day}");
    assert!(after(24.0 * 9.0, 0.5) == 0.0);
}

#[test]
fn clipping_paint_pulls_towards_the_wet_side_then_the_tread_bites_again() {
    for (side, wet, dry) in [(-1.0, 2, 3), (1.0, 3, 2)] {
        let (mut game, _) = start();
        let at = ahead(&game, 1.5) + game.rover.rot * Vec3::X * (side * 0.39);
        game.splash(2, 0.22, at + Vec3::Y * 0.1, Vec3::ZERO);
        go(&mut game, 0.9, 1.0);
        assert!(game.paint.on_wheel(0, wet).much > 0.9);
        assert_eq!(game.paint.on_wheel(0, dry).much, 0.0);
        assert!(game.rover.wheels[wet].slip > game.rover.wheels[dry].slip + 1.0);
        assert!(-game.rover.ang.y * side > 0.2);
        go(&mut game, 0.9, 1.0);
        assert!(game.paint.on_wheel(0, wet).much > 0.5, "still printing");
        assert!(game.rover.wheels[wet].slip < 0.2);
        assert!(game.rover.ang.y.abs() < 0.1);
    }
}

#[test]
fn tyres_can_dig_through_a_spill_on_a_soft_climb() {
    use tango_core::world::{Surface, World};
    for surface in [Surface::Mud, Surface::Snow] {
        let hill = World::bench(surface, 0.0, -0.1);
        let mut game = Game::in_world(hill.into(), Vec2::splat(1000.0), 0.0);
        game.force_sky(Some(Sky::FAIR));
        go(&mut game, 1.0, 0.0);
        let at = ahead(&game, 1.5);
        game.splash(1, 1.0, at, Vec3::ZERO);
        go(&mut game, 5.0, 1.0);
        assert!(game.paint.on_wheel(0, 0).much > 0.0);
        assert!(game.rover.pos.z < at.z - 1.0, "{surface:?}");
    }
}

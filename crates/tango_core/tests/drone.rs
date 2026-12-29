// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's helper drone, flown as the player flies it.

use tango_core::cargo::rack_centre;
use tango_core::drone::{Phase, RANGE, Stick};
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::kit::{Fitting, Spot};
use tango_core::rover::Controls;

fn run(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
}

/// Out on the open grass with the drone fitted and nobody about.
fn field() -> Game {
    let mut game = Game::in_world(crate::shared_island(), Vec2::new(2300.0, 2500.0), 0.0);
    game.fit(Fitting::Drone);
    run(&mut game, 1.0);
    game
}

fn tagged(game: &Game, tag: &str) -> usize {
    island::tagged(&game.items, tag).unwrap()
}

/// Work the sticks until it hangs at `to`, as a careful pilot would.
fn fly_to(game: &mut Game, to: Vec3, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        let d = &game.drone;
        let off = ((to - d.pos) * 1.4 - d.vel * 0.25).clamp_length_max(6.0);
        game.drone.stick = Some(Stick { go: Vec2::new(off.x, -off.z) / 6.5, lift: off.y / 2.6, yaw: 0.0 });
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
}

/// Stand a thing on the ground beside the rover.
fn lay(game: &mut Game, i: usize, off: Vec2) -> Vec3 {
    let at = game.rover.pos.xz() + off;
    let it = &mut game.items[i];
    it.pos = Vec3::new(at.x, game.world.height(at.x, at.y) + it.half.y + 0.01, at.y);
    (it.rot, it.vel, it.ang, it.carried) = (Default::default(), Vec3::ZERO, Vec3::ZERO, false);
    it.wake();
    it.pos
}

#[test]
fn it_fetches_a_tin_and_sets_it_on_the_lid_when_called() {
    let mut game = field();
    let tin = game.tins[0].item;
    let at = lay(&mut game, tin, Vec2::new(5.0, 2.0));
    game.launch_drone().unwrap();
    fly_to(&mut game, at + Vec3::Y * 1.5, 4.0);
    fly_to(&mut game, at + Vec3::Y * 0.4, 3.0);
    assert_eq!(game.drone_claw(), Ok(Some(tin)), "drone {:?}, tin {:?}", game.drone.pos, game.items[tin].pos);
    fly_to(&mut game, at + Vec3::Y * 2.0, 3.0);
    assert!(game.items[tin].pos.y > at.y + 1.0, "it never came off the ground");
    game.drone.stick = None;
    game.drone.recall();
    run(&mut game, 25.0);
    assert_eq!(game.drone.phase, Phase::Home);
    assert!(game.aboard(tin), "tin {:?}, lid {:?}", game.items[tin].pos, rack_centre(&game.rover));
}

#[test]
fn a_light_part_let_go_over_its_place_is_bolted_on() {
    let mut game = field();
    let lamps = tagged(&game, "kit-lamps");
    game.kit.fitted.retain(|t| t != "kit-lamps");
    let at = lay(&mut game, lamps, Vec2::new(-3.0, -2.0));
    run(&mut game, 0.5);
    assert!(!game.rover.spec.headlamps);
    game.launch_drone().unwrap();
    fly_to(&mut game, at + Vec3::Y * 1.5, 4.0);
    fly_to(&mut game, at + Vec3::Y * 0.35, 3.0);
    assert_eq!(game.drone_claw(), Ok(Some(lamps)));
    assert_eq!(game.drone_place(lamps), None);
    let place = game.rover.pos + game.rover.rot * Fitting::Lamps.room(&game.rover.spec).0;
    fly_to(&mut game, place + Vec3::Y * 1.4, 5.0);
    // Well clear of the crane, which stands over the bumper.
    fly_to(&mut game, place + Vec3::Y * 0.85, 4.0);
    assert_eq!(game.drone_place(lamps), Some(Spot::On), "lamps {:?}, place {place:?}", game.items[lamps].pos);
    game.drone_claw().unwrap();
    assert!(game.kit.wears("kit-lamps") && game.rover.spec.headlamps);
}

#[test]
fn a_battery_stays_on_the_ground() {
    let mut game = field();
    let pack = (0..game.items.len()).find(|&i| Fitting::of(game.items[i].kind) == Some(Fitting::Pack)).unwrap();
    let at = lay(&mut game, pack, Vec2::new(4.0, 0.0));
    let top = Vec3::Y * game.items[pack].half.y;
    game.launch_drone().unwrap();
    fly_to(&mut game, at + top + Vec3::Y * 1.4, 4.0);
    fly_to(&mut game, at + top + Vec3::Y * 0.3, 3.0);
    assert_eq!(game.drone_claw(), Ok(Some(pack)));
    fly_to(&mut game, at + Vec3::Y * 3.0, 4.0);
    assert!(game.items[pack].pos.y < at.y + 0.1, "it lifted {} kg", game.items[pack].mass);
    assert!(game.drone.strain > 0.8);
}

#[test]
fn it_comes_home_by_itself_from_too_far_or_too_flat() {
    let mut game = field();
    game.launch_drone().unwrap();
    let from = game.drone.pos;
    fly_to(&mut game, from + Vec3::new(-RANGE * 1.3, 25.0, 0.0), 30.0);
    assert!(game.drone.phase != Phase::Out, "still going at {}", game.drone.pos.distance(from));
    game.drone.stick = None;
    for _ in 0..60 {
        if game.drone.phase != Phase::Home {
            run(&mut game, 1.0);
        }
    }
    assert_eq!(game.drone.phase, Phase::Home);
    // It fills itself from the rover.
    let (wh, was) = (game.rover.battery_wh, game.drone.charge);
    assert!(was < 1.0);
    run(&mut game, 5.0);
    assert!(game.drone.charge > was && game.rover.battery_wh < wh);
    game.launch_drone().unwrap();
    run(&mut game, 1.0);
    game.drone.charge = 0.05;
    run(&mut game, 10.0);
    assert_eq!(game.drone.phase, Phase::Home);
}

#[test]
fn it_takes_a_new_player_little_to_own_one() {
    let mut game = crate::new_game();
    let hall = game.world.plots.halls[0];
    game.place_rover(hall.centre, hall.yaw);
    run(&mut game, 1.5);
    assert!(game.launch_drone().is_err(), "nobody is given one");
    let i = tagged(&game, "kit-drone");
    assert_eq!(game.owing(i), Some(4));
    assert!(game.bench_parts().contains(&i), "the spanners reach the counter");
    assert!(game.bench_put(i, Spot::On).is_err(), "it has to be paid for");
    let best = game.nails(tango_core::island::Town::Saltgrass).into_iter().map(|job| game.pay(job)).max().unwrap();
    assert!(best >= 4, "one job off the depot's board covers it, not {best}");
    game.stores.credit = best;
    game.bench_put(i, Spot::On).unwrap();
    assert_eq!(game.stores.credit, best - 4);
    game.launch_drone().unwrap();
    run(&mut game, 0.5);
    assert!(game.bench_put(i, Spot::Ground).is_err());
    assert!(game.items[i].pos.distance(game.drone.pos) < 0.2, "what flies is what was on the counter");
}

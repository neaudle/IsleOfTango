// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Supper out at the long table (`feast.rs`).

use crate::new_game;
use tango_core::cargo::{ADRIFT, ItemKind};
use tango_core::chompy::Task;
use tango_core::feast::Stage;
use tango_core::game::Game;
use tango_core::game::save::{resume, snapshot};
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::island::plans::PLANS;
use tango_core::pasts::Event;
use tango_core::rover::Controls;
use tango_core::supper::Pot;
use tango_core::weather::Sky;

/// Just before supper on a dry day, with a finished table and fish in at the Line House.
fn dusk(kg: f32) -> (Game, usize) {
    dusk_with(kg, 5)
}

/// The same with only so much of the table there.
fn dusk_with(kg: f32, pieces: usize) -> (Game, usize) {
    let mut game = new_game();
    game.place_rover(Vec2::new(2300.0, 2300.0), 0.0);
    game.force_sky(Some(Sky::FAIR));
    game.clock = (3.0 * 24.0 + 16.95) * 3600.0;
    game.gather();
    game.look_up();
    game.get_made(0, pieces);
    let house = PLANS[0].home(&game.world).unwrap();
    game.supper.pots.insert(house, Pot::of(kg));
    (game, house)
}

fn run(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 20.0) as usize {
        game.tick(&Controls::default(), 0.05);
    }
}

fn until(game: &mut Game, most: f32, what: &str, so: impl Fn(&Game) -> bool) {
    for _ in 0..(most * 2.0) as usize {
        if so(game) {
            return;
        }
        run(game, 0.5);
    }
    let out: Vec<_> = game.people.iter().filter(|p| p.outdoors()).map(|p| (p.name, p.doing, p.at(), p.bowl.is_some())).collect();
    let pot = game.item_of(ItemKind::Cookpot).map(|i| game.items[i].pos);
    panic!("not {what} after {most} s at {:.0}, pot at {pot:?}: {:?}, {out:?}", game.minute_of_day(), game.supper.feast);
}

fn stage(game: &Game) -> Option<Stage> {
    game.supper.feast.as_ref().map(|f| f.stage)
}

#[test]
fn supper_goes_out_to_the_table_and_the_pot_comes_home_empty() {
    let (mut game, house) = dusk(6.0);
    let pot = game.item_of(ItemKind::Cookpot).unwrap();
    until(&mut game, 90.0, "on its way",|g| stage(g) == Some(Stage::Out));
    assert!(game.people.iter().any(|p| p.carrying == Some(pot)), "in somebody's arms");
    assert_eq!(game.guests(house).count(), 0, "nobody goes in to a supper that is out");
    until(&mut game, 180.0, "on the table", |g| stage(g) == Some(Stage::Served));
    run(&mut game, 2.0);
    let it = &game.items[pot];
    assert!(!it.carried && it.pos.xz().distance(PLANS[0].at) < 0.2 && (it.rot * Vec3::Y).y > 0.99, "it stands there by itself: {}", it.pos);
    let full = it.mass;
    let cook = game.supper.feast.as_ref().unwrap().cook;
    assert!(game.people[cook].after().is_none(), "they have done with carrying it");
    until(&mut game, 240.0, "company", |g| g.people.iter().filter(|p| p.bowl.is_some()).count() >= 2);
    assert!(game.items[pot].mass < full, "what they have is out of the pot");

    // Half way through a spoonful it is all still there.
    let mut again = resume(&snapshot(&game).unwrap()).unwrap();
    run(&mut game, 3.0);
    run(&mut again, 3.0);
    assert!(snapshot(&game).unwrap() == snapshot(&again).unwrap());

    let who = |g: &Game| g.supper.feast.as_ref().map(|f| f.had.keys().copied().collect::<Vec<_>>());
    until(&mut game, 120.0, "the cook as well", |g| who(g).is_some_and(|had| had.contains(&cook)));
    until(&mut game, 420.0, "neighbours too", |g| who(g).is_some_and(|had| had.iter().any(|&i| g.people[i].house != Some(house))));
    until(&mut game, 700.0, "home again", |g| g.supper.feast.is_none());
    assert_eq!(game.items[pot].pos, ADRIFT);
    assert!(!game.supper.pots.contains_key(&house) && game.people.iter().all(|p| p.bowl.is_none()));
    assert!(game.pasts.of_house(house).iter().any(|p| matches!(p.event, Event::CameRound { .. })));
}

#[test]
fn a_pot_that_is_knocked_off_the_table_is_picked_up_and_one_that_is_spilt_is_the_end_of_it() {
    let (mut game, _) = dusk(6.0);
    let pot = game.item_of(ItemKind::Cookpot).unwrap();
    until(&mut game, 200.0, "on the table", |g| stage(g) == Some(Stage::Served));
    let beside = |g: &Game, off: f32| Vec3::new(PLANS[0].at.x + off, g.world.height(PLANS[0].at.x + off, PLANS[0].at.y) + 0.13, PLANS[0].at.y);
    let at = beside(&game, 4.0);
    game.items[pot].stand(at, Quat::IDENTITY);
    run(&mut game, 1.0);
    until(&mut game, 120.0, "back on it", |g| g.served(PLANS[0].at).is_some());
    let at = beside(&game, 4.0) + Vec3::Y * 0.06;
    game.items[pot].stand(at, Quat::from_rotation_z(1.6));
    until(&mut game, 5.0, "spilt", |g| g.supper.feast.as_ref().is_some_and(|f| f.bowls == 0));
    until(&mut game, 240.0, "taken home", |g| g.supper.feast.is_none() && g.items[pot].pos == ADRIFT);
}

#[test]
fn nobody_eats_out_in_the_rain_or_with_no_table_to_eat_at() {
    let (mut game, _) = dusk(6.0);
    game.force_sky(Some(Sky { rain: 0.8, ..Sky::FAIR }));
    run(&mut game, 30.0);
    assert!(game.supper.feast.is_none());
    let (mut game, _) = dusk_with(6.0, 4);
    for _ in 0..30 {
        run(&mut game, 1.0);
        assert!(game.supper.feast.is_none());
    }
}

#[test]
fn chompy_takes_a_full_pot_by_the_lip_and_sets_it_down_without_spilling_any() {
    let (mut game, _) = dusk(6.0);
    let pot = game.item_of(ItemKind::Cookpot).unwrap();
    until(&mut game, 200.0, "on the table", |g| stage(g) == Some(Stage::Served));
    // On the road, well away from anybody with a spoon.
    game.place_rover(Vec2::new(2596.0, 2372.0), 0.0);
    run(&mut game, 2.0);
    let ahead = game.rover.pos + game.rover.forward() * 0.95;
    let at = Vec3::new(ahead.x, game.world.height(ahead.x, ahead.z) + 0.125, ahead.z);
    game.items[pot].stand(at, Quat::IDENTITY);
    run(&mut game, 0.5);
    let full = game.items[pot].mass;
    let level = |g: &Game| (g.items[pot].rot * Vec3::Y).y;
    game.arm.chompy.start(Task::Fetch(pot));
    let mut least = 1.0f32;
    for _ in 0..160 {
        run(&mut game, 0.05);
        least = least.min(level(&game));
    }
    assert!(game.arm.held.is_some_and(|h| h.item == pot && h.anchor[1] > 0.04), "by the lip: {:?}, {:?}", game.arm.held, game.arm.chompy.task);
    assert!(game.arm.chompy.task == Task::Carry && least > 0.9, "carried level: {least}, {:?}", game.arm.chompy.task);
    game.arm.chompy.start(Task::Lay(at));
    until(&mut game, 10.0, "set down", |g| g.arm.held.is_none());
    run(&mut game, 1.0);
    assert!(level(&game) > 0.97 && game.items[pot].pos.distance(at) < 0.15, "it stands: {} {}", level(&game), game.items[pot].pos - at);
    assert_eq!(game.items[pot].mass, full, "with everything in it");
}

#[test]
fn when_both_tables_are_ready_the_outdoor_supper_is_local() {
    use tango_core::island::moor;
    let (mut game, _) = dusk(6.0);
    game.place_rover(moor::GREEN, 0.0);
    game.get_made(1, PLANS[1].pieces.len());
    let creel = game.boats.all[1].house.unwrap();
    game.supper.pots.insert(creel, Pot::of(3.0));
    until(&mut game, 120.0, "supper by the pitch", |g| g.served(moor::TABLE).is_some());
    assert!(game.eats_out(creel));
}

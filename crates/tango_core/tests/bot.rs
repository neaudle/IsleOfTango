// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The depot's own cooler and the dinner tins it carries, lived alongside
//! as the player's rover would: its round, what the islanders do with its
//! rack, and what happens when the two coolers get in each other's way.

use crate::shared_island as island;
use tango_core::game::events::BotEvent::{Hoisted, Loaded, SetUp};
use tango_core::game::events::MotionEvent::Knock;
use tango_core::game::events::PeopleEvent::{Answered, Handed, Righted};
use tango_core::bot::{self, Leg};
use tango_core::cargo;
use tango_core::game::{Event, Game};
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::island::{self, MARO, RENN};
use tango_core::people::{self, Answer};
use tango_core::rover::{Controls, Rover};

/// A game with the player's rover parked well out of the way, and Renn up
/// at the mast where the dinner goes.
fn game() -> Game {
    let mut game = Game::in_world(island(), Vec2::new(2300.0, 2500.0), 0.0);
    crate::mend_the_dish(&mut game);
    game
}

fn run(game: &mut Game, input: Controls, seconds: f32) -> Vec<Event> {
    let mut seen = Vec::new();
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
        seen.append(&mut game.events);
    }
    seen
}

fn run_until(game: &mut Game, limit: f32, mut done: impl FnMut(&Game) -> bool) -> (bool, Vec<Event>) {
    let mut seen = Vec::new();
    for _ in 0..(limit * 60.0) as usize {
        game.tick(&Controls::default(), 1.0 / 60.0);
        seen.append(&mut game.events);
        if done(game) {
            return (true, seen);
        }
    }
    (false, seen)
}

/// Move the island clock and stand everybody where that hour has them.
fn at_hour(game: &mut Game, hour: f64) {
    let day = (game.clock / 86_400.0).floor();
    game.clock = day * 86_400.0 + hour * 3600.0;
    people::settle(&mut game.people, &game.errands, &game.world, game.clock);
}

/// Set the depot's cooler down on the road `short` metres before a stop,
/// already on its way there.
fn on_the_road(game: &mut Game, leg: Leg, short: f32) {
    let world = game.world.clone();
    let (from, to) = if leg == Leg::Up { (bot::BAY, bot::MAST_STOP) } else { (bot::MAST_STOP, bot::BAY) };
    let route = world.route(from, to);
    let mut left = 0.0;
    let mut i = route.len() - 1;
    while i > 1 && left < short {
        left += route[i].distance(route[i - 1]);
        i -= 1;
    }
    let heading = people::heading_to(route[i + 1] - route[i]);
    let b = game.bot.as_mut().unwrap();
    b.rover = Rover::parked(b.rover.spec.clone(), &world, route[i], heading);
    b.set_out(&world, leg);
}

/// Stand a tin on the cooler's rack, as if somebody had just set it there.
fn rack(game: &mut Game, tin: usize) {
    let r = &game.bot.as_ref().unwrap().rover;
    let it = &mut game.items[game.tins[tin].item];
    it.pos = cargo::rack_centre(r) + r.up() * (it.half.y + 0.012);
    it.rot = r.rot;
    it.vel = Vec3::ZERO;
    it.ang = Vec3::ZERO;
    it.carried = false;
    it.wake();
}

fn on_rack(game: &Game, tin: usize) -> bool {
    game.bot.as_ref().unwrap().carries(&game.items[game.tins[tin].item])
}

#[test]
fn the_depot_loads_dinner_and_the_cooler_sets_out_with_it() {
    // The game opens at 12:20 with dinner on the sorting crate. Nobody is
    // told to do anything: its drone hoists it over, and the cooler leaves at
    // half past with the tin riding loose on its rack.
    let mut game = game();
    assert_eq!(game.tin_shelved(0), Some(false));
    assert!(game.tins[0].full && !game.tins[1].full);
    let (left, seen) = run_until(&mut game, 40.0, |g| g.bot.as_ref().unwrap().at().distance(bot::BAY) > 12.0);
    assert!(seen.contains(&Event::Bot(Hoisted(game.tins[0].item))), "the drone never loaded it: {:?}", game.bot.as_ref().unwrap().drone);
    assert!(left, "it never left its bay");
    let b = game.bot.as_ref().unwrap();
    assert_eq!(b.leg, Leg::Up);
    assert!(on_rack(&game, 0), "dinner is not on the rack");
    assert!(game.minute_of_day() >= bot::LEAVES, "it left early, at minute {}", game.minute_of_day());
    assert!(!b.rover.tipped());
}

#[test]
fn maro_loads_dinner_when_the_drone_cannot() {
    let mut game = game();
    let day = game.day();
    game.bot.as_mut().unwrap().gave_up = Some(day);
    let (left, seen) = run_until(&mut game, 60.0, |g| g.bot.as_ref().unwrap().leg == Leg::Up);
    assert!(left && seen.contains(&Event::Bot(Loaded(MARO, game.tins[0].item))), "{:?}", game.people[MARO].doing);
}

#[test]
fn it_goes_without_dinner_at_last_call_and_only_once_a_day() {
    let mut game = game();
    // Somebody has walked off with the tin.
    let it = &mut game.items[game.tins[0].item];
    it.pos = Vec3::new(2300.0, 200.0, 2400.0);
    game.clock = (3.0 * 24.0 + 12.0) * 3600.0 + 58.0 * 60.0;
    run(&mut game, Controls::default(), 3.0);
    assert_eq!(game.bot.as_ref().unwrap().leg, Leg::Depot, "it waits for its tin until last call");
    let (left, _) = run_until(&mut game, 20.0, |g| g.bot.as_ref().unwrap().leg == Leg::Up);
    assert!(left, "it never gave up waiting");
    // Home again the same afternoon, it stays put.
    let world = game.world.clone();
    let b = game.bot.as_mut().unwrap();
    b.rover = Rover::parked(b.rover.spec.clone(), &world, bot::BAY, bot::BAY_HEADING);
    b.set_out(&world, Leg::Depot);
    game.clock = (3.0 * 24.0 + 13.0) * 3600.0 + 20.0 * 60.0;
    run(&mut game, Controls::default(), 5.0);
    assert_eq!(game.bot.as_ref().unwrap().leg, Leg::Depot);
}

#[test]
fn the_tins_change_over_at_the_relay() {
    // It arrives with dinner. Renn takes that off and sets yesterday's
    // empty on the rack, and only then does it start for home.
    let mut game = game();
    at_hour(&mut game, 16.0);
    on_the_road(&mut game, Leg::Up, 45.0);
    rack(&mut game, 0);
    let (arrived, _) = run_until(&mut game, 60.0, |g| g.bot.as_ref().unwrap().leg == Leg::Mast);
    assert!(arrived, "it never reached the relay: {:?}", game.bot.as_ref().unwrap().at());
    assert!(on_rack(&game, 0), "dinner fell off on the last of the climb");
    let (left, seen) = run_until(&mut game, 90.0, |g| g.bot.as_ref().unwrap().leg == Leg::Down);
    assert!(left, "it never started home: Renn is {:?}", game.people[RENN].doing);
    assert_eq!(game.tin_shelved(0), Some(true), "dinner is not on Renn's box");
    assert!(seen.contains(&Event::Bot(Loaded(RENN, game.tins[1].item))));
    assert!(on_rack(&game, 1), "the empty is not on the rack");
    assert!(game.bot.as_ref().unwrap().rover.up().y > 0.9);
    // A couple of hours later the dinner has been eaten.
    assert!(game.tins[0].full);
    game.clock += 2.2 * 3600.0;
    run(&mut game, Controls::default(), 2.5);
    assert!(!game.tins[0].full, "nobody ate it");
}

#[test]
fn the_empty_comes_home_and_goes_out_full_the_next_day() {
    let mut game = game();
    at_hour(&mut game, 16.5);
    on_the_road(&mut game, Leg::Down, 30.0);
    game.bot.as_mut().unwrap().run_day = Some(game.day());
    // Dinner went up today: the first tin is at the relay, the second is coming down.
    let (shelf, _) = island::tin_shelf(&game.world, true, 0);
    game.items[game.tins[0].item].pos = shelf;
    rack(&mut game, 1);
    let (home, _) = run_until(&mut game, 40.0, |g| g.bot.as_ref().unwrap().leg == Leg::Depot);
    assert!(home, "it never got back to its bay");
    let (shelved, _) = run_until(&mut game, 60.0, |g| g.tin_shelved(1) == Some(false));
    assert!(shelved, "Maro never took the empty in: {:?}", game.people[MARO].doing);
    assert!(!game.tins[1].full);
    run(&mut game, Controls::default(), 2.5);
    // Filled before the next run, loaded, and away again.
    game.clock = (game.day() as f64 + 1.0) * 86_400.0 + 11.6 * 3600.0;
    run(&mut game, Controls::default(), 2.5);
    assert!(game.tins[1].full, "nobody filled it for today");
    at_hour(&mut game, 12.1);
    let (left, seen) = run_until(&mut game, 80.0, |g| g.bot.as_ref().unwrap().leg == Leg::Up);
    assert!(left, "it did not go out the next day");
    assert!(seen.contains(&Event::Bot(Hoisted(game.tins[1].item))));
    run(&mut game, Controls::default(), 3.0);
    assert!(on_rack(&game, 1));
}

#[test]
fn it_stops_for_the_rover_and_then_goes_round_it() {
    // The player parks across its way out of the yard. It pulls up short,
    // waits, backs off and goes round, and neither of them ends up over.
    let mut game = game();
    let (out, _) = run_until(&mut game, 60.0, |g| g.bot.as_ref().unwrap().at().distance(bot::BAY) > 14.0);
    assert!(out);
    // Squarely on the line it means to drive, five metres on.
    let bot = game.bot.as_ref().unwrap();
    let d = bot.driver.as_ref().unwrap();
    let from = bot.rover.pos.xz();
    let block = d.path[d.next..].iter().copied().find(|p| p.distance(from) > 5.0).unwrap();
    let ahead = (block - from).normalize();
    let block = from + ahead * 5.0;
    let heading = bot.rover.heading() + std::f32::consts::PI;
    game.place_rover(block, heading);
    let held = Controls { handbrake: true, ..Default::default() };
    let mut nearest = f32::MAX;
    let mut braking_frames = 0;
    let mut backed_up = false;
    let mut stopped = false;
    let mut passed = false;
    for _ in 0..(25.0 * 60.0) as usize {
        game.tick(&held, 1.0 / 60.0);
        let b = &game.bot.as_ref().unwrap().rover;
        let gap = b.pos.distance(game.rover.pos);
        nearest = nearest.min(gap);
        if !stopped && b.brake_lights() {
            braking_frames += 1;
        }
        backed_up |= stopped && b.speed() < -0.2 && b.lamps(1.0).1;
        stopped |= gap < 3.0 && b.vel.length() < 0.1;
        passed |= (b.pos.xz() - block).dot(ahead) > 3.0;
    }
    assert!(braking_frames >= 6, "too brief to see it braking ({braking_frames} frames)");
    assert!(backed_up, "no reversing lamps on the detour");
    assert!(stopped, "it never pulled up for the rover in its way: nearest {nearest:.2}");
    assert!(passed, "it never got past");
    assert!(nearest > 0.55, "they came to {nearest:.2} m: one went through the other");
    assert!(game.rover.pos.xz().distance(block) < 0.6, "the rover was shoved {:.2} m", game.rover.pos.xz().distance(block));
    assert!(!game.rover.tipped() && !game.bot.as_ref().unwrap().rover.tipped());
    assert!(on_rack(&game, 0), "dinner did not survive the detour");
}

#[test]
fn the_two_coolers_are_solid_to_each_other() {
    // Driven into from behind at speed, the parked one is knocked along
    // and the one that hit it is stopped: neither passes through.
    let mut game = game();
    at_hour(&mut game, 9.0);
    let b = &game.bot.as_ref().unwrap().rover;
    let (ahead, heading, start) = (b.forward().xz().normalize(), b.heading(), b.pos.xz());
    game.place_rover(start - ahead * 6.0, heading);
    let seen = run(&mut game, Controls { throttle: 1.0, ..Default::default() }, 3.0);
    let b = &game.bot.as_ref().unwrap().rover;
    assert!(b.pos.xz().distance(start) > 0.3, "it was not moved by the knock");
    assert!((b.pos.xz() - game.rover.pos.xz()).dot(ahead) > 0.5, "the rover went through it");
    assert!(seen.iter().any(|e| matches!(e, Event::Motion(Knock(v)) if *v > 1.8)), "no knock was felt: {seen:?}");
}

#[test]
fn a_neighbour_sets_it_back_on_its_wheels() {
    let mut game = game();
    at_hour(&mut game, 9.0);
    let b = &mut game.bot.as_mut().unwrap().rover;
    b.rot = Quat::from_rotation_z(1.5) * b.rot;
    b.pos.y += 0.1;
    let (up, seen) = run_until(&mut game, 40.0, |g| g.bot.as_ref().unwrap().rover.up().y > 0.9);
    assert!(up, "nobody came: Maro is {:?}", game.people[MARO].doing);
    let seen = [seen, run(&mut game, Controls::default(), 1.0)].concat();
    assert!(seen.contains(&Event::Bot(SetUp(MARO))), "{seen:?}");
    assert!(!seen.iter().any(|e| matches!(e, Event::People(Righted(_)))), "that is for the player's rover");
}

#[test]
fn spilled_dinner_can_be_carried_up_by_the_rover() {
    // The tin is the rover's to carry if it picks it up. Maro leaves a
    // dinner on the rover's rack alone and points up the hill when asked;
    // Renn lifts it off himself.
    let mut game = game();
    at_hour(&mut game, 14.0);
    let item = game.tins[0].item;
    let maro = game.people[MARO].at();
    game.place_rover(maro + Vec2::new(2.2, 0.4), people::heading_to(Vec2::new(-2.2, -0.4)));
    let it = &mut game.items[item];
    it.pos = cargo::rack_centre(&game.rover) + Vec3::Y * (it.half.y + 0.012);
    it.rot = game.rover.rot;
    it.carried = false;
    it.wake();
    game.bot.as_mut().unwrap().run_day = Some(game.day());
    let seen = crate::wiggle(&mut game, 8.0);
    assert!(game.aboard(item), "Maro took a dinner that was on its way up: {:?}", game.people[MARO].doing);
    assert!(seen.contains(&Event::People(Answered(MARO, Answer::Point))), "{seen:?}");
    let renn = game.people[RENN].at();
    game.place_rover(renn + Vec2::new(2.2, 1.2), people::heading_to(Vec2::new(-2.2, -1.2)));
    let it = &mut game.items[item];
    it.pos = cargo::rack_centre(&game.rover) + Vec3::Y * (it.half.y + 0.012);
    it.rot = game.rover.rot;
    it.vel = Vec3::ZERO;
    it.wake();
    let (shelved, seen) = run_until(&mut game, 40.0, |g| g.tin_shelved(0) == Some(true));
    assert!(seen.contains(&Event::People(Handed(RENN, item))), "Renn never took it: {:?}", game.people[RENN].doing);
    assert!(shelved, "he never put it down");
}

#[test]
fn a_save_keeps_the_round_where_it_was() {
    let mut game = game();
    at_hour(&mut game, 14.0);
    on_the_road(&mut game, Leg::Up, 200.0);
    rack(&mut game, 0);
    game.bot.as_mut().unwrap().run_day = Some(game.day());
    run(&mut game, Controls::default(), 4.0);
    let text = game.save();
    let before = game.bot.as_ref().unwrap().at();
    let mut again = Game::in_world(island(), Vec2::new(2300.0, 2500.0), 0.0);
    again.load(&text).unwrap();
    let b = again.bot.as_ref().unwrap();
    assert_eq!(b.leg, Leg::Up);
    assert_eq!(b.run_day, Some(game.day()));
    assert!(b.at().distance(before) < 0.01);
    assert!(on_rack(&again, 0), "the tin did not come back on the rack");
    assert_eq!(again.tin_shelved(1), Some(true));
    assert_eq!((again.tins[0].full, again.tins[1].full), (true, false));
    // And it carries on up the hill.
    run(&mut again, Controls::default(), 6.0);
    let b = again.bot.as_ref().unwrap();
    assert!(b.at().distance(before) > 8.0, "it did not drive on after the load");
    assert!(on_rack(&again, 0));
    // A save from before there was a second cooler still loads, with it at home.
    let mut old: serde_json::Value = serde_json::from_str(&text).unwrap();
    old.as_object_mut().unwrap().remove("bot");
    old.as_object_mut().unwrap().remove("tins");
    again.load(&old.to_string()).unwrap();
    assert_eq!(again.bot.as_ref().unwrap().leg, Leg::Depot);
    assert!(again.bot.as_ref().unwrap().at().distance(bot::BAY) < 0.5);
}

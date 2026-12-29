// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The ferry across the Narrows, used as a rover would use it: drive on at
//! one slip, ride the deck over, drive off at the other.
//!
//! The deck's place is part of the world it belongs to, so every test here
//! builds an island of its own.

use tango_core::game::events::ExplorationEvent::Found;
use tango_core::game::events::PeopleEvent::{Finished, Handed};
use std::f32::consts::FRAC_PI_2;
use std::sync::Arc;
use tango_core::cargo::{self, Item, ItemKind};
use tango_core::ferry::{self, CROSSING, Ferry, SAILINGS, TURNAROUND};
use tango_core::game::{Event, Game};
use tango_core::game::events::FerryEvent::{Boarded, Sailed, Landed};
use tango_core::ledger::Deed;
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island::{self, HALLA, SORREL};
use tango_core::people::Doing;
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

fn game() -> Game {
    let mut game = Game::in_world(Arc::new(World::new(42)), island::START, 0.0);
    game.bot = None;
    game
}

/// Jump to a time on day 5 and let the ferry and everybody settle into it.
fn at_time(game: &mut Game, hour: f64, minute: f64) {
    game.clock = 5.0 * 86_400.0 + hour * 3600.0 + minute * 60.0;
    game.sail();
    tango_core::people::settle(&mut game.people, &game.errands, &game.world, game.clock);
}

fn run(game: &mut Game, input: Controls, seconds: f32) -> Vec<Event> {
    let mut seen = Vec::new();
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
        seen.append(&mut game.events);
    }
    seen
}

fn idle() -> Controls {
    Controls::default()
}

/// Set the rover down on the middle of the deck, nose to the east.
fn park_on_deck(game: &mut Game) {
    let world = game.world.clone();
    let deck = world.deck.as_ref().unwrap();
    game.place_rover(deck.centre(), FRAC_PI_2);
    run(game, idle(), 1.0);
    assert!(game.on_ferry() && game.rover.grounded_wheels() == 4, "the rover stands on the deck");
}

#[test]
fn the_timetable_runs_four_round_trips_and_lies_west_overnight() {
    let at = |h: f32, m: f32| Ferry::at(h * 60.0 + m);
    assert_eq!(at(3.0, 0.0).berth, Some(false), "it lies at the west slip through the night");
    assert_eq!(at(3.0, 0.0).next, (false, SAILINGS[0]));
    assert_eq!(at(5.0, 50.0).ramps[0], 0.0, "the west ramp is down before the first sailing");
    assert!(at(5.0, 59.5).ramps[0] > 0.5 && at(5.0, 55.0).warning(), "the lamp flashes and the ramp comes up before it goes");
    let mid = at(6.0, CROSSING / 2.0);
    assert!(mid.berth.is_none() && mid.eastbound && (mid.across - 0.5).abs() < 0.01 && mid.ramps == [1.0, 1.0]);
    let over = at(6.0, CROSSING + 5.0);
    assert_eq!((over.berth, over.across, over.ramps[1]), (Some(true), 1.0, 0.0), "at the east slip with the ramp down");
    assert_eq!(over.next, (true, SAILINGS[0] + TURNAROUND));
    assert_eq!(at(23.0, 0.0).berth, Some(false), "and home again after the last run");
    assert_eq!(at(23.0, 0.0).next, (false, SAILINGS[0]));
    // It never jumps: no minute of the day moves it further than a boat goes.
    let mut last = at(0.0, 0.0).across;
    for half_minute in 1..2880 {
        let now = Ferry::at(half_minute as f32 * 0.5).across;
        assert!((now - last).abs() < 0.012, "a jump of {} at minute {}", now - last, half_minute as f32 * 0.5);
        last = now;
    }
}

#[test]
fn a_rover_drives_on_at_the_slip_rides_the_deck_over_and_drives_off_on_the_far_island() {
    let mut game = game();
    at_time(&mut game, 9.0, 40.0);
    assert_eq!(game.ferry.berth, Some(false));
    // Up the slip under its own power, onto the deck, and stop.
    game.place_rover(island::on_slip(false, 14.0, 0.0), FRAC_PI_2);
    let mut seen = run(&mut game, idle(), 1.0);
    assert!(!game.on_ferry());
    for _ in 0..600 {
        let ahead = game.world.deck.as_ref().unwrap().local(game.rover.pos.xz()).y;
        let go = if ahead < -1.0 { 0.6 } else { 0.0 };
        game.tick(&Controls { throttle: go, handbrake: go == 0.0, ..idle() }, 1.0 / 60.0);
    }
    assert!(game.on_ferry() && game.rover.speed() < 0.2, "parked aboard, {:?}", game.rover.pos);
    assert_eq!(game.world.ground(game.rover.pos.x, game.rover.pos.z).surface, Surface::Deck);
    let safe = game.safe.0;
    // A parcel on the rack and a loose one on the deck come too.
    let rack = cargo::rack_centre(&game.rover) + Vec3::Y * 0.08;
    game.items[1] = Item::at(ItemKind::Parcel, rack, game.rover.rot);
    let deck_spot = game.world.deck.as_ref().unwrap().to_world(Vec2::new(1.2, -3.0));
    game.items[2] = Item::on_ground(ItemKind::Parcel, &game.world, deck_spot.x, deck_spot.y, 0.3);
    // Twenty minutes to wait and seventy under way: three real minutes.
    seen.extend(run(&mut game, idle(), (20.0 + CROSSING + 4.0) * 2.0));
    assert_eq!(game.ferry.berth, Some(true), "the ferry is at the east slip");
    assert!(game.on_ferry() && !game.rover.flooded && game.rover.up().y > 0.95, "the rover crossed dry and upright at {:?}", game.rover.pos);
    assert!(game.rover.pos.xz().distance(island::SLIP_EAST) < 12.0);
    assert!(game.aboard(1), "the parcel is still on the rack");
    assert!(ferry::aboard(game.world.deck.as_ref().unwrap(), game.items[2].pos), "the loose parcel is still on the deck");
    assert!(game.safe.0.distance(safe) < 1.0, "a moving deck is never remembered as safe ground");
    let crossing: Vec<_> = seen.iter().filter_map(|event| match event {
        Event::Ferry(step) => Some(*step),
        _ => None,
    }).collect();
    assert_eq!(crossing, [Boarded, Sailed(true), Landed(true)]);
    assert_eq!(game.ledger.count(|d| matches!(d, Deed::Crossed(true))), 1);
    // And off up the far slip.
    seen.extend(run(&mut game, Controls { throttle: 0.7, ..idle() }, 9.0));
    seen.extend(run(&mut game, idle(), 2.0));
    let here = game.rover.pos;
    assert!(here.x > island::SLIP_EAST.x + 6.0 && !game.on_ferry() && !game.rover.flooded, "ashore on the east island at {here:?}");
    let landing = game.world.place_named(island::EAST_SLIP).unwrap();
    assert!(seen.contains(&Event::Exploration(Found(landing))), "the landing goes in the logbook");
    assert!(game.safe.0.x > island::SLIP_EAST.x, "the far shore is safe ground to be fetched back to");
}

#[test]
fn the_raised_ramps_and_bulwarks_keep_a_careless_rover_aboard_under_way() {
    for (heading, steer) in [(FRAC_PI_2, 0.0), (-FRAC_PI_2, 0.0), (FRAC_PI_2, 1.0), (0.0, 0.0), (std::f32::consts::PI, 0.3)] {
        let mut game = game();
        at_time(&mut game, 10.0, 30.0);
        assert!(game.ferry.berth.is_none());
        let world = game.world.clone();
        game.place_rover(world.deck.as_ref().unwrap().centre(), heading);
        run(&mut game, Controls { throttle: 1.0, steer, ..idle() }, 8.0);
        assert!(game.on_ferry() && !game.rover.flooded, "heading {heading} steer {steer}: still aboard at {:?}", world.deck.as_ref().unwrap().local(game.rover.pos.xz()));
    }
}

#[test]
fn a_save_made_in_mid_crossing_comes_back_on_the_deck() {
    let mut game = game();
    at_time(&mut game, 14.0, 20.0);
    park_on_deck(&mut game);
    run(&mut game, idle(), 5.0);
    let text = game.save();
    let (pos, clock) = (game.rover.pos, game.clock);
    // The ferry carries on; then the save is loaded into the same world.
    run(&mut game, idle(), 30.0);
    assert!(game.rover.pos.distance(pos) > 100.0);
    game.load(&text).unwrap();
    assert_eq!(game.clock, clock);
    run(&mut game, idle(), 2.0);
    assert!(game.on_ferry() && game.rover.pos.distance(pos) < 30.0 && !game.rover.flooded, "back aboard at {:?}", game.rover.pos);
    // Halla is standing at her place by the rail again, not trotting after
    // it for the rest of the crossing.
    let at = game.world.deck.as_ref().unwrap().local(game.people[HALLA].at());
    assert!(matches!(game.people[HALLA].doing, Doing::At(_)), "Halla is {:?} after the load", game.people[HALLA].doing);
    assert!(at.distance(Vec2::new(-1.65, 0.4)) < 0.6, "Halla is at {at:?} on the deck");
}

#[test]
fn the_belt_starts_the_carding_engine_and_the_greens_reach_the_depot() {
    let mut game = game();
    at_time(&mut game, 11.0, 0.0);
    // Each brought to its owner on the rack, as a parcel would be.
    for (errand, who) in [(island::BELT_ERRAND, island::BRAM), (island::GREENS_ERRAND, island::MARO)] {
        assert_eq!(game.errands[errand].who, who);
        let item = game.errands[errand].item;
        game.place_rover(game.people[who].at() + Vec2::new(-1.6, 0.4), 0.0);
        let rack = cargo::rack_centre(&game.rover) + Vec3::Y * 0.08;
        game.items[item] = Item::at(game.items[item].kind, rack, game.rover.rot);
        let seen = run(&mut game, idle(), 16.0);
        assert!(seen.contains(&Event::People(Handed(who, item))), "{} never took it: {:?}", game.people[who].name, game.people[who].doing);
    }
    assert_eq!(game.items[game.errands[island::GREENS_ERRAND].item].kind, ItemKind::Greens);
    // The belt goes on in Bram's own time, and then the engine runs.
    let mut seen = Vec::new();
    for _ in 0..40 {
        seen.extend(run(&mut game, idle(), 30.0));
        if seen.contains(&Event::People(Finished(island::BELT_ERRAND))) {
            break;
        }
    }
    assert!(seen.contains(&Event::People(Finished(island::BELT_ERRAND))), "Bram never got the belt on: {:?}", game.errands[island::BELT_ERRAND].stage);
}

#[test]
fn the_skipper_keeps_to_the_deck_all_day_and_the_shepherd_meets_the_afternoon_boat() {
    let mut game = game();
    // A dry day: what a shower does to it is in tests/weather.rs.
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.place_rover(Vec2::new(2300.0, 2500.0), 0.0);
    at_time(&mut game, 4.0, 0.0);
    assert_eq!(game.people[HALLA].doing, Doing::Indoors);
    let deck_of = |game: &Game| game.world.deck.as_ref().unwrap().local(game.people[HALLA].at());
    // Only the clock, the ferry and the people are stepped: a day in a blink.
    let mut events = Vec::new();
    let mut met_boat = false;
    let dt = 1.0 / 20.0;
    while game.clock < 5.0 * 86_400.0 + 23.0 * 3600.0 {
        game.clock += dt as f64 * 30.0;
        game.sail();
        let around = tango_core::people::Around {
            words: &[],
            world: &game.world,
            rover: &mut game.rover,
            arm: &mut game.arm,
            items: &mut game.items,
            clock: game.clock,
            over: 0.0,
            shown: None,
            gesture: None,
            bot: None,
            bot_over: 0.0,
            chores: &[], owed: &[], tasks: &[], sore: &[], bogged: 0.0, sights: &[], towing: None, found: &[],
        };
        tango_core::people::step(&mut game.people, &mut game.errands, around, dt, &mut events);
        let minute = game.minute_of_day();
        if (360.0..1270.0).contains(&minute) {
            let at = deck_of(&game);
            assert!(game.people[HALLA].outdoors() && at.distance(Vec2::new(-1.65, 0.4)) < 0.6, "Halla is at her place on the deck at {minute}: {at:?}");
            assert!((game.people[HALLA].pos.y - game.world.deck.as_ref().unwrap().height).abs() < 0.2);
        }
        let sorrel = &game.people[SORREL];
        if (912.0..955.0).contains(&minute) && sorrel.at().distance(island::on_slip(true, 24.0, 1.9)) < 0.5 {
            met_boat |= game.ferry.berth == Some(true);
        }
    }
    assert!(met_boat, "Sorrel is standing on the landing when the afternoon boat is in");
    assert_eq!(game.people[HALLA].doing, Doing::Indoors, "and Halla has walked home from the west slip");
}

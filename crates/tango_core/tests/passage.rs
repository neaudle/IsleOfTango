// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Neighbours taking the ferry: down to the slip, over on the deck, a visit
//! and home again. The deck belongs to its world, so each test has its own.

use tango_core::ferry;
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::island;
use tango_core::people::{self, Doing};
use tango_core::rover::Controls;
use tango_core::weather::Sky;

const DT: f32 = 1.0 / 20.0;

/// An island at this hour of day 5, dry, with everybody where they would be.
fn at(hour: f64) -> Game {
    let mut game = Game::in_world(crate::shared_island(), island::START, 0.0);
    game.place_rover(Vec2::new(2300.0, 2500.0), 0.0);
    game.bot = None;
    game.force_sky(Some(Sky::FAIR));
    game.clock = (5.0 * 24.0 + hour) * 3600.0;
    game.sail();
    people::settle(&mut game.people, &game.errands, &game.world, game.clock);
    game
}

fn step(game: &mut Game) {
    game.clock += DT as f64 * 30.0;
    game.sail();
    game.step_truck(&Controls::default(), DT);
    let around = people::Around { words: &[], world: &game.world, rover: &mut game.rover, arm: &mut game.arm, items: &mut game.items, clock: game.clock, over: 0.0, shown: None, gesture: None, bot: None, bot_over: 0.0, chores: &[], owed: &[], tasks: &[], sore: &[], bogged: 0.0, sights: &[], towing: None, found: &[] };
    people::step(&mut game.people, &mut game.errands, around, DT, &mut Vec::new());
}

fn hour(game: &Game) -> f64 {
    game.clock.rem_euclid(86_400.0) / 3600.0
}

fn named(game: &Game, name: &str) -> usize {
    game.people.iter().position(|p| p.name == name).unwrap()
}

fn east(p: Vec2) -> bool {
    p.x > 4400.0
}

#[test]
fn travellers_cross_on_the_deck_visit_and_are_home_by_night() {
    let mut game = at(4.0);
    let deck = game.world.clone();
    let deck = deck.deck.as_ref().unwrap();
    // What each did, and when: went aboard for a crossing, and got off it.
    let mut crossings: Vec<Vec<(bool, f64)>> = vec![Vec::new(); game.people.len()];
    let mut was: Vec<bool> = vec![false; game.people.len()];
    let (mut waited, mut together, mut waved) = (0, 0, false);
    let mut resumed = false;
    let mut walking_home = false;
    let pia = named(&game, "Pia");
    while hour(&game) < 23.5 {
        if !resumed && hour(&game) >= 14.5 {
            let seats = |game: &Game| game.people.iter().filter(|p| p.riding()).map(|p| (p.name, deck.local(p.at()))).collect::<Vec<_>>();
            let before = seats(&game);
            assert!(before.len() >= 2, "{before:?}, and {:?}", ["Mattis", "Lusa"].map(|n| &game.people[named(&game, n)]).map(|p| (p.name, p.at(), p.doing, p.passage_line())));
            game.load(&game.save()).unwrap();
            assert_eq!(seats(&game), before);
            resumed = true;
        }
        // Back on her own island, but still walking home from the last boat.
        let p = &game.people[pia];
        if !walking_home && hour(&game) > 21.0 && !p.travelling() && p.doing == Doing::Walking && !deck.covers(p.at()) {
            let at = p.at();
            game.load(&game.save()).unwrap();
            assert_eq!(game.people[pia].at(), at);
            assert!(game.people[pia].outdoors() && game.people[pia].room.is_none());
            walking_home = true;
        }
        step(&mut game);
        let now = hour(&game);
        let sailing = game.ferry.berth.is_none();
        let mut aboard = 0;
        for (i, p) in game.people.iter().enumerate().filter(|(_, p)| p.station.is_none()) {
            let on = p.outdoors() && ferry::aboard(deck, p.pos);
            if sailing && on {
                aboard += 1;
                let l = deck.local(p.at()).abs();
                assert!(l.x < 2.3 && l.y < 6.0, "{} is at {l:?} on the deck at {now:.2}", p.name);
                if !was[i] {
                    crossings[i].push((game.ferry.eastbound, now));
                }
                waved |= p.wave > 0.0;
            }
            // Nobody gets over the water any other way.
            if p.outdoors() && !on {
                assert!(game.world.water_level(p.pos.x, p.pos.z) < p.pos.y + 0.3, "{} is in the sea at {} at {now:.2}", p.name, p.at());
            }
            was[i] = sailing && on;
            waited += (p.waiting_at(false) || p.waiting_at(true)) as u32;
        }
        together = together.max(aboard);
    }
    for (name, there, back) in [("Mattis", 8.0, 14.0), ("Pia", 10.0, 20.0), ("Lusa", 12.0, 14.0), ("Hedda", 16.0, 18.0), ("Odde", 18.0, 20.0)] {
        let i = named(&game, name);
        let p = &game.people[i];
        let times: Vec<f64> = crossings[i].iter().map(|c| c.1.floor()).collect();
        assert_eq!(times, [there, back], "{name} crossed at {:?}", crossings[i]);
        assert_eq!(crossings[i][0].0, !east(p.door), "{name} goes over first");
        assert_eq!(p.doing, Doing::Indoors, "{name} is home by night, not at {}", p.at());
        assert!(!p.travelling());
    }
    assert!(walking_home);
    assert!(together >= 2, "somebody has company on the way over");
    assert!(waited > 0, "somebody waits at a slip");
    assert!(waved, "and is waved to");
}

#[test]
fn an_hour_dropped_into_finds_travellers_where_the_boats_would_have_them() {
    let aboard = |game: &Game, name: &str| ferry::aboard(game.world.deck.as_ref().unwrap(), game.people[named(game, name)].pos);
    let game = at(14.5);
    assert!(aboard(&game, "Lusa") && aboard(&game, "Mattis"));
    let mut game = at(10.5);
    assert!(aboard(&game, "Pia"));
    // And they stay aboard, and get off at the other side.
    for _ in 0..(75.0 * 2.0 / DT) as usize {
        step(&mut game);
    }
    let pia = &game.people[named(&game, "Pia")];
    assert!(!ferry::aboard(game.world.deck.as_ref().unwrap(), pia.pos) && east(pia.at()), "Pia is at {}", pia.at());
    let game = at(15.0);
    let pia = &game.people[named(&game, "Pia")];
    assert!(east(pia.at()) && pia.outdoors() && pia.travelling());
    // No traveller shares a place on the deck or the bench with anybody.
    let mut game = game;
    for h in 0..48 {
        game.clock = (5.0 * 24.0 + h as f64 * 0.5 + 0.01) * 3600.0;
        game.sail();
        people::settle(&mut game.people, &game.errands, &game.world, game.clock);
        let out: Vec<_> = game.people.iter().filter(|p| p.outdoors()).collect();
        for (i, a) in out.iter().enumerate() {
            for b in &out[i + 1..] {
                assert!(!(a.travelling() || b.travelling()) || a.at().distance(b.at()) > 0.4, "{} and {} at {:.1}", a.name, b.name, h as f64 * 0.5);
            }
        }
    }
}

#[test]
fn a_save_in_mid_crossing_keeps_passengers_aboard() {
    let mut game = at(12.4);
    for _ in 0..200 {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
    let lusa = named(&game, "Lusa");
    assert!(game.people[lusa].riding());
    let text = game.save();
    for _ in 0..1200 {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
    game.load(&text).unwrap();
    assert!(game.people[lusa].riding(), "still aboard before the first frame");
    for _ in 0..200 {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
    let deck = game.world.deck.as_ref().unwrap();
    assert!(game.people[lusa].riding() && ferry::aboard(deck, game.people[lusa].pos), "Lusa is at {}", game.people[lusa].at());
    assert!(matches!(game.people[lusa].doing, Doing::At(_)));
}

#[test]
fn whoever_misses_the_boat_does_not_walk_into_the_sea_after_it() {
    let mut game = at(9.0);
    let pia = named(&game, "Pia");
    // Held up at home until it has gone: the next would have her back too late to be worth it.
    let door = game.people[pia].door;
    while hour(&game) < 10.02 {
        step(&mut game);
        let y = game.world.height(door.x, door.y);
        game.people[pia].pos = door.extend(y).xzy();
    }
    while hour(&game) < 13.0 {
        step(&mut game);
        assert!(!game.people[pia].riding() && !east(game.people[pia].at()));
    }
    // Coming home, there is always a next boat to wait for.
    let mut game = at(17.9);
    let hedda = named(&game, "Hedda");
    let off = island::on_slip(false, 80.0, 1.0);
    while hour(&game) < 18.02 {
        step(&mut game);
        let y = game.world.height(off.x, off.y);
        game.people[hedda].pos = off.extend(y).xzy();
    }
    while hour(&game) < 19.0 {
        step(&mut game);
    }
    assert!(game.people[hedda].waiting_at(false), "Hedda is {:?} at {}", game.people[hedda].doing, game.people[hedda].at());
}

#[test]
fn a_late_passenger_does_not_resume_in_two_places() {
    let mut game = at(22.0);
    let lusa = named(&game, "Lusa");
    assert!(game.people[lusa].room.is_some());
    // She missed the last boat and is still at the west slip.
    let mut saved = game.people[lusa].save();
    saved.pos = island::at_shelter(false, Vec2::new(0.0, 2.0)).to_array();
    let population = game.people.len();
    game.people[lusa].restore(&game.world, &game.ferry, population, &saved);
    step(&mut game);
    let p = &game.people[lusa];
    assert!(p.outdoors() && p.travelling() && p.room.is_none());
}

#[test]
fn a_full_ferry_leaves_room_for_wheels_and_the_overflow_waits_ashore() {
    let mut game = at(10.5);
    let pia = named(&game, "Pia");
    // A group making the same trip, more than the rails can hold.
    game.people.extend(vec![game.people[pia].clone(); 16]);
    people::settle(&mut game.people, &game.errands, &game.world, game.clock);
    let deck = game.world.deck.as_ref().unwrap();
    let mut aboard = Vec::new();
    let mut waiting = Vec::new();
    for p in game.people.iter().filter(|p| p.riding() || p.waiting_at(false)) {
        let places = if p.riding() {
            assert!(deck.local(p.at()).x.abs() > 1.5);
            &mut aboard
        } else {
            assert!(!east(p.at()) && !deck.covers(p.at()));
            &mut waiting
        };
        assert!(places.iter().all(|at: &Vec2| at.distance(p.at()) > 0.9));
        places.push(p.at());
    }
    assert_eq!(aboard.len(), 12);
    assert!(waiting.len() >= 5);
}
